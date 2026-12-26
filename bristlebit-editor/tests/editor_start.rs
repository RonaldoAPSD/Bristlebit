// tests/editor_start.rs — step 1-18: the start screen, with its recent projects.

mod common;

use bristlebit::engine::GameState;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::guides::Guide;
use bristlebit_editor::editor::prefs::UiScaleChoice;
use bristlebit_editor::editor::projects::recent::RecentStore;
use bristlebit_editor::editor::projects::slashes;
use bristlebit_editor::editor::start_screen::Spot;
use bristlebit_editor::editor::EditorState;
use bristlebit_sim::scripting::LogEntry;
use common::start::*;
use std::cell::RefCell;
use std::path::PathBuf;
use std::rc::Rc;

/// Three projects in the list, Alpha on top, and Gone, whose folder is not there.
fn with_projects(name: &str) -> (StartHarness, Vec<String>) {
    let base = base(name);
    let at = |n: &str| base.join("Documents/Bristlebit").join(n);
    let folders = vec![
        project(&at("alpha"), "Alpha", &["title.level", "town.level"]),
        project(&at("beta"), "Beta", &["main.level"]),
        slashes(at("gone")),
    ];
    list(&base, &[(&folders[0], "Alpha"), (&folders[1], "Beta"), (&folders[2], "Gone")]);
    (StartHarness::new(&base), folders)
}

// ── Opening ─────────────────────────────────────────────────────────────────

#[test]
fn the_last_project_opens_with_one_click_or_with_enter() {
    let (mut h, folders) = with_projects("last");
    assert_eq!(h.screen.marked(), Some(folders[0].as_str()));
    h.click(Spot::Open);
    assert_eq!(h.opened().unwrap().project_folder, folders[0]);
    let (mut h, folders) = with_projects("last_enter");
    h.key(Key::Enter);
    assert_eq!(h.opened().unwrap().project_folder, folders[0]);
}

#[test]
fn a_double_click_opens_and_one_click_only_marks() {
    let (mut h, folders) = with_projects("double");
    h.click(Spot::Row(1));
    assert!(h.opened().is_none());
    assert_eq!(h.screen.marked(), Some(folders[1].as_str()));
    h.double_click(Spot::Row(0));
    assert_eq!(h.opened().unwrap().project_name, "Alpha");
}

/// The editor notes the open level, and the start screen opens on it. It also comes
/// to the top of the list, once.
#[test]
fn a_project_opens_on_the_level_that_was_open_last() {
    let (mut h, folders) = with_projects("level");
    h.key(Key::Enter);
    let project = h.opened().unwrap();
    assert!(project.level_path.ends_with("title.level"));
    let store = || RecentStore::File(h.base.join("settings/recent_projects.ron"));
    let editor = EditorState::new_from_result(project).unwrap().with_recent(store());
    let level = |list: RecentStore| list.load().find(&folders[0]).unwrap().level.clone();
    assert_eq!(level(store()).as_deref(), Some("title.level"));
    drop(editor);
    // Another one is opened in the editor.
    let mut e = common::EditorHarness::with_state(
        EditorState::load(&format!("{}/town.level", folders[0])).unwrap(),
    );
    e.state.open_project_folder(folders[0].clone());
    e.state = std::mem::replace(&mut e.state, EditorState::new("")).with_recent(store());
    e.frame();
    assert_eq!(level(store()).as_deref(), Some("town.level"));

    let mut h = StartHarness::new(&h.base);
    h.click(Spot::Row(1));
    h.click(Spot::Open);
    assert_eq!(h.opened().unwrap().project_name, "Beta");
    assert_eq!(h.names(), ["Beta", "Alpha", "Gone"]);
    let mut h = StartHarness::new(&h.base);
    h.click(Spot::Row(1));
    h.click(Spot::Open);
    assert!(h.opened().unwrap().level_path.ends_with("town.level"));
}

#[test]
fn play_plays_the_saved_project_from_its_start() {
    let (mut h, folders) = with_projects("play");
    h.key(Key::P);
    let level = h.played().expect("a level to play");
    assert_eq!(level.path, format!("{}/title.level", folders[0]));
    // It is still the same screen when the game is over.
    h.screen.receive_script_log(vec![LogEntry::error("player.rhai: line 3 is wrong")]);
    h.frame();
    assert!(h.screen.message().unwrap().contains("line 3 is wrong"));
    // Never another level than the one the game starts on.
    std::fs::write(format!("{}/title.level", folders[0]), "(").unwrap();
    h.click(Spot::Play);
    assert!(h.played().is_none());
    assert!(h.screen.message().unwrap().contains("title.level can't be read"));
}

/// R234: with settings that could not be read it played another game: from the first
/// level by name, and with the default rules.
#[test]
fn r234_play_refuses_a_project_whose_settings_cannot_be_read() {
    let (mut h, folders) = with_projects("r234");
    let file = format!("{}/project.ron", folders[0]);
    let good = std::fs::read_to_string(&file).unwrap();
    std::fs::write(&file, "(name: \"cut o").unwrap();
    h.click(Spot::Play);
    assert!(h.played().is_none());
    assert!(h.screen.message().unwrap().contains("project.ron can't be read"));
    std::fs::write(&file, good).unwrap();
    h.click(Spot::Play);
    assert!(h.played().is_some());
}

// ── Projects that are damaged or gone ────────────────────────────────────────

#[test]
fn r155_a_project_that_cannot_be_opened_says_why() {
    let (mut h, folders) = with_projects("r155");
    std::fs::write(format!("{}/main.level", folders[1]), "(name: \"cut o").unwrap();
    let mut h = StartHarness::new(&{
        h.frame();
        h.base
    });
    h.click(Spot::Row(1));
    assert!(h.said().contains("can't be read"), "the list says so at once");
    assert!(h.screen.problem_of(&folders[1]).unwrap().contains("main.level"));
    h.click(Spot::Open);
    assert!(h.opened().is_none());
    assert!(h.screen.message().unwrap().contains("main.level can't be read"));
    // One that fails only in the editor comes back with its reason.
    h.screen = bristlebit_editor::editor::start_screen::StartScreen::new(setup(&h.base))
        .saying("The disk is on fire.");
    h.settle();
    assert!(h.said().contains("The disk is on fire."));
    h.click(Spot::CloseMessage);
    assert!(h.screen.message().is_none());
}

#[test]
fn a_folder_that_is_gone_says_so_and_can_be_taken_off_the_list() {
    let (mut h, folders) = with_projects("gone");
    assert!(h.said().contains("folder not found"));
    h.click(Spot::Row(2));
    assert_eq!(h.screen.marked(), Some(folders[2].as_str()));
    // Its Open does nothing, and Enter says why.
    h.click(Spot::Open);
    assert!(h.opened().is_none());
    h.click(Spot::Row(2));
    h.key(Key::Enter);
    assert!(h.opened().is_none());
    assert!(h.screen.message().unwrap().contains("is not there"));
    h.key(Key::Delete);
    assert_eq!(h.names(), ["Alpha", "Beta"]);
}

/// The list was read once, when the program started. A folder that was put back, or a
/// level that was put right, stayed "not found" until the next start.
#[test]
fn r266_coming_back_to_the_window_looks_at_the_projects_again() {
    let (mut h, folders) = with_projects("again");
    let (alpha, away) = (PathBuf::from(&folders[0]), h.base.join("away"));
    let is_found = |h: &StartHarness| h.screen.problem_of(&folders[0]).is_none();
    std::fs::rename(&alpha, &away).unwrap();
    h.come_back();
    assert_eq!(h.said().matches("folder not found").count(), 2, "Alpha and the one that is gone");
    std::fs::rename(&away, &alpha).unwrap();
    h.come_back();
    assert_eq!(h.said().matches("folder not found").count(), 1);

    let level = alpha.join("title.level");
    let whole = std::fs::read(&level).unwrap();
    std::fs::write(&level, "(version: 11, name: \"T").unwrap();
    h.come_back();
    assert!(!is_found(&h), "a level that was damaged meanwhile");
    std::fs::write(&level, whole).unwrap();
    h.come_back();
    assert!(is_found(&h));
    h.click(Spot::Row(0));
    h.click(Spot::Open);
    assert!(h.opened().is_some(), "and it opens");
}

#[test]
fn removing_a_project_never_touches_its_files() {
    let (mut h, folders) = with_projects("remove");
    let before = files_in(&h.base.join("Documents"));
    h.key(Key::Delete);
    assert_eq!(h.names(), ["Beta", "Gone"]);
    assert_eq!(h.screen.marked(), Some(folders[1].as_str()), "the next one is marked");
    h.click(Spot::Remove);
    h.click(Spot::Remove);
    assert!(h.names().is_empty());
    assert_eq!(files_in(&h.base.join("Documents")), before);
    h.key(Key::Delete);
    h.key(Key::Enter);
    h.key(Key::P);
    assert!(h.opened().is_none(), "nothing is marked, and nothing happens");
}

#[test]
fn the_first_start_lists_the_projects_of_the_old_folder() {
    let base = base("old");
    project(&base.join("Projects/front"), "Front", &["main.level"]);
    let before = files_in(&base.join("Projects"));
    let mut h = StartHarness::new(&base);
    assert_eq!(h.names(), ["Front"]);
    h.key(Key::Delete);
    let h = StartHarness::new(&base);
    assert!(h.names().is_empty(), "it does not come back");
    assert_eq!(files_in(&base.join("Projects")), before, "and it is where it was");
}

// ── Keys and mouse ──────────────────────────────────────────────────────────

#[test]
fn letters_typed_in_find_are_no_shortcuts_and_escape_does_not_quit() {
    let (mut h, folders) = with_projects("find");
    h.click(Spot::Find);
    for (key, letter) in [(Key::N, "n"), (Key::O, "o"), (Key::P, "p")] {
        h.key_with(key, letter, 1.0 / 60.0);
    }
    assert!(!h.screen.is_making() && h.played().is_none());
    assert_eq!(h.screen.find(), "nop");
    assert!(h.said().contains("No project is called that."));
    h.key(Key::Delete);
    assert_eq!(h.names().len(), 3, "Del belongs to the text as well");
    h.ctrl(Key::A);
    h.type_text("bet");
    assert_eq!(h.screen.marked(), Some(folders[1].as_str()), "what is marked is shown");
    // Enter goes to the list, and once more opens.
    h.key(Key::Enter);
    assert!(h.opened().is_none());
    h.key(Key::Enter);
    assert_eq!(h.opened().unwrap().project_name, "Beta");
    for _ in 0..3 {
        h.key(Key::Escape);
        assert!(h.screen.take_transition().is_none());
    }
    // Out of the field, letters are shortcuts again.
    h.key(Key::N);
    assert!(h.screen.is_making());
}

#[test]
fn r105_a_resting_mouse_does_not_hold_the_arrow_keys() {
    let (mut h, folders) = with_projects("r105_mouse");
    let (x, y) = h.middle(Spot::Row(2));
    h.move_mouse(x, y);
    h.frame();
    assert_eq!(h.screen.marked(), Some(folders[0].as_str()), "resting marks nothing");
    h.key(Key::Down);
    assert_eq!(h.screen.marked(), Some(folders[1].as_str()));
    h.key(Key::Up);
    assert_eq!(h.screen.marked(), Some(folders[0].as_str()));
    // Also after a click beside everything.
    h.click(Spot::Row(0));
    h.key(Key::Down);
    assert_eq!(h.screen.marked(), Some(folders[1].as_str()));
}

/// Where each text ends, against what it is drawn in: the part that is not cut off.
fn text_that_is_cut(h: &StartHarness) -> Vec<String> {
    let mut clip = f32::MAX;
    let mut cut = Vec::new();
    for op in &h.ops {
        match op {
            DrawOp::Scissor(r) => clip = r.map_or(f32::MAX, |r| r.x + r.w),
            DrawOp::Text { text, origin, raster_px, texel_scale, .. } => {
                // The letters of the theme's font are all 0.586 as wide as it is high.
                let wide = text.chars().count() as f32 * raster_px * texel_scale * 0.586;
                if origin.x + wide > clip + 2.0 {
                    cut.push(text.clone());
                }
            }
            _ => {}
        }
    }
    cut
}

#[test]
fn r105_long_names_stay_in_their_boxes() {
    let base = base("r105_text");
    let long = "The Extraordinarily Long Adventures Of A Hedgehog Who Went To The Market";
    let folder = base.join("Documents").join("deep/".repeat(12)).join("a_very_long_folder_name");
    let folder = project(&folder, long, &["main.level"]);
    list(&base, &[(&folder, long)]);
    let mut h = StartHarness::new(&base);
    for (w, high) in [(1440, 900), (1280, 720), (900, 600), (640, 400)] {
        h.resize(w, high);
        assert_eq!(text_that_is_cut(&h), Vec::<String>::new(), "at {w} by {high}");
        h.key(Key::N);
        h.type_text(long);
        h.settle();
        assert_eq!(text_that_is_cut(&h), Vec::<String>::new(), "New Project at {w} by {high}");
        h.key(Key::Escape);
    }
}

#[test]
fn r80_the_start_screen_follows_the_theme_and_the_ui_scale() {
    let base = base("r80");
    let height = |choice: UiScaleChoice| {
        let mut setup = setup(&base);
        setup.prefs.ui_scale = choice;
        let mut h = StartHarness::with(&base, setup);
        h.resize(2880, 1800);
        assert_eq!(h.screen.theme().name, h.screen.prefs().theme);
        let sizes = h.ops.iter().filter_map(|op| match op {
            DrawOp::Text { raster_px, .. } => Some(*raster_px),
            _ => None,
        });
        (h.screen.place_of(Spot::New).unwrap().h, sizes.fold(0.0, f32::max))
    };
    // 2x is the size in the pictures. The letters are drawn anew for each size.
    assert_eq!(height(UiScaleChoice::Fixed(1)), (44.0, 17.0), "never smaller than that");
    assert_eq!(height(UiScaleChoice::Fixed(2)), (44.0, 17.0));
    assert_eq!(height(UiScaleChoice::Fixed(3)), (66.0, 25.5));
    assert_eq!(height(UiScaleChoice::Fixed(4)), (88.0, 34.0));
}

/// In every window everything can be reached, if need be by scrolling.
#[test]
fn every_part_can_be_reached_at_every_size() {
    let (base, folders) = {
        let (h, folders) = with_projects("sizes");
        (h.base, folders)
    };
    for scale in [UiScaleChoice::Fixed(1), UiScaleChoice::Fixed(2), UiScaleChoice::Fixed(3)] {
        for (w, high) in [(1440, 900), (1280, 720), (1000, 640), (700, 480), (420, 320)] {
            let mut setup = setup(&base);
            setup.prefs.ui_scale = scale;
            // Reading the samples again for each of them would only take time.
            setup.places.demos = None;
            let mut h = StartHarness::with(&base, setup);
            h.resize(w, high);
            // Tab goes round all of it and brings each part into view.
            let mut seen = Vec::new();
            for _ in 0..24 {
                h.key(Key::Tab);
                for spot in [Spot::New, Spot::PickProject, Spot::Open, Spot::Play, Spot::Show] {
                    let at = h.screen.place_of(spot);
                    let inside = |r: &bristlebit_sim::math::Rect| {
                        r.x >= 0.0
                            && r.x + r.w <= w as f32
                            && r.y >= 0.0
                            && r.y + r.h <= high as f32
                    };
                    if at.as_ref().is_some_and(inside) && !seen.contains(&spot) {
                        seen.push(spot);
                    }
                }
            }
            assert_eq!(seen.len(), 5, "{scale:?} at {w} by {high}: only {seen:?}");
            assert_eq!(h.screen.marked(), Some(folders[0].as_str()));
        }
    }
}

// ── Folders, the system and the guides ───────────────────────────────────────

/// Answers the system's window with `folder`.
fn picks(h: &mut StartHarness, folder: PathBuf) {
    h.screen.system().pick_folder = Box::new(move |_, _| Some(folder.clone()));
}

#[test]
fn a_folder_that_is_no_project_is_only_written_in_after_a_yes() {
    let (mut h, _) = with_projects("ask");
    let notes = h.base.join("My Notes");
    std::fs::create_dir(&notes).unwrap();
    std::fs::write(notes.join("diary.txt"), "mine").unwrap();
    let before = files_in(&notes);
    picks(&mut h, notes.clone());
    for no in [true, false] {
        h.key(Key::O);
        // Where its line ends depends on how long the folder's path is.
        let said = h.said().replace('\n', " ");
        assert!(said.contains("is not a Bristlebit project"), "{said}");
        assert_eq!(files_in(&notes), before, "asking writes nothing");
        // The keys and buttons of the page do nothing now.
        h.key(Key::N);
        assert!(!h.screen.is_making() && h.screen.place_of(Spot::New).is_none());
        if no {
            h.key(Key::Escape);
        } else {
            h.click(Spot::Answer(false));
        }
        assert!(h.opened().is_none());
        assert_eq!(files_in(&notes), before);
    }
    h.click(Spot::PickProject);
    h.click(Spot::Answer(true));
    let project = h.opened().expect("now it is one");
    assert_eq!(project.project_name, "My Notes");
    let names: Vec<_> = files_in(&notes).into_iter().map(|(name, _)| name).collect();
    assert_eq!(names, ["diary.txt", "main.level", "project.ron"]);
    assert_eq!(h.names()[0], "My Notes");
}

/// The question cut a long path at its end, so it did not say which folder it was about,
/// and for a folder in a project both paths looked the same.
#[test]
fn r267_the_question_shows_the_end_of_a_long_path() {
    let (mut h, _) = with_projects("long");
    let deep = h.base.join("a_folder_with_quite_a_long_name/and_one_more_in_it/Notes");
    let game = h.base.join("a_folder_with_quite_a_long_name/another_long_one/deep/game");
    std::fs::create_dir_all(&deep).unwrap();
    project(&game, "Game", &["main.level"]);
    std::fs::create_dir_all(game.join("scripts")).unwrap();
    picks(&mut h, deep);
    h.key(Key::O);
    let said = h.said().replace('\n', " ");
    assert!(said.contains("it/Notes is not a Bristlebit project"), "{said}");
    h.key(Key::Escape);
    picks(&mut h, game.join("scripts"));
    h.key(Key::O);
    let said = h.said().replace('\n', " ");
    assert!(said.contains("game/scripts is part of the project Game."), "{said}");
    assert!(said.contains("deep/game."), "{said}");
}

/// Every kind of folder in a project leads to that project, and never to a new one.
#[test]
fn r232_a_folder_in_a_project_offers_that_project() {
    let (mut h, folders) = with_projects("r232_open");
    let alpha = PathBuf::from(&folders[0]);
    for inside in ["scripts", "assets/tiles", "levels"] {
        std::fs::create_dir_all(alpha.join(inside)).unwrap();
    }
    // A folder with levels looks like a project of its own.
    std::fs::copy(alpha.join("town.level"), alpha.join("levels/deep.level")).unwrap();
    let before = files_in(&h.base.join("Documents"));
    for inside in ["scripts", "assets/tiles", "levels"] {
        picks(&mut h, alpha.join(inside));
        h.key(Key::O);
        let said = h.said().replace('\n', " ");
        assert!(said.contains("part of the project Alpha"), "{inside}: {said}");
        assert!(!said.contains("Make a project"), "{inside}: {said}");
        h.click(Spot::Answer(false));
        assert!(h.opened().is_none());
        h.key(Key::O);
        h.key(Key::Enter);
        let project = h.opened().expect("Enter opens the project around it");
        assert_eq!(project.project_folder, folders[0], "{inside}");
        assert_eq!(files_in(&h.base.join("Documents")), before, "nothing is written");
    }
}

/// The other way round it is the same: a folder with projects in it cannot become one.
#[test]
fn r232_a_folder_that_holds_projects_does_not_become_one() {
    let (mut h, _) = with_projects("r232_around");
    for folder in ["Documents/Bristlebit", "Documents"] {
        let before = files_in(&h.base.join("Documents"));
        let folder_there = h.base.join(folder);
        picks(&mut h, folder_there);
        h.key(Key::O);
        assert!(!h.said().contains("Make a project"), "{folder}: {}", h.said());
        let said = h.screen.message().expect("it says why").to_string();
        assert!(said.contains("Alpha") && said.contains("Beta"), "{said}");
        h.key(Key::Enter);
        h.opened();
        assert_eq!(files_in(&h.base.join("Documents")), before);
    }
}

#[test]
fn r232_a_project_that_is_in_another_one_still_opens() {
    let (mut h, folders) = with_projects("r232_nested");
    let nested = PathBuf::from(&folders[0]).join("old/nested");
    let nested = project(&nested, "Nested", &["main.level"]);
    picks(&mut h, PathBuf::from(&nested));
    h.key(Key::O);
    assert_eq!(h.opened().unwrap().project_folder, nested);
    // And from the list, where it is on top now.
    let mut h = StartHarness::new(&h.base);
    h.key(Key::Enter);
    assert_eq!(h.opened().unwrap().project_folder, nested);
}

#[test]
fn a_folder_with_levels_opens_without_a_question_and_stays_as_it_is() {
    let (mut h, _) = with_projects("levels_only");
    let folder = h.base.join("loose");
    project(&folder, "x", &["one.level"]);
    std::fs::remove_file(folder.join("project.ron")).unwrap();
    let before = files_in(&folder);
    picks(&mut h, folder.clone());
    h.key(Key::O);
    let project = h.opened().unwrap();
    assert_eq!(project.project_name, "loose");
    EditorState::new_from_result(project).unwrap();
    assert_eq!(files_in(&folder), before);
}

#[test]
fn a_sample_is_never_opened_in_its_own_folder() {
    let (mut h, _) = with_projects("sample_in_place");
    picks(&mut h, repo().join("demos/rpg"));
    h.key(Key::O);
    assert!(h.opened().is_none());
    assert!(h.screen.message().unwrap().contains("samples"));
}

#[test]
fn show_folder_and_the_guides_go_to_the_system() {
    let (mut h, folders) = with_projects("system");
    let asked = Rc::new(RefCell::new(Vec::new()));
    let (a, b) = (asked.clone(), asked.clone());
    h.screen.system().show_folder = Box::new(move |folder| {
        a.borrow_mut().push(slashes(folder));
        Ok(())
    });
    h.screen.system().open_page = Box::new(move |page| {
        assert!(page.is_file());
        b.borrow_mut().push(page.file_name().unwrap().to_string_lossy().into_owned());
        Ok(())
    });
    h.click(Spot::Show);
    for guide in Guide::ALL {
        h.click(Spot::Learn(guide));
    }
    let asked = asked.borrow().clone();
    assert_eq!(
        asked,
        [folders[0].as_str(), "first-project.html", "script-functions.html", "README.html"]
    );
    h.screen.system().open_page = Box::new(|_| Err("no browser".to_string()));
    h.click(Spot::Learn(Guide::All));
    assert!(h.screen.message().unwrap().contains("no browser"));
}

/// Nothing on the screen moves, so nothing is drawn (`engine/rest.rs`).
#[test]
fn the_start_screen_rests() {
    let (mut h, _) = with_projects("rests");
    h.settle();
    assert!(h.screen.is_still());
    h.key(Key::Down);
    h.settle();
}
