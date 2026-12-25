// tests/turn_animation.rs — Phase 5.5 Part 3 (docs/bristlebit-phase5.5-plan.md):
// proves the animation queue actually blocks turn resolution, not just that
// the plumbing compiles. The wait is counted by the simulation, in ticks
// (`SimState::animations`, R148); these tests go through a real `PlayState`,
// key buffer included, because that is where D19's key press got lost.
//
// Defect D20 (docs/bristlebit-refactor-plan.md §3) changed what "blocks turn
// resolution" means: from the WHOLE animation queue (any entity's animation
// held up EVERY actor's next turn) to PER ACTOR (only the specific actor
// about to act next needs its own prior animation to have finished). The
// first two tests below predate that fix and use a single actor throughout
// (the player animates itself) — under a single actor, per-actor and global
// gating are indistinguishable, so they keep proving the same safety
// invariant (an actor can't get a second animation before its first
// finishes) unchanged. `two_actors_animations_overlap_instead_of_stacking`
// is D20's own regression test — it needs a SECOND actor to tell the two
// gating strategies apart at all.

use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use std::collections::BTreeMap;

mod common;

const FRAME_DT: f32 = 1.0 / 60.0;

fn step(play: &mut PlayState) {
    play_frame(play, &mut InputManager::new());
}

/// A turn-based game of `data`, started.
fn turn_based(data: LevelData) -> PlayState {
    let mut play = PlayState::from_level(data, BTreeMap::new());
    play.apply_play_settings(&PlaySettings {
        gameplay_loop: GameplayLoop::TurnBased,
        ..Default::default()
    });
    play.on_start(&mut EventBus::new(), 20, 10);
    play
}

fn turns(persistent: &BTreeMap<String, rhai::Dynamic>) -> i64 {
    persistent.get("turns").and_then(|d| d.as_int().ok()).unwrap_or(0)
}

/// Unlike `step` above, takes a *shared* `InputManager`: D19 is about a press
/// that has to outlast several ticks while the animation plays.
fn play_frame(play: &mut PlayState, input: &mut InputManager) {
    common::play_tick(play, input, (20, 10));
    input.decay(FRAME_DT);
}

#[test]
fn a_key_pressed_while_an_animation_plays_is_not_lost() {
    // D19 (docs/bristlebit-refactor-plan.md §3): a movement key tapped while an
    // enemy's (or here, the player's own) animation is still draining used
    // to vanish rather than being honored once the queue emptied, because
    // `bristlebit::sim::step`'s unconditional `consume_step()` claims a
    // buffered press every real frame regardless of whether `PlayState`
    // goes on to read it. The player moves itself here (no separate enemy
    // needed) — the failure mode is identical either way, since it lives in
    // the animation wait itself, not in anything
    // enemy-specific.
    let mut script_path = common::test_temp_dir();
    script_path.push("bristlebit_test_d19_buffered_press.rhai");
    std::fs::write(
        &script_path,
        r#"
        fn on_input(id, ctx) {
            if ctx.just_pressed("d") { ctx.submit(id, "move", [1.0, 0.0]); }
        }
        fn on_turn(id, ctx) {
            if ctx.command_action() == "move" {
                let dx = ctx.command_param(0);
                ctx.set_position(id, ctx.get_x(id) + dx, ctx.get_y(id));
                ctx.animate_move(id, ctx.get_x(id), ctx.get_y(id), 5.0 / 60.0);
                ctx.act(100.0);
            }
        }
    "#,
    )
    .expect("write temp script");

    let mut data = LevelData::with_player(10, 10);
    data.player_mut().unwrap().script = Some(script_path.to_string_lossy().to_string());

    let mut play = turn_based(data);
    let player_id = play.state().world.find_by_tag("player").expect("player should have spawned");
    let start = play.state().world.get_global_position(player_id);

    let mut input = InputManager::new();

    // Frame 1: press "d" — resolves the first move and queues a 5-frame
    // animation.
    input.handle_pressed(Key::D);
    play_frame(&mut play, &mut input);
    input.handle_released(Key::D);
    assert_eq!(
        play.state().world.get_global_position(player_id),
        Vec2::new(start.x + 1.0, start.y),
        "the first press must move the player one cell"
    );

    // Frame 2: the FIRST blocked frame (animation elapsed 0 < 5/60, still
    // draining) — tap "d" again right here. Before the D19 fix, this press
    // would be claimed and discarded by this frame's own `consume_step()`
    // without ever being read, since `update` takes the animation-blocked
    // branch and never used to look at input there at all.
    input.handle_pressed(Key::D);
    play_frame(&mut play, &mut input);
    input.handle_released(Key::D);

    // Frames 3-7: drain the remaining animation with no further input.
    for _ in 0..5 {
        play_frame(&mut play, &mut input);
    }

    // The frame-2 press must have survived and been honored once stepping
    // resumed — the player should now be two cells over, not stuck at one
    // (which is what D19 looked like: the second tap silently vanished).
    assert_eq!(
        play.state().world.get_global_position(player_id),
        Vec2::new(start.x + 2.0, start.y),
        "a key pressed while the animation queue was draining must not be silently dropped (D19)"
    );

    let _ = std::fs::remove_file(&script_path);
}

#[test]
fn the_scheduler_waits_for_the_animation_queue_to_drain_before_the_next_turn() {
    // The player is the only actor and its own `on_input` submits
    // unconditionally, so its turn resolves every step nothing else is
    // blocking — the simplest possible setup for observing whether the
    // *animation* queue, not the scheduler itself, is what withholds the
    // next turn. Every turn queues a same-position "move" animation lasting
    // 5 real frames (5/60s at FRAME_DT) — long enough to observe several
    // blocked steps without being so long the test is slow, short enough
    // that the assertions below aren't sensitive to float-rounding right at
    // the boundary (they check well inside/outside the 5-frame window, not
    // exactly on it).
    let mut script_path = common::test_temp_dir();
    script_path.push("bristlebit_test_turn_animation.rhai");
    std::fs::write(
        &script_path,
        r#"
        fn on_input(id, ctx) {
            ctx.submit(id, "tick", []);
        }
        fn on_turn(id, ctx) {
            let n = ctx.get_persistent("turns");
            let n = if n == () { 0 } else { n };
            ctx.set_persistent("turns", n + 1);
            ctx.animate_move(id, ctx.get_x(id), ctx.get_y(id), 5.0 / 60.0);
            ctx.act(100.0);
        }
    "#,
    )
    .expect("write temp script");

    let mut data = LevelData::with_player(10, 10);
    data.player_mut().unwrap().script = Some(script_path.to_string_lossy().to_string());

    let mut play = turn_based(data);

    step(&mut play);
    assert_eq!(
        turns(&play.state().persistent),
        1,
        "the first step must resolve exactly one turn and queue its animation"
    );

    // Comfortably inside the 5-frame window — no further turn may resolve
    // while that animation is still draining.
    step(&mut play);
    step(&mut play);
    assert_eq!(
        turns(&play.state().persistent),
        1,
        "no further turn may resolve while the animation queue is still draining"
    );

    // Comfortably past the 5-frame window (6 more steps, 8 total since the
    // turn that queued it) — stepping must have resumed, and exactly once,
    // not more (a bug that ignored the gate entirely would show turns > 2
    // here just as readily as a bug that never resumed would show turns
    // stuck at 1).
    for _ in 0..6 {
        step(&mut play);
    }
    assert_eq!(
        turns(&play.state().persistent),
        2,
        "the scheduler must resolve exactly one more turn once the animation queue drains"
    );

    let _ = std::fs::remove_file(&script_path);
}

#[test]
fn two_actors_animations_overlap_instead_of_stacking() {
    // D20: an AI actor's own animation must not hold up the PLAYER's next
    // turn — only the AI actor's own next turn should wait on it. The
    // player submits "tick" unconditionally and never animates (matching
    // enemy.rhai's real player.rhai counterpart); the AI actor queues a
    // 10-frame animation every turn it takes. Under the old whole-queue gate
    // this test's own final assertions would fail: the player's turn count
    // would stay stuck at 1 while the AI's animation drains, instead of
    // advancing to 2 immediately.
    let mut player_script = common::test_temp_dir();
    player_script.push("bristlebit_test_d20_player.rhai");
    std::fs::write(
        &player_script,
        r#"
        fn on_input(id, ctx) { ctx.submit(id, "tick", []); }
        fn on_turn(id, ctx) {
            let n = ctx.get_persistent("turns");
            let n = if n == () { 0 } else { n };
            ctx.set_persistent("turns", n + 1);
            ctx.act(100.0);
        }
    "#,
    )
    .expect("write temp script");

    let mut ai_script = common::test_temp_dir();
    ai_script.push("bristlebit_test_d20_ai.rhai");
    std::fs::write(
        &ai_script,
        r#"
        fn on_turn(id, ctx) {
            let n = ctx.get_global("ai_turns");
            let n = if n == () { 0 } else { n };
            ctx.set_global("ai_turns", n + 1);
            ctx.animate_move(id, ctx.get_x(id), ctx.get_y(id), 10.0 / 60.0);
            ctx.act(100.0);
        }
    "#,
    )
    .expect("write temp script");

    let mut data = LevelData::with_player(10, 10);
    data.player_mut().unwrap().script = Some(player_script.to_string_lossy().to_string());
    let mut ai_tile = ObjectRecord::from(TileRecord::new(
        3,
        3,
        1,
        'r',
        Color::Red,
        Color::Reset,
        true,
        false,
        "ai",
    ));
    ai_tile.script = Some(ai_script.to_string_lossy().to_string());
    ai_tile.actor = Some(ActorRecord::default());
    data.objects.push(ai_tile);

    let mut play = turn_based(data);

    fn ai_turns(play: &PlayState) -> i64 {
        play.globals().get("ai_turns").and_then(|d| d.as_int().ok()).unwrap_or(0)
    }

    // Step 1: player's turn (never blocked — it has no animation of its own,
    // and the scheduler starts with the local actor first).
    step(&mut play);
    assert_eq!(
        turns(&play.state().persistent),
        1,
        "the player's first turn must resolve immediately"
    );
    assert_eq!(ai_turns(&play), 0, "the AI hasn't had a turn yet");

    // Step 2: the AI's turn — resolves and queues its 10-frame animation.
    step(&mut play);
    assert_eq!(
        ai_turns(&play),
        1,
        "the AI's first turn must resolve on its own step, unblocked (nothing animated yet)"
    );

    // Step 3: back to the player. Under the OLD whole-queue gate this would
    // be blocked (the AI's animation from step 2 is still draining) and
    // `turns` would stay at 1. Under D20's per-actor gate the player is
    // never blocked by an animation that isn't its own.
    step(&mut play);
    assert_eq!(
        turns(&play.state().persistent),
        2,
        "D20: the player's turn must resolve even while the AI's own animation is still draining"
    );

    // Step 4: the AI's turn comes up again, but its OWN animation from step
    // 2 (10 frames) has only had 2 real frames pass since (steps 3 and this
    // one) — it must NOT get a second turn yet. This is the safety
    // invariant D20 must preserve: an actor can't receive a new animation
    // before its previous one finishes.
    step(&mut play);
    assert_eq!(
        ai_turns(&play),
        1,
        "the AI's own still-draining animation must still block its own next turn"
    );

    // Drain well past the 10-frame window, stepping throughout so the
    // now-unblocked AI actually gets to act again.
    for _ in 0..12 {
        step(&mut play);
    }
    assert_eq!(ai_turns(&play), 2, "the AI's turn must resume once its own animation finishes");

    let _ = std::fs::remove_file(&player_script);
    let _ = std::fs::remove_file(&ai_script);
}
