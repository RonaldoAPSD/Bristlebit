// tests/editor_new_project.rs — step 1-18: the page that makes a project.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit_editor::editor::projects::places::{Places, DEMOS};
use bristlebit_editor::editor::start_screen::{Setup, Spot};
use bristlebit_editor::editor::EditorState;
use bristlebit_sim::level::LevelData;
use common::start::*;
use std::path::Path;

/// The page, with the keyboard in the name.
fn page(name: &str) -> StartHarness {
    let mut h = StartHarness::new(&base(name));
    h.key(Key::N);
    assert!(h.screen.is_making());
    h
}
fn documents(h: &StartHarness) -> Vec<String> {
    files_in(&h.base.join("Documents")).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn an_empty_project_is_made_and_opened_without_leaving_the_page() {
    let mut h = page("empty");
    h.type_text("Lantern Run");
    assert!(h.said().contains("lantern_run") && h.said().contains("This folder is free."));
    assert!(documents(&h).is_empty(), "nothing is written before Create");
    h.click(Spot::Create);
    let project = h.opened().expect("it opens");
    assert_eq!(
        documents(&h),
        [
            "Bristlebit/",
            "Bristlebit/lantern_run/",
            "Bristlebit/lantern_run/main.level",
            "Bristlebit/lantern_run/project.ron"
        ]
    );
    assert_eq!(h.names(), ["Lantern Run"]);
    let settings = ProjectData::load(&project.project_folder).unwrap();
    assert_eq!(settings.start_level.as_deref(), Some("main.level"));
    let level = LevelData::load(&project.level_path).unwrap();
    assert!(level.objects.is_empty() && level.all_tiles().is_empty());
    // It is all saved, so closing it at once asks nothing.
    let mut editor = EditorState::new_from_result(project).unwrap();
    assert!(bristlebit::engine::GameState::close_requested(&mut editor));
}

/// Nothing here makes a player, or says that there is none.
#[test]
fn nothing_on_the_page_mentions_a_player() {
    let mut h = page("no_player");
    h.type_text("A");
    assert!(!h.said().to_lowercase().contains("player"), "{}", h.said());
}

#[test]
fn r154_projects_go_in_documents_and_not_where_the_program_was_started() {
    let mut h = page("r154");
    let here = std::env::current_dir().unwrap();
    assert!(h.said().contains("Documents/Bristlebit"));
    h.type_text("R154 Test");
    h.ctrl(Key::Enter);
    let folder = h.opened().unwrap().project_folder;
    assert!(Path::new(&folder).starts_with(h.base.join("Documents/Bristlebit")), "{folder}");
    assert!(!here.join("Projects/r154_test").exists() && !here.join("r154_test").exists());
}

#[test]
fn r156_fast_typing_keeps_every_letter_in_its_place() {
    // N, and a frame that is long enough for two steps: the N is not typed.
    let mut h = StartHarness::new(&base("r156"));
    h.key_with(Key::N, "n", 2.5 / 60.0);
    assert_eq!(h.screen.new_name(), "");
    // Capitals, and letters that no English keyboard has.
    h.type_text("ThE QuIcK ");
    h.type_text("Brown Fóx é");
    assert_eq!(h.screen.new_name(), "ThE QuIcK Brown Fóx é");
    // In the first moment, before the field has been drawn.
    let mut h = StartHarness::new(&base("r156_first"));
    h.key_with(Key::N, "n", 1.0 / 60.0);
    h.type_text("Quick");
    assert_eq!(h.screen.new_name(), "Quick");
    // Enter that comes with the last letters does not lose them.
    h.key_with(Key::Enter, "er", 1.0 / 60.0);
    assert_eq!(h.screen.new_name(), "Quicker");
    assert!(h.opened().is_none(), "one Enter only ends the name");
    h.key(Key::Enter);
    assert_eq!(h.opened().unwrap().project_name, "Quicker");
}

#[test]
fn a_used_name_gets_the_next_free_folder_and_the_page_says_so() {
    let mut h = page("used");
    project(&h.base.join("Documents/Bristlebit/lantern_run"), "Old", &["main.level"]);
    let before = files_in(&h.base.join("Documents/Bristlebit/lantern_run"));
    h.type_text("Lantern Run");
    assert!(h.said().contains("lantern_run_2"));
    assert!(h.said().contains("lantern_run is already used."));
    // Another program takes that one while the page is open.
    let taken = h.base.join("Documents/Bristlebit/lantern_run_2");
    std::fs::create_dir(&taken).unwrap();
    std::fs::write(taken.join("x"), "").unwrap();
    h.click(Spot::Create);
    assert!(h.opened().is_none(), "it first has to be shown");
    assert!(h.screen.message().unwrap().contains("lantern_run_3"));
    h.click(Spot::Create);
    assert!(h.opened().unwrap().project_folder.ends_with("lantern_run_3"));
    assert_eq!(files_in(&h.base.join("Documents/Bristlebit/lantern_run")), before);
}

/// The folder follows the disk by itself, after a second at the most.
#[test]
fn the_page_notices_when_the_folder_gets_used() {
    let mut h = page("notices");
    h.type_text("Game");
    let taken = h.base.join("Documents/Bristlebit/game");
    std::fs::create_dir_all(&taken).unwrap();
    std::fs::write(taken.join("x"), "").unwrap();
    for _ in 0..70 {
        h.frame();
    }
    assert!(h.said().contains("game_2"));
}

#[test]
fn every_sample_is_copied_with_the_name_that_was_typed() {
    let demos = repo().join("demos");
    let before = files_in(&demos);
    for (n, demo) in DEMOS.into_iter().enumerate() {
        let mut h = StartHarness::new(&base(&format!("sample_{n}")));
        h.click(Spot::Sample(n));
        assert!(h.screen.is_making());
        assert_eq!(h.screen.new_name(), demo.name, "its own name to begin with");
        if n == 0 {
            h.type_text("My Own Game");
        }
        h.ctrl(Key::Enter);
        let project = h.opened().expect(demo.name);
        let name = if n == 0 { "My Own Game" } else { demo.name };
        assert_eq!(ProjectData::name_for(&project.project_folder), name);
        assert!(Path::new(&project.project_folder).starts_with(&h.base));
        assert!(documents(&h).iter().all(|f| !f.ends_with(".sav") && !f.ends_with("preview.png")));
        let editor = EditorState::new_from_result(project).unwrap();
        assert_eq!(editor.project_name.as_deref(), Some(name));
    }
    assert_eq!(files_in(&demos), before, "the samples are only read");
}

#[test]
fn picking_a_sample_never_changes_a_name_that_was_typed() {
    let mut h = page("typed");
    h.click(Spot::From(1));
    assert_eq!(h.screen.new_name(), DEMOS[0].name);
    h.click(Spot::From(0));
    assert_eq!(h.screen.new_name(), "");
    h.click(Spot::Name);
    h.type_text("Mine");
    h.click(Spot::From(2));
    assert_eq!(h.screen.new_name(), "Mine");
    assert!(h.said().contains("Set by the sample."));
    // Back and here again: everything is as it was left.
    h.key(Key::Escape);
    assert!(!h.screen.is_making());
    h.key(Key::N);
    assert_eq!(h.screen.new_name(), "Mine");
}

#[test]
fn time_tile_and_view_go_in_the_settings() {
    let mut h = page("choices");
    h.type_text("Choices");
    // Each list opens on what is chosen now.
    for (spot, key) in [(Spot::Time, Key::Down), (Spot::Tile, Key::Down), (Spot::View, Key::Up)] {
        h.click(spot);
        h.key(key);
        h.key(Key::Enter);
        assert!(h.opened().is_none(), "Enter was for the list");
    }
    // Escape closes an open list, and not the page.
    h.click(Spot::Tile);
    h.key(Key::Escape);
    assert!(h.screen.is_making());
    h.click(Spot::Create);
    let project = ProjectData::load(&h.opened().unwrap().project_folder).unwrap();
    assert_eq!(project.gameplay_loop, GameplayLoop::TurnBased);
    assert_eq!(project.ai_turns_per_step, 256);
    assert_eq!((project.world_cell, project.pixels_per_unit), ((16, 16), 16.0));
    assert_eq!(project.view, (320, 180));
}

#[test]
fn when_making_fails_everything_stays_typed_and_nothing_is_left() {
    let mut h = page("fails");
    // A file where the folder Bristlebit has to go.
    std::fs::write(h.base.join("Documents/Bristlebit"), "a file").unwrap();
    h.type_text("Lantern Run");
    h.click(Spot::Create);
    assert!(h.opened().is_none());
    let said = h.screen.message().expect("it says why").to_string();
    assert!(said.contains("could not be made"), "{said}");
    assert!(h.screen.is_making());
    assert_eq!(h.screen.new_name(), "Lantern Run");
    assert_eq!(documents(&h), ["Bristlebit"], "only what was there");
    assert!(h.names().is_empty());
    // And it works once the file is out of the way.
    std::fs::remove_file(h.base.join("Documents/Bristlebit")).unwrap();
    h.click(Spot::Create);
    assert_eq!(h.opened().unwrap().project_name, "Lantern Run");
}

#[test]
fn without_documents_or_samples_the_page_says_so() {
    let base = base("nothing");
    let elsewhere = base.join("elsewhere");
    std::fs::create_dir(&elsewhere).unwrap();
    let places = Places { documents: Some(base.join("gone")), ..Places::default() };
    let mut h = StartHarness::with(&base, Setup { places, ..setup(&base) });
    assert!(h.said().contains("samples are not here"));
    assert!(h.screen.place_of(Spot::Sample(0)).is_none());
    h.key(Key::N);
    assert!(h.screen.place_of(Spot::From(1)).is_none());
    let said = h.said().replace('\n', " ");
    assert!(said.contains("samples are not here") && said.contains("can't be opened"), "{said}");
    h.type_text("Game");
    h.click(Spot::Create);
    h.ctrl(Key::Enter);
    assert!(h.opened().is_none(), "there is no place for it");
    let there = elsewhere.clone();
    h.screen.system().pick_folder = Box::new(move |_, _| Some(there.clone()));
    h.click(Spot::PickPlace);
    h.click(Spot::Create);
    let folder = h.opened().unwrap().project_folder;
    assert!(Path::new(&folder).starts_with(&elsewhere), "{folder}");
}

#[test]
fn r232_no_project_is_made_in_another_one_or_in_the_demos() {
    let mut h = page("r232_new");
    let outer = h.base.join("Outer");
    project(&outer, "Outer Game", &["main.level"]);
    std::fs::create_dir_all(outer.join("a/b")).unwrap();
    let demos = repo().join("demos");
    let before = (files_in(&outer), files_in(&demos));
    h.click(Spot::From(0));
    h.click(Spot::Name);
    h.type_text("Lantern Run");
    for (place, reason) in [
        (outer.clone(), "Outer Game"),
        (outer.join("a/b"), "Outer Game"),
        (demos.clone(), "samples"),
        (demos.join("rpg/scripts"), "samples"),
    ] {
        h.screen.system().pick_folder = Box::new(move |_, _| Some(place.clone()));
        h.click(Spot::PickPlace);
        let said = h.screen.message().expect("it says why").to_string();
        assert!(said.contains(reason), "{said}");
        assert!(h.screen.is_making());
        assert_eq!(h.screen.new_name(), "Lantern Run");
        assert!(h.said().contains("Documents/Bristlebit"), "the place before it stays");
    }
    // The place becomes a project while the page is open.
    std::fs::create_dir_all(h.base.join("Documents/Bristlebit")).unwrap();
    let settings = h.base.join("Documents/Bristlebit/project.ron");
    std::fs::copy(outer.join("project.ron"), &settings).unwrap();
    h.click(Spot::Create);
    assert!(h.opened().is_none());
    let said = h.said().replace('\n', " ");
    assert!(said.contains("Outer Game"), "{said}");
    assert_eq!(h.screen.new_name(), "Lantern Run");
    assert_eq!((files_in(&outer), files_in(&demos)), before);
    std::fs::remove_file(settings).unwrap();
    for _ in 0..70 {
        h.frame(); // the page looks again after a second at the most
    }
    h.click(Spot::Create);
    assert!(h.opened().is_some(), "and then it works");
}

/// The usual place can be bad from the start.
#[test]
fn r232_documents_in_a_project_is_said_at_once() {
    let base = base("r232_documents");
    project(&base.join("Documents"), "Everything", &["main.level"]);
    let mut h = StartHarness::new(&base);
    h.key(Key::N);
    h.type_text("Game");
    let said = h.said().replace('\n', " ");
    assert!(said.contains("Everything"), "{said}");
    h.click(Spot::Create);
    assert!(h.opened().is_none());
    let there = base.join("elsewhere");
    std::fs::create_dir(&there).unwrap();
    h.screen.system().pick_folder = Box::new(move |_, _| Some(there.clone()));
    h.click(Spot::PickPlace);
    h.click(Spot::Create);
    assert!(h.opened().is_some());
}

/// The buttons are on the screen at every size.
#[test]
fn a_project_can_be_made_in_every_window() {
    use bristlebit_editor::editor::prefs::UiScaleChoice;
    for (n, scale) in [1, 2, 3].map(UiScaleChoice::Fixed).into_iter().enumerate() {
        for (w, high) in [(1440, 900), (1280, 720), (900, 600), (700, 480), (420, 420)] {
            let base = base(&format!("window_{n}_{w}"));
            let mut setup = setup(&base);
            setup.prefs.ui_scale = scale;
            let mut h = StartHarness::with(&base, setup);
            h.resize(w, high);
            h.key(Key::N);
            h.type_text("Small Window");
            h.click(Spot::Create);
            assert!(h.opened().is_some(), "{scale:?} at {w} by {high}");
        }
    }
}
