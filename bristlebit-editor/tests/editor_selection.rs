// tests/editor_selection.rs — what Delete, Duplicate and the menus do with what
// is selected (step 1-16), through the real editor.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::ui::{menu_entries, HierarchySelection, MenuKind, Page, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use common::{canvas_pixel_for_grid, click_page, open_menu, press, EditorHarness};

fn tile(x: i32, y: i32, solid: bool, tag: &str) -> TileRecord {
    TileRecord::new(x, y, 1, 's', Color::White, Color::Reset, solid, false, tag)
}

/// A level of 12 by 8 in a project of its own, with one script.
fn level(tag: &str, fill: impl FnOnce(&mut LevelGrid)) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("selection_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.rhai"), "let a = 1;\n").unwrap();
    let mut grid = LevelGrid::new(12, 8);
    fill(&mut grid);
    let path = dir.join("m.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    h
}

fn put(grid: &mut LevelGrid, tile: TileRecord) {
    grid.place(tile.x, tile.y, tile.layer, tile);
}
fn click_cell(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.click(px, py);
}
fn point_at(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.move_mouse(px, py);
}
fn pick(h: &mut EditorHarness, what: HierarchySelection) {
    press(h, WidgetId::HierarchyRow(what));
}
fn tiles(h: &EditorHarness) -> Vec<(i32, i32)> {
    h.state.grid().tiles.keys().map(|(x, y, _)| (*x, *y)).collect()
}
fn spawns(h: &EditorHarness) -> Vec<(&str, f32, f32)> {
    h.state.grid().spawns.iter().map(|(n, x, y)| (n.as_str(), *x, *y)).collect()
}

/// Whether the title bar says something with `words` in it.
fn says(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}

/// Clicks a line of a menu by its name. `false` when it is grey: a menu stays
/// open when a grey line is clicked.
fn choose(h: &mut EditorHarness, kind: MenuKind, name: &str) -> bool {
    open_menu(h, kind);
    let names: Vec<String> = menu_entries(kind).into_iter().map(|l| l.label).collect();
    let n = names.iter().position(|l| l == name).unwrap_or_else(|| panic!("{name}: {names:?}"));
    press(h, WidgetId::MenuItem(kind, n));
    let grey = h.state.active_menu().is_some();
    if grey {
        h.key(Key::Escape);
    }
    h.frame();
    !grey
}

fn open_the_script(h: &mut EditorHarness) {
    let files = h.state.file_browser_files();
    let n = files.iter().position(|f| f.contains("a.rhai")).unwrap();
    press(h, WidgetId::FileBrowserRow(n));
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Script));
}

// ── Delete ───────────────────────────────────────────────────────────────────

/// With the Select tool and nothing to delete, Del erased what the mouse was on.
#[test]
fn r220_del_in_select_only_deletes_what_is_selected() {
    let mut h = level("del", |g| {
        put(g, tile(5, 5, false, "gem"));
        put(g, tile(7, 5, false, "gem"));
    });
    let all = [(5, 5), (7, 5)];
    h.key(Key::Q);

    point_at(&mut h, 5, 5);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), all, "nothing is selected");
    assert!(says(&mut h, "Nothing is selected"));

    click_cell(&mut h, 3, 3);
    point_at(&mut h, 5, 5);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), all, "empty ground is selected");
    assert!(says(&mut h, "Nothing is there"));

    assert_eq!(h.state.undo_len(), 0);

    click_cell(&mut h, 7, 5);
    point_at(&mut h, 5, 5);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), [(5, 5)], "the selected one, not the one under the mouse");
}

#[test]
fn r220_del_with_a_drawing_tool_erases_under_the_mouse() {
    let mut h = level("del_tool", |g| {
        put(g, tile(5, 5, false, "gem"));
        put(g, tile(7, 5, false, "gem"));
        g.spawns.push(("gate".into(), 9.0, 5.0));
    });
    for key in [Key::R, Key::B] {
        h.key(key);
    }
    point_at(&mut h, 5, 5);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), [(7, 5)]);
    // Something that is selected goes before what the mouse is on.
    pick(&mut h, HierarchySelection::Spawn(0));
    point_at(&mut h, 7, 5);
    h.key(Key::Delete);
    assert!(spawns(&h).is_empty() && tiles(&h) == [(7, 5)]);
}

// ── Pages without the map ────────────────────────────────────────────────────

/// Edit > Delete on the Script page took away a spawn that nobody saw.
#[test]
fn r221_delete_on_the_script_page_deletes_nothing() {
    let mut h = level("page_delete", |g| g.spawns.push(("gate".into(), 9.0, 5.0)));
    pick(&mut h, HierarchySelection::Spawn(0));
    open_the_script(&mut h);
    let works = choose(&mut h, MenuKind::Edit, "Delete");
    assert_eq!(spawns(&h), [("gate", 9.0, 5.0)]);
    assert!(!works, "it is grey");
}

/// Other lines left the script for the map, and Undo on the page of the settings
/// changed the level behind it.
#[test]
fn r221_edit_and_level_are_grey_where_there_is_no_map() {
    let mut h = level("pages", |g| {
        put(g, tile(5, 5, false, "gem"));
        g.spawns.push(("gate".into(), 9.0, 5.0));
    });
    // Something to undo and something to paste, so that nothing is grey only
    // for want of it.
    h.key(Key::C);
    let (a, b) = (canvas_pixel_for_grid(&h, 5, 5), canvas_pixel_for_grid(&h, 6, 6));
    h.drag(a, b);
    h.key(Key::Escape);
    click_cell(&mut h, 3, 3);
    pick(&mut h, HierarchySelection::Spawn(0));
    let before = (h.state.undo_len(), h.state.grid().to_level_data().to_ron().unwrap());
    assert_eq!(before.0, 1);

    open_the_script(&mut h);
    for page in ["script", "settings"] {
        if page == "settings" {
            assert!(choose(&mut h, MenuKind::Edit, "Editor Settings..."));
        }
        let in_page = |h: &EditorHarness| match page {
            "script" => matches!(h.state.mode(), EditorMode::Script),
            _ => matches!(h.state.mode(), EditorMode::EditorSettings),
        };
        assert!(in_page(&h), "{page}");
        for kind in [MenuKind::Edit, MenuKind::Level] {
            for line in menu_entries(kind) {
                if ["Editor Settings...", "Tilesets...", "Animation Clips..."]
                    .contains(&line.label.as_str())
                {
                    continue; // pages of their own
                }
                assert!(!choose(&mut h, kind, &line.label), "{page}: {} is not grey", line.label);
                assert!(in_page(&h), "{page}: {} left the page", line.label);
            }
        }
    }
    h.key(Key::Escape);
    let after = (h.state.undo_len(), h.state.grid().to_level_data().to_ron().unwrap());
    assert_eq!(after, before, "the level is as it was");
}

/// Undo and Redo are for the script there, and still work.
#[test]
fn r221_undo_on_the_script_page_is_for_the_script() {
    let mut h = level("script_undo", |_| {});
    click_cell(&mut h, 3, 3);
    open_the_script(&mut h);
    h.type_text("x");
    assert!(h.state.script_undo_len() > 0);
    assert!(choose(&mut h, MenuKind::Edit, "Undo"));
    assert_eq!(h.state.script_buffer()[0], "let a = 1;");
    assert!(choose(&mut h, MenuKind::Edit, "Redo"));
    assert_ne!(h.state.script_buffer()[0], "let a = 1;");
    click_page(&mut h, Page::Map);
    assert_eq!(tiles(&h), [(3, 3)]);
}

// ── Duplicate ────────────────────────────────────────────────────────────────

/// The copy was called `gate Copy` each time, stood one cell down and right even
/// outside the level or in a wall, and was not selected.
#[test]
fn r222_a_duplicated_spawn_gets_a_free_name_and_cell_and_is_selected() {
    let mut h = level("spawn", |g| {
        g.spawns.push(("gate".into(), 11.0, 7.0)); // the last cell
        g.spawns.push(("gate 2".into(), 10.0, 7.0));
        put(g, tile(10, 6, true, "wall"));
        let mut exit = ObjectRecord::new(11.0, 6.0, 1);
        exit.next_level = Some("other.level".into());
        g.add_object(exit);
        g.add_object(ObjectRecord::player(1.0, 1.0, 0));
    });
    // From the right-click menu, and with the key.
    for key in [false, true] {
        let gate = HierarchySelection::Spawn(0);
        if key {
            pick(&mut h, gate);
            h.ctrl(Key::D);
        } else {
            let (px, py) = common::middle_of(&h, WidgetId::HierarchyRow(gate));
            h.right_click(px, py);
            let lines = &h.state.context_menu().unwrap().items;
            let n = lines.iter().position(|(name, _)| *name == "Duplicate").unwrap();
            press(&mut h, WidgetId::ContextMenuRow(n));
        }
        h.frame();
        assert_eq!(spawns(&h).len(), 3);
        let (name, x, y) = spawns(&h)[2];
        assert_eq!(name, "gate 3");
        assert!((0.0..12.0).contains(&x) && (0.0..8.0).contains(&y), "{x},{y}");
        let taken = [(11.0, 7.0), (10.0, 7.0), (10.0, 6.0), (11.0, 6.0), (1.0, 1.0)];
        assert!(!taken.contains(&(x, y)), "{x},{y}");
        // The copy is selected: Del takes it away, and nothing else.
        h.key(Key::Delete);
        assert_eq!(spawns(&h), [("gate", 11.0, 7.0), ("gate 2", 10.0, 7.0)]);
    }
}

#[test]
fn ctrl_d_twice_makes_two_copies_and_undo_takes_them_back() {
    let mut h = level("twice", |g| put(g, tile(5, 5, false, "gem")));
    h.key(Key::Q);
    click_cell(&mut h, 5, 5);
    point_at(&mut h, 9, 2); // the mouse does not matter
    h.ctrl(Key::D);
    h.ctrl(Key::D);
    assert_eq!(tiles(&h), [(5, 5), (6, 5), (7, 5)]);
    assert!(h.state.grid().tiles.values().all(|t| t.tag == "gem"));
    assert_eq!(h.state.undo_len(), 2);
    h.ctrl(Key::Z);
    assert_eq!(tiles(&h), [(5, 5), (6, 5)]);
    h.ctrl(Key::Z);
    assert_eq!(tiles(&h), [(5, 5)]);
    // What was selected is gone, so there is nothing to copy.
    h.ctrl(Key::D);
    assert_eq!(tiles(&h), [(5, 5)]);

    h.ctrl(Key::Y);
    h.ctrl(Key::Y);
    assert_eq!(tiles(&h).len(), 3);
}

#[test]
fn a_spawn_is_duplicated_twice_and_undone() {
    let mut h = level("spawn_twice", |g| g.spawns.push(("gate".into(), 5.0, 5.0)));
    pick(&mut h, HierarchySelection::Spawn(0));
    h.ctrl(Key::D);
    h.ctrl(Key::D);
    let names: Vec<_> = spawns(&h).iter().map(|s| s.0).collect();
    assert_eq!(names, ["gate", "gate 2", "gate 3"]);
    for left in [2, 1] {
        h.ctrl(Key::Z);
        assert_eq!(spawns(&h).len(), left);
    }
}

#[test]
fn nothing_is_duplicated_on_a_locked_layer() {
    let mut h = level("locked", |g| put(g, tile(5, 5, false, "gem")));
    press(&mut h, WidgetId::LayersButton);
    press(&mut h, WidgetId::LayerLocked(1));
    press(&mut h, WidgetId::LayersButton);
    h.key(Key::Q);
    click_cell(&mut h, 5, 5);
    h.ctrl(Key::D);
    assert_eq!(tiles(&h), [(5, 5)]);
    assert_eq!(h.state.undo_len(), 0);
    assert!(says(&mut h, "Main is locked"));
}

#[test]
fn duplicate_is_in_the_edit_menu_between_paste_and_delete() {
    let lines = menu_entries(MenuKind::Edit);
    let at = lines.iter().position(|l| l.label == "Duplicate").expect("no Duplicate");
    assert_eq!(lines[at - 1].label, "Paste");
    assert_eq!(lines[at + 1].label, "Delete");
    assert_eq!(lines[at].key, "Ctrl+D");

    let mut h = level("menu", |g| put(g, tile(5, 5, false, "gem")));
    // Grey with nothing and with an empty cell selected, wherever the mouse was
    // before.
    h.key(Key::Q);
    point_at(&mut h, 5, 5);
    assert!(!choose(&mut h, MenuKind::Edit, "Duplicate"));
    click_cell(&mut h, 3, 3);
    assert!(!choose(&mut h, MenuKind::Edit, "Duplicate"));
    // Nor does the key copy what the mouse is on.
    point_at(&mut h, 5, 5);
    h.ctrl(Key::D);
    h.key(Key::B);
    h.ctrl(Key::D);
    assert_eq!(tiles(&h), [(5, 5)]);

    h.key(Key::Q);
    click_cell(&mut h, 5, 5);
    assert!(choose(&mut h, MenuKind::Edit, "Duplicate"));
    assert_eq!(tiles(&h), [(5, 5), (6, 5)]);
}

// ── Objects and the ground under them (step 1-19) ────────────────────────────

fn object(name: &str, x: f32, y: f32) -> ObjectRecord {
    ObjectRecord { name: name.into(), glyph: 'o', ..ObjectRecord::new(x, y, 1) }
}
/// The names of the objects, in their order, with their cells.
fn objects(h: &EditorHarness) -> Vec<(&str, i32, i32)> {
    let all = h.state.grid().objects.values();
    all.map(|o| (o.name.as_str(), o.cell().0, o.cell().1)).collect()
}
fn only(h: &EditorHarness, name: &str) -> ObjectRecord {
    h.state.grid().objects.values().find(|o| o.name == name).expect(name).clone()
}

/// A chest on a floor, with a chest on the layer above it and nothing beside it.
fn chest_on_floor(tag: &str) -> EditorHarness {
    level(tag, |g| {
        put(g, tile(5, 5, false, "floor"));
        g.add_object(object("Chest", 5.0, 5.0));
    })
}

#[test]
fn deleting_and_copying_an_object_never_touches_the_ground() {
    let mut h = chest_on_floor("ground");
    let floor = h.state.grid().tiles.clone();
    h.key(Key::Q);
    click_cell(&mut h, 5, 5);
    h.key(Key::Delete);
    assert!(objects(&h).is_empty());
    assert!(says(&mut h, "Chest is deleted"));
    assert_eq!(h.state.grid().tiles, floor);
    h.ctrl(Key::Z);
    assert_eq!(objects(&h), [("Chest", 5, 5)]);
    h.ctrl(Key::D);
    assert_eq!(objects(&h), [("Chest", 5, 5)], "nothing is selected any more");
    click_cell(&mut h, 5, 5);
    h.ctrl(Key::D);
    h.ctrl(Key::D);
    assert_eq!(objects(&h), [("Chest", 5, 5), ("Chest 2", 6, 5), ("Chest 3", 7, 5)]);
    assert_eq!(h.state.grid().tiles, floor);
}

/// A click takes the object, and another click on it the ground under it.
#[test]
fn a_second_click_selects_what_is_behind() {
    let mut h = level("behind", |g| {
        put(g, tile(5, 5, false, "floor"));
        g.add_object(object("Chest", 5.0, 5.0));
        g.add_object(ObjectRecord { layer: 2, ..object("Bird", 5.0, 5.0) });
    });
    h.key(Key::Q);
    for name in ["BIRD", "CHEST", "FLOOR", "BIRD"] {
        click_cell(&mut h, 5, 5);
        assert!(says(&mut h, name), "{name} is in the Inspector");
    }
    // On a layer that is hidden it is not there for the mouse.
    press(&mut h, WidgetId::LayersButton);
    press(&mut h, WidgetId::LayerShown(2));
    press(&mut h, WidgetId::LayersButton);
    click_cell(&mut h, 8, 2);
    click_cell(&mut h, 5, 5);
    assert!(says(&mut h, "CHEST"));
}

/// The brush paints under an object, and the eraser says what removes one.
#[test]
fn the_brush_and_the_eraser_only_change_the_ground() {
    let mut h = level("brush", |g| {
        g.add_object(object("Chest", 5.0, 5.0));
    });
    click_cell(&mut h, 5, 5);
    assert_eq!((tiles(&h), objects(&h)), (vec![(5, 5)], vec![("Chest", 5, 5)]));
    h.key(Key::E);
    click_cell(&mut h, 5, 5);
    assert_eq!((tiles(&h), objects(&h)), (vec![], vec![("Chest", 5, 5)]));
    assert!(!says(&mut h, "Del removes"), "there was ground to erase");
    click_cell(&mut h, 5, 5);
    assert!(says(&mut h, "The eraser only removes ground. Del removes Chest."));
    assert_eq!(objects(&h).len(), 1);
    h.key(Key::Delete);
    assert!(objects(&h).is_empty(), "and it does");
}

#[test]
fn an_object_on_a_locked_layer_stays_as_it_is() {
    let mut h = chest_on_floor("locked_object");
    press(&mut h, WidgetId::LayersButton);
    press(&mut h, WidgetId::LayerLocked(1));
    press(&mut h, WidgetId::LayersButton);
    // Another layer is in use: it is the object's own that counts.
    h.key(Key::Key1);
    h.key(Key::Q);
    click_cell(&mut h, 5, 5);
    for key in [Key::Delete, Key::Semicolon] {
        h.key(key);
    }
    h.ctrl(Key::D);
    assert_eq!((objects(&h), h.state.undo_len()), (vec![("Chest", 5, 5)], 0));
    assert!(says(&mut h, "Main is locked"));
}

// ── Copies of a player ───────────────────────────────────────────────────────

fn drag_area(h: &mut EditorHarness, key: Key, from: (i32, i32), to: (i32, i32)) {
    h.key(key);
    let (a, b) = (canvas_pixel_for_grid(h, from.0, from.1), canvas_pixel_for_grid(h, to.0, to.1));
    h.drag(a, b);
}
fn paste_at(h: &mut EditorHarness, x: i32, y: i32) {
    h.key(Key::V);
    click_cell(h, x, y);
}

#[test]
fn a_copy_of_the_player_is_the_next_player_and_leaves_the_camera() {
    let mut h = level("copy_player", |g| {
        g.add_object(ObjectRecord { name: "Hero".into(), ..ObjectRecord::player(2.0, 2.0, 0) });
    });
    h.key(Key::Q);
    click_cell(&mut h, 2, 2);
    h.ctrl(Key::D);
    let (hero, copy) = (only(&h, "Hero"), only(&h, "Hero 2"));
    assert_eq!((hero.driven_by(), hero.camera_follow), (Some(0), true));
    assert_eq!((copy.driven_by(), copy.camera_follow), (Some(1), false));
    // Eight players are all there can be.
    for _ in 0..7 {
        h.ctrl(Key::D);
    }
    let drivers: Vec<_> = h.state.grid().objects.values().map(|o| o.driven_by()).collect();
    let mut expected: Vec<_> = (0..8).map(Some).collect();
    expected.push(None);
    assert_eq!(drivers, expected);
    assert!(says(&mut h, "All 8 players have an object already, so nobody plays Hero 9."));
    // Without a camera anywhere else, a copy would keep it.
    let mut h = level("copy_camera", |g| {
        g.add_object(ObjectRecord { name: "Hero".into(), ..ObjectRecord::player(2.0, 2.0, 0) });
    });
    drag_area(&mut h, Key::C, (1, 1), (3, 3));
    h.key(Key::Q);
    click_cell(&mut h, 2, 2);
    h.key(Key::Delete);
    paste_at(&mut h, 6, 3);
    assert_eq!(only(&h, "Hero").driven_by(), Some(0));
    assert!(only(&h, "Hero").camera_follow);
}

#[test]
fn cutting_and_pasting_changes_nothing_about_a_player_and_takes_the_ground_along() {
    let mut h = level("cut_player", |g| {
        put(g, tile(3, 2, false, "floor"));
        g.add_object(object("Before", 0.0, 0.0));
        g.add_object(ObjectRecord { name: "Hero".into(), ..ObjectRecord::player(3.0, 2.0, 0) });
        g.add_object(object("Next", 4.0, 2.0));
    });
    let hero = only(&h, "Hero");
    drag_area(&mut h, Key::X, (3, 2), (4, 3));
    assert_eq!((tiles(&h), objects(&h)), (vec![], vec![("Before", 0, 0)]));
    assert_eq!(h.state.undo_len(), 1, "ground and objects are one step");
    paste_at(&mut h, 7, 5);
    assert_eq!(tiles(&h), [(7, 5)]);
    assert_eq!(objects(&h), [("Before", 0, 0), ("Hero", 7, 5), ("Next", 8, 5)]);
    assert_eq!(only(&h, "Hero"), ObjectRecord { x: 7.0, y: 5.0, ..hero.clone() });
    // A second time it is a copy.
    paste_at(&mut h, 1, 5);
    assert_eq!(
        (only(&h, "Hero 2").driven_by(), only(&h, "Hero 2").camera_follow),
        (Some(1), false)
    );
    for _ in 0..3 {
        h.ctrl(Key::Z);
    }
    assert_eq!(objects(&h), [("Before", 0, 0), ("Hero", 3, 2), ("Next", 4, 2)], "in their order");
    assert_eq!(only(&h, "Hero"), hero);
}

#[test]
fn pasting_leaves_an_object_that_is_there_alone_and_says_so() {
    let mut h = level("paste_on", |g| {
        g.add_object(object("Chest", 2.0, 2.0));
        g.add_object(object("Guard", 3.0, 2.0));
        g.add_object(object("Statue", 7.0, 5.0));
    });
    drag_area(&mut h, Key::C, (2, 2), (3, 2));
    paste_at(&mut h, 7, 5);
    assert_eq!(objects(&h)[2..], [("Statue", 7, 5), ("Guard 2", 8, 5)]);
    assert!(says(&mut h, "One object was left out: its cell has one already."));
}

// ── Make Object ──────────────────────────────────────────────────────────────

#[test]
fn a_ground_tile_becomes_an_object_with_the_same_look_and_undo_puts_it_back() {
    let mut h = level("make", |g| {
        let mut spikes = tile(5, 5, true, "spikes");
        spikes.collider_layer = "enemy".into();
        put(g, spikes);
        put(g, tile(6, 5, true, ""));
        g.add_object(object("spikes", 1.0, 1.0));
    });
    let before = h.state.grid().to_level_data().to_ron().unwrap();
    let id = common::make_object(&mut h, 5, 5);
    let made = h.state.grid().objects[&id].clone();
    assert_eq!((made.name.as_str(), made.glyph, made.tag.as_str()), ("spikes 2", 's', "spikes"));
    assert!(made.solid && !made.trigger && made.can_be_seen());
    assert_eq!((made.collider_layer.as_str(), made.size, made.order()), ("enemy", (1.0, 1.0), 10));
    assert_eq!(tiles(&h), [(6, 5)], "the ground is the object now");
    assert_eq!(h.state.undo_len(), 1);
    // It is selected, ready for a script.
    assert!(says(&mut h, "SPIKES 2"));
    h.ctrl(Key::Z);
    assert_eq!(h.state.grid().to_level_data().to_ron().unwrap(), before);
    // A plain wall was on "solid", and still is.
    let id = common::make_object(&mut h, 6, 5);
    assert_eq!(h.state.grid().objects[&id].collider_layer, "solid");
}

/// R227: the cell of a deleted spawn stayed selected, so a second Del took the
/// ground away that the spawn was on.
#[test]
fn r227_a_second_del_after_a_spawn_leaves_the_ground_alone() {
    let mut h = level("r227", |g| {
        put(g, tile(4, 4, false, "floor"));
        put(g, tile(6, 4, false, "floor"));
        g.spawns = vec![("gate".into(), 4.0, 4.0), ("well".into(), 6.0, 4.0)];
    });
    h.key(Key::Q);
    // Selected on the map, and selected in the Hierarchy.
    click_cell(&mut h, 4, 4);
    h.key(Key::Delete);
    assert_eq!(spawns(&h), [("well", 6.0, 4.0)]);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), [(4, 4), (6, 4)], "nothing is selected any more");
    pick(&mut h, HierarchySelection::Spawn(0));
    h.key(Key::Delete);
    h.key(Key::Delete);
    assert!(spawns(&h).is_empty());
    assert_eq!(tiles(&h), [(4, 4), (6, 4)]);
    assert_eq!(h.state.undo_len(), 2, "the second Del was no step");
    h.ctrl(Key::Z);
    h.ctrl(Key::Z);
    assert_eq!(spawns(&h), [("gate", 4.0, 4.0), ("well", 6.0, 4.0)]);
}
