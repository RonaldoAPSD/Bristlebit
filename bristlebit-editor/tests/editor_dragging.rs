// tests/editor_dragging.rs — step 1-19: objects and spawns are dragged on the map,
// and files and tiles of the palette are dragged onto it, through the real editor.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{HierarchySelection, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use bristlebit_sim::tileset::SpriteRef;
use common::{canvas_pixel_for_grid, middle_of, press, select_dock_tab, EditorHarness};

/// A project with a level of 14 by 10: moss all over Main, a chest at (3, 3) with a
/// script, a guard at (6, 3), a spawn at (9, 3), and a bird above the moss at (3, 6)
/// on Foreground. Beside it are two scripts, a picture and a clip.
fn project(tag: &str) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("dragging_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["assets/tilesets", "assets/clips"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let image = |w, h| image::RgbaImage::from_pixel(w, h, image::Rgba([200, 90, 40, 255]));
    image(16, 16).save(dir.join("hero.png")).unwrap();
    image(32, 16).save(dir.join("assets/tilesets/fx.png")).unwrap();
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
    write("open.rhai", "let a = 1;\n");
    write("talk.rhai", "let b = 1;\n");
    write(
        "assets/tilesets/fx.ron",
        r#"(name: "fx", image: "fx.png", cell_w: 16, cell_h: 16, columns: 2, rows: 1,
            regions: [(name: "a", col: 0, row: 0), (name: "b", col: 1, row: 0)])"#,
    );
    write(
        "assets/clips/pulse.ron",
        r#"(name: "pulse", tileset: "fx", frames: ["a", "b"], fps: 4.0)"#,
    );

    let mut grid = LevelGrid::new(14, 10);
    for (x, y) in (0..10).flat_map(|y| (0..14).map(move |x| (x, y))) {
        let moss = TileRecord::new(x, y, 1, ',', Color::Green, Color::Reset, false, false, "moss");
        grid.place(x, y, 1, moss);
    }
    let object = |name: &str, x, y, layer| {
        let glyph = name.chars().next().unwrap();
        ObjectRecord { name: name.into(), glyph, ..ObjectRecord::new(x, y, layer) }
    };
    grid.add_object(ObjectRecord {
        script: Some("open.rhai".into()),
        ..object("Chest", 3.0, 3.0, 1)
    });
    grid.add_object(object("Guard", 6.0, 3.0, 1));
    grid.add_object(object("Bird", 3.0, 6.0, 2));
    if tag == "look" {
        grid.add_object(ObjectRecord { fg: Color::Green, ..object("Frog", 6.0, 6.0, 1) });
    }
    grid.spawns.push(("gate".into(), 9.0, 3.0));
    let path = dir.join("m.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    select_dock_tab(&mut h, PanelId::FileBrowser);
    h
}

fn cell(h: &EditorHarness, x: i32, y: i32) -> (f32, f32) {
    canvas_pixel_for_grid(h, x, y)
}
fn drag(h: &mut EditorHarness, from: (i32, i32), to: (i32, i32)) {
    let (a, b) = (cell(h, from.0, from.1), cell(h, to.0, to.1));
    h.drag(a, b);
    h.frame();
}
fn places(h: &EditorHarness) -> Vec<(&str, i32, i32)> {
    let all = h.state.grid().objects.values();
    all.map(|o| (o.name.as_str(), o.cell().0, o.cell().1)).collect()
}
const START: [(&str, i32, i32); 3] = [("Chest", 3, 3), ("Guard", 6, 3), ("Bird", 3, 6)];
fn named(h: &EditorHarness, name: &str) -> ObjectRecord {
    h.state.grid().objects.values().find(|o| o.name == name).expect(name).clone()
}
fn saved(h: &EditorHarness) -> String {
    h.state.grid().to_level_data().to_ron().unwrap()
}
fn says(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}
/// Where a file is in the Files panel, after opening the folders it is in.
fn file(h: &mut EditorHarness, folders: &[&str], name: &str) -> (f32, f32) {
    let row = |h: &EditorHarness, name: &str| {
        let files = h.state.file_browser_files();
        let n = files.iter().position(|f| f.contains(name));
        WidgetId::FileBrowserRow(n.unwrap_or_else(|| panic!("{name}: {files:?}")))
    };
    for folder in folders {
        let at = row(h, &format!("/ {folder}"));
        press(h, at);
        h.frame();
    }
    middle_of(h, row(h, name))
}
fn drop_file(h: &mut EditorHarness, folders: &[&str], name: &str, to: (i32, i32)) {
    let (from, to) = (file(h, folders, name), cell(h, to.0, to.1));
    h.drag(from, to);
    h.frame();
}

// ── On the map ───────────────────────────────────────────────────────────────

#[test]
fn an_object_is_dragged_as_one_step_and_the_ground_stays() {
    let mut h = project("move");
    h.key(Key::Q);
    let (before, ground) = (saved(&h), h.state.grid().tiles.clone());
    drag(&mut h, (3, 3), (5, 6));
    assert_eq!(places(&h), [("Chest", 5, 6), ("Guard", 6, 3), ("Bird", 3, 6)]);
    assert_eq!(h.state.grid().tiles, ground, "where it was and where it is");
    assert_eq!(h.state.undo_len(), 1);
    assert!(says(&mut h, "CHEST"), "it is selected");
    // Over other cells on the way, and from where it is now.
    let way: Vec<_> =
        [(5, 6), (6, 3), (3, 6), (7, 7)].into_iter().map(|(x, y)| cell(&h, x, y)).collect();
    h.drag_through(&way);
    assert_eq!(places(&h)[0], ("Chest", 7, 7));
    h.ctrl(Key::Z);
    h.ctrl(Key::Z);
    assert_eq!(saved(&h), before);
    h.ctrl(Key::Y);
    assert_eq!(places(&h)[0], ("Chest", 5, 6));
}

#[test]
fn a_spawn_is_dragged_too() {
    let mut h = project("spawn");
    h.key(Key::Q);
    drag(&mut h, (9, 3), (11, 8));
    assert_eq!(h.state.grid().spawns, [("gate".to_string(), 11.0, 8.0)]);
    assert_eq!(h.state.undo_len(), 1);
    h.ctrl(Key::Z);
    assert_eq!(h.state.grid().spawns, [("gate".to_string(), 9.0, 3.0)]);
}

/// On another layer the same cell is free.
#[test]
fn an_object_never_takes_the_place_of_another() {
    let mut h = project("taken");
    h.key(Key::Q);
    drag(&mut h, (3, 3), (6, 3));
    assert_eq!(places(&h), START);
    assert!(says(&mut h, "Guard is in that cell already, on Main."));
    assert_eq!(h.state.undo_len(), 0);
    drag(&mut h, (3, 3), (3, 6));
    assert_eq!(places(&h)[0], ("Chest", 3, 6), "under the bird");
}

#[test]
fn escape_and_letting_go_beside_the_map_change_nothing() {
    let mut h = project("escape");
    h.key(Key::Q);
    let (from, to) = (cell(&h, 3, 3), cell(&h, 8, 8));
    h.press_left_at(from.0, from.1);
    h.move_held(to.0, to.1);
    h.key(Key::Escape);
    h.move_held(to.0 + 8.0, to.1);
    h.release_left();
    h.frame();
    assert_eq!(places(&h), START);
    assert!(matches!(h.state.mode(), EditorMode::Inspect), "with the same tool");
    // Over a panel.
    let palette = middle_of(&h, WidgetId::PaletteNewBtn);
    h.drag(from, palette);
    h.frame();
    assert_eq!((places(&h), h.state.undo_len()), (START.to_vec(), 0));
    // A press that does not go anywhere is a click, and another one goes on to the
    // ground under it.
    h.click(from.0, from.1);
    assert!(says(&mut h, "MOSS"), "it was selected already");
    assert_eq!(h.state.undo_len(), 0);
}

#[test]
fn nothing_is_dragged_off_or_onto_a_locked_layer() {
    let mut h = project("locked");
    press(&mut h, WidgetId::LayersButton);
    press(&mut h, WidgetId::LayerLocked(1));
    press(&mut h, WidgetId::LayersButton);
    h.key(Key::Q);
    drag(&mut h, (3, 3), (5, 6));
    assert!(says(&mut h, "Main is locked"));
    drop_file(&mut h, &[], "talk.rhai", (8, 8));
    drop_file(&mut h, &[], "talk.rhai", (6, 3));
    assert_eq!((places(&h), h.state.undo_len()), (START.to_vec(), 0));
    // The bird is on another one.
    drag(&mut h, (3, 6), (4, 6));
    assert_eq!(places(&h)[2], ("Bird", 4, 6));
}

/// What was drawn close to a cell: thin lines of a frame, and letters.
fn drawn_at(h: &EditorHarness, x: i32, y: i32) -> (usize, Vec<char>) {
    let (px, py) = cell(h, x, y);
    let near = |x: f32, y: f32| (x - px).abs() < 12.0 && (y - py).abs() < 16.0;
    let (mut lines, mut letters) = (0, Vec::new());
    for op in h.draw_ops() {
        match op {
            DrawOp::Fill(r) if near(r.x, r.y) && (r.w <= 2.0 || r.h <= 2.0) => lines += 1,
            DrawOp::Char { ch, pos, .. } if near(pos.x, pos.y) => letters.push(*ch),
            _ => {}
        }
    }
    (lines, letters)
}

/// Where it will land is shown on the map before the button is let go.
#[test]
fn a_drag_shows_where_it_will_land() {
    let mut h = project("landing");
    h.key(Key::Q);
    let (from, to) = (cell(&h, 3, 3), cell(&h, 8, 7));
    h.move_mouse(1.0, 1.0);
    h.start_recording();
    h.frame();
    let before = drawn_at(&h, 8, 7);
    assert!(!before.1.contains(&'C'));
    h.press_left_at(from.0, from.1);
    h.move_held(to.0, to.1);
    h.start_recording();
    h.move_held(to.0 + 1.0, to.1);
    let now = drawn_at(&h, 8, 7);
    assert!(now.0 > before.0, "a frame around the cell: {now:?}, before {before:?}");
    assert!(now.1.contains(&'C'), "and the chest, which is not there yet: {now:?}");
    assert_eq!(places(&h), START);
    h.release_left();
}

// ── Onto the map ─────────────────────────────────────────────────────────────

#[test]
fn a_picture_a_clip_and_a_script_make_a_new_object_each() {
    let mut h = project("new");
    let ground = h.state.grid().tiles.clone();
    drop_file(&mut h, &[], "hero.png", (8, 8));
    assert_eq!(h.state.undo_len(), 1);
    drop_file(&mut h, &[], "talk.rhai", (10, 8));
    drop_file(&mut h, &["assets", "clips"], "pulse.ron", (12, 8));
    let (hero, talk, pulse) = (named(&h, "hero"), named(&h, "talk"), named(&h, "pulse"));
    assert_eq!((hero.cell(), hero.sprite), ((8, 8), Some(SpriteRef::new("hero", "hero"))));
    assert_eq!((talk.cell(), talk.script.as_deref()), ((10, 8), Some("talk.rhai")));
    assert!(!talk.can_be_seen(), "it has no picture, and is marked on the map");
    assert_eq!((pulse.cell(), pulse.clip.as_deref()), ((12, 8), Some("pulse")));
    assert!(matches!(h.state.mode(), EditorMode::Inspect));
    assert!(says(&mut h, "PULSE"), "the last one is selected");
    assert_eq!((h.state.undo_len(), h.state.grid().tiles.clone()), (3, ground));
}

#[test]
fn a_tile_of_the_palette_is_dragged_onto_the_map_as_an_object() {
    let mut h = project("palette");
    let entry = h.state.palette_tile(1).clone();
    let count = h.state.palette_tile_count();
    let from = middle_of(&h, WidgetId::PaletteRow(1));
    let to = cell(&h, 8, 8);
    h.drag(from, to);
    h.frame();
    let made = named(&h, &entry.name);
    assert_eq!((made.cell(), made.glyph, made.fg), ((8, 8), entry.glyph, entry.fg));
    assert_eq!((made.solid, made.trigger), (entry.solid, entry.trigger));
    assert_eq!(h.state.palette_tile_count(), count);
    // It is refused where an object is, and a second one has another name.
    let guard = cell(&h, 6, 3);
    let from = middle_of(&h, WidgetId::PaletteRow(1));
    h.drag(from, guard);
    assert!(says(&mut h, "Guard is in that cell already"));
    h.drag(from, cell(&h, 9, 8));
    h.frame();
    assert_eq!(named(&h, &format!("{} 2", entry.name)).cell(), (9, 8));
    assert_eq!(h.state.undo_len(), 2);
    // Without a drag it is only picked for the brush, as before.
    press(&mut h, WidgetId::PaletteRow(0));
    assert_eq!((h.state.palette_selected(), h.state.undo_len()), (0, 2));
}

#[test]
fn a_picture_or_a_clip_changes_only_the_look_of_an_object() {
    let mut h = project("look");
    let before = named(&h, "Guard");
    drop_file(&mut h, &[], "hero.png", (6, 3));
    let now = named(&h, "Guard");
    assert_eq!(now.sprite, Some(SpriteRef::new("hero", "hero")));
    assert_eq!(ObjectRecord { sprite: None, ..now }, before, "and nothing else");
    // A green letter does not make a green picture: the game would tint it.
    drop_file(&mut h, &[], "hero.png", (6, 6));
    assert_eq!(named(&h, "Frog").fg, Color::White);
    h.ctrl(Key::Z);
    assert_eq!(named(&h, "Frog").fg, Color::Green);
    drop_file(&mut h, &["assets", "clips"], "pulse.ron", (6, 3));
    assert_eq!(named(&h, "Guard").clip.as_deref(), Some("pulse"));
    assert_eq!((&places(&h)[..3], h.state.undo_len()), (&START[..], 2));
    // On what the user sees there, also when another layer is in use.
    let up = file(&mut h, &[], "[UP]");
    h.click(up.0, up.1);
    h.frame();
    drop_file(&mut h, &["clips"], "pulse.ron", (3, 6));
    assert_eq!(named(&h, "Bird").clip.as_deref(), Some("pulse"));
}

#[test]
fn a_script_is_attached_and_asks_before_it_replaces_another() {
    let mut h = project("script");
    drop_file(&mut h, &[], "talk.rhai", (6, 3));
    assert_eq!(named(&h, "Guard").script.as_deref(), Some("talk.rhai"), "it had none");
    assert_eq!(h.state.undo_len(), 1);
    drop_file(&mut h, &[], "talk.rhai", (6, 3));
    assert!(says(&mut h, "Guard runs it already."));

    for (button, script, steps) in [(0, "open.rhai", 1), (1, "talk.rhai", 2)] {
        drop_file(&mut h, &[], "talk.rhai", (3, 3));
        assert!(matches!(h.state.mode(), EditorMode::Question(_)));
        assert_eq!(named(&h, "Chest").script.as_deref(), Some("open.rhai"), "not yet");
        press(&mut h, WidgetId::WindowButton(button));
        h.frame();
        assert_eq!(named(&h, "Chest").script.as_deref(), Some(script));
        assert_eq!(h.state.undo_len(), steps);
    }
    h.ctrl(Key::Z);
    assert_eq!(named(&h, "Chest").script.as_deref(), Some("open.rhai"));
}

/// A click on a script opens it, as before it could be dragged.
#[test]
fn a_script_still_opens_with_a_click() {
    let mut h = project("click");
    let (x, y) = file(&mut h, &[], "talk.rhai");
    h.click(x, y);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Script));
}

/// What the words beside the mouse say is what happens.
#[test]
fn the_words_beside_the_mouse_say_what_letting_go_does() {
    let mut h = project("words");
    let from = file(&mut h, &[], "talk.rhai");
    h.press_left_at(from.0, from.1);
    for (at, words) in [
        ((8, 8), "a new object at (8,8)"),
        ((6, 3), "the script of Guard"),
        ((3, 3), "another script for Chest?"),
    ] {
        let to = cell(&h, at.0, at.1);
        h.move_held(to.0, to.1);
        assert!(says(&mut h, words), "{words}");
    }
    h.key(Key::Escape);
    h.release_left();
    h.frame();
    assert_eq!((places(&h), h.state.undo_len()), (START.to_vec(), 0));
    let line = WidgetId::HierarchyRow(HierarchySelection::Spawn(0));
    assert!(h.state.ui_frame().rect_of(line).is_some());
}
