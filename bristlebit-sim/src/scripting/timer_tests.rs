// scripting/timer_tests.rs — ScriptEngine timer unit tests.
//
// Split into its own sibling file (via `#[path]` in engine.rs's `mod
// timer_tests;` declaration, right next to the existing `mod tests;` ->
// engine_tests.rs) rather than appended to engine_tests.rs — that file was
// already at 496/600 lines (CLAUDE.md's hard limit) before Phase 6 Step 9
// (docs/bristlebit-phase6-plan.md) added timer coverage, and appending would
// have pushed it to 613. Same second-file-via-`#[path]` pattern this crate
// already uses for `apply.rs`/`api_spatial.rs`, applied to a test module
// instead of an `impl` block.
//
// Nothing shipped (`demos/roguelike/`, `demos/shooter/`) calls `start_timer`/`timer_done`/
// `cancel_timer` at all, so this is the only coverage the mechanism has. Each
// test seeds `state.timers` directly (same "poke the field, don't go through
// the API" trick `engine_tests.rs`'s own
// `hot_reload_clears_only_the_reloaded_scripts_entities` already uses for
// `engine.scopes`) so it isolates the storage/decay/lifecycle mechanism
// itself from `on_start`/`start_timer` plumbing that isn't what this step
// changed.
//
// Step 7.5-8 (docs/bristlebit-master-plan.md §5.6) fixed D22 (a cancelled
// timer and a just-consumed one used to collapse to the same -1.0 sentinel,
// so `cancel_timer` never actually prevented `timer_done` from firing, and
// `timer_done` itself kept reporting `true` forever after its first real
// fire instead of exactly once) — `timer_done_returns_true_exactly_once`
// and `cancel_timer_prevents_timer_done_from_ever_firing` below are the
// regression tests that fix would have needed and never had.

use super::*;
use crate::components::Script;

/// Mirrors `engine_tests.rs`'s own `test_layers()` — duplicated rather than
/// shared across the two sibling test files, since sharing it would need its
/// own plumbing (a `pub(super)` helper module) for one line of code.
fn test_layers() -> crate::layers::LayerRegistry {
    crate::layers::LayerRegistry::new(&["solid".to_string()])
}

#[test]
fn a_timer_reports_done_only_once_decay_carries_it_to_zero_or_below() {
    let path = "bristlebit_test_timer_decay.rhai".to_string();
    let source = r#"fn on_update(id, ctx) { ctx.set_global("done", ctx.timer_done("t")); }"#;

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let entity = state.world.spawn();
    state.world.add_script(entity, Script::new(&path));

    // 1.5 sim steps' worth (delta = 1/60 in every call below) — deliberately
    // not exactly on a step boundary, so the first call leaves it positive
    // and the second reliably carries it negative, with no floating-point
    // near-zero ambiguity.
    state
        .timers
        .entry(entity)
        .or_default()
        .insert("t".to_string(), TimerState::Running(1.5 / 60.0));

    let snapshot1 =
        Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    // A tick moves timers on just before its scripts run (simulation/tick.rs).
    state.count_down_timers(1.0 / 60.0, None);
    engine.run_scripts(
        &mut state,
        snapshot1,
        &mut log,
        PassArgs {
            delta_time: 1.0 / 60.0,
            elapsed: 0.0,
            devices: Default::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );
    assert_eq!(
        state.globals.get("done").and_then(|d| d.as_bool().ok()),
        Some(false),
        "must not report done before decay carries it past zero"
    );

    let snapshot2 =
        Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    state.count_down_timers(1.0 / 60.0, None);
    engine.run_scripts(
        &mut state,
        snapshot2,
        &mut log,
        PassArgs {
            delta_time: 1.0 / 60.0,
            elapsed: 0.0,
            devices: Default::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );
    assert_eq!(
        state.globals.get("done").and_then(|d| d.as_bool().ok()),
        Some(true),
        "must report done once decay carries it to zero or below"
    );
}

#[test]
fn despawn_removes_the_entitys_timers() {
    let path = "bristlebit_test_despawn_timer_cleanup.rhai".to_string();
    let source = "fn on_update(id, ctx) { ctx.despawn(id); }\n";

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let entity = state.world.spawn();
    state.world.add_script(entity, Script::new(&path));
    state.timers.entry(entity).or_default().insert("t".to_string(), TimerState::Running(5.0));

    let snapshot = Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    engine.run_scripts(
        &mut state,
        snapshot,
        &mut log,
        PassArgs {
            delta_time: 1.0 / 60.0,
            elapsed: 0.0,
            devices: Default::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );

    assert!(
        !state.timers.contains_key(&entity),
        "a despawned entity's timers must not leak forever"
    );
}

#[test]
fn hot_reload_clears_only_the_reloaded_scripts_entities_timers() {
    let (path_a, path_b) = ("a.rhai".to_string(), "b.rhai".to_string());

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path_a, "fn on_update(id, ctx) {}", &mut log));
    assert!(engine.compile_str(&path_b, "fn on_update(id, ctx) {}", &mut log));

    let mut state = SimState::new(42);
    let entity_a = state.world.spawn();
    let entity_b = state.world.spawn();
    state.world.add_script(entity_a, Script::new(&path_a));
    state.world.add_script(entity_b, Script::new(&path_b));

    state.timers.entry(entity_a).or_default().insert("t".to_string(), TimerState::Running(5.0));
    state.timers.entry(entity_b).or_default().insert("t".to_string(), TimerState::Running(5.0));

    engine.reload(&path_a, "fn on_update(id, ctx) { }", &mut state, &mut log);

    assert!(
        !state.timers.contains_key(&entity_a),
        "the reloaded script's entity must lose its stale timers, same as its scope"
    );
    assert!(
        state.timers.contains_key(&entity_b),
        "an unrelated entity's timers must survive another script's hot-reload"
    );
}

/// The core D22 regression: before this step, `timer_done`'s first `true`
/// rewrote storage to the same `-1.0` `cancel_timer` used, which was still
/// inside its own "done" range — so a SECOND check after the first fire
/// read `true` again, forever, not "exactly once" as documented. Seeds
/// `Fired` directly (skipping decay, which `a_timer_reports_done_only_once_
/// decay_carries_it_to_zero_or_below` above already covers) so this test
/// isolates the fire -> consume -> stays-consumed transition itself.
#[test]
fn timer_done_returns_true_exactly_once_not_forever() {
    let path = "bristlebit_test_timer_exactly_once.rhai".to_string();
    let source = r#"fn on_update(id, ctx) { ctx.set_global("done", ctx.timer_done("t")); }"#;

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let entity = state.world.spawn();
    state.world.add_script(entity, Script::new(&path));
    state.timers.entry(entity).or_default().insert("t".to_string(), TimerState::Fired);

    let run = |engine: &mut ScriptEngine, state: &mut SimState, log: &mut Vec<LogEntry>| {
        let snapshot =
            Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
        engine.run_scripts(
            state,
            snapshot,
            log,
            PassArgs {
                delta_time: 1.0 / 60.0,
                elapsed: 0.0,
                devices: Default::default(),
                spawns: &Default::default(),
                camera_pos: crate::math::Vec2::ZERO,
                commands: BTreeMap::new(),
                viewport_size: (80, 24),
            },
        );
        state.globals.get("done").and_then(|d| d.as_bool().ok())
    };

    assert_eq!(
        run(&mut engine, &mut state, &mut log),
        Some(true),
        "must report done on first check"
    );
    assert_eq!(
        run(&mut engine, &mut state, &mut log),
        Some(false),
        "D22: must NOT report done again on a second check — the pre-7.5-8 sentinel bug made \
         this read true forever"
    );
}

/// The other half of D22: `cancel_timer` must actually stop `timer_done`
/// from ever firing, not just delay it — before this step the two states
/// were the same stored value, so cancelling did nothing observable.
#[test]
fn cancel_timer_prevents_timer_done_from_ever_firing() {
    let path = "bristlebit_test_timer_cancel.rhai".to_string();
    let source = r#"fn on_update(id, ctx) { ctx.set_global("done", ctx.timer_done("t")); }"#;

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let entity = state.world.spawn();
    state.world.add_script(entity, Script::new(&path));
    // Seeded as already-cancelled, same as `cancel_timer` would leave it —
    // decay (a separate concern, covered above) never touches a
    // `Cancelled` timer either, so this is equivalent to starting it and
    // cancelling it before it could ever fire.
    state.timers.entry(entity).or_default().insert("t".to_string(), TimerState::Cancelled);

    let snapshot = Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    engine.run_scripts(
        &mut state,
        snapshot,
        &mut log,
        PassArgs {
            delta_time: 1.0 / 60.0,
            elapsed: 0.0,
            devices: Default::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );
    assert_eq!(
        state.globals.get("done").and_then(|d| d.as_bool().ok()),
        Some(false),
        "D22: a cancelled timer must never report done"
    );
}

/// R251: asked twice in one function, it was true both times. What it uses up was
/// only gone after the pass.
#[test]
fn r251_timer_done_twice_in_one_function_is_true_once() {
    let path = "bristlebit_test_timer_twice.rhai".to_string();
    let source = r#"fn on_update(id, ctx) {
        ctx.set_global("done", "" + ctx.timer_done("t") + ctx.timer_done("t"));
    }"#;
    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));
    let mut state = SimState::new(42);
    // Two that run the same script: each has a timer of its own.
    for _ in 0..2 {
        let entity = state.world.spawn();
        state.world.add_script(entity, Script::new(&path));
        state.timers.entry(entity).or_default().insert("t".to_string(), TimerState::Fired);
    }
    for expected in ["truefalse", "falsefalse"] {
        let snapshot =
            Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
        engine.run_scripts(
            &mut state,
            snapshot,
            &mut log,
            PassArgs {
                delta_time: 1.0 / 60.0,
                elapsed: 0.0,
                devices: Default::default(),
                spawns: &Default::default(),
                camera_pos: crate::math::Vec2::ZERO,
                commands: BTreeMap::new(),
                viewport_size: (80, 24),
            },
        );
        assert_eq!(state.globals["done"].to_string(), expected, "{log:?}");
    }
}
