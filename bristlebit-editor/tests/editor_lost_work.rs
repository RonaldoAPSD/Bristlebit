// bristlebit-editor/tests/editor_lost_work.rs — step 1-2 (docs/roadmap.md):
// nothing the user made is thrown away without asking. Each defect's test
// carries its R-number, and drives the editor the way a person would, through
// `EditorHarness`.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use common::{click_menu_item, open_menu, select_dock_tab, EditorHarness};
use std::path::{Path, PathBuf};

/// A project on disk: `project.ron`, `main.level` and `cave.level` (each named
/// after its file), and two scripts. `main.level` is open.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ProjectData::new("Proj", GameplayLoop::RealTime).save(&dir.to_string_lossy()).unwrap();
    for name in ["main", "cave"] {
        let mut data = EditorState::new("").grid().to_level_data();
        data.name = name.to_string();
        data.save(&dir.join(format!("{name}.level")).to_string_lossy()).unwrap();
    }
    std::fs::write(dir.join("a.rhai"), "// script a\n").unwrap();
    std::fs::write(dir.join("b.rhai"), "// script b\n").unwrap();
    let state = EditorState::load(&dir.join("main.level").to_string_lossy()).unwrap();
    let mut h = EditorHarness::with_state(state);
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    (h, dir)
}

fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

/// Picks an item of a menu-bar menu.
fn pick(h: &mut EditorHarness, menu: MenuKind, pred: impl Fn(&ToolbarAction) -> bool) {
    open_menu(h, menu);
    click_menu_item(h, menu, pred);
    h.frame();
}

/// Clicks a widget the last frame drew.
fn click_widget(h: &mut EditorHarness, id: WidgetId) {
    let r = h.state.ui_frame().rect_of(id).unwrap_or_else(|| panic!("{id:?} was not drawn"));
    h.click(r.x + 2.0, r.y + 2.0);
    h.frame(); // what was pressed while drawing is done in the next step
}

/// Clicks `name` in the Files panel.
fn click_file(h: &mut EditorHarness, name: &str) {
    select_dock_tab(h, PanelId::FileBrowser);
    let row = h.state.file_browser_files().iter().position(|f| f.contains(name)).expect("listed");
    // Scroll down to it when the panel is too short to show every file.
    let panel = h.state.panels().get(PanelId::FileBrowser).rect;
    while h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(row)).is_none() {
        let first = h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(row - 1));
        assert!(first.is_some(), "{name} is one row out of view at most");
        h.wheel(panel.x + 60.0, panel.y + panel.h / 2.0, -1.0);
    }
    click_widget(h, WidgetId::FileBrowserRow(row));
    h.frame();
}

/// Answers a text prompt: clears what it was filled with, types, Enter.
fn answer(h: &mut EditorHarness, text: &str) {
    for _ in 0..200 {
        h.key(Key::Backspace);
    }
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}

// ── R164: a name already in use ──────────────────────────────────────────────

#[test]
fn r164_new_level_never_overwrites_a_level_without_asking() {
    let (mut h, dir) = project("r164_new");
    let before = read(dir.join("cave.level"));
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewLevel));
    answer(&mut h, "cave");
    assert_eq!(read(dir.join("cave.level")), before, "cave.level was replaced");
}

#[test]
fn r164_renaming_a_level_never_overwrites_another_without_asking() {
    let (mut h, dir) = project("r164_rename");
    let before = read(dir.join("cave.level"));
    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::RenameLevel));
    answer(&mut h, "cave");
    assert_eq!(read(dir.join("cave.level")), before, "cave.level was replaced");
    assert!(dir.join("main.level").exists(), "the level being renamed stays where it was");
}

#[test]
fn r164_save_as_never_overwrites_a_level_without_asking() {
    let (mut h, dir) = project("r164_save_as");
    let before = read(dir.join("cave.level"));
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::SaveAs));
    let target = dir.join("cave.level").to_string_lossy().into_owned();
    answer(&mut h, &target);
    assert_eq!(read(dir.join("cave.level")), before, "cave.level was replaced");
}

// ── R157: hidden panels ──────────────────────────────────────────────────────

#[test]
fn r157_a_panel_behind_another_tab_takes_no_clicks_and_no_wheel() {
    let (mut h, dir) = project("r157");
    for n in 0..30 {
        std::fs::write(dir.join(format!("c{n:02}.rhai")), "").unwrap();
    }
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    // Files and Console share the bottom. With the Console in front, nothing
    // done to it may reach the list of files behind it.
    select_dock_tab(&mut h, PanelId::FileBrowser);
    let before = h.state.file_browser_cursor();
    select_dock_tab(&mut h, PanelId::Console);
    let console = h.state.panels().get(PanelId::Console).rect;
    let (x, y) = (console.x + 60.0, console.y + console.h / 2.0);
    h.wheel(x, y, -5.0);
    h.click(x, y);
    assert_eq!(h.state.file_browser_cursor(), before, "a hidden file was picked");
    assert!(matches!(h.state.mode(), bristlebit_editor::editor::EditorMode::Paint(_)));
    select_dock_tab(&mut h, PanelId::FileBrowser);
    let first = h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(0));
    assert!(first.is_some(), "the hidden list was scrolled");
}

// ── Found while planning this step ───────────────────────────────────────────

#[test]
fn r167_opening_another_script_never_drops_unsaved_edits() {
    let (mut h, _dir) = project("other_script");
    click_file(&mut h, "a.rhai");
    h.type_text("// my edit ");
    h.key(Key::Escape);
    click_file(&mut h, "b.rhai");
    assert!(h.state.script_buffer().join("\n").contains("script b"), "b is shown at once");
    h.key(Key::Escape);
    click_file(&mut h, "a.rhai");
    assert!(h.state.script_buffer().join("\n").contains("my edit"), "the edit was dropped");
}

#[test]
fn r166_switching_level_keeps_the_projects_palette() {
    let (mut h, dir) = project("palette_switch");
    std::fs::write(
        dir.join("project.palette.ron"),
        r#"(tiles: [(name: "Mine", glyph: 'M', fg: White, bg: Reset, solid: true, trigger: false, tag: "")], selected: 0, collapsed: [])"#,
    )
    .unwrap();
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    assert_eq!(h.state.palette_tile_count(), 1);
    click_file(&mut h, "cave.level");
    assert_eq!(h.state.grid().name, "cave", "the level did switch");
    assert_eq!(h.state.palette_tile_count(), 1, "the palette went back to the default one");
}

// ── The questions ────────────────────────────────────────────────────────────

/// Marks the level unsaved by painting one tile.
fn paint(h: &mut EditorHarness) {
    let (x, y) = common::canvas_pixel_for_grid(h, 5, 5);
    h.click(x, y);
    assert!(h.state.unsaved());
}

fn asking(h: &EditorHarness) -> bool {
    matches!(h.state.mode(), EditorMode::Question(_))
}

/// Closes the window the way the engine does. True if the program would end.
fn close_window(h: &mut EditorHarness) -> bool {
    let closes = h.state.close_requested();
    h.frame();
    closes
}

#[test]
fn r124_closing_the_window_asks_about_unsaved_work_first() {
    let (mut h, dir) = project("r124");
    assert!(close_window(&mut h), "nothing is unsaved, so there is nothing to ask");

    paint(&mut h);
    let before = read(dir.join("main.level"));
    assert!(!close_window(&mut h), "the level has changes");
    assert!(asking(&h));
    assert!(!close_window(&mut h), "pressing the close button again only keeps asking");

    h.key(Key::Escape);
    assert!(!asking(&h));
    assert!(h.state.unsaved(), "cancelling loses nothing");
    assert!(h.state.take_transition().is_none(), "and closes nothing");

    close_window(&mut h);
    h.key(Key::Enter); // the amber button: Save
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    assert_ne!(read(dir.join("main.level")), before, "the level was saved on the way out");
}

#[test]
fn r124_each_unsaved_file_has_its_own_tick_box() {
    let (mut h, dir) = project("r124_ticks");
    let level = read(dir.join("main.level"));
    paint(&mut h);
    click_file(&mut h, "a.rhai");
    h.type_text("// edited ");
    close_window(&mut h); // straight from the fullscreen script editor
    click_widget(&mut h, WidgetId::QuestionTick(0)); // not the level
    click_widget(&mut h, WidgetId::WindowButton(0));
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    assert_eq!(read(dir.join("main.level")), level, "the level's box was not ticked");
    assert!(read(dir.join("a.rhai")).contains("// edited"), "the script's was");
}

#[test]
fn r124_cancelling_goes_back_to_what_the_user_was_doing() {
    let (mut h, _dir) = project("r124_back");
    click_file(&mut h, "a.rhai");
    h.type_text("x");
    close_window(&mut h);
    h.type_text("not for the script");
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Script), "back in the script editor");
    assert!(!h.state.script_buffer().join("").contains("not for"), "the question had the keyboard");
}

#[test]
fn r124_a_failed_save_does_not_close_the_window() {
    let (mut h, dir) = project("r124_fail");
    paint(&mut h);
    std::fs::remove_dir_all(&dir).unwrap(); // the drive was unplugged, say
    close_window(&mut h);
    h.key(Key::Enter);
    assert!(h.state.take_transition().is_none(), "the level could not be saved");
    assert!(h.state.unsaved());
}

#[test]
fn r124_an_edited_palette_counts_as_unsaved_work() {
    let (mut h, dir) = project("r124_palette");
    click_widget(&mut h, WidgetId::PaletteEditBtn);
    h.frame();
    click_widget(&mut h, WidgetId::PaletteEditorToggle { is_solid: true });
    h.key(Key::Escape); // leaves without [ Save & Close ]
    h.ctrl(Key::S); // saving the level does not save the palette
    assert!(!h.state.unsaved());
    assert!(!close_window(&mut h), "the palette has changes");
    h.key(Key::Enter);
    assert!(dir.join("project.palette.ron").exists());
}

#[test]
fn r167_closing_the_project_asks_about_unsaved_work_first() {
    let (mut h, _dir) = project("r167_close");
    paint(&mut h);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::CloseProject));
    assert!(asking(&h));
    assert!(h.state.take_transition().is_none());
    h.key(Key::Tab); // Do not save
    h.key(Key::Space);
    assert!(matches!(h.state.take_transition(), Some(Transition::ToStart)));
}

#[test]
fn r167_the_same_script_is_not_read_again_over_its_edits() {
    let (mut h, _dir) = project("r167_same");
    click_file(&mut h, "a.rhai");
    h.type_text("// mine ");
    h.key(Key::Escape);
    click_file(&mut h, "a.rhai");
    assert!(matches!(h.state.mode(), EditorMode::Script));
    assert!(h.state.script_buffer().join("").contains("// mine"));
}

/// New Level with a name that is taken, up to the question.
fn new_level_called_cave(tag: &str) -> (EditorHarness, PathBuf) {
    let (mut h, dir) = project(tag);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewLevel));
    answer(&mut h, "cave");
    assert!(asking(&h));
    (h, dir)
}

#[test]
fn r164_a_taken_name_offers_a_free_one() {
    let (mut h, dir) = new_level_called_cave("r164_free");
    h.key(Key::Enter);
    assert!(dir.join("cave_2.level").exists());
    assert_eq!(h.state.grid().name, "cave_2");
}

#[test]
fn r164_a_taken_name_can_be_typed_again() {
    let (mut h, dir) = new_level_called_cave("r164_again");
    click_widget(&mut h, WidgetId::WindowButton(1));
    assert!(matches!(h.state.mode(), EditorMode::Prompt(_)));
    answer(&mut h, "grotto");
    assert!(dir.join("grotto.level").exists());
}

#[test]
fn r164_replace_replaces_and_cancel_changes_nothing() {
    let (mut h, dir) = new_level_called_cave("r164_replace");
    let main = read(dir.join("main.level"));
    h.key(Key::Escape);
    assert_eq!(h.state.grid().name, "main", "still on the level it was");

    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::RenameLevel));
    answer(&mut h, "cave");
    click_widget(&mut h, WidgetId::WindowButton(2));
    assert_eq!(h.state.grid().name, "cave");
    assert!(!dir.join("main.level").exists(), "it is the same level under a new name");
    assert_eq!(read(dir.join("cave.level")), main, "and it has the cave's file now");
}

#[test]
fn r164_keeping_a_levels_own_name_is_not_taking_one() {
    let (mut h, dir) = project("r164_own");
    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::RenameLevel));
    answer(&mut h, "main");
    assert!(!asking(&h));
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::SaveAs));
    let own = dir.join("main.level").to_string_lossy().into_owned();
    answer(&mut h, &own);
    assert!(!asking(&h));
}

#[test]
fn r153_project_settings_never_reset_a_project_file_that_cannot_be_read() {
    let (mut h, dir) = project("r153_settings");
    std::fs::write(dir.join("project.ron"), "(name: \"Mine\", oops").unwrap();
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::ProjectSettings));
    assert!(!matches!(h.state.mode(), EditorMode::ProjectSettings));
    assert!(read(dir.join("project.ron")).contains("oops"));
}

/// R207: a `project.palette.ron` that could not be read was taken for one the
/// editor had read. The built-in palette is shown instead, and saving that wrote
/// over the file without a word.
#[test]
fn r207_a_palette_that_cannot_be_read_is_never_written_over_without_asking() {
    let (mut h, dir) = project("r207");
    let file = dir.join("project.palette.ron");
    let theirs = "(tiles: [ my own tiles, with one comma too many,, ])";
    std::fs::write(&file, theirs).unwrap();
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    assert!(!h.state.unsaved(), "nothing was changed yet");
    click_widget(&mut h, WidgetId::PaletteEditBtn);
    h.frame();
    click_widget(&mut h, WidgetId::PaletteEditorToggle { is_solid: true });
    h.key(Key::Escape);

    let save = |h: &mut EditorHarness| {
        assert!(!close_window(h), "the palette has changes");
        h.key(Key::Enter); // Save 1
        h.frame();
        assert!(asking(h), "about the file that is there");
        assert_eq!(read(&file), theirs);
    };
    save(&mut h);
    h.key(Key::Enter); // Cancel
    assert_eq!(read(&file), theirs);

    save(&mut h);
    click_widget(&mut h, WidgetId::WindowButton(1)); // Keep mine
    assert!(read(&file).contains("Wall"));
}
