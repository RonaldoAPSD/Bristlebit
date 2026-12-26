// tests/play_session.rs — step 1-9: the editor's preview and an exported game
// run on the same code (`PlaySession`), and a running game reaches files only
// through its project's `LevelSource`.
//
// `Player` below does what `Engine::run` does with a state each frame, without
// a window: `run_frame`, then `take_transition`.

mod common;

use std::path::{Path, PathBuf};
use std::sync::Once;
use std::time::{Duration, SystemTime};

use bristlebit::audio::AudioEngine;
use bristlebit::level_source::{ProjectFiles, UnsavedFiles};
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit::sim::{run_frame, Devices, StepClock};
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::scripting::LogEntry;

const VIEW: (usize, usize) = (80, 24);
const LAUNCHES: [Launch; 4] =
    [Launch::Editor, Launch::StartScreen, Launch::LevelFile, Launch::ExportedGame];

/// The folder the "program was started from": never the project's. The whole
/// test program shares it, because a program has only one.
fn started_from() -> PathBuf {
    static SET: Once = Once::new();
    let dir = common::test_temp_dir().join("started_from");
    SET.call_once(|| {
        std::fs::create_dir_all(&dir).unwrap();
        std::env::set_current_dir(&dir).unwrap();
    });
    dir
}

/// An empty project folder, with a `project.ron`.
fn project(name: &str) -> PathBuf {
    started_from();
    let dir = common::test_temp_dir().join(format!("session_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    ProjectData::new(name, GameplayLoop::RealTime).save(&dir.to_string_lossy()).unwrap();
    dir
}

/// A level called `name` in `dir`, whose player runs `script`. Not saved.
fn level(dir: &Path, name: &str, script: &str) -> LevelData {
    std::fs::write(dir.join(format!("{name}.rhai")), script).unwrap();
    let mut data = LevelData::with_player(20, 10);
    data.name = name.to_string();
    data.seed = 7;
    data.player_mut().unwrap().script = Some(format!("{name}.rhai"));
    data.path = dir.join(format!("{name}.level")).to_string_lossy().into_owned();
    data
}

fn on_disk(level: LevelData) -> LevelData {
    level.save(&level.path).unwrap();
    level
}

struct Player {
    session: PlaySession,
    input: InputManager,
    audio: AudioEngine,
    clock: StepClock,
}

impl Player {
    fn start(level: LevelData, launch: Launch) -> Self {
        Self::with(PlaySession::new(level, PlaySettings::default(), launch))
    }

    fn with(mut session: PlaySession) -> Self {
        session.on_start(&mut EventBus::new(), VIEW.0, VIEW.1);
        Player {
            session,
            input: InputManager::new(),
            audio: AudioEngine::silent(),
            clock: StepClock::new(),
        }
    }

    /// One drawn frame, `seconds` after the last. Returns how the run ended,
    /// if it did.
    fn frame(&mut self, seconds: f32) -> Option<Transition> {
        self.ticks_of_a_frame(seconds);
        self.session.take_transition()
    }

    fn ticks_of_a_frame(&mut self, seconds: f32) {
        let mut devices = Devices {
            input: &mut self.input,
            mouse: &mut MouseState::new(),
            gamepad: &mut GamepadState::unplugged(),
            audio: &mut self.audio,
        };
        run_frame(&mut self.session, &mut devices, &mut self.clock, seconds, VIEW);
    }

    fn frames(&mut self, n: usize) {
        for _ in 0..n {
            assert!(self.frame(1.0 / 60.0).is_none(), "the game ended by itself");
        }
    }

    fn global(&self, name: &str) -> String {
        self.session.play().globals().get(name).map(|v| v.to_string()).unwrap_or_default()
    }

    fn persistent(&self, name: &str) -> i64 {
        let value = self.session.play().state().persistent.get(name);
        value.and_then(common::dynamic_as_i64).unwrap_or(-1)
    }

    /// Everything a save would hold.
    fn everything(&self) -> String {
        SaveState::new("", self.session.play().state().clone()).to_ron().unwrap()
    }
}

fn count(log: &[LogEntry], text: &str) -> usize {
    log.iter().filter(|l| l.text.contains(text)).count()
}

/// Notes that the file was changed `seconds` from now, so that a test does not
/// depend on how finely the disk keeps time.
fn change(path: &Path, text: &str, seconds: u64) {
    std::fs::write(path, text).unwrap();
    let file = std::fs::File::options().write(true).open(path).unwrap();
    file.set_modified(SystemTime::now() + Duration::from_secs(seconds)).unwrap();
}

/// The step's "Done when": one game, with a level change, a save, a load and
/// random numbers, is the same game however it was started.
#[test]
fn a_preview_and_an_exported_game_play_the_same() {
    let dir = project("same");
    let first = on_disk(level(
        &dir,
        "first",
        r#"
        fn on_start(id, ctx) { ctx.set_persistent("coins", 3); }
        fn on_update(id, ctx) {
            ctx.add_persistent("coins", 1);
            if ctx.get_elapsed() > 0.2 { ctx.load_level("second.level"); }
        }
    "#,
    ));
    on_disk(level(
        &dir,
        "second",
        r#"
        fn on_update(id, ctx) {
            ctx.set_position(id, ctx.random_int(1, 9), 4);
            ctx.add_global("ticks", 1);
            let ticks = ctx.get_global("ticks");
            if ticks == () { return; }
            if ticks == 10.0 { ctx.save_game("middle.sav"); }
            // Once only: the save was made before the mark was.
            if ticks == 30.0 && ctx.load_data("loaded.sav") == () {
                ctx.save_data("loaded.sav", true);
                ctx.load_game("middle.sav");
            }
        }
    "#,
    ));
    let mut ends = Vec::new();
    for launch in LAUNCHES {
        for file in ["middle.sav", "loaded.sav"] {
            let _ = std::fs::remove_file(dir.join(file));
        }
        let mut player = Player::start(first.clone(), launch);
        player.frames(100);
        assert!(dir.join("loaded.sav").exists(), "{launch:?} never loaded its save");
        assert!(player.persistent("coins") > 3, "the coins came along");
        ends.push(player.everything());
    }
    for (end, launch) in ends.iter().zip(LAUNCHES) {
        assert!(*end == ends[0], "a preview and a game started by {launch:?} part ways");
    }
}

/// Only the preview offers the way back, and each run ends in its own way.
#[test]
fn quitting_a_preview_goes_back_to_the_editor() {
    let dir = project("quit");
    let start = on_disk(level(&dir, "main", "fn on_update(id, ctx) { ctx.quit_game(); }"));
    for launch in LAUNCHES {
        let end = Player::start(start.clone(), launch).frame(1.0 / 60.0);
        match launch {
            Launch::Editor => assert!(matches!(end, Some(Transition::ToEditor))),
            Launch::StartScreen => assert!(matches!(end, Some(Transition::ToStart))),
            _ => assert!(matches!(end, Some(Transition::Quit)), "{launch:?}"),
        }
    }
}

/// A next level that is missing or damaged leaves the running game as it was.
#[test]
fn a_level_that_cannot_be_loaded_leaves_the_game_running() {
    let dir = project("broken");
    std::fs::write(dir.join("damaged.level"), "(name: \"x\", wid").unwrap();
    std::fs::write(dir.join("damaged.sav"), "(version: 2, level").unwrap();
    let start = on_disk(level(
        &dir,
        "main",
        r#"
        fn on_update(id, ctx) {
            let n = ctx.get_global("n");
            if n == () { ctx.load_level("missing.level"); }
            else if n == 1.0 { ctx.load_level("damaged.level"); }
            else if n == 2.0 { ctx.load_game("missing.sav"); }
            else if n == 3.0 { ctx.load_game("damaged.sav"); }
            ctx.add_global("n", 1);
        }
    "#,
    ));
    for launch in LAUNCHES {
        let mut player = Player::start(start.clone(), launch);
        player.frames(10);
        assert_eq!(player.global("n"), "11.0", "{launch:?}"); // one is ready at once
        let log = player.session.take_script_log();
        assert_eq!(count(&log, "load_level failed"), 2, "{log:?}");
        assert_eq!(count(&log, "load_game failed"), 2, "{log:?}");
    }
}

/// R123, the last moment: the save's level goes away after the simulation has
/// looked at it, and before the session does.
#[test]
fn r123_a_saves_level_that_vanishes_while_loading_leaves_the_game_running() {
    let dir = project("vanish");
    let start = on_disk(level(
        &dir,
        "main",
        r#"
        fn on_update(id, ctx) {
            ctx.add_global("n", 1);
            if ctx.get_global("n") == 1.0 { ctx.save_game("a.sav"); ctx.load_game("a.sav"); }
        }
    "#,
    ));
    let mut player = Player::start(start.clone(), Launch::ExportedGame);
    player.ticks_of_a_frame(1.0 / 60.0); // two ticks: one is ready at once
    assert!(player.session.is_leaving(), "the save is about to load");
    std::fs::remove_file(&start.path).unwrap();
    assert!(player.session.take_transition().is_none());
    player.frames(5);
    assert_eq!(player.global("n"), "7.0", "it went on counting");
    assert_eq!(count(&player.session.take_script_log(), "Can't load the save"), 1);
}

/// A level that takes long to load does not begin with a rush of ticks, and
/// has run once before it is first drawn.
#[test]
fn a_new_level_begins_with_exactly_one_tick() {
    let dir = project("one_tick");
    let start =
        on_disk(level(&dir, "a", r#"fn on_update(id, ctx) { ctx.load_level("b.level"); }"#));
    on_disk(level(&dir, "b", r#"fn on_update(id, ctx) { ctx.add_global("n", 1); }"#));
    // Three seconds of loading, or a frame too short for a tick of its own.
    for seconds in [3.0, 0.001] {
        let mut player = Player::start(start.clone(), Launch::ExportedGame);
        assert!(player.frame(1.0 / 60.0).is_none());
        assert_eq!(player.global("n"), "", "b has begun and not run yet");
        player.frame(seconds);
        assert_eq!(player.global("n"), "1.0", "after {seconds} seconds");
    }
}

// ── Files ───────────────────────────────────────────────────────────────────

/// R141: the simulation opens no file. Changed scripts are found by the
/// session, for whoever is making the game, and never in an exported one.
#[test]
fn r141_a_changed_script_reaches_a_running_game_unless_it_was_exported() {
    for launch in LAUNCHES {
        let dir = project("reload");
        let start = on_disk(level(
            &dir,
            "main",
            r#"fn on_update(id, ctx) { ctx.set_global("v", "old"); }"#,
        ));
        let mut player = Player::start(start, launch);
        player.frames(40);
        assert_eq!(player.global("v"), "old");
        change(
            &dir.join("main.rhai"),
            r#"fn on_update(id, ctx) { ctx.set_global("v", "new"); }"#,
            5,
        );
        player.frames(40);
        let expected = if launch == Launch::ExportedGame { "old" } else { "new" };
        assert_eq!(player.global("v"), expected, "{launch:?}");
    }
}

/// A script changed in the half second before the first look is not missed,
/// and one that was not changed is not reloaded: that would stop its timers.
#[test]
fn r141_the_first_look_compares_the_text() {
    let dir = project("first_look");
    let old = r#"fn on_update(id, ctx) { ctx.set_global("v", "old"); }"#;
    let start = on_disk(level(&dir, "main", old));
    let mut player = Player::start(start.clone(), Launch::Editor);
    player.frames(100);
    assert_eq!(count(&player.session.take_script_log(), "Hot-reloaded"), 0);

    let mut player = Player::start(start, Launch::Editor);
    player.frames(3);
    std::fs::write(dir.join("main.rhai"), old.replace("old", "new")).unwrap();
    player.frames(40);
    assert_eq!(player.global("v"), "new");
}

/// R189: a mistake made while the game runs is reported once, the old script
/// goes on, and the correction is picked up.
#[test]
fn r189_a_broken_script_change_is_reported_once() {
    let dir = project("broken_reload");
    let script = r#"fn on_update(id, ctx) { ctx.set_global("v", "old"); ctx.add_global("n", 1); }"#;
    let start = on_disk(level(&dir, "main", script));
    let mut player = Player::start(start, Launch::Editor);
    player.frames(40);
    change(&dir.join("main.rhai"), "fn on_update(id, ctx) { let = ; }", 5);
    let before = player.global("n");
    player.frames(200);
    assert_ne!(player.global("n"), before, "the old script goes on");
    assert_eq!(count(&player.session.take_script_log(), "Reload '"), 1);
    change(&dir.join("main.rhai"), &script.replace("old", "new"), 10);
    player.frames(40);
    assert_eq!(player.global("v"), "new");
}

/// R186: what F5 plays is the level on the editor's screen, also after a
/// restart, on the way back from another level, and in a loaded save.
#[test]
fn r186_a_preview_remembers_unsaved_edits() {
    let dir = project("unsaved");
    let mut edited = on_disk(level(
        &dir,
        "main",
        r#"
        fn on_start(id, ctx) { ctx.add_persistent("visits", 1); }
        fn on_update(id, ctx) {
            ctx.set_global("wide", ctx.get_level_width());
            if ctx.get_persistent("visits") == 1.0 { ctx.load_level("other.level"); }
            else if ctx.load_data("done.sav") == () {
                ctx.save_data("done.sav", true);
                ctx.save_game("game.sav");
                ctx.load_game("game.sav");
            }
        }
    "#,
    ));
    on_disk(level(&dir, "other", r#"fn on_update(id, ctx) { ctx.load_level("main.level"); }"#));
    edited.width = 33; // not saved

    let mut player = Player::start(edited.clone(), Launch::Editor);
    player.frames(20);
    assert_eq!(player.persistent("visits"), 2, "it went there and back");
    assert!(dir.join("done.sav").exists(), "and loaded a save");
    assert_eq!(player.global("wide"), "33");
    let saved = LevelData::load(&edited.path).unwrap();
    assert_eq!(saved.width, 20, "the file is left alone");

    // Played by itself, the file is all there is.
    std::fs::remove_file(dir.join("done.sav")).unwrap();
    let mut player = Player::start(saved, Launch::LevelFile);
    player.frames(20);
    assert_eq!(player.global("wide"), "20");
}

/// R186, for a level that has no file yet.
#[test]
fn r186_a_level_that_was_never_saved_can_restart() {
    let dir = project("never_saved");
    let start = level(
        &dir,
        "new",
        r#"
        fn on_start(id, ctx) { ctx.add_persistent("visits", 1); }
        fn on_update(id, ctx) {
            if ctx.get_persistent("visits") < 3 { ctx.load_level("new.level"); }
        }
    "#,
    );
    let mut player = Player::start(start, Launch::Editor);
    player.frames(20);
    assert_eq!(player.persistent("visits"), 3);
}

/// R187: a save goes in its own project's folder, wherever the program was
/// started from, so two projects cannot write over each other's.
#[test]
fn r187_saves_go_in_the_projects_folder() {
    let script = r#"
        fn on_start(id, ctx) { ctx.save_game("r187.sav"); ctx.save_data("r187_best.sav", 5); }
    "#;
    for launch in LAUNCHES {
        let dir = project("own_saves");
        // Kept in a subfolder, as a level in `levels/` is.
        std::fs::create_dir_all(dir.join("levels")).unwrap();
        let start = on_disk(level(&dir.join("levels"), "main", script));
        Player::start(start, launch).frames(2);
        for name in ["r187.sav", "r187_best.sav"] {
            assert!(dir.join(name).exists(), "{launch:?}: {name}");
            assert!(!started_from().join(name).exists(), "{launch:?}: {name}");
        }
    }
}

/// R187: saves made before that are still found, until there is a newer one.
#[test]
fn r187_a_save_in_the_old_place_still_opens() {
    let dir = project("old_saves");
    std::fs::write(started_from().join("r187_old.sav"), "7").unwrap();
    let script = r#"
        fn on_update(id, ctx) {
            ctx.set_global("best", ctx.load_data("r187_old.sav"));
            if ctx.get_elapsed() > 0.1 { ctx.save_data("r187_old.sav", 8); }
        }
    "#;
    let start = on_disk(level(&dir, "main", script));
    let mut player = Player::start(start, Launch::ExportedGame);
    player.frames(2);
    assert_eq!(player.global("best"), "7");
    player.frames(20);
    assert_eq!(player.global("best"), "8");
    let old = std::fs::read_to_string(started_from().join("r187_old.sav")).unwrap();
    assert_eq!(old, "7", "the old file is left alone");
}

/// R230: two copies of a demo, and the demo itself, give their saves the same
/// name. One of them must not go on with a game of another that is still in the
/// old place.
#[test]
fn r230_a_project_does_not_find_the_save_of_another_one_in_the_old_place() {
    let script = r#"
        fn on_start(id, ctx) { ctx.save_game("r230.sav"); ctx.save_data("r230_best.sav", 5); }
    "#;
    let first = project("r230_first");
    let level_of_first = on_disk(level(&first, "main", script));
    Player::start(level_of_first, Launch::LevelFile).frames(2);
    for name in ["r230.sav", "r230_best.sav"] {
        std::fs::rename(first.join(name), started_from().join(name)).unwrap();
    }
    let look = r#"
        fn on_update(id, ctx) {
            ctx.set_global("best", ctx.load_data("r230_best.sav"));
            ctx.load_game("r230.sav");
        }
    "#;
    // A saved game says which project it is from, whenever that was made.
    let mine = ProjectFiles::of_level(&first.join("main.level").to_string_lossy());
    assert!(mine.read_save("r230.sav").is_ok(), "its own is found");
    let other = project("r230_other");
    let start = on_disk(level(&other, "main", look));
    let files = ProjectFiles::of_level(&start.path);
    assert!(files.read_save("r230.sav").is_err(), "a game of another project");
    // Everything else goes by its age.
    let an_hour_ago = SystemTime::now() - Duration::from_secs(3600);
    let best = started_from().join("r230_best.sav");
    std::fs::File::options().write(true).open(&best).unwrap().set_modified(an_hour_ago).unwrap();
    let mut player = Player::start(start, Launch::LevelFile);
    player.frames(3);
    assert_eq!(player.global("best"), "", "a score from before this project was made");
    assert!(count(&player.session.take_script_log(), "load_game failed") > 0);
    for name in ["r230.sav", "r230_best.sav"] {
        let _ = std::fs::remove_file(started_from().join(name));
    }
}

/// R188: the editor's Console gets what scripts logged in every level of a
/// preview, not only in the last one.
#[test]
fn r188_the_log_of_earlier_levels_reaches_the_editor() {
    let dir = project("logs");
    let start = on_disk(level(
        &dir,
        "a",
        r#"
        fn on_start(id, ctx) { ctx.log("hello from a"); }
        fn on_update(id, ctx) { ctx.load_level("b.level"); }
    "#,
    ));
    on_disk(level(&dir, "b", r#"fn on_start(id, ctx) { ctx.log("hello from b"); }"#));
    let mut player = Player::start(start, Launch::Editor);
    player.frames(5);
    let log = player.session.take_script_log();
    assert_eq!((count(&log, "hello from a"), count(&log, "hello from b")), (1, 1), "{log:?}");
}

/// Step 1-15: F5 plays what is in the editor, and none of it is saved. The
/// front level comes by itself; everything else in `UnsavedFiles`.
#[test]
fn a_preview_plays_every_unsaved_file() {
    let dir = project("unsaved_files");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    let first =
        on_disk(level(&dir, "first", r#"fn on_update(id, ctx) { ctx.set_global("v", "saved"); }"#));
    let mut second = on_disk(level(
        &dir,
        "second",
        r#"fn on_update(id, ctx) { ctx.set_global("v", "second " + ctx.get_level_width()); }"#,
    ));
    let mut unsaved = UnsavedFiles::default();
    let edited = r#"
        import "rules.rhai" as rules;
        fn on_update(id, ctx) {
            ctx.set_global("v", rules::word());
            if ctx.get_elapsed() > 1.0 { ctx.load_level("second.level"); }
        }
    "#;
    unsaved.add(&path("first.rhai"), edited.into());
    // Only in the editor: there is no such file.
    unsaved.add(&path("rules.rhai"), r#"fn word() { "edited" }"#.into());
    second.width = 33;
    unsaved.add(&path("second.level"), second.to_ron().unwrap());

    let mut player =
        Player::with(PlaySession::preview(first.clone(), PlaySettings::default(), unsaved));
    // Longer than the script watch waits before it looks at the disk.
    player.frames(45);
    assert_eq!(player.global("v"), "edited", "the unsaved script, and the file it imports");
    player.frames(60);
    assert_eq!(player.global("v"), "second 33", "the unsaved second level");
    assert!(!dir.join("rules.rhai").exists());
    assert_eq!(LevelData::load(&second.path).unwrap().width, 20, "nothing was saved");

    // The same project played as a level file has only what is on the disk.
    let mut player = Player::start(first, Launch::LevelFile);
    player.frames(45);
    assert_eq!(player.global("v"), "saved");
}

// ── The engine's own lines, and the way back (step 1-20) ─────────────────────

const BROKEN: &str = "fn on_update(id, ctx) { ctx.log(\"hello\"); ctx.draw_hudd(1); }";

#[test]
fn r184_an_exported_game_never_shows_the_engines_own_lines() {
    let dir = project("r184");
    for launch in LAUNCHES {
        let mut player = Player::start(on_disk(level(&dir, "a", BROKEN)), launch);
        (0..10).for_each(|_| assert!(player.frame(1.0 / 60.0).is_none()));
        let lines = player.session.play().notices();
        if launch == Launch::ExportedGame {
            assert!(lines.is_empty(), "{lines:?}");
            continue;
        }
        let wrong = lines.iter().find(|l| l.contains("draw_hudd")).expect("it is shown");
        assert!(wrong.starts_with("Function not found: draw_hudd"), "{wrong}");
        assert!(wrong.ends_with("(a.rhai, line 1)"), "{wrong}");
        assert!(lines.contains(&"hello".to_string()), "{lines:?}");
        assert!(!lines.iter().any(|l| l.contains("compiled")), "that is no news: {lines:?}");
        // They go away, and the log has them in full.
        (0..27).for_each(|_| assert!(player.frame(0.5).is_none()));
        let left = player.session.play().notices();
        assert!(!left.iter().any(|l| l.contains("draw_hudd")), "{left:?}");
        let log = player.session.take_script_log();
        assert!(log.iter().any(|l| l.text.contains("draw_hudd") && l.text.contains(".rhai'")));
    }
}

/// Also with a pause scene that is broken, which was the way back until then.
#[test]
fn r249_shift_f5_always_leads_back_and_does_nothing_in_an_exported_game() {
    let dir = project("r249");
    std::fs::create_dir_all(dir.join("scenes")).unwrap();
    std::fs::write(dir.join("scenes/pause.rhai"), "fn on_input(id, ctx) { }").unwrap();
    for launch in LAUNCHES {
        let mut player = Player::start(on_disk(level(&dir, "a", "")), launch);
        assert!(player.frame(1.0 / 60.0).is_none());
        let words = player.session.play().notices().join(" ");
        assert_eq!(
            words.contains("Shift+F5"),
            matches!(launch, Launch::Editor | Launch::StartScreen),
            "{launch:?}: {words}"
        );
        player.input.handle_pressed(Key::Escape);
        assert!(player.frame(1.0 / 60.0).is_none());
        player.input.handle_released(Key::Escape);
        player.input.handle_pressed(Key::F5);
        assert!(player.frame(1.0 / 60.0).is_none(), "F5 alone is the game's");
        player.input.handle_released(Key::F5);
        player.frame(1.0 / 60.0);
        player.input.handle_pressed(Key::LeftShift);
        player.input.handle_pressed(Key::F5);
        let end = player.frame(1.0 / 60.0);
        match launch {
            Launch::Editor => assert!(matches!(end, Some(Transition::ToEditor))),
            Launch::StartScreen => assert!(matches!(end, Some(Transition::ToStart))),
            _ => assert!(end.is_none(), "{launch:?}"),
        }
    }
}

/// Step 1-21: F3 opens the engine's panel while a game is made, and nothing in a finished
/// one. The game's own scripts hear of the key in both.
#[test]
fn f3_belongs_to_the_game_when_it_is_exported() {
    let dir = project("f3");
    let script = r#"
        fn on_update(id, ctx) {
            if ctx.just_pressed("f3") { ctx.set_global("heard", ctx.get_global("heard") + 1); }
        }
        fn on_start(id, ctx) { ctx.set_global("heard", 0); }
    "#;
    let start = on_disk(level(&dir, "f3", script));
    for launch in LAUNCHES {
        let mut player = Player::start(start.clone(), launch);
        player.frames(2);
        for pressed in 1..=2 {
            player.input.handle_pressed(Key::F3);
            player.frames(2);
            player.input.handle_released(Key::F3);
            player.frames(2);
            assert_eq!(player.global("heard"), pressed.to_string(), "{launch:?}");
            let is_open = launch != Launch::ExportedGame && pressed == 1;
            assert_eq!(player.session.play().shows_debug(), is_open, "{launch:?}");
        }
    }
}
