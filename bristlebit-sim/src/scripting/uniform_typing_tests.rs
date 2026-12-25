// scripting/uniform_typing_tests.rs — regression tests for 7.5-1
// (docs/bristlebit-master-plan.md §5.6, R31/R32): every coordinate/size/
// layer-order function accepts both int and float literals, and
// `remove_global`/`clear_persistent`/`load_level` no longer alias other
// operations through a shared sentinel. Split into its own sibling file
// (via `#[path]` in engine.rs's `mod uniform_typing_tests;` declaration,
// next to the existing `mod tests;` -> engine_tests.rs, `mod timer_tests;`
// -> timer_tests.rs, and `mod safety_tests;` -> safety_tests.rs) rather
// than appended to engine_tests.rs, which this step's own coverage pushed
// to 762/750 lines (CLAUDE.md's hard limit) — same reasoning
// timer_tests.rs's and safety_tests.rs's own header comments give for
// their own splits.

use super::*;
use crate::components::Script;
use crate::world::World;

/// Mirrors `engine_tests.rs`'s, `timer_tests.rs`'s, and `safety_tests.rs`'s
/// own `test_layers()`.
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
            devices: Default::default(),
            spawns: &Default::default(),
            camera_pos: crate::math::Vec2::ZERO,
            commands: BTreeMap::new(),
            viewport_size: (80, 24),
        },
    );
}

/// Compile `source`, attach it to a fresh scripted entity in
/// a fresh world, and run one update pass. Returns the world and the log —
/// mirrors `engine_tests.rs`'s own `run_source`.
fn run_source(name: &str, source: &str) -> (World, Vec<LogEntry>) {
    let path = format!("bristlebit_test_typing_{}.rhai", name);

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let driver = state.world.spawn();
    state.world.add_script(driver, Script::new(&path));

    run_scripts_once(&mut engine, &mut state, &mut log);
    (state.world, log)
}

/// Like `run_source`, but also hands back the full `SimState` —
/// needed by tests below that check `globals`/`pending_level` directly
/// rather than a side effect on `World`.
fn run_source_with_result(
    name: &str,
    source: &str,
) -> (SimState, ScriptUpdateResult, Vec<LogEntry>) {
    let path = format!("bristlebit_test_typing_{}.rhai", name);

    let mut engine = ScriptEngine::new(test_layers());
    let mut log = Vec::new();
    assert!(engine.compile_str(&path, source, &mut log));

    let mut state = SimState::new(42);
    let driver = state.world.spawn();
    state.world.add_script(driver, Script::new(&path));

    let snapshot = Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    let result = engine.run_scripts(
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
    (state, result, log)
}

/// R31: `draw_hud`'s `x`/`y` are `i64`-typed — Rhai never coerces int<->float
/// for a registered native function, so a script writing FLOAT literals used
/// to fail to resolve at all ("function not found"), the same class of error
/// `engine_tests.rs`'s own
/// `a_genuine_function_not_found_error_inside_on_update_is_logged_and_disables_the_script`
/// pins, just triggered by the right function name with the wrong argument
/// type instead of a nonexistent name.
#[test]
fn draw_hud_accepts_float_coordinate_literals_not_just_int() {
    let (_world, log) = run_source(
        "draw_hud_float",
        r#"
        fn on_update(id, ctx) { ctx.draw_hud(1.0, 2.0, "hp", "White", "Reset"); }
    "#,
    );
    assert!(
        !log.iter().any(|e| e.level == LogLevel::Error),
        "draw_hud must accept float coordinate literals, not just int: {:?}",
        log
    );
}

/// R31, the reverse direction: `set_position`'s `x`/`y` are `f64`-typed, so
/// INT literals used to fail the same way.
#[test]
fn set_position_accepts_int_coordinate_literals_not_just_float() {
    let (_world, log) = run_source(
        "set_position_int",
        r#"
        fn on_update(id, ctx) { ctx.set_position(id, 5, 7); }
    "#,
    );
    assert!(
        !log.iter().any(|e| e.level == LogLevel::Error),
        "set_position must accept int coordinate literals, not just float: {:?}",
        log
    );
}

/// R31 spot-check beyond `api.rs`: `get_entity_at` (`api_spatial.rs`) is
/// `f64`-typed too, and a script spatial-querying with int literals (the
/// common case — `ctx.get_entity_at(5, 5)`, not `5.0, 5.0`) is exactly the
/// R31 report's own shape.
#[test]
fn get_entity_at_accepts_int_coordinate_literals_not_just_float() {
    let (_world, log) = run_source(
        "get_entity_at_int",
        r#"
        fn on_update(id, ctx) { let _hit = ctx.get_entity_at(5, 5); }
    "#,
    );
    assert!(
        !log.iter().any(|e| e.level == LogLevel::Error),
        "get_entity_at must accept int coordinate literals, not just float: {:?}",
        log
    );
}

/// R32: `set_global`/`remove_global` used to both write `Dynamic::UNIT` into
/// the same pending-write map, so `apply.rs`'s own apply loop (`if
/// v.is_unit() { remove } else { insert }`) treated `set_global("k", ())` —
/// a script legitimately storing unit — exactly like `remove_global("k")`.
/// `PendingWrite::Set(())` vs `::Remove` now keep the two apart.
#[test]
fn set_global_can_store_unit_instead_of_silently_deleting_the_key() {
    let (state, _result, _log) = run_source_with_result(
        "set_global_unit",
        r#"
        fn on_update(id, ctx) { ctx.set_global("k", ()); }
    "#,
    );
    assert!(
        state.globals.contains_key("k"),
        "set_global(\"k\", ()) must store the key, not delete it"
    );
    assert!(state.globals.get("k").unwrap().is_unit());
}

/// R32: `load_level` used to guard with `if pending_level.is_none()` —
/// first-wins, inconsistent with `save_game`/`play_music`, which already
/// overwrite unconditionally (last-wins). A script calling `load_level`
/// twice in the same pass now gets the LAST one, matching those two.
#[test]
fn load_level_is_last_wins_not_first_wins() {
    let (_world, result, _log) = run_source_with_result(
        "load_level_last_wins",
        r#"
        fn on_update(id, ctx) {
            ctx.load_level("first.level");
            ctx.load_level("second.level");
        }
    "#,
    );
    assert_eq!(result.pending_level.as_deref(), Some("second.level"));
}

/// R239: the calls from the playtest that stopped a script with "Function not found",
/// although the number was right. `numbers_tests.rs` goes through every function.
#[test]
fn r239_the_calls_of_the_playtest_take_either_kind_of_number() {
    for call in [
        r#"ctx.start_timer("t", 1)"#,
        "ctx.act(100)",
        "ctx.set_speed(id, 100)",
        r#"ctx.submit(id, "walk", [], 100)"#,
        "ctx.random_bool(1)",
        "ctx.shake_camera(1, 1)",
        "ctx.set_clip_speed(id, 2)",
        r#"ctx.register_clip("walk", "ab", 4, true)"#,
        r#"ctx.animate_flash(id, "Red", 1)"#,
        "ctx.animate_shake(id, 1)",
        r#"ctx.highlight_cell(1, 1, "Red", 1)"#,
        r#"ctx.highlight_cells([[1, 1]], "Red", 1)"#,
        "ctx.animate_move(id, 3, 4, 0.5)",
        "ctx.random_int(1.0, 6.0)",
        "ctx.set_random_seed(7.0)",
        "ctx.compute_fov(3, 3, 8.0)",
        "ctx.move_range(1, 1, 5.0, #{})",
        "ctx.reachable_within(id, 5.0)",
        r#"ctx.wrap_text("some words", 20.0)"#,
        "ctx.set_frame(id, 1.0)",
        r#"ctx.set_controller(id, "player", 0.0)"#,
        r#"ctx.draw_menu(1, 1, 10.0, ["a"], 0, "White", "Black", "Black", "White")"#,
        "ctx.set_position(id, 5, 5.5)",
    ] {
        let (_, log) = run_source("r239", &format!("fn on_update(id, ctx) {{ {call}; }}"));
        assert!(log.is_empty(), "{call}: {}", log[0].text);
    }
}

/// Where a whole number is needed, one with decimals is no typing mistake of the
/// kind, and the message says which value it is.
#[test]
fn r239_a_number_that_does_not_fit_is_named() {
    for (call, says) in [
        ("ctx.set_frame(id, 2.5)", "set_frame: value 2 has to be a whole number, and it is 2.5"),
        ("ctx.act(\"a lot\")", "act: value 1 has to be a number, and it is the text \"a lot\""),
        ("ctx.get_x(())", "get_x: value 1 has to be a whole number, and it is nothing, ()"),
    ] {
        let (_, log) = run_source("r239_wrong", &format!("fn on_update(id, ctx) {{ {call}; }}"));
        assert!(log.iter().any(|l| l.text.contains(says)), "{call}: {log:?}");
    }
}
