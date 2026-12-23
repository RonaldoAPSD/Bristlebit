// tests/two_players.rs — Step 9.6-1 (docs/bristlebit-master-plan.md §5.8.6):
// two local players. The Player is player 0's commander; `on_start` spawns a
// second commander and hands it to player 1 (`set_controller`). Under
// `TurnModel::Alternating` they take turns: a command without `act()` keeps
// the turn, "end" calls it. Also: an AI commander holding its turn
// (`hold_turn`), the getters, a level-authored player-1 actor, and saves.

mod common;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::components::Controller;
use bristlebit_sim::level::ActorRecord;
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, StepInput};
use std::collections::{BTreeMap, BTreeSet};

/// Both commanders run this. M moves (keeps the turn), E ends it. Each
/// records which player last gave a command.
const COMMANDER: &str = r#"
fn on_start(id, ctx) {
    if ctx.has_tag(id, "player") {
        let blue = ctx.spawn_entity("B", 9.0, 5.0, "blue");
        ctx.set_script(blue, "commander.rhai");
        ctx.make_actor(blue, 100);
        ctx.set_controller(blue, "player", 1);
    }
}
fn on_input(id, ctx) {
    if ctx.just_pressed("m") { ctx.submit(id, "move", []); }
    if ctx.just_pressed("e") { ctx.submit(id, "end", []); }
}
fn on_turn(id, ctx) {
    let slot = ctx.get_player_slot(id);
    if ctx.command_action() == "move" {
        ctx.set_global("last", slot);
        let _n = ctx.add_global("moves_" + slot, 1);
    }
    if ctx.command_action() == "end" {
        ctx.set_global("last", slot);
        ctx.act(100.0);
    }
}
"#;

/// The Player's commander against a computer commander that moves "one
/// unit" per step for three steps (`hold_turn`), then ends its turn.
const VS_AI: &str = r#"
fn on_start(id, ctx) {
    let blue = ctx.spawn_entity("B", 9.0, 5.0, "blue");
    ctx.set_script(blue, "ai.rhai");
    ctx.make_actor(blue, 100);
    ctx.set_global("blue", blue);
}
fn on_input(id, ctx) { if ctx.just_pressed("e") { ctx.submit(id, "end", []); } }
fn on_turn(id, ctx) { if ctx.command_action() == "end" { ctx.act(100.0); } }
"#;
const AI: &str = r#"
fn on_turn(id, ctx) {
    let n = ctx.add_global("ai_moves", 1);
    if n % 3 != 0 { ctx.hold_turn(); }
}
"#;

struct H {
    sim: Simulation,
    world: World,
    persistent: BTreeMap<String, rhai::Dynamic>,
    logs: Vec<LogEntry>,
}

fn project(tag: &str, scripts: &[(&str, &str)], player_script: &str, ai_turns: u32) -> H {
    let dir = common::test_temp_dir().join(format!("two_players_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for (name, text) in scripts {
        std::fs::write(dir.join(name), text).unwrap();
    }
    let mut data = LevelData::empty(20, 10);
    data.tiles.clear();
    data.seed = 7;
    data.path = dir.join("level.level").to_string_lossy().into_owned();
    data.player.script = Some(player_script.to_string());
    load(data, ai_turns)
}

fn load(data: LevelData, ai_turns: u32) -> H {
    let mut sim = Simulation::new(data);
    sim.set_level_source(Box::new(FsLevelSource));
    sim.set_ai_turns_per_step(ai_turns);
    let mut world = World::new();
    let mut persistent = BTreeMap::new();
    let logs = sim.on_start(&mut world, 40, 20, &mut persistent);
    let mut h = H { sim, world, persistent, logs };
    h.step(None); // set_script lands a step late
    h
}

impl H {
    fn step(&mut self, key: Option<&str>) {
        let keys: BTreeSet<String> = key.map(|k| [k.to_string()].into()).unwrap_or_default();
        let input = InputSnapshot { held: keys.clone(), pressed: keys };
        let out = self.sim.step(
            &mut self.world,
            StepInput {
                input: &input,
                mouse: MouseSnapshot::default(),
                gamepad: &GamepadSnapshot::default(),
                external_commands: &[],
                animating: &[],
                camera_origin: Vec2::ZERO,
                sim_dt: 1.0 / 60.0,
                elapsed: 0.0,
                viewport_w: 40,
                viewport_h: 20,
            },
            &mut self.persistent,
        );
        self.logs.extend(out.logs);
    }

    /// A key press, then a quiet step.
    fn press(&mut self, key: &str) {
        self.step(Some(key));
        self.step(None);
    }

    fn num(&self, key: &str) -> i64 {
        let v = self.sim.globals().get(key).cloned().unwrap_or(rhai::Dynamic::UNIT);
        v.as_int().ok().or(v.as_float().ok().map(|f| f as i64)).unwrap_or(-99)
    }

    fn tagged(&self, tag: &str) -> EntityId {
        self.world.find_by_tag(tag).unwrap_or_else(|| panic!("no {tag}"))
    }

    fn problems(&self) -> Vec<String> {
        self.logs.iter().filter(|l| l.level != LogLevel::Info).map(|l| l.text.clone()).collect()
    }
}

#[test]
fn two_local_commanders_alternate_and_a_move_keeps_the_turn() {
    let mut h = project("alternate", &[("commander.rhai", COMMANDER)], "commander.rhai", 256);
    let blue = h.tagged("blue");
    assert_eq!(h.world.actors[&blue].controller, Controller::Local(1));

    // Player 0 moves twice: still player 0's turn.
    h.press("m");
    h.press("m");
    assert_eq!((h.num("moves_0"), h.num("moves_1")), (2, -99));
    assert_eq!(h.num("last"), 0);
    // E ends it: the same keys now drive player 1.
    h.press("e");
    h.press("m");
    assert_eq!((h.num("moves_0"), h.num("moves_1")), (2, 1));
    assert_eq!(h.num("last"), 1);
    h.press("e");
    h.press("m");
    assert_eq!(h.num("moves_0"), 3, "back to player 0");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn an_ai_commander_holds_its_turn_one_move_per_step() {
    let mut h = project("hold", &[("vs.rhai", VS_AI), ("ai.rhai", AI)], "vs.rhai", 256);
    // The Player goes first; ending the turn hands it to the computer, which
    // answers in the same step (ai_turns_per_step) — but only one move: even
    // with 256 AI turns allowed per step, a held turn is one move a step.
    h.step(Some("e"));
    assert_eq!(h.num("ai_moves"), 1);
    h.step(None);
    assert_eq!(h.num("ai_moves"), 2);
    h.step(None);
    assert_eq!(h.num("ai_moves"), 3, "the third move ends the computer's turn");
    for _ in 0..5 {
        h.step(None);
    }
    assert_eq!(h.num("ai_moves"), 3, "then it waits for the player");
    h.step(Some("e"));
    h.step(None);
    assert!(h.num("ai_moves") >= 4, "the player ended the turn again");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn the_getters_name_each_controller_and_bad_requests_warn() {
    const PROBE: &str = r#"
    fn on_start(id, ctx) {
        let a = ctx.spawn_entity("a", 3.0, 3.0, "a");
        ctx.make_actor(a, 100);
        let b = ctx.spawn_entity("b", 4.0, 3.0, "b");
        ctx.make_actor(b, 100);
        ctx.set_controller(b, "player", 1);
        let c = ctx.spawn_entity("c", 5.0, 3.0, "c");     // not an actor
        ctx.set_controller(c, "player", 1);
        ctx.set_controller(a, "wizard", 0);               // unknown kind
        ctx.set_controller(a, "player", 9);               // out of range
        ctx.set_global("a", a);
        ctx.set_global("b", b);
        ctx.set_global("c", c);
    }
    fn on_update(id, ctx) {
        if ctx.has_global("read") { return; }
        ctx.set_global("read", true);
        let a = ctx.get_global("a");
        let b = ctx.get_global("b");
        let c = ctx.get_global("c");
        ctx.set_global("kinds", ctx.get_controller(id) + "," + ctx.get_controller(a) + ","
            + ctx.get_controller(b) + "," + ctx.get_controller(c));
        ctx.set_global("slots", ctx.get_player_slot(id) + "," + ctx.get_player_slot(a) + ","
            + ctx.get_player_slot(b) + "," + ctx.get_player_slot(c));
    }
    "#;
    let mut h = project("getters", &[("probe.rhai", PROBE)], "probe.rhai", 1);
    h.step(None);
    let s = |k: &str| h.sim.globals().get(k).map(|v| v.to_string()).unwrap_or_default();
    assert_eq!(s("kinds"), "player,ai,player,");
    assert_eq!(s("slots"), "0,-1,1,-1");
    let warns = h.problems();
    assert_eq!(warns.len(), 2, "{warns:#?}");
    assert!(warns[0].contains("unknown controller 'wizard'"));
    assert!(warns[1].contains("out of range"));
    let c = h.tagged("c");
    assert!(!h.world.actors.contains_key(&c), "set_controller doesn't make an actor");
}

#[test]
fn a_level_tile_can_be_player_ones_commander() {
    // The same game as the first test, but blue is painted in the level
    // with "driven by: player 1" (`ActorRecord::player`), not spawned.
    const PAINTED: &str = r#"
    fn on_input(id, ctx) {
        if ctx.just_pressed("m") { ctx.submit(id, "move", []); }
        if ctx.just_pressed("e") { ctx.submit(id, "end", []); }
    }
    fn on_turn(id, ctx) {
        let slot = ctx.get_player_slot(id);
        if ctx.command_action() == "move" { let _n = ctx.add_global("moves_" + slot, 1); }
        if ctx.command_action() == "end" { ctx.act(100.0); }
    }
    "#;
    let dir = common::test_temp_dir().join("two_players_painted");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("cmd.rhai"), PAINTED).unwrap();
    let mut data = LevelData::empty(20, 10);
    data.tiles.clear();
    data.path = dir.join("level.level").to_string_lossy().into_owned();
    data.player.script = Some("cmd.rhai".to_string());
    let mut blue = TileRecord::new(9, 5, 1, 'B', Color::Blue, Color::Reset, false, false, "blue");
    blue.script = Some("cmd.rhai".to_string());
    blue.actor = Some(ActorRecord { player: Some(1), ..ActorRecord::default() });
    data.tiles.push(blue);

    // The field survives a save of the level file, and an older level
    // without it still reads as the computer's.
    let text = ron::ser::to_string(&data).unwrap();
    assert!(text.contains("player:Some(1)"), "{text}");
    let old: ActorRecord = ron::de::from_str("(speed: 100)").unwrap();
    assert_eq!(old.player, None);

    let mut h = load(data, 1);
    let blue = h.tagged("blue");
    assert_eq!(h.world.actors[&blue].controller, Controller::Local(1));
    h.press("e");
    h.press("m");
    assert_eq!(h.num("moves_1"), 1, "player 1 has the turn after player 0 ends");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn a_save_keeps_who_drives_each_commander() {
    let mut h = project("save", &[("commander.rhai", COMMANDER)], "commander.rhai", 256);
    h.press("e"); // player 1's turn now
    let blue = h.tagged("blue");
    let saved = ron::ser::to_string(&h.world).unwrap();
    let world: World = ron::de::from_str(&saved).unwrap();
    assert_eq!(world.actors[&blue].controller, Controller::Local(1));
    let player = world.find_by_tag("player").unwrap();
    assert_eq!(world.actors[&player].controller, Controller::Local(0));
}
