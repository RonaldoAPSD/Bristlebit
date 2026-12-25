// tests/editor_keys.rs — keys, typing and the mouse on the map page and in a script,
// as the playtest found them wrong (step 1-20). Each test carries its R-number.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::{LevelGrid, ObjectId};
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{
    HierarchySelection, InspectorField, MenuKind, ToolbarAction, WidgetId,
};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::{ActorRecord, ObjectRecord, TileRecord};
use common::{canvas_pixel_for_grid, press, select_dock_tab, EditorHarness};
use std::path::PathBuf;

/// Two objects, First at (3,3) and Second at (8,3), a wall at (5,6), and a script of
/// 200 lines.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("keys_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("scripts/inner")).unwrap();
    let lines: Vec<String> = (0..200).map(|n| format!("let line_{n} = {n};")).collect();
    std::fs::write(dir.join("scripts/long.rhai"), lines.join("\n")).unwrap();
    std::fs::write(dir.join("scripts/inner/deep.rhai"), "let deep = 1;\n").unwrap();
    let mut grid = LevelGrid::new(20, 12);
    for (name, x) in [("First", 3.0), ("Second", 8.0)] {
        let mut object = ObjectRecord::new(x, 3.0, 1);
        object.actor = (tag == "r254").then(ActorRecord::default);
        (object.name, object.glyph) = (name.into(), 'o');
        grid.add_object(object);
    }
    let wall = TileRecord::new(5, 6, 1, '#', Color::White, Color::Reset, false, false, "");
    grid.place(5, 6, 1, wall);
    let path = dir.join("main.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.use_own_clipboard();
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.resize(1440, 900);
    h.frame();
    (h, dir)
}

fn id(h: &EditorHarness, name: &str) -> ObjectId {
    *h.state.grid().objects.iter().find(|(_, o)| o.name == name).expect("there").0
}
fn object<'a>(h: &'a EditorHarness, name: &str) -> &'a ObjectRecord {
    &h.state.grid().objects[&id(h, name)]
}
fn point_at(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.move_mouse(px, py);
    h.frame();
}
/// First is picked in the Hierarchy, and the mouse rests on Second.
fn first_picked_mouse_on_second(tag: &str) -> EditorHarness {
    let (mut h, _) = project(tag);
    let first = HierarchySelection::Object(id(&h, "First"));
    press(&mut h, WidgetId::HierarchyRow(first));
    point_at(&mut h, 8, 3);
    h
}

// ── R237: a key is about what is selected ────────────────────────────────────

#[test]
fn r237_solid_and_trigger_change_the_selected_object_and_not_the_one_under_the_mouse() {
    let mut h = first_picked_mouse_on_second("r237_ticks");
    h.key(Key::Semicolon);
    h.key(Key::Apostrophe);
    let ticks = |h: &EditorHarness, name: &str| (object(h, name).solid, object(h, name).trigger);
    assert_eq!((ticks(&h, "First"), ticks(&h, "Second")), ((true, true), (false, false)));
}

#[test]
fn r237_tag_script_and_exit_are_typed_for_the_selected_object() {
    for (key, field) in [
        (Key::I, InspectorField::Tag),
        (Key::T, InspectorField::Script),
        (Key::D, InspectorField::Exit),
    ] {
        let mut h = first_picked_mouse_on_second(&format!("r237_{key:?}"));
        h.key(key);
        h.frame();
        h.frame();
        assert!(h.state.inspector_place(field).is_some(), "{field:?} is shown");
        let first = HierarchySelection::Object(id(&h, "First"));
        assert_eq!(h.state.selected(), Some(first), "{key:?} selects nothing else");
        if key == Key::I {
            h.type_text("hero");
            h.key(Key::Enter);
            h.frame();
            assert_eq!((&*object(&h, "First").tag, &*object(&h, "Second").tag), ("hero", ""));
        } else {
            assert!(h.state.kit().popup_is_open(), "{key:?} opens the list");
        }
    }
}

#[test]
fn r237_a_selected_tile_of_the_ground_counts_as_well() {
    let (mut h, _) = project("r237_ground");
    h.key(Key::Q);
    let (x, y) = canvas_pixel_for_grid(&h, 5, 6);
    h.click(x, y);
    point_at(&mut h, 8, 3);
    h.key(Key::Semicolon);
    assert!(h.state.grid().get(5, 6, 1).unwrap().solid);
    assert!(!object(&h, "Second").solid);
}

/// Only when nothing is selected it is the thing under the mouse, as it was.
#[test]
fn r237_with_nothing_selected_a_key_is_about_what_is_under_the_mouse() {
    let (mut h, _) = project("r237_none");
    point_at(&mut h, 8, 3);
    h.key(Key::Semicolon);
    assert!(object(&h, "Second").solid && !object(&h, "First").solid);
    point_at(&mut h, 5, 6);
    h.key(Key::Apostrophe);
    assert!(h.state.grid().get(5, 6, 1).unwrap().trigger);
}

/// Shift+F5 starts where the selected thing is, as Play From Here in the menu does.
#[test]
fn r237_play_from_here_starts_at_what_is_selected() {
    use bristlebit::engine::{GameState, Transition};
    let (mut h, _) = project("r237_play");
    common::open_menu(&mut h, MenuKind::Level);
    common::click_menu_item(&mut h, MenuKind::Level, |a| {
        matches!(a, ToolbarAction::AddObject(_)) && format!("{a:?}").contains("Player")
    });
    h.frame();
    let first = HierarchySelection::Object(id(&h, "First"));
    press(&mut h, WidgetId::HierarchyRow(first));
    point_at(&mut h, 8, 3);
    h.press_key(Key::LeftShift);
    h.key(Key::F5);
    let Some(Transition::ToPlay(level)) = h.state.take_transition() else { panic!("no game") };
    let player = level.objects.iter().find(|o| o.driven_by().is_some()).unwrap();
    assert_eq!((player.x, player.y), (3.0, 3.0));
}

// ── R243, R254: fields of the Inspector ──────────────────────────────────────

#[test]
fn r243_ctrl_s_saves_while_a_field_of_the_inspector_is_typed_in() {
    let (mut h, dir) = project("r243");
    let first = HierarchySelection::Object(id(&h, "First"));
    press(&mut h, WidgetId::HierarchyRow(first));
    common::click_field(&mut h, InspectorField::Name);
    h.type_text("Hero");
    h.ctrl(Key::S);
    h.frame();
    assert!(!h.state.unsaved(), "the star stayed");
    let text = std::fs::read_to_string(dir.join("main.level")).unwrap();
    assert!(text.contains("\"Hero\""), "with what was typed");
}

#[test]
fn r243_ctrl_s_saves_while_something_is_looked_for() {
    let (mut h, _) = project("r243_find");
    let (x, y) = canvas_pixel_for_grid(&h, 1, 1);
    h.click(x, y);
    assert!(h.state.unsaved());
    press(&mut h, WidgetId::PaletteSearchBar);
    h.type_text("wa");
    h.ctrl(Key::S);
    h.frame();
    assert!(
        !h.state.unsaved_labels().iter().any(|l| l == "main"),
        "{:?}",
        h.state.unsaved_labels()
    );
}

#[test]
fn r254_tab_after_the_name_of_a_new_stat_goes_to_its_value() {
    let (mut h, _) = project("r254");
    let first = id(&h, "First");
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Object(first)));
    for (name, value) in [("hp", 12.0), ("atk", 3.0)] {
        common::click_field(&mut h, InspectorField::ActorStatAdd);
        h.frame();
        h.type_text(name);
        h.key(Key::Tab);
        h.frame();
        h.type_text(&value.to_string());
        h.key(Key::Enter);
        h.frame();
        let stats = &h.state.grid().objects[&first].actor.as_ref().unwrap().stats;
        assert_eq!(stats.get(name), Some(&value), "{stats:?}");
    }
    assert_eq!(h.state.active_layer(), 1, "no digit was taken for a layer");
}

// ── R238, R257, R78: the text of a script ────────────────────────────────────

fn open_long(h: &mut EditorHarness) {
    select_dock_tab(h, PanelId::FileBrowser);
    for name in ["scripts", "long.rhai"] {
        let n = h.state.file_browser_files().iter().position(|f| f.contains(name)).unwrap();
        press(h, WidgetId::FileBrowserRow(n));
        h.frame();
        // Two clicks on one place are not a double click.
        (0..40).for_each(|_| h.frame());
    }
    assert_eq!(h.state.page(), PageId::Script);
}

#[test]
fn r238_a_script_takes_what_another_program_copied() {
    let (mut h, _) = project("r238");
    open_long(&mut h);
    h.state.put_on_clipboard("fn a() {\r\n    1\r\n}");
    h.ctrl(Key::V);
    let lines = h.state.script_buffer()[..4].to_vec();
    assert_eq!(lines, ["fn a() {", "    1", "}let line_0 = 0;", "let line_1 = 1;"]);
    // And what is copied here can be pasted elsewhere, and here again.
    h.press_key(Key::LeftShift);
    h.key(Key::Home);
    h.release_key(Key::LeftShift);
    h.ctrl(Key::C);
    assert_eq!(h.state.clipboard_text().as_deref(), Some("}"));
    h.key(Key::End);
    h.ctrl(Key::V);
    assert_eq!(h.state.script_buffer()[2], "}let line_0 = 0;}");
}

#[test]
fn r257_ctrl_home_and_ctrl_end_go_to_the_ends_of_the_script() {
    let (mut h, _) = project("r257");
    open_long(&mut h);
    h.ctrl(Key::End);
    assert_eq!(h.state.script_cursor(), (19, 199));
    h.key(Key::Home);
    assert_eq!(h.state.script_cursor(), (0, 199));
    h.press_key(Key::LeftShift);
    h.ctrl(Key::Home);
    h.release_key(Key::LeftShift);
    assert_eq!(h.state.script_cursor(), (0, 0));
    assert_eq!(h.state.script_selection(), Some(((0, 0), (0, 199))), "Shift selects");
}

#[test]
fn r78_page_down_and_page_up_move_by_what_is_shown() {
    let (mut h, _) = project("r78_page");
    open_long(&mut h);
    h.key(Key::PageDown);
    let one = h.state.script_cursor().1;
    assert!((15..60).contains(&one), "{one}");
    h.key(Key::PageDown);
    assert_eq!(h.state.script_cursor().1, 2 * one);
    h.press_key(Key::LeftShift);
    h.key(Key::PageUp);
    h.release_key(Key::LeftShift);
    assert_eq!(h.state.script_selection(), Some(((0, one), (0, 2 * one))));
    for _ in 0..20 {
        h.key(Key::PageDown);
    }
    assert_eq!(h.state.script_cursor().1, 199);
}

#[test]
fn r78_dragging_the_mouse_selects_text() {
    let (mut h, _) = project("r78_drag");
    open_long(&mut h);
    let (from, to) = (h.state.script_letter(4, 1).unwrap(), h.state.script_letter(8, 3).unwrap());
    h.drag(from, to);
    assert_eq!(h.state.script_selection(), Some(((4, 1), (8, 3))));
    h.type_text("x");
    assert_eq!(h.state.script_buffer()[1], "let x_3 = 3;");
    // A click alone selects nothing.
    h.click(from.0, from.1);
    h.frame();
    assert_eq!(h.state.script_selection(), None);
    // Under the last line that is shown, the text comes up.
    let below = (from.0, 899.0);
    h.press_left_at(from.0, from.1);
    for _ in 0..240 {
        h.move_held(below.0, below.1);
    }
    h.release_left();
    let (_, line) = h.state.script_cursor();
    assert!((60..199).contains(&line), "{line}");
}

// ── R255, R256: Files and Find ───────────────────────────────────────────────

#[test]
fn r255_a_double_click_on_a_folder_opens_it_and_stays_there() {
    let (mut h, _) = project("r255");
    select_dock_tab(&mut h, PanelId::FileBrowser);
    let n = h.state.file_browser_files().iter().position(|f| f.contains("scripts")).unwrap();
    let (x, y) = common::middle_of(&h, WidgetId::FileBrowserRow(n));
    h.click(x, y);
    h.click(x, y);
    h.frame();
    assert!(h.state.file_browser_files().iter().any(|f| f.contains("long.rhai")));
    // Later, a click there is one on what is there now.
    (0..40).for_each(|_| h.frame());
    h.click(x, y);
    h.frame();
    assert!(h.state.file_browser_files().iter().any(|f| f.contains("main.level")), "back up");
}

#[test]
fn r256_what_is_looked_for_on_the_tile_page_does_not_hide_tiles_of_the_map() {
    let (mut h, _) = project("r256");
    let row = |h: &EditorHarness| h.state.ui_frame().rect_of(WidgetId::PaletteRow(5)).is_some();
    assert!(row(&h));
    press(&mut h, WidgetId::PaletteEditBtn);
    h.frame();
    assert_eq!(h.state.page(), PageId::Tiles);
    press(&mut h, WidgetId::PaletteSearchBar);
    h.type_text("wat");
    h.key(Key::Escape);
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Map);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    h.frame();
    assert!(row(&h), "all tiles are listed");
}
