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
use bristlebit_sim::level::old::TileRecord;
use common::{canvas_pixel_for_grid, click_page, open_menu, press, EditorHarness};

fn tile(x: i32, y: i32, solid: bool, tag: &str) -> TileRecord {
    TileRecord::new(x, y, 1, 's', Color::White, Color::Reset, solid, false, tag)
}

/// A level of 12 by 8 in a project of its own, with one script. The player
/// starts at (1, 1).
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
    h.state.grid().extra_spawns.iter().map(|(n, x, y)| (n.as_str(), *x, *y)).collect()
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

    pick(&mut h, HierarchySelection::Player);
    point_at(&mut h, 5, 5);
    h.key(Key::Delete);
    assert_eq!(tiles(&h), all, "the player is selected");
    assert!(says(&mut h, "The player cannot be deleted"));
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
        g.extra_spawns.push(("gate".into(), 9.0, 5.0));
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
    let mut h = level("page_delete", |g| g.extra_spawns.push(("gate".into(), 9.0, 5.0)));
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
        g.extra_spawns.push(("gate".into(), 9.0, 5.0));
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
        g.extra_spawns.push(("gate".into(), 11.0, 7.0)); // the last cell
        g.extra_spawns.push(("gate 2".into(), 10.0, 7.0));
        put(g, tile(10, 6, true, "wall"));
        let mut exit = tile(11, 6, false, "");
        exit.next_level = Some("other.level".into());
        put(g, exit);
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
    let mut h = level("spawn_twice", |g| g.extra_spawns.push(("gate".into(), 5.0, 5.0)));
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
    // Grey with nothing, with the ground and with the player selected, wherever
    // the mouse was before.
    h.key(Key::Q);
    point_at(&mut h, 5, 5);
    assert!(!choose(&mut h, MenuKind::Edit, "Duplicate"));
    click_cell(&mut h, 3, 3);
    assert!(!choose(&mut h, MenuKind::Edit, "Duplicate"));
    pick(&mut h, HierarchySelection::Player);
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
