// tests/editor_map.rs — what is above the map (a tab for each level, the tools,
// the layer list) and what the tools do on it (step 1-16), through the real
// editor.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::mouse::MouseButton;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{InspectorField, ToolKind, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState, TextInputPurpose};
use bristlebit_sim::level::{LevelData, ObjectRecord};
use common::{canvas_pixel_for_grid, click_field, middle_of, press, EditorHarness};
use std::path::PathBuf;

/// A project of its own with these levels, all open, the last one in front.
fn project(tag: &str, levels: &[&str]) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("map_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(format!("{name}.level")).to_string_lossy().into_owned();
    for name in levels {
        let mut grid = LevelGrid::new(20, 12);
        grid.name = name.to_string();
        grid.to_level_data().save(&path(name)).unwrap();
    }
    let mut h = EditorHarness::with_state(EditorState::load(&path(levels[0])).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    for name in &levels[1..] {
        h.press_key(Key::LeftCtrl);
        h.key(Key::O);
        h.release_key(Key::LeftCtrl);
        h.type_text(name);
        h.key(Key::Enter);
        h.frame();
    }
    (h, dir)
}

fn texts(h: &mut EditorHarness) -> Vec<String> {
    h.start_recording();
    h.frame();
    let text = |op: &DrawOp| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    h.draw_ops().iter().filter_map(text).collect()
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    texts(h).iter().any(|t| t == words)
}
fn click_cell(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.click(px, py);
}
fn tiles(h: &EditorHarness) -> usize {
    h.state.grid().tiles.len()
}
const TOOLS: [&str; 6] = ["Select", "Brush", "Rect", "Line", "Fill", "Erase"];
fn tool(h: &mut EditorHarness, name: &str) {
    press(h, WidgetId::Tool(TOOLS.iter().position(|t| *t == name).unwrap()));
}

// ── Level tabs ───────────────────────────────────────────────────────────────

#[test]
fn each_open_level_has_a_tab() {
    let (mut h, _) = project("tabs", &["Town", "Inn", "Field"]);
    assert_eq!(h.state.grid().name, "Field");
    press(&mut h, WidgetId::LevelTab(1));
    assert_eq!(h.state.grid().name, "Town");
    assert_eq!(tiles(&h), 0, "the click on the tab painted nothing");
    click_cell(&mut h, 4, 4);
    assert!(shows(&mut h, "Town *"), "it has changes");
    press(&mut h, WidgetId::LevelTab(2));
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("Inn", 0));
    press(&mut h, WidgetId::LevelTab(1));
    assert_eq!(tiles(&h), 1, "with its changes");
    press(&mut h, WidgetId::NewLevelTab);
    assert!(
        matches!(h.state.mode(), EditorMode::Prompt(p) if p.purpose == TextInputPurpose::NewLevelName)
    );
}

#[test]
fn closing_a_tab_asks_about_that_level_only() {
    let (mut h, _) = project("close", &["Town", "Inn", "Field"]);
    let middle = |h: &mut EditorHarness, n: u32| {
        let (x, y) = middle_of(h, WidgetId::LevelTab(n));
        h.tap(MouseButton::Middle, x, y);
    };
    click_cell(&mut h, 4, 4);
    // Another one goes without a question: it has no changes.
    middle(&mut h, 2);
    assert!(h.state.ui_frame().rect_of(WidgetId::LevelTab(2)).is_none());
    assert_eq!(h.state.grid().name, "Field", "the one in front stays");
    middle(&mut h, 3);
    let EditorMode::Question(q) = h.state.mode() else { panic!("it has changes") };
    assert_eq!(q.ticks().len(), 1);
    assert!(q.ticks()[0].label.contains("Field"));
    h.key(Key::Escape);
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("Field", 1), "nothing is lost");
    middle(&mut h, 3);
    h.key(Key::Tab); // "Do not save"
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().name, "Town");
    // The last one stays.
    middle(&mut h, 1);
    assert_eq!(h.state.grid().name, "Town");
    assert!(h.state.ui_frame().rect_of(WidgetId::LevelTab(1)).is_some());
}

#[test]
fn a_tab_has_a_menu_to_close_the_others() {
    let (mut h, _) = project("others", &["Town", "Inn", "Field"]);
    let (x, y) = middle_of(&h, WidgetId::LevelTab(2));
    h.right_click(x, y);
    assert!(h.state.kit().popup_is_open());
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().name, "Inn");
    assert!(h.state.ui_frame().rect_of(WidgetId::LevelTab(1)).is_none());
    assert!(h.state.ui_frame().rect_of(WidgetId::LevelTab(3)).is_none());

    // A right press on the map while the menu is open closes it, and erases
    // nothing.
    click_cell(&mut h, 4, 4);
    let (x, y) = middle_of(&h, WidgetId::TitleBar(PanelId::Palette));
    h.right_click(x, y);
    let (x, y) = canvas_pixel_for_grid(&h, 4, 4);
    h.right_click(x, y);
    assert!(!h.state.kit().popup_is_open());
    assert_eq!(tiles(&h), 1);
}

#[test]
fn twenty_tabs_can_all_be_clicked() {
    let names: Vec<String> = (0..20).map(|n| format!("A level with a long name {n}")).collect();
    let names: Vec<&str> = names.iter().map(String::as_str).collect();
    let (mut h, _) = project("many", &names);
    let right = h.state.panels().viewport().rect.right();
    for n in 1..=20 {
        let r = h.state.ui_frame().rect_of(WidgetId::LevelTab(n)).expect("shown");
        assert!(r.right() <= right + 1.0, "{n}: {r:?}");
        press(&mut h, WidgetId::LevelTab(n));
        assert_eq!(h.state.grid().name, names[n as usize - 1]);
    }
}

// ── Tools ────────────────────────────────────────────────────────────────────

#[test]
fn every_tool_on_the_strip_can_be_picked() {
    let mut h = EditorHarness::new();
    for (name, kind) in [
        ("Rect", ToolKind::Rect),
        ("Line", ToolKind::Line),
        ("Fill", ToolKind::Fill),
        ("Erase", ToolKind::Erase),
        ("Brush", ToolKind::Paint),
    ] {
        tool(&mut h, name);
        assert!(matches!(h.state.mode(), EditorMode::Paint(t) if *t == kind), "{name}");
    }
    tool(&mut h, "Select");
    assert!(matches!(h.state.mode(), EditorMode::Inspect));
    assert_eq!(tiles(&h), 0);
}

#[test]
fn the_brush_and_the_eraser_have_a_size() {
    let mut h = EditorHarness::new();
    press(&mut h, WidgetId::BrushSmaller);
    press(&mut h, WidgetId::BrushBigger);
    click_cell(&mut h, 5, 5);
    assert_eq!(tiles(&h), 4, "2 by 2");
    press(&mut h, WidgetId::BrushBigger);
    click_cell(&mut h, 12, 8);
    assert_eq!(tiles(&h), 4 + 9, "3 by 3, around the mouse");
    assert!(h.state.grid().get(11, 7, 1).is_some() && h.state.grid().get(13, 9, 1).is_some());
    assert_eq!(h.state.undo_len(), 2, "one step for each");
    // Only the part inside the level.
    click_cell(&mut h, 0, 0);
    assert_eq!(tiles(&h), 13 + 4);

    tool(&mut h, "Erase");
    let (a, b) = (canvas_pixel_for_grid(&h, 11, 8), canvas_pixel_for_grid(&h, 13, 8));
    h.drag(a, b);
    h.frame();
    assert_eq!(tiles(&h), 8);
    h.ctrl(Key::Z);
    assert_eq!(tiles(&h), 17, "the whole drag is one step");
}

/// A tap goes down and up within one step, and painting only asked whether the
/// button is still down.
#[test]
fn r214_a_tap_paints_and_erases() {
    let mut h = EditorHarness::new();
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.tap(MouseButton::Left, x, y);
    assert_eq!(tiles(&h), 1);
    assert_eq!(h.state.undo_len(), 1);
    h.tap(MouseButton::Right, x, y);
    assert_eq!(tiles(&h), 0);
    h.tap(MouseButton::Left, x, y);
    tool(&mut h, "Erase");
    h.tap(MouseButton::Left, x, y);
    assert_eq!(tiles(&h), 0);
    tool(&mut h, "Rect");
    h.tap(MouseButton::Left, x, y);
    assert_eq!(tiles(&h), 1, "a rectangle of one cell");
}

// ── Layers ───────────────────────────────────────────────────────────────────

fn open_layers(h: &mut EditorHarness) {
    if h.state.ui_frame().rect_of(WidgetId::LayerRow(0)).is_none() {
        press(h, WidgetId::LayersButton);
    }
}
fn close_layers(h: &mut EditorHarness) {
    if h.state.ui_frame().rect_of(WidgetId::LayerRow(0)).is_some() {
        press(h, WidgetId::LayersButton);
    }
    assert!(h.state.ui_frame().rect_of(WidgetId::LayerRow(0)).is_none());
}

#[test]
fn the_layer_list_opens_picks_and_closes() {
    let mut h = EditorHarness::new();
    open_layers(&mut h);
    press(&mut h, WidgetId::LayerRow(2));
    assert_eq!(h.state.active_layer(), 2);
    assert!(shows(&mut h, "[Foreground v]"));
    close_layers(&mut h);
    open_layers(&mut h);
    // A press beside it closes it and does nothing else.
    let (x, y) = canvas_pixel_for_grid(&h, 3, 9);
    h.press_left_at(x, y);
    h.move_held(x + 30.0, y);
    h.release_left();
    h.frame();
    assert!(h.state.ui_frame().rect_of(WidgetId::LayerRow(0)).is_none());
    assert_eq!(tiles(&h), 0);
}

#[test]
fn a_hidden_or_locked_layer_is_not_changed() {
    for which in [WidgetId::LayerShown(1), WidgetId::LayerLocked(1)] {
        let mut h = EditorHarness::new();
        click_cell(&mut h, 5, 5);
        let steps = h.state.undo_len();
        open_layers(&mut h);
        press(&mut h, which);
        close_layers(&mut h);

        click_cell(&mut h, 8, 5); // brush
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.right_click(x, y);
        for name in ["Rect", "Fill", "Erase"] {
            tool(&mut h, name);
            h.click(x, y);
        }
        tool(&mut h, "Line");
        h.click(x, y);
        click_cell(&mut h, 9, 5);
        for key in [Key::Delete, Key::Semicolon, Key::Apostrophe, Key::I, Key::T, Key::D] {
            h.move_mouse(x, y);
            h.key(key);
            assert!(!matches!(h.state.mode(), EditorMode::Prompt(_)), "{key:?} asks nothing");
        }
        assert_eq!((tiles(&h), h.state.undo_len()), (1, steps), "{which:?}");
        assert!(!h.state.grid().get(5, 5, 1).unwrap().trigger);

        // The other layers are as they were, and what was done can be undone.
        h.key(Key::Key1);
        h.key(Key::Escape);
        click_cell(&mut h, 8, 5);
        assert_eq!(tiles(&h), 2);
        h.ctrl(Key::Z);
        h.ctrl(Key::Z);
        assert_eq!(tiles(&h), 0);
    }
}

#[test]
fn the_inspector_does_not_change_a_locked_layer() {
    let mut h = EditorHarness::new();
    click_cell(&mut h, 5, 5);
    tool(&mut h, "Select");
    click_cell(&mut h, 5, 5);
    open_layers(&mut h);
    press(&mut h, WidgetId::LayerLocked(1));
    close_layers(&mut h);
    let before = h.state.grid().get(5, 5, 1).unwrap().trigger;
    click_field(&mut h, InspectorField::Trigger);
    h.frame();
    assert_eq!(h.state.grid().get(5, 5, 1).unwrap().trigger, before);
    assert!(shows(&mut h, "*Untitled  32x20  U:1 R:0") || h.state.undo_len() == 1);
}

/// Hiding and locking are the editor's only: the file and the game have all of
/// it. What an export holds is tested beside it (impl_state/export_tests.rs).
#[test]
fn hidden_and_locked_layers_are_saved_and_played() {
    let (mut h, dir) = project("layers", &["Town"]);
    let mut n = 0;
    for key in [Key::Key1, Key::Key2, Key::Key3] {
        h.key(key);
        n += 1;
        click_cell(&mut h, 3 + n, 5);
    }
    let whole = format!("{:?}", h.state.grid().to_level_data());
    open_layers(&mut h);
    for id in [WidgetId::LayerShown(0), WidgetId::LayerShown(1), WidgetId::LayerLocked(2)] {
        press(&mut h, id);
    }
    close_layers(&mut h);
    assert!(h.state.unsaved(), "still from the painting");

    h.ctrl(Key::S);
    assert!(!h.state.unsaved());
    let file = dir.join("Town.level");
    let saved = LevelData::load(file.to_str().unwrap()).unwrap();
    let layers: Vec<u8> = saved.all_tiles().iter().map(|t| t.layer).collect();
    assert_eq!(layers, [0, 1, 2]);
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(!text.contains("hidden") && !text.contains("locked"), "and nothing about hiding");

    // Hiding is no change to the level.
    open_layers(&mut h);
    press(&mut h, WidgetId::LayerShown(2));
    assert!(!h.state.unsaved());
    assert_eq!(format!("{:?}", h.state.grid().to_level_data()), whole);

    h.press_key(Key::F5);
    let Some(Transition::ToPlay(data)) = h.state.take_transition() else { panic!("F5 plays") };
    let layers: Vec<u8> = data.all_tiles().iter().map(|t| t.layer).collect();
    assert_eq!(layers, [0, 1, 2]);
}

// ── What is drawn over the tiles ─────────────────────────────────────────────

#[test]
fn the_selected_tile_and_the_spawns_have_their_names_on_the_map() {
    let mut grid = LevelGrid::new(20, 12);
    grid.spawns.push(("gate".into(), 3.0, 3.0));
    let dir =
        std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join("map_marks");
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    common::ensure_workspace_root_cwd();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    assert!(shows(&mut h, "Spawn: gate"));
    click_cell(&mut h, 5, 5);
    let name = h.state.palette_tile(h.state.palette_selected()).name.clone();
    let count = |h: &mut EditorHarness| texts(h).iter().filter(|t| **t == name).count();
    let before = count(&mut h);
    tool(&mut h, "Select");
    click_cell(&mut h, 5, 5);
    assert_eq!(count(&mut h), before + 1, "over the tile");
}

fn open_level(tag: &str, grid: &LevelGrid) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(format!("map_{tag}.level")).to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.frame();
    h
}

/// The game draws nothing for it. The editor shows where it is, by the first letter
/// of its name.
#[test]
fn an_object_without_a_picture_is_marked_on_the_map() {
    let mut grid = LevelGrid::new(20, 12);
    let waves = ObjectRecord { name: "Waves".into(), ..ObjectRecord::new(6.0, 4.0, 1) };
    assert!(!waves.can_be_seen());
    grid.add_object(waves);
    grid.add_object(ObjectRecord {
        name: "Vase".into(),
        glyph: 'v',
        ..ObjectRecord::new(8.0, 4.0, 1)
    });
    let mut h = open_level("unseen", &grid);
    let shown = texts(&mut h);
    assert!(shown.iter().any(|t| t == "W") && !shown.iter().any(|t| t == "V"), "{shown:?}");
    // It is found with the mouse like any other, and hidden with its layer.
    tool(&mut h, "Select");
    click_cell(&mut h, 6, 4);
    assert!(shows(&mut h, "WAVES"));
    click_cell(&mut h, 12, 9);
    open_layers(&mut h);
    press(&mut h, WidgetId::LayerShown(1));
    assert!(!texts(&mut h).iter().any(|t| t == "W"));
}

/// Home goes to the player, and without one to the middle. P did set the player's
/// start, and does nothing now.
#[test]
fn home_works_without_a_player_and_p_does_nothing() {
    for player in [true, false] {
        let mut grid = LevelGrid::new(300, 200);
        if player {
            grid.add_object(ObjectRecord::player(200.0, 40.0, 0));
        }
        let mut h = open_level(&format!("home_{player}"), &grid);
        h.key(Key::Home);
        for _ in 0..200 {
            h.frame();
        }
        let wanted = if player { (200, 40) } else { (150, 100) };
        let before = h.state.grid().to_level_data().to_ron().unwrap();
        // P, and then a click: it is still the brush that paints there.
        h.key(Key::P);
        assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)));
        let (cx, cy) = common::canvas_center(&h);
        h.click(cx, cy);
        let (x, y, _) = *h.state.grid().tiles.keys().next().expect("painted in the middle");
        assert!((x - wanted.0).abs() < 3 && (y - wanted.1).abs() < 3, "{player}: {x},{y}");
        h.ctrl(Key::Z);
        assert_eq!(h.state.grid().to_level_data().to_ron().unwrap(), before);
    }
}

#[test]
fn a_smaller_level_says_what_it_removed() {
    let mut grid = LevelGrid::new(20, 12);
    for (n, x) in [3.0, 15.0, 16.0].into_iter().enumerate() {
        let name = format!("o{n}");
        grid.add_object(ObjectRecord { name, glyph: 'o', ..ObjectRecord::new(x, 4.0, 1) });
    }
    grid.spawns = vec![("in".into(), 1.0, 1.0), ("out".into(), 12.0, 1.0)];
    let mut h = open_level("smaller", &grid);
    h.key(Key::Z);
    h.type_text("10");
    h.key(Key::Enter);
    h.frame();
    let says = |t: &String| t.contains("That removed 2 objects and 1 spawn.");
    assert!(texts(&mut h).iter().any(says));
    assert_eq!((h.state.grid().objects.len(), h.state.grid().spawns.len()), (1, 1));
    h.ctrl(Key::Z);
    assert_eq!((h.state.grid().objects.len(), h.state.grid().spawns.len()), (3, 2));
}
