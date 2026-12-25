// tests/editor_lists.rs — the Hierarchy and the Palette (step 1-16), by mouse and
// by keyboard, through the real editor. Which objects are listed, and in which
// group, is tested in src/editor/hierarchy.rs.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::grid::{LevelGrid, ObjectId};
use bristlebit_editor::editor::ui::{HierarchySelection, InspectorField, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::ObjectRecord;
use common::{canvas_pixel_for_grid, middle_of, press, EditorHarness};
use std::path::PathBuf;

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("lists_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A level with `n` spiders that have a script, on the foreground layer.
fn spiders(tag: &str, n: usize) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let mut grid = LevelGrid::new(200, 80);
    for i in 0..n {
        let (x, y) = ((i % 190) as i32 + 2, (i / 190) as i32 + 2);
        let mut spider = ObjectRecord::new(x as f32, y as f32, 2);
        (spider.glyph, spider.tag) = ('s', "spider".into());
        spider.script = Some("spider.rhai".into());
        // No name, as in a level from before objects had one: they get one.
        grid.add_object(spider);
    }
    grid.spawns.push(("gate".into(), 9.0, 9.0));
    let path = folder(tag).join("l.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    EditorHarness::with_state(EditorState::load(&path).unwrap())
}
/// The line of the spider in column `x` of the first row.
fn row(x: u32) -> WidgetId {
    WidgetId::HierarchyRow(HierarchySelection::Object(ObjectId(x - 1)))
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text == words))
}

#[test]
fn picking_an_object_selects_it_on_its_layer() {
    let mut h = spiders("pick", 3);
    press(&mut h, row(3));
    assert!(matches!(h.state.mode(), EditorMode::Inspect));
    assert_eq!(h.state.active_layer(), 2);
    assert!(shows(&mut h, "SPIDER 2"), "the Inspector is about it");
    // Selected on the map, it is the one that is marked: the arrows go on from it.
    press(&mut h, row(2));
    h.key(Key::Down);
    h.key(Key::Down);
    assert!(shows(&mut h, "(4,2)"));
    h.key(Key::Down); // the branch of the spawns
    h.key(Key::Left);
    h.frame();
    let spawn = WidgetId::HierarchyRow(HierarchySelection::Spawn(0));
    assert!(h.state.ui_frame().rect_of(spawn).is_none(), "folded by the keyboard");
    h.key(Key::Right);
    h.frame();
    press(&mut h, spawn);
    assert!(shows(&mut h, "Spawn: gate"));
    assert_eq!(h.state.undo_len(), 0, "looking changes nothing");
}

#[test]
fn the_hierarchy_finds_and_folds() {
    let mut h = spiders("find", 3);
    press(&mut h, WidgetId::HierarchyBranch(0));
    assert!(h.state.ui_frame().rect_of(row(2)).is_none());
    assert!(shows(&mut h, "[+] Things (3)"));
    // The search is the first thing Tab comes to.
    let (x, y) = middle_of(&h, WidgetId::HierarchyBranch(0));
    h.click(x, y - 26.0 * h.state.panels().unit());
    assert!(h.state.kit().takes_text());
    h.type_text("spider 2");
    h.frame();
    assert!(h.state.ui_frame().rect_of(row(3)).is_some(), "found in a folded group");
    assert!(h.state.ui_frame().rect_of(row(2)).is_none());
}

/// The Hierarchy stopped at the panel's height.
#[test]
fn r160_ten_thousand_objects_scroll_and_do_not_slow_the_editor() {
    let mut h = spiders("many", 10_000);
    let panel = h.state.panels().get(bristlebit_editor::editor::panel::PanelId::Hierarchy);
    let r = panel.content_rect();
    let last = HierarchySelection::Spawn(0);
    assert!(h.state.ui_frame().rect_of(WidgetId::HierarchyRow(last)).is_none());
    let from = std::time::Instant::now();
    for _ in 0..20 {
        h.wheel(r.x + 5.0, r.y + 40.0, -1000.0);
    }
    let each = from.elapsed() / 20;
    println!("10,000 objects: {each:?} for one step and one frame");
    assert!(h.state.ui_frame().rect_of(WidgetId::HierarchyRow(last)).is_some());
    // Generous, so that a busy computer does not fail it.
    assert!(each.as_millis() < 200, "{each:?}");
}

// ── The Palette ──────────────────────────────────────────────────────────────

#[test]
fn a_tile_gets_a_group_in_the_tile_editor() {
    let mut h = EditorHarness::new();
    press(&mut h, WidgetId::PaletteRow(1));
    assert_eq!(h.state.palette_selected(), 1);
    let rows = h.state.palette_layout_len();
    press(&mut h, WidgetId::PaletteEditBtn);
    press(&mut h, WidgetId::PaletteGroupBtn);
    h.type_text("Ground");
    h.key(Key::Enter);
    h.key(Key::Escape);
    assert_eq!(h.state.palette_tile(1).group, "Ground");
    h.frame();
    assert_eq!(h.state.palette_layout_len(), rows + 2, "its group, and Things for the rest");
    assert!(shows(&mut h, "[-] Ground"));
    // The first row is the group. A new tile goes in the group of the one in use.
    press(&mut h, WidgetId::PaletteNewBtn);
    assert_eq!(h.state.palette_tile(h.state.palette_selected()).group, "Ground");
    press(&mut h, WidgetId::PaletteRow(0));
    assert!(shows(&mut h, "[+] Ground (2)"));
}

#[test]
fn the_palette_is_searched_and_shown_as_pictures() {
    let mut h = EditorHarness::new();
    let all = h.state.palette_layout_len();
    press(&mut h, WidgetId::PaletteSearchBar);
    h.type_text("WAT");
    assert_eq!(h.state.palette_layout_len(), 1, "Water");
    press(&mut h, WidgetId::PaletteRow(0));
    assert_eq!(h.state.palette_tile(h.state.palette_selected()).name, "Water");
    press(&mut h, WidgetId::PaletteSearchBar);
    for _ in 0..3 {
        h.key(Key::Backspace);
    }
    h.key(Key::Enter);
    assert_eq!(h.state.palette_layout_len(), all);

    press(&mut h, WidgetId::PalettePictures);
    let (a, b) = (middle_of(&h, WidgetId::PaletteRow(0)), middle_of(&h, WidgetId::PaletteRow(1)));
    assert!(a.1 == b.1 && a.0 < b.0, "side by side");
    press(&mut h, WidgetId::PaletteRow(1));
    assert_eq!(h.state.palette_selected(), 1);
}

/// The arrow keys belong to the list the mouse is on, and to the map again as
/// soon as the mouse is there.
#[test]
fn the_arrows_move_in_the_palette_and_then_the_map_again() {
    let mut h = spiders("arrows", 1);
    press(&mut h, WidgetId::PaletteRow(0));
    h.key(Key::Down);
    assert_eq!(h.state.palette_selected(), 1);
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.move_mouse(x, y);
    h.frame();
    assert!(!h.state.kit().has_focus());
    h.key(Key::Down);
    assert_eq!(h.state.palette_selected(), 1);
    // The Inspector follows the mouse, though the Palette was used last.
    assert!(h.state.inspector_place(InspectorField::Section("Look")).is_none());
}

/// The palettes that come with the demos: every tile has a group, and the
/// characters of the town are found in them by name.
#[test]
fn the_demo_palettes_have_groups() {
    common::ensure_workspace_root_cwd();
    let mut state = EditorState::load("demos/rpg/town.level").unwrap();
    state.open_project_folder("demos/rpg".to_string());
    let mut h = EditorHarness::with_state(state);
    for words in ["[-] People", "Elder", "Shopkeeper", "[-] Exits"] {
        assert!(shows(&mut h, words), "{words}");
    }
    assert!((0..h.state.palette_tile_count()).all(|n| !h.state.palette_tile(n).group.is_empty()));
    assert!(h.state.unsaved_labels().is_empty(), "opening it changes nothing");
}
