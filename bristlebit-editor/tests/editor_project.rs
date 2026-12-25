// bristlebit-editor/tests/editor_project.rs — Step 9-6 (docs/bristlebit-master-
// plan.md §5.8): what a project needs that used to mean leaving the editor
// — File > Project Settings (writes `project.ron`), File > New Scene
// (`scenes/<name>.rhai` from a template) and New Script into a folder that
// doesn't exist yet — driven through `EditorHarness`.

mod common;

use bristlebit::engine::GameState;
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData, Scaling};
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::project_settings::{ProjectField, SettingsBox};
use bristlebit_editor::editor::ui::{MenuKind, Page, ToolbarAction, WidgetId};
use bristlebit_editor::editor::EditorMode;
use common::{click_menu_item, click_page, open_menu, press, EditorHarness};
use std::path::PathBuf;

/// A fresh project folder with a `project.ron` and one level, open in the
/// editor.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ProjectData::new("Proj", GameplayLoop::RealTime).save(&dir.to_string_lossy()).unwrap();
    let level = dir.join("main.level").to_string_lossy().into_owned();
    let mut h = EditorHarness::with_state(bristlebit_editor::editor::EditorState::new(&level));
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    (h, dir)
}

fn saved(dir: &std::path::Path) -> ProjectData {
    ProjectData::load(&dir.to_string_lossy()).expect("project.ron is still readable")
}

fn open_settings(h: &mut EditorHarness) {
    open_menu(h, MenuKind::File);
    click_menu_item(h, MenuKind::File, |a| matches!(a, ToolbarAction::ProjectSettings));
    h.frame();
    assert_eq!(h.state.page(), PageId::ProjectSettings);
}
fn field(h: &mut EditorHarness, field: ProjectField) {
    press(h, WidgetId::ProjectSettingsRow(field));
}

#[test]
fn project_settings_are_edited_undone_and_saved() {
    let (mut h, dir) = project("settings96");
    open_settings(&mut h);
    field(&mut h, ProjectField::TurnBased);
    assert_eq!(saved(&dir).gameplay_loop, GameplayLoop::RealTime, "not saved until asked");
    field(&mut h, ProjectField::CellW);
    h.type_text("16");
    h.key(Key::Enter);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::ProjectSettings));
    assert_eq!(h.state.settings().unwrap().world_cell, (16, 16));
    assert_eq!(h.state.undo_len(), 2, "each change is a step");

    h.ctrl(Key::Z);
    h.ctrl(Key::S);
    assert_eq!(saved(&dir).world_cell, (8, 16), "the last change was undone");
    assert_eq!(saved(&dir).gameplay_loop, GameplayLoop::TurnBased, "the one before was not");
    h.ctrl(Key::Y);
    h.ctrl(Key::S);
    assert_eq!(saved(&dir).world_cell, (16, 16));

    h.key(Key::Escape); // out of the field, if one still has the keyboard
    if h.state.page() == PageId::ProjectSettings {
        h.key(Key::Escape);
    }
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    let _ = std::fs::remove_dir_all(&dir);
}

/// Step 1-21: "Fill the screen" is what a project starts with, and the other choice is
/// saved, and played by F5 before that.
#[test]
fn how_a_game_fills_the_screen_is_a_setting() {
    let (mut h, dir) = project("scaling");
    open_settings(&mut h);
    assert_eq!(h.state.settings().unwrap().scaling, Scaling::Fill);
    field(&mut h, ProjectField::Scaling);
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.settings().unwrap().scaling, Scaling::WholeNumbers);
    assert_eq!(saved(&dir).scaling, Scaling::Fill, "not saved until asked");
    let unsaved = h.state.unsaved_files();
    let text = unsaved.text(&ProjectData::path_in(&dir.to_string_lossy())).unwrap().to_string();
    let played = ProjectData::from_ron(&text).unwrap().play_settings();
    assert_eq!(played.scaling, Scaling::WholeNumbers, "F5 plays what is on the page");
    h.ctrl(Key::S);
    assert_eq!(saved(&dir).scaling, Scaling::WholeNumbers);
    h.ctrl(Key::Z);
    assert_eq!(h.state.settings().unwrap().scaling, Scaling::Fill);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A name nobody pressed Enter after is still what the user typed.
#[test]
fn text_that_is_still_being_typed_is_not_lost() {
    type Leave = fn(&mut EditorHarness);
    let ways: [(&str, Leave); 5] = [
        ("Ctrl+S", |h| h.ctrl(Key::S)),
        ("another page", |h| click_page(h, Page::Map)),
        ("a click beside it", |h| {
            press(h, WidgetId::ProjectSettingsRow(ProjectField::TurnBased));
        }),
        ("Tab", |h| h.key(Key::Tab)),
        ("closing the window", |h| {
            assert!(!h.state.close_requested(), "there is something to save");
            h.frame();
            h.key(Key::Escape);
        }),
    ];
    for (n, (way, leave)) in ways.into_iter().enumerate() {
        let (mut h, dir) = project(&format!("typing_{n}"));
        open_settings(&mut h);
        field(&mut h, ProjectField::Name);
        h.type_text("Moonfall");
        leave(&mut h);
        h.frame();
        assert_eq!(h.state.settings().unwrap().name, "Moonfall", "{way}");
        let on_disk = if way == "Ctrl+S" { "Moonfall" } else { "Proj" };
        assert_eq!(saved(&dir).name, on_disk, "{way}");
    }
    // Escape means never mind, and leaves the page only the second time.
    let (mut h, _) = project("typing_escape");
    open_settings(&mut h);
    field(&mut h, ProjectField::Name);
    h.type_text("Moonfall");
    h.key(Key::Escape);
    assert_eq!(h.state.page(), PageId::ProjectSettings);
    assert_eq!(h.state.settings().unwrap().name, "Proj");
    h.key(Key::Escape);
    assert_eq!(h.state.page(), PageId::Map);
}

#[test]
fn a_name_cannot_be_taken_away_and_the_start_level_is_picked_from_a_list() {
    let (mut h, dir) = project("start");
    h.ctrl(Key::S);
    let level = std::fs::read_to_string(dir.join("main.level")).unwrap();
    std::fs::write(dir.join("arena.level"), level).unwrap();
    // The Files panel, and with it the list, looks again when a level is opened.
    open_menu(&mut h, MenuKind::File);
    click_menu_item(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::OpenLevel));
    h.key(Key::Escape);
    open_settings(&mut h);
    field(&mut h, ProjectField::Name);
    h.key(Key::Backspace);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.settings().unwrap().name, "Proj");

    assert_eq!(h.state.settings().unwrap().start_level.as_deref(), Some("main.level"));
    field(&mut h, ProjectField::StartLevel);
    h.key(Key::Up); // arena comes before main
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.settings().unwrap().start_level.as_deref(), Some("arena.level"));
}

#[test]
fn the_list_goes_to_a_box_and_finds_one() {
    let (mut h, _) = project("list");
    open_settings(&mut h);
    press(&mut h, WidgetId::SettingsBox(SettingsBox::Screen));
    h.type_text("320"); // its first field has the keyboard, with all of it selected
    h.key(Key::Tab);
    h.type_text("180");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.settings().unwrap().view, (320, 180));

    // Turn orders say nothing in real time.
    let order = h.state.settings().unwrap().turn_model;
    field(&mut h, ProjectField::TurnModel);
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.settings().unwrap().turn_model, order);
}

/// In a small window the boxes stand under each other, and scroll.
#[test]
fn every_setting_can_be_reached_in_a_small_window() {
    let (mut h, _) = project("small");
    open_settings(&mut h);
    h.resize(480, 260);
    h.frame();
    let work = h.state.panels().viewport().content_rect();
    let k = h.state.ui_space().pt_to_logical();
    let mut seen = Vec::new();
    for _ in 0..30 {
        for f in [ProjectField::Name, ProjectField::CellW, ProjectField::AiTurns] {
            if let Some(r) = h.state.ui_frame().rect_of(WidgetId::ProjectSettingsRow(f)) {
                assert!(r.y + 0.5 >= work.y && r.bottom() <= work.bottom() + 0.5, "{f:?}");
                seen.push(f);
            }
        }
        h.wheel((work.x + work.w / 2.0) * k, (work.y + work.h / 2.0) * k, -1.0);
    }
    for f in [ProjectField::Name, ProjectField::CellW, ProjectField::AiTurns] {
        assert!(seen.contains(&f), "{f:?} never came into view");
    }
}

#[test]
fn new_scene_writes_a_working_template_into_scenes() {
    let (mut h, dir) = project("scene96");
    open_menu(&mut h, MenuKind::File);
    click_menu_item(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewScene));
    h.type_text("inventory");
    h.key(Key::Enter);
    let path = dir.join("scenes").join("inventory.rhai");
    let text = std::fs::read_to_string(&path).expect("scenes/inventory.rhai was created");
    assert!(text.contains("pop_scene"), "{text}");
    rhai::Engine::new().compile(&text).expect("the template compiles");

    // It opened in the script editor; leave it.
    h.key(Key::Escape);
    h.frame();
    // A second New Scene with the same name never overwrites.
    std::fs::write(&path, "// mine").unwrap();
    open_menu(&mut h, MenuKind::File);
    click_menu_item(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewScene));
    h.type_text("inventory");
    h.key(Key::Enter);
    assert_eq!(std::fs::read_to_string(&path).unwrap(), "// mine");
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn r114_new_script_creates_the_folder_it_names() {
    let (mut h, dir) = project("script96");
    open_menu(&mut h, MenuKind::File);
    click_menu_item(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewScript));
    h.type_text("scripts/ai");
    h.key(Key::Enter);
    assert!(dir.join("scripts").join("ai.rhai").exists());
    let _ = std::fs::remove_dir_all(&dir);
}

/// Step 9.5-5: Level > Collision Layers... edits the names a level's
/// collider layers and masks resolve against — the shooter's "enemy" and
/// "pbullet" layers had no other way into a level.
#[test]
fn collision_layers_are_edited_from_the_level_menu_and_saved() {
    let (mut h, dir) = project("layers955");
    open_menu(&mut h, MenuKind::Level);
    click_menu_item(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::CollisionLayers));
    assert!(matches!(h.state.mode(), EditorMode::Prompt(_)), "a prompt, prefilled with the list");
    for _ in 0..12 {
        h.key(Key::Backspace);
    }
    h.type_text("solid, enemy pbullet,enemy,  ");
    h.key(Key::Enter);
    h.frame();
    h.ctrl(Key::S); // save the level
    h.frame();
    let level =
        bristlebit_sim::level::LevelData::load(&dir.join("main.level").to_string_lossy()).unwrap();
    assert_eq!(
        level.collision_layers,
        vec!["solid", "enemy", "pbullet"],
        "trimmed, de-duplicated, in order"
    );
}
