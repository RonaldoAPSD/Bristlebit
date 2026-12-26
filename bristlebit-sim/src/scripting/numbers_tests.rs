// scripting/numbers_tests.rs — every function a script can call, with every kind of
// number (R239). The list comes from the registration itself, so a new function is
// tested without anybody thinking of it.

use super::super::numbers::{Functions, Kind, Signature};
use super::*;
use crate::components::Script;

fn all() -> Vec<Signature> {
    let mut rhai = Engine::new();
    let mut list = Functions::new(&mut rhai);
    crate::scripting::registry::register_all(&mut list);
    list.known
}

/// What the log says after `call` was made once.
fn log_of(call: &str) -> Vec<String> {
    let mut engine = ScriptEngine::new(crate::layers::LayerRegistry::new(&["solid".into()]));
    let (path, mut log) = ("numbers.rhai".to_string(), Vec::new());
    assert!(engine.compile_str(&path, &format!("fn on_update(id, ctx) {{ {call}; }}"), &mut log));
    let mut state = SimState::new(42);
    let entity = state.world.spawn();
    state.world.add_script(entity, Script::new(&path));
    let snapshot = Rc::new(WorldSnapshot::build(&state.world, &engine.layers, &Default::default()));
    let args = PassArgs {
        delta_time: 1.0 / 60.0,
        elapsed: 0.0,
        devices: Default::default(),
        spawns: &Default::default(),
        camera_pos: crate::math::Vec2::ZERO,
        commands: BTreeMap::new(),
        viewport_size: (80, 24),
    };
    engine.run_scripts(&mut state, snapshot, &mut log, args);
    log.into_iter().map(|l| l.text).collect()
}

/// A call of the function, with `number` for the nth of its numbers.
fn call(f: &Signature, number: impl Fn(usize, Kind) -> &'static str) -> String {
    let mut n = 0;
    let values = f.takes.iter().map(|kind| match kind {
        Kind::Number | Kind::Whole => {
            n += 1;
            number(n - 1, *kind)
        }
        Kind::Text => "\"a\"",
        Kind::Flag => "true",
        Kind::List => "[]",
        Kind::Map => "#{}",
        Kind::Any => "1",
    });
    let values: Vec<&str> = values.collect();
    format!("ctx.{}({})", f.name, values.join(", "))
}

fn numbers(f: &Signature) -> usize {
    f.takes.iter().filter(|k| matches!(k, Kind::Number | Kind::Whole)).count()
}

/// Whether the script could not call it like that.
fn refused(call: &str) -> Option<String> {
    let bad = |l: &String| l.contains("Function not found") || l.contains("has to be");
    log_of(call).into_iter().find(bad)
}

#[test]
fn r239_every_function_takes_whole_and_decimal_numbers_and_both_mixed() {
    let all = all();
    assert!(all.len() > 200, "that is not all of them: {}", all.len());
    for f in all.iter().filter(|f| numbers(f) > 0) {
        for way in [
            call(f, |_, _| "1"),
            call(f, |_, _| "1.0"),
            call(f, |n, _| if n % 2 == 0 { "1" } else { "1.0" }),
            call(f, |n, _| if n % 2 == 0 { "1.0" } else { "1" }),
        ] {
            assert_eq!(refused(&way), None, "{way}");
        }
    }
}

#[test]
fn r239_a_whole_number_with_decimals_is_refused_with_its_place_and_a_reason() {
    for f in all() {
        let places: Vec<usize> = f
            .takes
            .iter()
            .enumerate()
            .filter(|(_, k)| **k == Kind::Whole)
            .map(|(n, _)| n)
            .collect();
        for place in places {
            let nth =
                f.takes[..place].iter().filter(|k| matches!(k, Kind::Number | Kind::Whole)).count();
            let way = call(&f, |n, _| if n == nth { "2.5" } else { "1" });
            let says =
                format!("{}: value {} has to be a whole number, and it is 2.5", f.name, place + 1);
            let log = log_of(&way);
            assert!(log.iter().any(|l| l.contains(&says)), "{way}: {log:?}");
        }
        // Where decimals make sense they are taken.
        let way = call(&f, |_, kind| if kind == Kind::Number { "2.5" } else { "1" });
        assert_eq!(refused(&way), None, "{way}");
    }
}

/// `Functions::add` is the only way in. Rhai's own would take one kind of number.
// The rule about files is for the game. This test reads its own source.
#[test]
#[allow(clippy::disallowed_methods)]
fn r239_no_function_is_registered_past_the_list() {
    let folder = concat!(env!("CARGO_MANIFEST_DIR"), "/src/scripting");
    for entry in std::fs::read_dir(folder).unwrap() {
        let path = entry.unwrap().path();
        let name = path.file_name().unwrap().to_string_lossy().into_owned();
        // `numbers.rs` is that way in, and engine.rs only takes two of Rhai's own away.
        if !name.ends_with(".rs") || ["numbers.rs", "numbers_tests.rs"].contains(&&*name) {
            continue;
        }
        let text = std::fs::read_to_string(&path).unwrap();
        for (n, line) in text.lines().enumerate() {
            let is_own = line.contains("register_fn(") && !line.trim_start().starts_with("//");
            let is_taken_away = line.contains("\"sleep\"") || line.contains("\"timestamp\"");
            assert!(!is_own || is_taken_away, "{name}:{}: use `to.add`", n + 1);
        }
    }
}
