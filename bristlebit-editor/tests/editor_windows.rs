// tests/editor_windows.rs — the small windows over a page (step 1-17): the ones
// that ask for a name or a size, and the questions. What the answers do to the
// files is tested in editor_lost_work.rs and editor_documents.rs.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{MenuKind, ToolKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState, TextInputPurpose};
use bristlebit_sim::level::TileRecord;
use common::{canvas_pixel_for_grid, click_menu_item, open_menu, press, EditorHarness};
use std::path::PathBuf;

fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("windows_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.rhai"), "let a = 1;\n").unwrap();
    let mut grid = LevelGrid::new(20, 12);
    let gem = TileRecord::new(5, 5, 1, 's', Color::White, Color::Reset, false, false, "gem");
    grid.place(5, 5, 1, gem);
    let path = dir.join("main.level").to_string_lossy().into_owned();
    bristlebit::files::OnDisk::save(&grid.to_level_data(), &path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    (h, dir)
}

fn pick(h: &mut EditorHarness, menu: MenuKind, action: ToolbarAction) {
    open_menu(h, menu);
    click_menu_item(h, menu, |a| *a == action);
}
fn asks_for(h: &EditorHarness) -> Option<TextInputPurpose> {
    match h.state.mode() {
        EditorMode::Prompt(p) => Some(p.purpose),
        _ => None,
    }
}
fn says(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}
fn point_at(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.move_mouse(px, py);
    h.frame();
}
fn open_script(h: &mut EditorHarness) {
    let n = h.state.file_browser_files().iter().position(|f| f.contains("a.rhai")).unwrap();
    press(h, WidgetId::FileBrowserRow(n));
    assert_eq!(h.state.page(), PageId::Script);
}

const NEW: [ToolbarAction; 2] = [ToolbarAction::NewLevel, ToolbarAction::NewScript];

/// Closing a text box went to the map with the brush, whatever was there before.
#[test]
fn a_closed_window_gives_back_what_it_interrupted() {
    for way in ["Escape", "X", "Cancel"] {
        let (mut h, _) = project(&format!("back_{way}"));
        let close = |h: &mut EditorHarness| match way {
            "Escape" => h.key(Key::Escape),
            "Cancel" => press(h, WidgetId::WindowButton(1)),
            _ => {
                let r = h.state.ui_frame().rect_of(WidgetId::Window).unwrap();
                let k = h.state.ui_space().pt_to_logical();
                h.click((r.right() - 8.0) * k, (r.y + 8.0) * k);
                h.frame();
            }
        };
        h.key(Key::Q);
        for action in NEW {
            pick(&mut h, MenuKind::File, action);
            assert!(asks_for(&h).is_some());
            h.type_text("never mind");
            close(&mut h);
            assert!(matches!(h.state.mode(), EditorMode::Inspect), "{way}: {:?}", h.state.mode());
        }
        open_script(&mut h);
        for action in NEW {
            pick(&mut h, MenuKind::File, action);
            assert_eq!(h.state.page(), PageId::Script, "the script is still under it");
            close(&mut h);
            assert!(matches!(h.state.mode(), EditorMode::Script), "{way}");
        }
        pick(&mut h, MenuKind::File, ToolbarAction::OpenLevel);
        h.key(Key::Escape);
        assert!(matches!(h.state.mode(), EditorMode::Script), "Open Level too");
        assert!(!h.state.script_unsaved(), "and nothing was typed in it");
    }
}

/// With the mouse over the map, the window lost the keyboard in the next frame.
#[test]
fn a_window_keeps_the_keyboard_wherever_the_mouse_is() {
    let (mut h, _) = project("keyboard");
    let (x, y) = canvas_pixel_for_grid(&h, 8, 8);
    h.click(x, y);
    assert!(!h.state.close_requested());
    for _ in 0..5 {
        h.frame();
        assert!(h.state.kit().has_focus_in("Window"));
    }
    h.key(Key::Tab); // Do not save
    h.key(Key::Enter);
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
}

/// The press that opened a window went on to the button that came up under the
/// mouse.
#[test]
fn the_press_that_opens_a_window_presses_nothing_in_it() {
    let (mut h, dir) = project("press");
    image::RgbaImage::new(16, 16).save(dir.join("loose.png")).unwrap();
    h.state.begin_tileset_import(&dir.join("loose.png")).unwrap();
    h.frame();
    let (x, y) = common::middle_of(&h, WidgetId::ImporterSheet);
    h.click(x, y);
    h.type_text("rock");
    press(&mut h, WidgetId::ImporterCancel);
    assert!(matches!(h.state.mode(), EditorMode::Question(_)));
    assert!(h.state.tileset_import().is_some());
}

#[test]
fn a_name_typed_fast_and_a_size_make_a_level() {
    let (mut h, dir) = project("new_level");
    pick(&mut h, MenuKind::File, ToolbarAction::NewLevel);
    // Letters and Enter in one step.
    h.type_fast("cave", Key::Enter);
    h.frame();
    assert!(dir.join("cave.level").exists());
    assert_eq!((h.state.grid().width, h.state.grid().height), (32, 20), "the usual size");

    pick(&mut h, MenuKind::File, ToolbarAction::NewLevel);
    h.type_text("hall");
    h.key(Key::Tab);
    h.type_text("48");
    h.key(Key::Tab);
    h.type_text("30");
    press(&mut h, WidgetId::WindowButton(0));
    assert_eq!(h.state.grid().name, "hall");
    assert_eq!((h.state.grid().width, h.state.grid().height), (48, 30));
}

/// The size is still there after "That name is taken" > Rename.
#[test]
fn a_taken_name_does_not_lose_the_size() {
    let (mut h, dir) = project("taken_size");
    pick(&mut h, MenuKind::File, ToolbarAction::NewLevel);
    h.type_text("main");
    h.key(Key::Tab);
    h.type_text("48");
    h.key(Key::Enter);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Question(_)));
    press(&mut h, WidgetId::WindowButton(1)); // Rename
    assert_eq!(h.state.prompt_buffer(), "main");
    h.type_text("other");
    h.key(Key::Enter);
    assert!(dir.join("other.level").exists());
    assert_eq!(h.state.grid().width, 48);
}

#[test]
fn a_name_that_cannot_be_used_is_said_in_the_window() {
    let (mut h, dir) = project("bad_name");
    pick(&mut h, MenuKind::File, ToolbarAction::NewScene);
    // Without a name the amber button is grey, and Enter does nothing.
    h.key(Key::Enter);
    press(&mut h, WidgetId::WindowButton(0));
    assert_eq!(asks_for(&h), Some(TextInputPurpose::NewSceneName));
    press(&mut h, WidgetId::WindowText);
    h.type_text("two words");
    h.key(Key::Enter);
    assert!(says(&mut h, "Only letters, digits and _"));
    // The field has the keyboard again, with all of it selected.
    h.type_text("pause");
    assert!(!says(&mut h, "Only letters, digits and _"), "it was about the old name");
    h.key(Key::Enter);
    assert!(dir.join("scenes/pause.rhai").exists());

    pick(&mut h, MenuKind::File, ToolbarAction::NewScript);
    h.type_text("a");
    h.key(Key::Enter);
    assert!(says(&mut h, "already a file called a.rhai"));
    assert_eq!(std::fs::read_to_string(dir.join("a.rhai")).unwrap(), "let a = 1;\n");
}

/// A tap on Alt under a window would have opened the menus behind it.
#[test]
fn alt_does_not_open_the_menus_behind_a_window() {
    let (mut h, _) = project("alt");
    pick(&mut h, MenuKind::File, ToolbarAction::NewLevel);
    h.key(Key::LeftAlt);
    h.frame();
    assert!(h.state.active_menu().is_none());
    assert!(asks_for(&h).is_some());
}

/// The window is closed from every page with a question over it, and the page is
/// there behind it.
#[test]
fn a_question_leaves_the_page_under_it() {
    let (mut h, _) = project("under");
    let (x, y) = canvas_pixel_for_grid(&h, 8, 8);
    h.click(x, y);
    open_script(&mut h);
    assert!(!h.state.close_requested());
    h.frame();
    assert_eq!(h.state.page(), PageId::Script);
    assert!(says(&mut h, "EDIT: a.rhai"), "the script is behind the question");
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Script));
}

/// Tag, script and exit are no text boxes any more: their keys go to the field of
/// the Inspector, for the tile the mouse is on.
#[test]
fn the_keys_for_tag_script_and_exit_go_to_the_inspector() {
    let (mut h, _) = project("fields");
    // The Inspector may be closed.
    pick(&mut h, MenuKind::View, ToolbarAction::ToggleInspector);
    assert!(!h.state.panels().is_drawn(PanelId::Inspector));
    point_at(&mut h, 5, 5);
    h.key(Key::I);
    h.type_text("ruby");
    // The mouse on its way over the map does not change what it is about.
    point_at(&mut h, 9, 9);
    h.key(Key::Enter);
    h.frame();
    let tag = |h: &EditorHarness| h.state.grid().get(5, 5, 1).unwrap().tag.clone();
    assert_eq!(tag(&h), "ruby");
    assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)), "with the same tool");
    assert_eq!(h.state.undo_len(), 1);
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    assert_eq!(tag(&h), "gem");

    // The other two are lists: the one file there is comes after "none".
    point_at(&mut h, 5, 5);
    h.key(Key::T);
    h.frame();
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().get(5, 5, 1).unwrap().script.as_deref(), Some("a.rhai"));
    h.key(Key::Escape);
    point_at(&mut h, 5, 5);
    h.key(Key::D);
    h.frame();
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().get(5, 5, 1).unwrap().next_level.as_deref(), Some("main.level"));

    // Where there is no tile they do nothing.
    h.key(Key::Escape);
    point_at(&mut h, 9, 9);
    let before = h.state.undo_len();
    h.key(Key::I);
    h.key(Key::Escape);
    assert_eq!(h.state.undo_len(), before);
}

/// R216: the question about a palette that cannot be read spoke of a name that is
/// taken, and offered to take what cannot be read.
#[test]
fn r216_a_palette_that_cannot_be_read_is_called_that() {
    let (h, dir) = project("r216");
    drop(h);
    let file = dir.join("project.palette.ron");
    std::fs::write(&file, "(tiles: [ this is not a palette").unwrap();
    let path = dir.join("main.level").to_string_lossy().into_owned();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    press(&mut h, WidgetId::PaletteNewBtn);
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAll);
    let EditorMode::Question(q) = h.state.mode() else { panic!("it did not ask") };
    assert_eq!(q.title(), "Its file cannot be read");
    assert!(q.lines().join(" ").contains("cannot be read here"), "{:?}", q.lines());
    let buttons: Vec<String> = q.buttons().into_iter().map(|b| b.0).collect();
    assert_eq!(buttons, ["Cancel", "Replace it"]);
    press(&mut h, WidgetId::WindowButton(0));
    assert!(std::fs::read_to_string(&file).unwrap().contains("not a palette"), "left alone");
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAll);
    press(&mut h, WidgetId::WindowButton(1));
    assert!(std::fs::read_to_string(&file).unwrap().contains("New Item"));
}
