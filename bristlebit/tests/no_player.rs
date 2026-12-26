// tests/no_player.rs — step 1-19: a level without a player, such as a title
// screen or a strategy game, is an ordinary level. Its scripts get the keyboard
// and the mouse in `on_update`, menus and dialogue work, a script can move the
// camera, and nothing complains that nobody is there.
//
// The game runs in `PlaySession`, as with F5 and in an exported game.

mod common;

use std::path::PathBuf;

use bristlebit::audio::AudioEngine;
use bristlebit::mouse::MouseButton;
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit::sim::{step, Devices};
use bristlebit_sim::components::Controller;
use bristlebit_sim::scripting::LogLevel;

const VIEW: (usize, usize) = (80, 24);
const LOOPS: [GameplayLoop; 2] = [GameplayLoop::RealTime, GameplayLoop::TurnBased];

struct Game {
    session: PlaySession,
    input: InputManager,
    mouse: MouseState,
    log: Vec<String>,
}

fn folder(name: &str, gameplay_loop: GameplayLoop) -> PathBuf {
    let dir = common::test_temp_dir().join(format!("no_player_{name}_{gameplay_loop:?}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

/// A big level with one object, which runs `script`. Nobody plays it.
fn level(dir: &std::path::Path, script: &str) -> LevelData {
    std::fs::write(dir.join("boss.rhai"), script).unwrap();
    let mut level = LevelData::empty(300, 200);
    level.path = dir.join("main.level").to_string_lossy().into_owned();
    let mut object = ObjectRecord::new(3.0, 4.0, 1);
    (object.tag, object.script) = ("boss".into(), Some("boss.rhai".into()));
    level.objects.push(object);
    level
}

impl Game {
    fn start(level: LevelData, gameplay_loop: GameplayLoop) -> Self {
        level.save(&level.path).unwrap();
        let settings = PlaySettings { gameplay_loop, ..PlaySettings::default() };
        let mut session = PlaySession::new(level, settings, Launch::Editor);
        session.on_start(&mut EventBus::new(), VIEW.0, VIEW.1);
        Game { session, input: InputManager::new(), mouse: MouseState::new(), log: Vec::new() }
    }

    fn ticks(&mut self, n: usize) {
        for _ in 0..n {
            let mut devices = Devices {
                input: &mut self.input,
                mouse: &mut self.mouse,
                gamepad: &mut GamepadState::unplugged(),
                audio: &mut AudioEngine::silent(),
            };
            step(&mut self.session, &mut devices, VIEW);
            assert!(self.session.take_transition().is_none(), "the game ended");
        }
        let log = self.session.take_script_log();
        self.log.extend(log.into_iter().filter(|l| l.level != LogLevel::Info).map(|l| l.text));
    }

    fn tap(&mut self, key: Key) {
        self.input.handle_pressed(key);
        self.ticks(1);
        self.input.handle_released(key);
        self.ticks(2);
    }

    fn state(&self) -> &bristlebit_sim::state::SimState {
        self.session.play().state()
    }
    fn global(&self, name: &str) -> String {
        self.state().globals.get(name).map(|v| v.to_string()).unwrap_or_default()
    }
}

#[test]
fn keys_and_the_mouse_reach_scripts_that_nobody_plays() {
    let script = r#"
    fn on_update(id, ctx) {
        if ctx.just_pressed("w") { ctx.add_global("taps", 1); }
        if ctx.is_held("d") { ctx.add_global("held", 1); }
        if ctx.mouse_left_pressed() {
            ctx.set_global("x", ctx.get_mouse_world_x().floor());
            ctx.set_global("y", ctx.get_mouse_world_y().floor());
        }
    }"#;
    for gameplay_loop in LOOPS {
        let mut g = Game::start(level(&folder("keys", gameplay_loop), script), gameplay_loop);
        assert!(g.state().world.find_by_tag("player").is_none());
        assert!(g.state().world.actors.is_empty(), "nobody is made");
        g.ticks(2);
        g.tap(Key::W);
        g.tap(Key::W);
        g.input.handle_pressed(Key::D);
        g.ticks(5);
        g.input.handle_released(Key::D);
        (g.mouse.pixel_x, g.mouse.pixel_y, g.mouse.in_bounds) = (84.0, 50.0, true);
        g.mouse.handle_pressed(MouseButton::Left);
        g.ticks(2);
        assert_eq!((g.global("taps"), g.global("held")), ("2.0".into(), "5.0".into()));
        // The camera starts at the corner: 84 pixels are 10.5 letters of 8.
        assert_eq!((g.global("x"), g.global("y")), ("10.0".into(), "3.0".into()));
        assert!(g.log.is_empty(), "{:?}", g.log);
    }
}

#[test]
fn menus_dialogue_and_the_pause_menu_work() {
    let script = r#"
    fn on_start(id, ctx) { ctx.set_var(id, "m", ctx.menu_open(["Play", "Options", "Quit"])); }
    fn on_update(id, ctx) {
        let m = ctx.get_var(id, "m");
        if !ctx.has_var(id, "d") && ctx.menu_closed(m) {
            ctx.set_global("chosen", ctx.menu_selection(m));
            ctx.set_var(id, "d", ctx.draw_dialogue("Well chosen.", "Clerk"));
        } else if ctx.has_var(id, "d") && ctx.dialogue_done(ctx.get_var(id, "d")) {
            ctx.set_global("read", true);
        }
        ctx.add_global("updates", 1);
    }"#;
    for gameplay_loop in LOOPS {
        let mut g = Game::start(level(&folder("menus", gameplay_loop), script), gameplay_loop);
        g.ticks(2);
        g.tap(Key::Down);
        g.tap(Key::Enter);
        assert_eq!((g.global("chosen"), g.global("read")), ("1".into(), String::new()));
        g.tap(Key::Enter);
        assert_eq!(g.global("read"), "true");
        g.tap(Key::Escape);
        assert_eq!(g.state().scenes.len(), 1, "Escape opens the pause menu");
        let updates = g.global("updates");
        g.ticks(5);
        assert_eq!(g.global("updates"), updates, "the level waits behind it");
        g.tap(Key::Enter);
        g.ticks(3);
        assert!(g.state().scenes.is_empty() && g.global("updates") != updates, "and goes on");
        assert!(g.log.is_empty(), "{:?}", g.log);
    }
}

#[test]
fn a_script_moves_the_camera_of_a_strategy_game() {
    let script = r#"
    fn on_start(id, ctx) { ctx.set_camera_speed(0.0); ctx.set_global("cx", 150.0); }
    fn on_update(id, ctx) {
        if ctx.is_held("right") { ctx.add_global("cx", 1.0); }
        ctx.set_camera_target(ctx.get_global("cx"), 100.0);
    }"#;
    for gameplay_loop in LOOPS {
        let mut g = Game::start(level(&folder("camera", gameplay_loop), script), gameplay_loop);
        g.ticks(3);
        assert_eq!(g.state().camera_position, Some(Vec2::new(150.0, 100.0)));
        g.input.handle_pressed(Key::Right);
        g.ticks(10);
        g.input.handle_released(Key::Right);
        g.ticks(3);
        assert_eq!(g.state().camera_position, Some(Vec2::new(160.0, 100.0)));
        let drawn = g.session.play().camera.position;
        assert!((drawn.x - 160.0).abs() < 0.01, "what is drawn went along: {drawn:?}");
        assert!(g.log.is_empty(), "{:?}", g.log);
    }
}

/// A title screen without a player leads into a level with one, and back. A game
/// saved without a player goes on without one.
#[test]
fn levels_with_and_without_a_player_lead_to_each_other() {
    let title = r#"
    fn on_update(id, ctx) {
        if ctx.just_pressed("enter") { ctx.load_level("cave.level", "door"); }
        if ctx.just_pressed("s") { ctx.set_global("n", 7); ctx.save_game("t.sav"); }
        if ctx.just_pressed("l") { ctx.load_game("t.sav"); }
    }"#;
    for gameplay_loop in LOOPS {
        let dir = folder("both", gameplay_loop);
        let mut cave = LevelData::with_player(20, 20);
        cave.add_spawn("door", (6.0, 7.0));
        std::fs::write(
            dir.join("back.rhai"),
            r#"fn on_update(id, ctx) {
                if ctx.just_pressed("x") { ctx.load_level("main.level", "gate"); } }"#,
        )
        .unwrap();
        cave.player_mut().unwrap().script = Some("back.rhai".into());
        cave.save(&dir.join("cave.level").to_string_lossy()).unwrap();
        let mut main = level(&dir, title);
        main.add_spawn("gate", (1.0, 1.0));

        let mut g = Game::start(main, gameplay_loop);
        g.ticks(2);
        g.tap(Key::S);
        g.tap(Key::L);
        assert_eq!(g.global("n"), "7");
        assert!(g.state().world.actors.is_empty(), "loading a game makes nobody either");
        g.tap(Key::Enter);
        let world = &g.state().world;
        let player = world.find_by_tag("player").expect("the cave has a player");
        assert_eq!(world.get_global_position(player), Vec2::new(6.0, 7.0));
        assert_eq!(world.actors[&player].controller, Controller::Player(0));
        g.tap(Key::X);
        assert!(g.state().world.find_by_tag("boss").is_some(), "back at the title");
        assert!(g.state().world.actors.is_empty());
        assert!(g.log.is_empty(), "entering at a spawn with nobody is no problem: {:?}", g.log);
    }
}

/// A script can still give an object to a player while the game runs.
#[test]
fn an_object_becomes_a_player_when_a_script_says_so() {
    let script = r#"
    fn on_start(id, ctx) { ctx.make_actor(id, 100); ctx.set_controller(id, "player", 0); }
    fn on_input(id, ctx) { if ctx.just_pressed("w") { ctx.submit(id, "go", []); } }
    fn on_turn(id, ctx) { ctx.add_global("turns", 1); ctx.act(100.0); }"#;
    let gameplay_loop = GameplayLoop::TurnBased;
    let mut g = Game::start(level(&folder("made", gameplay_loop), script), gameplay_loop);
    g.ticks(3);
    g.tap(Key::W);
    assert_eq!(g.global("turns"), "1.0");
    assert!(g.log.is_empty(), "{:?}", g.log);
}
