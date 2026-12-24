// editor/start_screen/tests.rs — the start screen never damages a project
// that is already there (step 1-2, docs/roadmap.md).

use super::*;
use crate::editor::EditorState;
use bristlebit::files::OnDisk;
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;
use bristlebit::project::ProjectData;
use std::path::{Path, PathBuf};

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// One frame with `key` just pressed.
fn press(s: &mut StartScreen, key: Key) {
    let mut input = InputManager::new();
    input.handle_pressed(key);
    input.consume_step(); // what `sim::step` does before `update`
    s.update_logic(&input, &MouseState::new(), 80, 24, &mut false);
}

/// The project the start screen asked the app to open, if it did.
fn opened(s: &mut StartScreen) -> Option<StartResult> {
    match s.pending_transition.take() {
        Some(Transition::ToEditorWithResult(r)) => Some(r),
        _ => None,
    }
}

/// A finished project in `dir`, with settings of its own and one level at
/// `level`. Returns its `project.ron`.
fn existing_project(dir: &Path, level: &str) -> String {
    let path = dir.join(level);
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut project = ProjectData::new("Old Game", GameplayLoop::TurnBased);
    project.world_cell = (16, 16);
    project.save(&dir.to_string_lossy()).unwrap();
    EditorState::new("").grid().to_level_data().save(&path.to_string_lossy()).unwrap();
    std::fs::read_to_string(dir.join("project.ron")).unwrap()
}

/// Up to the folder step of New Project, about to make `name` inside `dir`.
fn new_project_in(dir: &Path, name: &str) -> StartScreen {
    let mut s = StartScreen::new();
    s.name_buf = name.to_string();
    s.fb_path = dir.to_path_buf();
    s.refresh_fb_entries();
    s.fb_cursor = 0; // "create it here"
    s.screen = Screen::FolderBrowser;
    s
}

#[test]
fn r152_new_project_never_replaces_a_project_with_the_same_name() {
    let dir = temp("r152");
    let before = existing_project(&dir.join("my_game"), "main.level");
    // Differently typed, but it becomes the same folder.
    let mut s = new_project_in(&dir, "My Game");
    press(&mut s, Key::Enter);
    if s.screen == Screen::NewTemplate {
        press(&mut s, Key::Enter);
    }
    if let Some(r) = opened(&mut s) {
        let _ = EditorState::new_from_result(r);
    }
    let after = std::fs::read_to_string(dir.join("my_game/project.ron")).unwrap();
    assert_eq!(after, before, "project.ron was replaced");
    assert_eq!(s.screen, Screen::NewName, "back to pick something else");

    s.name_buf = "My Game Two".to_string();
    press(&mut s, Key::Enter);
    assert_eq!(s.screen, Screen::NewTemplate, "a free name carries on in the same folder");
    press(&mut s, Key::Enter);
    let r = opened(&mut s).expect("the project is made");
    assert!(r.project_folder.ends_with("my_game_two"), "{}", r.project_folder);
}

#[test]
fn r153_opening_a_project_with_levels_in_a_subfolder_keeps_its_project_file() {
    let dir = temp("r153");
    let before = existing_project(&dir, "levels/town.level");
    let mut s = StartScreen::new();
    s.open_project(&dir.to_string_lossy(), &mut false);
    let r = opened(&mut s).expect("the project opens");
    let editor = EditorState::new_from_result(r).expect("the editor opens it");
    let after = std::fs::read_to_string(dir.join("project.ron")).unwrap();
    assert_eq!(after, before, "project.ron was reset");
    assert!(
        editor.level.disk.path().ends_with("town.level"),
        "opened {}",
        editor.level.disk.path()
    );
}

#[test]
fn r153_opening_a_project_with_no_level_yet_keeps_its_project_file() {
    let dir = temp("r153_none");
    let before = existing_project(&dir, "main.level");
    std::fs::remove_file(dir.join("main.level")).unwrap();
    let mut s = StartScreen::new();
    s.open_project(&dir.to_string_lossy(), &mut false);
    let r = opened(&mut s).expect("the project opens");
    EditorState::new_from_result(r).expect("the editor opens it");
    let after = std::fs::read_to_string(dir.join("project.ron")).unwrap();
    assert_eq!(after, before, "project.ron was reset");
}

#[test]
fn r153_a_project_with_several_levels_in_subfolders_lists_them() {
    let dir = temp("r153_many");
    existing_project(&dir, "act1/town.level");
    existing_project(&dir, "act2/town.level");
    let mut s = StartScreen::new();
    s.open_project(&dir.to_string_lossy(), &mut false);
    assert_eq!(s.screen, Screen::LevelPicker);
    assert_eq!(s.level_list.len(), 2, "{:?}", s.level_list);
}
