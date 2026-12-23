// tests/save_and_continue.rs — step 1-5's promise: a game that is saved and
// loaded goes on exactly as if it had never been saved.
//
// The first two tests check it on real games. Each plays one game on without
// stopping and another from a save of it, with the same input, and compares
// everything a save holds after every stretch. That finds what the rule in
// `bristlebit-sim/src/state.rs` is about: a value that changes the game and is
// not in `SimState` makes the two drift apart. The rest are defects, one by one:
// R126, R127 and R139 from step 1-5, and R128 from step 1-6.

mod common;
mod tactics;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit::project::ProjectData;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::graph::{ports_for, NodeGraph, NodeId, NodeKind, PortDir};
use bristlebit_sim::level::TileRecord;
use bristlebit_sim::save::SAVE_FORMAT_VERSION;
use bristlebit_sim::scripting::LogLevel;
use bristlebit_sim::simulation::{Simulation, TickInput, TickOutput};
use common::TurnHarness;
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

const ROGUELIKE: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/roguelike");
/// How long the two games run side by side after the save.
const TICKS: usize = 500;
/// How often they are compared on the way, so that a failure says when.
const COMPARE_EVERY: usize = 50;

/// Fails at the first line where two saves differ, and shows only that part:
/// a whole save is thousands of lines.
fn assert_same_game(kept: &Simulation, loaded: &Simulation, when: &str) {
    let (a, b) = (kept.save().to_ron().unwrap(), loaded.save().to_ron().unwrap());
    if a == b {
        return;
    }
    let at = a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(0);
    let near =
        |s: &str| s.lines().skip(at.saturating_sub(6)).take(10).collect::<Vec<_>>().join("\n");
    panic!("{when}, line {at} differs.\n--- never saved:\n{}\n--- loaded:\n{}", near(&a), near(&b));
}

// ── The two real games ──────────────────────────────────────────────────

/// Floor 3 of a run, with a player who survives the test.
fn roguelike() -> TurnHarness {
    let numbers = [
        ("run_seed", 777_i64),
        ("depth", 3),
        ("hp", 9999),
        ("max_hp", 9999),
        ("power", 2),
        ("defense", 1),
        ("xp", 0),
        ("level", 1),
        ("kills", 0),
    ];
    let mut run: BTreeMap<String, rhai::Dynamic> =
        numbers.map(|(k, v)| (k.to_string(), v.into())).into();
    for list in ["inventory", "log"] {
        run.insert(list.into(), rhai::Array::new().into());
    }
    for (slot, kind, bonus) in [("weapon", "dagger", 1_i64), ("armour", "none", 0)] {
        let item = rhai::Map::from([
            ("kind".into(), kind.to_string().into()),
            ("name".into(), kind.to_string().into()),
            ("bonus".into(), bonus.into()),
        ]);
        run.insert(slot.into(), item.into());
    }
    let level = LevelData::load(&format!("{ROGUELIKE}/dungeon.level")).unwrap();
    let mut h = TurnHarness::continue_run(level, run);
    use_project_settings(&mut h);
    // Every other monster is confused, as by a scroll, and stumbles at random:
    // nothing else on a floor rolls dice once it has been built.
    let world = &mut h.sim.state.world;
    let monsters = world.tags.iter().filter(|(_, t)| t.name == "monster").map(|(id, _)| *id);
    for id in monsters.step_by(2) {
        let vars = &mut world.vars.entry(id).or_default().values;
        vars.insert("confused".into(), 100_000_i64.into());
    }
    h
}

/// What `bristlebit-app` does for every game it starts, new or loaded.
fn use_project_settings(h: &mut TurnHarness) {
    let settings = ProjectData::load(ROGUELIKE).unwrap().play_settings();
    h.sim.set_turn_model(settings.turn_model);
    h.sim.set_ai_turns_per_step(settings.ai_turns_per_step);
}

/// The key for step `i`: long walks in changing directions, so that the
/// player explores, wakes monsters and fights them.
fn key(i: usize) -> Option<&'static str> {
    const WALK: [&str; 7] = ["right", "down", "left", "down", "right", "up", "left"];
    i.is_multiple_of(2).then(|| WALK[(i / 24) % WALK.len()])
}

#[test]
fn the_roguelike_goes_on_from_a_save_as_if_never_saved() {
    // Right at the start, while scripts are being attached; after one step;
    // and well into the floor.
    for save_at in [0, 1, 37, 260] {
        let mut never_saved = roguelike();
        for i in 0..save_at {
            never_saved.frame(key(i));
        }
        let mut loaded = never_saved.save_and_reload();
        use_project_settings(&mut loaded);
        let (turns, random) =
            (never_saved.sim.state.turn_number, never_saved.sim.state.random.clone());
        for tick in 0..TICKS {
            let k = key(save_at + tick);
            assert_eq!(never_saved.frame(k), loaded.frame(k), "whose turn it was, tick {tick}");
            if (tick + 1) % COMPARE_EVERY == 0 {
                let when = format!("saved at {save_at}, {} ticks later", tick + 1);
                assert_same_game(&never_saved.sim, &loaded.sim, &when);
            }
        }
        // Otherwise this would pass by nothing happening.
        let after = &never_saved.sim.state;
        assert!(after.turn_number > turns + 50, "the player took {} turns", after.turn_number);
        assert_ne!(after.random, random, "nothing drew a random number");
        assert!(loaded.logs.iter().all(|l| l.level != LogLevel::Error), "{:#?}", loaded.logs);
    }
}

#[test]
fn ember_front_goes_on_from_a_save_as_if_never_saved() {
    use tactics::{project, DEMO, H};
    let start = |tag: &str| {
        let dir = project(tag, true);
        let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
        data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
        // Two computers play, so the match needs no input.
        H::load_days(data, "watch", None)
    };
    let orders = |h: &H| h.sim.globals()["history"].clone().into_array().unwrap().len();
    // Early on, and in the middle of the third day's fighting.
    for save_at in [40, 1500] {
        let mut never_saved = start(&format!("continue_{save_at}"));
        never_saved.run(save_at);
        let orders_before = orders(&never_saved);
        let mut loaded = never_saved.save_and_reload();
        for stretch in 1..=TICKS / COMPARE_EVERY {
            never_saved.run(COMPARE_EVERY);
            loaded.run(COMPARE_EVERY);
            let when = format!("saved at {save_at}, {} ticks later", stretch * COMPARE_EVERY);
            assert_same_game(&never_saved.sim, &loaded.sim, &when);
        }
        assert!(orders(&never_saved) > orders_before + 3, "units moved after the save");
        never_saved.clean();
        loaded.clean();
    }
}

// ── The defects ─────────────────────────────────────────────────────────

/// A small level in a folder of its own, with one scripted object at (3, 3).
struct Small {
    dir: PathBuf,
    sim: Simulation,
    logs: Vec<String>,
}

impl Small {
    fn new(tag: &str, object: impl FnOnce(&Path, &mut TileRecord)) -> Self {
        let dir = common::test_temp_dir().join(format!("save_and_continue_{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let mut level = LevelData::empty(20, 10);
        level.seed = 5;
        level.path = dir.join("small.level").to_string_lossy().into_owned();
        let mut tile =
            TileRecord::new(3, 3, 1, 'o', Color::White, Color::Reset, false, true, "object");
        object(&dir, &mut tile);
        level.tiles.push(tile);
        level.save(&level.path.clone()).unwrap();
        Self::begin(dir, Simulation::new(level))
    }

    fn scripted(tag: &str, source: &str) -> Self {
        Self::new(tag, |dir, tile| {
            std::fs::write(dir.join("object.rhai"), source).unwrap();
            tile.script = Some("object.rhai".into());
        })
    }

    fn begin(dir: PathBuf, mut sim: Simulation) -> Self {
        sim.set_level_source(Box::new(FsLevelSource));
        let logs = sim.on_start(80, 24).into_iter().map(|l| l.text).collect();
        Small { dir, sim, logs }
    }

    /// Saves to a file and loads it, with the level read again from its own.
    fn save_and_reload(&self) -> Self {
        let file = self.dir.join("game.sav").to_string_lossy().into_owned();
        self.sim.save().save_to_file(&file).unwrap();
        let save = SaveState::load_from_file(&file).unwrap();
        let level = LevelData::load(&save.level_path).unwrap();
        Self::begin(self.dir.clone(), Simulation::from_save(level, save))
    }

    fn step(&mut self) -> TickOutput {
        self.step_with(&[])
    }

    fn step_with(&mut self, keys: &[&str]) -> TickOutput {
        let keys: BTreeSet<String> = keys.iter().map(|k| k.to_string()).collect();
        let mut out = self.sim.tick(TickInput {
            input: &InputSnapshot { held: keys.clone(), pressed: keys },
            mouse: MouseSnapshot::default(),
            gamepad: &GamepadSnapshot::default(),
            external_commands: &[],
            camera_origin: Vec2::ZERO,
            viewport_w: 80,
            viewport_h: 24,
        });
        self.logs.extend(out.logs.drain(..).map(|l| l.text));
        out
    }

    fn run(&mut self, steps: usize) {
        (0..steps).for_each(|_| drop(self.step()));
    }

    fn global(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_default()
    }
}

#[test]
fn r126_a_save_keeps_the_random_stream_the_clock_timers_and_the_camera() {
    let mut kept = Small::scripted(
        "r126",
        r#"
        fn on_start(id, ctx) {
            ctx.start_timer("alarm", 1.0);
            ctx.set_camera_zoom(2.0);
            ctx.set_camera_target(7, 8);
            ctx.set_camera_speed(0);
        }
        fn on_update(id, ctx) {
            ctx.set_global("rolls", ctx.get_global("rolls") + " " + ctx.random_int(1, 1000));
            ctx.set_global("clock", ctx.get_elapsed());
            if ctx.timer_done("alarm") { ctx.set_global("rang_at", ctx.get_elapsed()); }
        }
    "#,
    );
    kept.run(30);
    let mut loaded = kept.save_and_reload();
    assert_eq!(loaded.sim.state.camera.zoom, 2.0);
    assert_eq!(loaded.sim.state.camera, kept.sim.state.camera);
    kept.run(60);
    loaded.run(60);
    for key in ["rolls", "clock", "rang_at"] {
        assert!(!kept.global(key).is_empty(), "{key} was never set");
        assert_eq!(loaded.global(key), kept.global(key), "{key}");
    }
    assert_same_game(&kept.sim, &loaded.sim, "60 steps after the save");
}

/// Found on the way: the camera went to the player after a load, whatever it
/// had been following.
#[test]
fn r126_the_camera_still_follows_the_object_the_level_chose() {
    let game = Small::new("r126_follow", |_, tile| tile.camera_follow = true);
    let object = game.sim.state.world.find_by_tag("object");
    assert!(object.is_some());
    assert_eq!(game.sim.state.camera_entity, object);
    assert_eq!(game.save_and_reload().sim.state.camera_entity, object);
}

/// A script that keeps the time something is due needs the real time when it
/// is loaded, not 0.
#[test]
fn r126_on_load_sees_the_time_and_the_turn_the_game_had_reached() {
    let mut game = Small::scripted(
        "r126_on_load",
        r#"
        fn on_load(id, ctx) {
            ctx.set_global("time", ctx.get_elapsed());
            ctx.set_global("turn", ctx.get_turn_number());
        }
    "#,
    );
    game.run(90);
    game.sim.state.turn_number = 12;
    let loaded = game.save_and_reload();
    assert_eq!(loaded.sim.globals()["time"].as_float().unwrap() as f32, loaded.sim.elapsed());
    assert!((loaded.sim.elapsed() - 1.5).abs() < 0.001, "{}", loaded.sim.elapsed());
    assert_eq!(loaded.global("turn"), "12");
}

/// `set_script` runs the new script's `on_start` one step later. A save made
/// between the two must not lose the call.
#[test]
fn r126_a_script_attached_just_before_the_save_still_starts() {
    let mut game = Small::scripted(
        "r126_attach",
        r#"
        fn on_update(id, ctx) {
            if ctx.has_global("made") { return; }
            ctx.set_global("made", true);
            ctx.set_script(ctx.spawn_entity("m", 5.0, 5.0, "made"), "made.rhai");
        }
    "#,
    );
    let made = r#"fn on_start(id, ctx) { ctx.add_global("starts", 1); }"#;
    std::fs::write(game.dir.join("made.rhai"), made).unwrap();
    game.step();
    assert_eq!(game.global("starts"), "", "not started yet");
    let mut loaded = game.save_and_reload();
    loaded.run(3);
    assert_eq!(loaded.global("starts"), "1.0");
}

#[test]
fn a_script_stopped_by_an_error_stays_stopped_until_its_file_changes() {
    let mut game = Small::scripted(
        "stopped",
        r#"fn on_update(id, ctx) { ctx.add_global("calls", 1); throw "broken"; }"#,
    );
    let calls = |g: &Small| g.global("calls");
    game.run(5);
    assert_eq!(calls(&game), "1.0", "called once, then stopped");

    let mut loaded = game.save_and_reload();
    loaded.run(5);
    assert_eq!(calls(&loaded), "1.0", "the same text would only fail again");

    let fixed = r#"fn on_update(id, ctx) { ctx.add_global("calls", 1); }"#;
    std::fs::write(game.dir.join("object.rhai"), fixed).unwrap();
    let mut loaded = game.save_and_reload();
    loaded.run(5);
    assert_eq!(calls(&loaded), "6.0", "a corrected script runs again");
}

/// A graph that adds one to the global "count" every step.
fn counting_graph() -> NodeGraph {
    let mut g = NodeGraph::default();
    let port = |g: &NodeGraph, node: NodeId, label: &str, dir: PortDir| {
        let ports = ports_for(&g.get(node).unwrap().kind);
        ports.iter().position(|p| p.label == label && p.dir == dir).expect(label)
    };
    let wire = |g: &mut NodeGraph, from: NodeId, out: &str, to: NodeId, input: &str| {
        let (o, i) = (port(g, from, out, PortDir::Out), port(g, to, input, PortDir::In));
        assert!(g.add_edge(from, o, to, i), "{out} -> {input}");
    };
    let update = g.add_node(NodeKind::OnUpdate, 0, 0);
    let get = g.add_node(NodeKind::GetGlobal { name: "count".into() }, 0, 0);
    let one = g.add_node(NodeKind::FloatLit { value: 1.0 }, 0, 0);
    let add = g.add_node(NodeKind::MathOp { op: bristlebit_sim::graph::MathOp::Add }, 0, 0);
    let set = g.add_node(NodeKind::SetGlobal { name: "count".into() }, 0, 0);
    wire(&mut g, update, "Out", set, "In");
    wire(&mut g, get, "Value", add, "A");
    wire(&mut g, one, "Value", add, "B");
    wire(&mut g, add, "Result", set, "Value");
    g
}

#[test]
fn r127_a_node_graph_still_runs_after_a_saved_game_is_loaded() {
    let mut game = Small::new("r127", |_, tile| tile.graph = Some(counting_graph()));
    game.run(4);
    assert_eq!(game.global("count"), "4.0");
    let mut loaded = game.save_and_reload();
    loaded.run(4);
    assert_eq!(loaded.global("count"), "8.0");
    let complaints: Vec<_> = loaded.logs.iter().filter(|l| l.contains("__script_")).collect();
    assert!(complaints.is_empty(), "{complaints:?}");
    // And again, from a save of the loaded game.
    let mut again = loaded.save_and_reload();
    again.run(2);
    assert_eq!(again.global("count"), "10.0");
}

/// The graph comes from the save, the script file from the disk: correcting a
/// script file reaches games that are already saved.
#[test]
fn r127_a_graph_with_a_script_file_keeps_both_and_reads_the_file_again() {
    let mut game = Small::new("r127_both", |dir, tile| {
        std::fs::write(dir.join("own.rhai"), r#"fn on_load(id, ctx) { }"#).unwrap();
        tile.graph = Some(counting_graph());
        tile.script = Some("own.rhai".into());
    });
    game.run(2);
    let newer = r#"fn on_load(id, ctx) { ctx.set_global("file", "read again"); }"#;
    std::fs::write(game.dir.join("own.rhai"), newer).unwrap();
    let mut loaded = game.save_and_reload();
    loaded.run(2);
    assert_eq!(
        (loaded.global("count"), loaded.global("file")),
        ("4.0".into(), "read again".into())
    );

    // A file that now defines the graph's own event is named, and the game
    // still loads.
    std::fs::write(game.dir.join("own.rhai"), "fn on_update(id, ctx) { }").unwrap();
    let mut loaded = game.save_and_reload();
    loaded.run(2);
    assert!(loaded.logs.iter().any(|l| l.contains("both define on_update")), "{:?}", loaded.logs);
}

#[test]
fn r139_loading_a_save_from_a_newer_version_leaves_the_game_running() {
    let mut game = Small::scripted(
        "r139",
        r#"fn on_update(id, ctx) {
            ctx.add_global("steps", 1);
            if ctx.get_global("steps") == 1.0 { ctx.load_game(ctx.get_persistent("save")); }
        }"#,
    );
    let file = game.dir.join("newer.sav").to_string_lossy().into_owned();
    let newer = SAVE_FORMAT_VERSION + 1;
    std::fs::write(&file, format!("(version: {newer}, something_new: true)")).unwrap();
    game.sim.state.persistent.insert("save".into(), file.into());
    for _ in 0..5 {
        assert!(game.step().pending_load.is_none());
    }
    assert_eq!(game.global("steps"), "5.0", "the game that was running carries on");
    let told: Vec<_> = game.logs.iter().filter(|l| l.contains("newer version")).collect();
    assert_eq!(told.len(), 1, "{:?}", game.logs);
}

// ── Step 1-6: saving in the middle of a tick ────────────────────────────

/// What `save_game("mid.sav")` wrote must be the game as it is once the tick
/// is over, whichever script asked for it. A game loaded from it then has to
/// go on like the one that was never saved.
fn check_save_made_by_a_script(mut kept: Small, pressed_later: &[&str]) {
    let file = kept.dir.join("mid.sav");
    let mut ticks = 0;
    while !file.exists() {
        kept.step();
        ticks += 1;
        assert!(ticks < 200, "nothing was saved: {:?}", kept.logs);
    }
    let written = std::fs::read_to_string(&file).unwrap();
    let save = SaveState::from_ron(&written).unwrap();
    let level = LevelData::load(&save.level_path).unwrap();
    let mode = kept.sim.gameplay_loop();
    let mut loaded = Small::begin(kept.dir.clone(), Simulation::from_save(level, save));
    loaded.sim.set_gameplay_loop(mode);
    assert_same_game(&kept.sim, &loaded.sim, "just loaded");
    for stretch in 1..=5 {
        for game in [&mut kept, &mut loaded] {
            game.step_with(pressed_later);
            game.run(COMPARE_EVERY);
        }
        assert_same_game(&kept.sim, &loaded.sim, &format!("stretch {stretch}"));
    }
}

/// `save_game` needs a full path here: a script's own is found from the folder
/// the program was started in.
fn saving_script(tag: &str, source: &str) -> String {
    let file = common::test_temp_dir().join(format!("save_and_continue_{tag}")).join("mid.sav");
    source.replace("SAVE", &format!("ctx.save_game({:?})", file.to_string_lossy()))
}

#[test]
fn r128_saving_during_a_turn_does_not_give_the_turn_back() {
    // An actor that saves in its third turn, and slides after every one.
    let source = r#"fn on_turn(id, ctx) {
        let n = ctx.add_global("turns", 1);
        ctx.set_position(id, ctx.get_x(id) + 1.0, 3.0);
        ctx.animate_move(id, ctx.get_x(id) + 1.0, 3.0, 0.1);
        if n == 3.0 { SAVE; }
        ctx.act(150.0);
    }
    fn on_update(id, ctx) { if ctx.is_animating(id) { ctx.add_global("sliding", 1); } }"#;
    let mut game = Small::new("r128_turn", |dir, tile| {
        std::fs::write(dir.join("object.rhai"), saving_script("r128_turn", source)).unwrap();
        tile.script = Some("object.rhai".into());
        tile.actor = Some(bristlebit_sim::level::ActorRecord::default());
    });
    game.sim.set_gameplay_loop(GameplayLoop::TurnBased);
    // The player only passes, or the object would never get a second turn.
    let player = game.sim.state.world.find_by_tag("player").unwrap();
    game.sim.state.scheduler.remove(player);
    check_save_made_by_a_script(game, &[]);
}

#[test]
fn a_save_made_during_a_collision_goes_on_as_if_never_saved() {
    let source = r#"
    fn on_update(id, ctx) { ctx.set_velocity(id, 0.0, 2.0); }
    fn on_collide(id, other, ctx) {
        ctx.set_position(id, 3, 1);
        if ctx.add_global("hits", 1) == 2.0 { SAVE; }
        ctx.start_timer("again", 0.5);
    }"#;
    let mut game = Small::new("r128_collide", |dir, tile| {
        std::fs::write(dir.join("object.rhai"), saving_script("r128_collide", source)).unwrap();
        tile.script = Some("object.rhai".into());
        tile.y = 1;
    });
    let player = game.sim.state.world.find_by_tag("player").unwrap();
    game.sim.state.world.transforms.get_mut(&player).unwrap().position = Vec2::new(3.0, 3.0);
    check_save_made_by_a_script(game, &[]);
}

/// Written before the turn order was made, a save from `on_start` opened as a
/// turn-based game in which nobody ever got a turn.
#[test]
fn a_save_made_in_on_start_has_the_turn_order() {
    let source = r#"fn on_start(id, ctx) { SAVE; }"#;
    let game = Small::scripted("on_start", &saving_script("on_start", source));
    assert!(!game.sim.state.scheduler.is_empty(), "the player has a turn");
    check_save_made_by_a_script(game, &[]);
}

#[test]
fn a_key_pressed_during_an_animation_is_kept_beside_the_game_and_not_saved() {
    let mut kept = Small::scripted("waiting_key", "");
    kept.sim.set_gameplay_loop(GameplayLoop::TurnBased);
    let player = kept.sim.state.world.find_by_tag("player").unwrap();
    let script = kept.dir.join("player.rhai").to_string_lossy().into_owned();
    std::fs::write(
        &script,
        r#"
        fn on_input(id, ctx) { if ctx.just_pressed("d") { ctx.submit(id, "step", []); } }
        fn on_turn(id, ctx) { if ctx.command_action() == "step" { ctx.add_global("steps", 1); } }
        "#,
    )
    .unwrap();
    kept.sim.state.world.add_script(player, bristlebit_sim::components::Script::new(&script));
    kept.sim.state.animations.insert(player, 10);
    // Loading compiles the script the player has just been given.
    let mut kept = kept.save_and_reload();
    kept.sim.set_gameplay_loop(GameplayLoop::TurnBased);
    kept.step_with(&["d"]);
    assert_eq!(kept.global("steps"), "", "it waits");
    let mut loaded = kept.save_and_reload();
    loaded.sim.set_gameplay_loop(GameplayLoop::TurnBased);
    // Step 1-7: a press nothing has been done with is not part of the game yet.
    // Another computer in the match would not have it either.
    assert_same_game(&kept.sim, &loaded.sim, "during the wait");
    kept.run(30);
    loaded.run(30);
    assert_eq!(kept.global("steps"), "1.0", "pressed once, seen once");
    assert_eq!(loaded.global("steps"), "", "the wait goes on, without the press");
}
