// bristlebit/tests/camera_script.rs — Step 9-2 (docs/bristlebit-master-plan.md
// §5.8): the script-drivable camera, driven through a real `PlayState`, and
// step 1-8's promise that what scripts read of it does not depend on the
// window or the screen.

mod common;

use bristlebit::audio::AudioEngine;
use bristlebit::engine::GameState;
use bristlebit::input::InputManager;
use bristlebit::play::PlayState;
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit::sim::{Devices, StepClock};
use bristlebit_sim::save::SaveState;
use std::collections::BTreeMap;

const VIEW: (usize, usize) = (20, 10);
/// The same in pixels: what the project would say.
const VIEW_PX: (u32, u32) = (160, 160);

/// A 60x40 level whose player runs `script`, started and ready to update.
fn play_with(tag: &str, script: &str) -> PlayState {
    let path = common::test_temp_dir().join(format!("camera_{tag}.rhai"));
    std::fs::write(&path, script).unwrap();
    let mut data = LevelData::with_player(60, 40);
    data.move_player((5.0, 5.0));
    data.player_mut().unwrap().script = Some(path.to_string_lossy().into_owned());
    let mut play = PlayState::from_level(data, BTreeMap::new());
    play.set_view(VIEW_PX);
    play.on_start(&mut EventBus::new(), 0, 0);
    play
}

fn update(play: &mut PlayState) {
    common::play_tick(play, &mut InputManager::new(), VIEW);
}

fn run(play: &mut PlayState, frames: usize) {
    for _ in 0..frames {
        update(play);
    }
}

#[test]
fn a_script_zooms_and_points_the_camera_and_reads_the_zoom_back() {
    let script = r#"
fn on_update(id, ctx) {
    ctx.set_camera_zoom(2);
    ctx.set_camera_speed(0);
    ctx.set_camera_target(30, 20);
    ctx.set_global("z", ctx.get_camera_zoom());
}
"#;
    let mut play = play_with("zoom", script);
    run(&mut play, 3);
    assert_eq!(play.camera.zoom, 2.0);
    assert_eq!(play.camera.position, Vec2::new(30.0, 20.0), "speed 0 jumps straight there");
    assert_eq!(play.globals().get("z").and_then(|v| v.as_float().ok()), Some(2.0));
    // At zoom 2 a 20x10 view spans 10x5 world units around the centre.
    assert_eq!(play.camera.top_left(), Vec2::new(25.0, 17.5));
}

#[test]
fn an_entity_target_is_followed_and_dropped_when_the_entity_goes() {
    let script = r#"
fn on_update(id, ctx) {
    let n = ctx.add_global("n", 1);
    if n == 1.0 {
        let e = ctx.spawn_entity("x", 40.0, 25.0, "beacon");
        ctx.set_camera_speed(0);
        ctx.set_camera_target(e);
    }
    if n == 4.0 { ctx.despawn(ctx.find_by_tag("beacon")); }
}
"#;
    let mut play = play_with("entity", script);
    run(&mut play, 3);
    assert_eq!(play.camera.position, Vec2::new(40.0, 25.0), "follows the beacon");
    run(&mut play, 3);
    let player = play.state().world.find_by_tag("player").unwrap();
    let p = play.state().world.get_global_position(player);
    // Back on the player, clamped to the level: (5,5) can't be a 20x10
    // view's centre, so the view's top-left sits on the level's corner.
    assert_eq!(play.camera.position, Vec2::new(p.x.max(10.0), p.y.max(5.0)));
}

#[test]
fn bounds_keep_the_view_inside_and_clearing_them_restores_the_level() {
    let script = r#"
fn on_update(id, ctx) {
    let n = ctx.add_global("n", 1);
    ctx.set_camera_speed(0);
    ctx.set_camera_target(0, 0);
    if n == 1.0 { ctx.set_camera_bounds(20, 10, 30, 20); }
    if n == 3.0 { ctx.clear_camera_bounds(); }
}
"#;
    let mut play = play_with("bounds", script);
    run(&mut play, 2);
    assert_eq!(play.camera.top_left(), Vec2::new(20.0, 10.0), "pinned to the bounds' corner");
    run(&mut play, 2);
    assert_eq!(play.camera.top_left(), Vec2::new(0.0, 0.0), "the level's own corner again");
}

#[test]
fn set_camera_is_a_point_target_that_clear_camera_target_undoes() {
    let script = r#"
fn on_update(id, ctx) {
    let n = ctx.add_global("n", 1);
    ctx.set_camera_speed(0);
    if n == 1.0 { ctx.set_camera(30, 20); }
    if n == 3.0 { ctx.clear_camera_target(); }
}
"#;
    let mut play = play_with("legacy", script);
    run(&mut play, 2);
    assert_eq!(play.camera.position, Vec2::new(30.0, 20.0));
    run(&mut play, 2);
    assert_eq!(play.camera.position, Vec2::new(10.0, 5.0), "back on the player (clamped)");
}

#[test]
fn nonsense_camera_values_are_ignored_or_clamped() {
    let script = r#"
fn on_update(id, ctx) {
    ctx.set_camera_zoom(100);
    ctx.set_camera_bounds(0, 0, -5, 10);
    ctx.set_camera_speed(-3);
    ctx.set_camera_target(-1);
}
"#;
    let mut play = play_with("nonsense", script);
    run(&mut play, 3);
    assert_eq!(play.camera.zoom, 8.0, "zoom clamps to 8");
    assert!(play.camera.position.x.is_finite());
}

/// The world point under text cell (10, 4) of the view: `on_update` writes it
/// down, after a tick that has drawn the camera once.
fn mouse_at_10_4(tag: &str, cell: (u32, u32), zoom: i32) -> (f64, f64) {
    let script = format!(
        r#"
fn on_update(id, ctx) {{
    ctx.set_camera_zoom({zoom});
    ctx.set_camera_speed(0);
    ctx.set_camera_target(30, 20);
    ctx.set_global("mx", ctx.get_mouse_world_x());
    ctx.set_global("my", ctx.get_mouse_world_y());
    ctx.set_global("sx", ctx.get_mouse_x());
}}
"#
    );
    let mut play = play_with(tag, &script);
    let settings = PlaySettings { world_cell: cell, ..Default::default() };
    play.set_world_cell(&settings);
    let mut mouse = MouseState::new();
    (mouse.pixel_x, mouse.pixel_y) = (80.0, 64.0);
    (mouse.cell_x, mouse.cell_y) = (10, 4);
    for _ in 0..3 {
        let mut devices = Devices {
            input: &mut InputManager::new(),
            mouse: &mut mouse,
            gamepad: &mut GamepadState::new(),
            audio: &mut AudioEngine::new(),
        };
        bristlebit::sim::step(&mut play, &mut devices, (0, 0));
    }
    let f = |k: &str| play.globals().get(k).and_then(|v| v.as_float().ok()).unwrap();
    assert_eq!(f("sx"), 10.0, "get_mouse_x stays the cell on the screen");
    (f("mx"), f("my"))
}

/// The view is 20 by 10 cells around (30, 20), and cell (10, 4) is its middle
/// column, one row above the middle.
#[test]
fn mouse_world_coordinates_account_for_the_zoom_and_the_world_cell() {
    assert_eq!(mouse_at_10_4("mouse", (8, 16), 1), (30.0, 19.0));
    assert_eq!(mouse_at_10_4("mouse_zoom", (8, 16), 2), (30.0, 19.5));
    // 16x16 world cells are two text cells wide and one tall.
    assert_eq!(mouse_at_10_4("mouse_cell", (16, 16), 1), (30.0, 19.0));
}

// ── Step 1-8: the view is the project's, and the camera is part of the game ──

/// What scripts read about the camera and the view, tick by tick, and the
/// whole game at the end, played in a window of `window` cells.
fn as_played_in(window: (usize, usize), frame: f32) -> (String, String) {
    let script = r#"
fn on_start(id, ctx) { ctx.set_global("start", ctx.get_camera_x()); ctx.set_global("read", ""); }
fn on_update(id, ctx) {
    let t = ctx.add_global("t", 1);
    if t == 5.0 { ctx.set_camera_target(50, 30); }
    ctx.set_global("read", ctx.get_global("read") + ctx.get_viewport_width() + "x"
        + ctx.get_viewport_height() + " " + ctx.get_camera_x() + "," + ctx.get_camera_y() + "\n");
}
"#;
    let mut play = play_with(&format!("window_{}", window.0), script);
    play.apply_play_settings(&PlaySettings {
        gameplay_loop: GameplayLoop::TurnBased,
        view: (640, 360),
        ..Default::default()
    });
    let mut clock = StepClock::new();
    while play.state().step_count < 40 {
        let mut devices = Devices {
            input: &mut InputManager::new(),
            mouse: &mut MouseState::new(),
            gamepad: &mut GamepadState::new(),
            audio: &mut AudioEngine::new(),
        };
        bristlebit::sim::run_frame(&mut play, &mut devices, &mut clock, frame, window);
    }
    let read = play.globals()["read"].to_string();
    (read.lines().take(40).collect::<Vec<_>>().join("\n"), format!("{:?}", play.camera.zoom))
}

#[test]
fn scripts_read_the_same_view_and_camera_in_every_window_and_at_every_frame_rate() {
    let small = as_played_in((40, 12), 1.0 / 60.0);
    assert!(small.0.starts_with("80x22 "), "{}", small.0);
    let places: std::collections::BTreeSet<&str> = small.0.lines().collect();
    assert!(places.len() > 20, "the camera was on its way all this time: {places:?}");
    assert_eq!(small, as_played_in((240, 67), 1.0 / 144.0));
    assert_eq!(small, as_played_in((480, 135), 1.0 / 60.0));
}

/// A camera call in `on_input` is for the player who made it. The game's own
/// camera, which scripts read and saves keep, stays where it was, and the view
/// goes back there when the script stops asking.
#[test]
fn a_camera_call_in_on_input_moves_only_this_screen_and_only_while_it_is_made() {
    let script = r#"
fn on_input(id, ctx) {
    if ctx.is_held("tab") {
        ctx.set_camera_speed(0);
        ctx.set_camera_zoom(2);
        ctx.set_camera_target(50, 30);
    }
}
fn on_update(id, ctx) {
    ctx.set_camera_speed(0);
    ctx.set_global("x", ctx.get_camera_x());
    ctx.set_global("z", ctx.get_camera_zoom());
}
"#;
    let mut play = play_with("peek", script);
    run(&mut play, 2);
    let home = play.camera.position;
    let mut input = InputManager::new();
    input.handle_pressed(Key::Tab);
    for _ in 0..3 {
        common::play_tick(&mut play, &mut input, VIEW);
    }
    assert_eq!((play.camera.position, play.camera.zoom), (Vec2::new(50.0, 30.0), 2.0));
    assert_eq!(play.state().camera_position, Some(home), "the game's camera has not moved");
    let read = |play: &PlayState, k: &str| play.globals()[k].as_float().unwrap();
    assert_eq!((read(&play, "x"), read(&play, "z")), (0.0, 1.0));
    input.handle_released(Key::Tab);
    for _ in 0..2 {
        input.clear();
        common::play_tick(&mut play, &mut input, VIEW);
    }
    assert_eq!((play.camera.position, play.camera.zoom), (home, 1.0), "and back");
}

/// A saved camera goes on from where it was, half-way through a glide.
#[test]
fn a_loaded_game_shows_the_camera_where_it_was_saved() {
    let script = "fn on_update(id, ctx) { ctx.set_camera_target(50, 30); }";
    let mut play = play_with("saved", script);
    play.state_mut().camera_position = Some(Vec2::new(20.0, 10.0));
    let save = SaveState::new("", play.state().clone());
    let save = SaveState::from_ron(&save.to_ron().unwrap()).unwrap();
    let mut loaded = PlayState::from_save(LevelData::with_player(60, 40), save);
    loaded.set_view(VIEW_PX);
    loaded.on_start(&mut EventBus::new(), 0, 0);
    update(&mut loaded);
    let at = loaded.camera.position;
    assert_eq!(Some(at), loaded.state().camera_position);
    assert!(at.x >= 20.0 && at.x < 25.0, "one tick on from (20, 10): {at:?}");
}

/// Play mode with a 16×16 world cell: the camera stretches the world (2, 1),
/// a 20-cell-wide view shows 10 world columns, and the clamped view still
/// never crosses the level's left/top edge.
#[test]
fn a_square_world_cell_halves_the_visible_world_width() {
    let mut play = play_with("cell", "fn on_update(id, ctx) {}");
    let settings = PlaySettings { world_cell: (16, 16), view: VIEW_PX, ..Default::default() };
    play.apply_play_settings(&settings);
    run(&mut play, 3);
    assert_eq!(play.camera.cell_scale, Vec2::new(2.0, 1.0));
    let left = play.camera.screen_to_world(Vec2::new(0.0, 0.0));
    let right = play.camera.screen_to_world(Vec2::new(VIEW.0 as f32, 0.0));
    assert!((right.x - left.x - 10.0).abs() < 1e-4, "{left:?}..{right:?}");
    assert!(left.x >= -1e-4 && left.y >= -1e-4, "clamped inside the level: {left:?}");
}
