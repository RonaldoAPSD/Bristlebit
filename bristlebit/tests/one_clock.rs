// tests/one_clock.rs — step 1-6: a game goes at the same speed on every screen.
//
// Drives `sim::run_frame`, the code the real main loop runs for every drawn
// frame, with frames of different lengths. No window is needed. What one tick
// does is tested elsewhere; this is about how many there are, and that nothing
// in the game depends on it.

mod common;

use bristlebit::audio::AudioEngine;
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit::sim::{run_frame, Devices, StepClock};
use bristlebit_sim::save::SaveState;
use bristlebit_sim::scripting::LogLevel;
use std::collections::BTreeMap;

const BOTH_MODES: [GameplayLoop; 2] = [GameplayLoop::RealTime, GameplayLoop::TurnBased];
const VIEW: (usize, usize) = (40, 20);

/// A level whose player runs `player`, with an AI actor at (6, 3) running
/// `monster` if there is one.
fn level(tag: &str, player: &str, monster: Option<&str>) -> LevelData {
    let dir = common::test_temp_dir().join(format!("one_clock_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("player.rhai"), player).unwrap();
    let mut data = LevelData::with_player(20, 10);
    data.seed = 3;
    data.path = dir.join("start.level").to_string_lossy().into_owned();
    data.player_mut().unwrap().script = Some("player.rhai".to_string());
    if let Some(source) = monster {
        std::fs::write(dir.join("monster.rhai"), source).unwrap();
        let mut m = ObjectRecord::from(TileRecord::new(
            6,
            3,
            1,
            'm',
            Color::Red,
            Color::Reset,
            false,
            true,
            "monster",
        ));
        m.script = Some("monster.rhai".to_string());
        m.actor = Some(ActorRecord::default());
        data.objects.push(m);
    }
    data
}

/// A game on a screen that draws as many frames a second as the test says.
struct Screen {
    play: PlayState,
    clock: StepClock,
    input: InputManager,
    mouse: MouseState,
    gamepad: GamepadState,
    audio: AudioEngine,
}

impl Screen {
    fn new(data: LevelData, gameplay_loop: GameplayLoop) -> Self {
        let mut play = PlayState::from_level(data, BTreeMap::new());
        play.apply_play_settings(&PlaySettings { gameplay_loop, ..Default::default() });
        play.on_start(&mut EventBus::new(), VIEW.0, VIEW.1);
        Screen {
            play,
            clock: StepClock::new(),
            input: InputManager::new(),
            mouse: MouseState::new(),
            gamepad: GamepadState::unplugged(),
            audio: AudioEngine::silent(),
        }
    }

    /// One drawn frame, `seconds` after the last.
    fn frame(&mut self, seconds: f32) {
        let mut devices = Devices {
            input: &mut self.input,
            mouse: &mut self.mouse,
            gamepad: &mut self.gamepad,
            audio: &mut self.audio,
        };
        assert!(!run_frame(&mut self.play, &mut devices, &mut self.clock, seconds, VIEW));
        let problems: Vec<_> =
            self.play.take_log().into_iter().filter(|l| l.level != LogLevel::Info).collect();
        assert!(problems.is_empty(), "{problems:?}");
    }

    fn ticks(&self) -> u64 {
        self.play.state().step_count
    }

    fn number(&self, global: &str) -> i64 {
        let value = self.play.globals().get(global);
        value.and_then(common::dynamic_as_i64).unwrap_or(0)
    }
}

#[test]
fn r125_a_five_second_timer_takes_five_seconds_at_every_frame_rate() {
    let script = r#"
        fn on_start(id, ctx) { ctx.start_timer("t", 5.0); }
        fn on_update(id, ctx) { if ctx.timer_done("t") { ctx.set_global("rang", 1); } }
    "#;
    for gameplay_loop in BOTH_MODES {
        for frames_a_second in [30, 60, 144] {
            let mut screen = Screen::new(level("timer", script, None), gameplay_loop);
            let mut frames = 0;
            while screen.number("rang") == 0 {
                screen.frame(1.0 / frames_a_second as f32);
                frames += 1;
                assert!(frames < frames_a_second * 20, "the timer never rang");
            }
            let seconds = frames as f32 / frames_a_second as f32;
            // To within one frame and two ticks.
            let allowed = 1.0 / frames_a_second as f32 + 2.0 / 60.0;
            assert!(
                (seconds - 5.0).abs() <= allowed,
                "{gameplay_loop:?} at {frames_a_second} frames a second: {seconds} seconds"
            );
        }
    }
}

/// What two computers with different screens would each have, after the same
/// number of ticks. The monster's slide holds up its own turns only.
#[test]
fn r148_waiting_for_an_animation_is_the_same_at_every_frame_rate() {
    let player = r#"
        fn on_input(id, ctx) { ctx.submit(id, "wait", []); }
        fn on_turn(id, ctx) { ctx.add_global("player_turns", 1); ctx.act(100.0); }
        fn on_update(id, ctx) { ctx.add_global("updates", 1); }
    "#;
    let monster = r#"
        fn on_turn(id, ctx) {
            ctx.add_global("monster_turns", 1);
            ctx.animate_move(id, ctx.get_x(id), ctx.get_y(id), 0.13 + ctx.random_float() / 5.0);
        }
    "#;
    let after = |frames_a_second: u32| {
        let data = level(&format!("wait_{frames_a_second}"), player, Some(monster));
        let mut screen = Screen::new(data, GameplayLoop::TurnBased);
        // About three seconds: tick 181, which frames of every length end on.
        while screen.ticks() < 181 {
            screen.frame(1.0 / frames_a_second as f32);
        }
        assert_eq!(screen.ticks(), 181);
        assert_eq!(screen.number("updates"), 181, "on_update must not wait");
        assert!(screen.number("monster_turns") > 5, "the monster acts");
        assert!(screen.number("monster_turns") < 25, "but waits for its slide");
        // Without the paths, which name this run's own folder.
        let text = SaveState::new("", screen.play.state().clone()).to_ron().unwrap();
        text.replace(&format!("one_clock_wait_{frames_a_second}"), "one_clock_wait")
    };
    let at_60 = after(60);
    assert_eq!(at_60, after(30), "30 frames a second");
    assert_eq!(at_60, after(144), "144 frames a second");
}

#[test]
fn a_real_time_game_never_stops_for_an_animation() {
    let script = r#"
        fn on_input(id, ctx) { ctx.submit(id, "act", []); }
        fn on_update(id, ctx) {
            if ctx.command_action() == "act" { ctx.add_global("inputs", 1); }
            if ctx.get_elapsed() == 0.0 { ctx.animate_flash(id, "Red", 1.0); }
            if ctx.is_animating(id) { ctx.add_global("flashing", 1); }
        }
    "#;
    let mut screen = Screen::new(level("flash", script, None), GameplayLoop::RealTime);
    for _ in 0..90 {
        screen.frame(1.0 / 60.0);
    }
    assert_eq!(screen.number("inputs"), screen.ticks() as i64, "the player can act throughout");
    assert_eq!(screen.number("flashing"), 59, "a second, less the tick it began in");
}

/// A slow frame is worth several ticks. Once one of them has left the level,
/// the rest must not run: they would leave it again.
#[test]
fn a_level_that_has_been_left_runs_no_more_ticks() {
    let script = r#"fn on_update(id, ctx) {
        ctx.set_persistent("left", ctx.get_persistent("left") + 1);
        ctx.load_level("next.level");
    }"#;
    for gameplay_loop in BOTH_MODES {
        let data = level("leave", script, None);
        let next = std::path::Path::new(&data.path).with_file_name("next.level");
        LevelData::with_player(5, 5).save(&next.to_string_lossy()).unwrap();
        let mut play = PlayState::from_level(data, [("left".into(), 0_i64.into())].into());
        play.on_start(&mut EventBus::new(), VIEW.0, VIEW.1);
        let mut screen = Screen::new(LevelData::with_player(5, 5), gameplay_loop);
        screen.play = play;
        screen.frame(0.1);
        assert_eq!(screen.play.state().persistent["left"].as_int(), Ok(1));
        assert!(matches!(screen.play.take_transition(), Some(Transition::ToPlay(_))));
    }
}

/// Five seconds in which the window was dragged about are lost, not made up
/// for in a rush. And a game that has just begun draws its HUD straight away.
#[test]
fn a_long_hitch_is_dropped_and_a_new_state_ticks_at_once() {
    let mut screen = Screen::new(level("hitch", "", None), GameplayLoop::TurnBased);
    screen.frame(0.0);
    assert_eq!(screen.ticks(), 1);
    screen.frame(5.0);
    assert_eq!(screen.ticks(), 9);
    screen.frame(0.001);
    assert_eq!(screen.ticks(), 9);
}
