// scripting/set_script_tests.rs — regression tests for 7.5-5 (docs/bristlebit-
// master-plan.md §5.6): `ctx.set_script` (attaches a script to an
// already-spawned entity, deferred like every other setter) and the
// `SimState::waiting_for_on_start` mechanism that gives the newly-attached entity its own
// `on_start` call at the next step boundary. Split into its own sibling
// file (via `#[path]` in engine.rs's `mod set_script_tests;` declaration) —
// same reasoning uniform_typing_tests.rs's/vars_tests.rs's/
// actor_stats_tests.rs's own header comments give for their own splits.
//
// `on_load` (the loaded-save counterpart to `on_start`, also new this step)
// is NOT covered here — it needs a real `Simulation::from_save` round trip
// to exercise (`Simulation::on_start`'s `is_loading_save` branch, in
// simulation.rs), which this file's `ScriptEngine`-only harness has no way
// to drive. See `bristlebit/tests/save_load_globals.rs`'s own `on_load`-named
// test for that coverage instead.

use super::*;
use crate::components::{Script, Transform};
use crate::level_source::LevelSource;

fn test_layers() -> crate::layers::LayerRegistry {
    crate::layers::LayerRegistry::new(&["solid".to_string()])
}

fn run_scripts_once(engine: &mut ScriptEngine, state: &mut SimState, log: &mut Vec<LogEntry>) {
    let snapshot = Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    engine.run_scripts(
        state,
        snapshot,
        log,
        PassArgs {
            delta_time: 1.0 / 60.0,
            elapsed: 0.0,
            input: crate::command::InputSnapshot::default(),
            mouse: crate::command::MouseSnapshot::default(),
            gamepad: crate::command::GamepadSnapshot::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );
}

/// Scripts by path. `set_script` finds the file it names through the
/// `LevelSource`, so these tests have to give the engine one.
struct Scripts(BTreeMap<String, String>);

impl LevelSource for Scripts {
    fn exists(&self, path: &str) -> bool {
        self.0.contains_key(path)
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        self.0.get(path).cloned().ok_or_else(|| "no such file".to_string())
    }
}

/// An engine that can find `scripts`, each a path and its text.
fn engine_with(scripts: &[(&str, &str)]) -> ScriptEngine {
    let files = scripts.iter().map(|(p, text)| (p.to_string(), text.to_string())).collect();
    let mut engine = ScriptEngine::new(test_layers());
    engine.set_path_resolver(String::new(), Rc::new(Scripts(files)));
    engine
}

/// The core contract: `set_script` attaches immediately (via `apply_ctx`,
/// same pass), but the attached entity's `on_start` does not run until the
/// FOLLOWING `run_scripts` call — not this one, and not by re-scanning
/// `scripted` mid-pass. `on_update` for the newly-attached entity is
/// naturally in the same boat (it wasn't in `scripted` this pass either,
/// since that list is built before the attach lands) but catches up on the
/// same next call `on_start` does, once `world.scripts` already lists it.
#[test]
fn set_script_attaches_this_pass_but_on_start_waits_for_the_next_one() {
    let target = r#"
        fn on_start(id, ctx) { ctx.set_global("b_on_start_ran", true); }
        fn on_update(id, ctx) { ctx.set_global("b_on_update_ran", true); }
    "#;
    let driver = r#"
        fn on_update(id, ctx) {
            if ctx.find_by_tag("target") == -1 {
                let e = ctx.spawn_entity("B", 0.0, 0.0, "target");
                ctx.set_script(e, "target.rhai");
            }
        }
    "#;
    let mut engine = engine_with(&[("target.rhai", target), ("driver.rhai", driver)]);
    let mut log = Vec::new();
    assert!(engine.compile("driver.rhai", &mut log));

    let mut state = SimState::new(42);
    let driver = state.world.spawn();
    state.world.add_transform(driver, Transform::new(0.0, 0.0));
    state.world.add_script(driver, Script::new("driver.rhai"));

    // Pass 1: driver spawns B and calls set_script on it.
    run_scripts_once(&mut engine, &mut state, &mut log);
    assert!(log.is_empty(), "unexpected script log after pass 1: {:?}", log);
    let target = state.world.find_by_tag("target").expect("B should have spawned");
    assert!(
        state.world.scripts.contains_key(&target),
        "set_script must attach within the same pass"
    );
    assert_eq!(
        state.waiting_for_on_start,
        vec![target],
        "the newly-attached entity must be queued for on_start, not run immediately"
    );

    // Pass 2: B's on_start fires (queued above), then its on_update — both
    // in this one call, since state.world.scripts already lists B by the time
    // this pass's own `scripted` snapshot is built.
    run_scripts_once(&mut engine, &mut state, &mut log);
    assert!(log.is_empty(), "unexpected script log after pass 2: {:?}", log);
    assert!(
        state.waiting_for_on_start.is_empty(),
        "waiting_for_on_start must drain once its entity's on_start has run"
    );
}

/// R10-style ghost-component guard (mirrored from `pending_tags`'s own,
/// 7A-1): `set_script` on an entity nothing else spawned this pass must not
/// create a `Script` component out of nowhere.
#[test]
fn set_script_on_a_nonexistent_entity_is_a_no_op() {
    let driver = r#"fn on_update(id, ctx) { ctx.set_script(9999, "unused.rhai"); }"#;
    let unused = "fn on_update(id, ctx) {}";
    let mut engine = engine_with(&[("unused.rhai", unused), ("driver.rhai", driver)]);
    let mut log = Vec::new();
    assert!(engine.compile("driver.rhai", &mut log));

    let mut state = SimState::new(42);
    let driver = state.world.spawn();
    state.world.add_transform(driver, Transform::new(0.0, 0.0));
    state.world.add_script(driver, Script::new("driver.rhai"));

    run_scripts_once(&mut engine, &mut state, &mut log);
    assert!(log.is_empty(), "unexpected script log: {:?}", log);
    assert!(
        !state.world.scripts.contains_key(&9999),
        "set_script on a nonexistent entity must not create a ghost Script component"
    );
    assert!(
        state.waiting_for_on_start.is_empty(),
        "a no-op attach must not queue an on_start call"
    );
}

/// A path that fails to compile is never attached — matches the sim
/// boundary's "a script can never crash the editor" rule: a typo'd path in
/// `set_script` logs a compile error (the same one a bad `script:` field in
/// a level file already produces) rather than leaving `World::scripts`
/// pointing at an AST that doesn't exist.
#[test]
fn set_script_with_a_path_that_fails_to_compile_never_attaches() {
    let driver = r#"
        fn on_update(id, ctx) {
            let e = ctx.spawn_entity("B", 0.0, 0.0, "target");
            ctx.set_script(e, "missing.rhai");
        }
    "#;
    let mut engine = engine_with(&[("driver.rhai", driver)]);
    let mut log = Vec::new();
    assert!(engine.compile("driver.rhai", &mut log));

    let mut state = SimState::new(42);
    let driver = state.world.spawn();
    state.world.add_transform(driver, Transform::new(0.0, 0.0));
    state.world.add_script(driver, Script::new("driver.rhai"));

    run_scripts_once(&mut engine, &mut state, &mut log);

    assert!(!log.is_empty(), "a nonexistent script path must log a compile error");
    let target = state.world.find_by_tag("target").expect("B should still have spawned");
    assert!(
        !state.world.scripts.contains_key(&target),
        "a script that fails to compile must never be attached"
    );
    assert!(
        state.waiting_for_on_start.is_empty(),
        "a failed attach must not queue an on_start call"
    );
}
