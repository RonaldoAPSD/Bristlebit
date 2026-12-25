// tests/spawn_points.rs — Step 9-4 (docs/bristlebit-master-plan.md §5.8):
// positional continuity and structured state. A level transition can name
// the spawn point the next level is entered at — `ctx.load_level(path,
// name)` from a script, or an exit tile whose target is `"path#name"` — and
// a party roster / inventory kept as nested maps and arrays in `persistent`
// survives a save file.

mod common;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::save::SaveState;
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, TickInput, TickOutput};

/// A `LevelSource` that knows one level, "town.level".
struct Town(LevelData);

impl LevelSource for Town {
    fn exists(&self, path: &str) -> bool {
        path == "town.level"
    }
    /// The levels' scripts are real files.
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        FsLevelSource.read_to_string(path)
    }
    fn load_level(&self, path: &str) -> Result<LevelData, String> {
        if path == "town.level" {
            Ok(self.0.clone())
        } else {
            Err(format!("no such level '{path}'"))
        }
    }
}

/// The town: the player normally starts at (2, 2); the inn's door is at
/// (15, 7).
fn town() -> LevelData {
    let mut data = LevelData::with_player(20, 10);
    data.move_player((2.0, 2.0));
    data.add_spawn("inn_door", (15.0, 7.0));
    data
}

/// A level whose player script runs `body` every update.
fn scripted_level(tag: &str, body: &str) -> LevelData {
    let path = common::test_temp_dir().join(format!("spawn_points_{tag}.rhai"));
    std::fs::write(&path, format!("fn on_update(id, ctx) {{ {body} }}")).unwrap();
    let mut data = LevelData::with_player(20, 10);
    data.player_mut().unwrap().script = Some(path.to_string_lossy().into_owned());
    data
}

fn step(sim: &mut Simulation) -> TickOutput {
    sim.tick(TickInput {
        input: &InputSnapshot::default(),
        mouse: MouseSnapshot::default(),
        gamepad: &GamepadSnapshot::default(),
        external_commands: &[],
    })
}

/// Starts `level` and returns where its player is, plus its start logs.
fn enter(level: LevelData) -> (Vec2, Vec<LogEntry>) {
    let mut sim = Simulation::new(level);
    sim.set_level_source(Box::new(FsLevelSource));
    let logs = sim.on_start();
    let player = sim.state.world.find_by_tag("player").expect("player spawned");
    (sim.state.world.get_global_position(player), logs)
}

/// Runs `level`'s script for one step and returns the level it asked for.
fn transition_from(level: LevelData) -> LevelData {
    let mut sim = Simulation::new(level);
    sim.set_level_source(Box::new(Town(town())));
    sim.on_start();
    let out = step(&mut sim);
    out.pending_level.expect("the transition loaded the town")
}

#[test]
fn load_level_with_a_spawn_name_enters_at_that_spawn() {
    let next =
        transition_from(scripted_level("named", r#"ctx.load_level("town.level", "inn_door");"#));
    assert_eq!(next.entry_spawn.as_deref(), Some("inn_door"));
    let (at, logs) = enter(next);
    assert_eq!(at, Vec2::new(15.0, 7.0));
    assert!(logs.iter().all(|l| l.level != LogLevel::Warning), "{logs:?}");
}

#[test]
fn load_level_without_a_spawn_name_enters_at_the_player_spawn() {
    let next = transition_from(scripted_level("plain", r#"ctx.load_level("town.level");"#));
    assert_eq!(next.entry_spawn, None);
    assert_eq!(enter(next).0, Vec2::new(2.0, 2.0));
}

#[test]
fn an_unknown_spawn_name_warns_and_falls_back_to_the_player_spawn() {
    let next =
        transition_from(scripted_level("missing", r#"ctx.load_level("town.level", "cellar");"#));
    let (at, logs) = enter(next);
    assert_eq!(at, Vec2::new(2.0, 2.0));
    assert!(
        logs.iter().any(|l| l.level == LogLevel::Warning && l.text.contains("cellar")),
        "{logs:?}"
    );
}

#[test]
fn an_exit_tile_can_name_the_spawn_it_leads_to() {
    // The player starts standing on an exit to "town.level#inn_door".
    let mut data = LevelData::with_player(10, 10);
    let mut exit = ObjectRecord::from(TileRecord::new(
        5,
        5,
        1,
        '>',
        Color::Cyan,
        Color::Reset,
        false,
        true,
        "door",
    ));
    exit.next_level = Some("town.level#inn_door".to_string());
    data.objects.push(exit);
    data.move_player((5.0, 5.0));

    let mut sim = Simulation::new(data);
    sim.set_level_source(Box::new(Town(town())));
    sim.on_start();
    let out = step(&mut sim);
    let next = out.pending_level.expect("the exit resolved \"town.level\" without its #suffix");
    assert_eq!(enter(next).0, Vec2::new(15.0, 7.0));
}

/// Until level format 10 the player's start was a spawn called "player". Exits
/// and scripts still go there by that name, into old levels and new ones.
#[test]
fn player_still_names_the_place_where_the_player_starts() {
    let old = "(version: 10, name: \"Town\", width: 20, height: 10, tiles: [], \
               spawns: { \"player\": (2.5, 30.0), \"inn_door\": (15.0, 7.0) })";
    let old = LevelData::from_ron("town.level", old).unwrap();
    // Not in a whole cell, and outside the level: it starts exactly there.
    for (town, at) in [(old, Vec2::new(2.5, 30.0)), (town(), Vec2::new(2.0, 2.0))] {
        let arrive = |mut from: LevelData, body: Option<&str>| {
            if let Some(body) = body {
                from = scripted_level("to_player", body);
            }
            let mut sim = Simulation::new(from);
            sim.set_level_source(Box::new(Town(town.clone())));
            sim.on_start();
            let next = step(&mut sim).pending_level.expect("the town loads");
            assert_eq!(next.entry_spawn.as_deref(), Some("player"));
            let (place, logs) = enter(next);
            assert!(logs.iter().all(|l| l.level != LogLevel::Warning), "{logs:?}");
            place
        };
        let mut door = LevelData::with_player(5, 5);
        let mut exit = ObjectRecord::new(1.0, 1.0, 1);
        (exit.trigger, exit.next_level) = (true, Some("town.level#player".into()));
        door.objects.push(exit);
        assert_eq!(arrive(door.clone(), None), at, "through an exit");
        assert_eq!(arrive(door, Some(r#"ctx.load_level("town.level", "player");"#)), at);
    }
}

#[test]
fn get_spawn_point_sees_every_spawn_including_the_players() {
    let mut level = scripted_level(
        "lookup",
        r#"let d = ctx.get_spawn_point("inn_door"); let p = ctx.get_spawn_point("player");
           ctx.set_global("dx", d[0]); ctx.set_global("px", p[0]);"#,
    );
    level.move_player((3.0, 4.0));
    level.add_spawn("inn_door", (15.0, 7.0));
    let mut sim = Simulation::new(level);
    sim.set_level_source(Box::new(FsLevelSource));
    sim.on_start();
    step(&mut sim);
    let g = |k: &str| sim.globals().get(k).and_then(|d| d.as_float().ok());
    assert_eq!((g("dx"), g("px")), (Some(15.0), Some(3.0)));
}

#[test]
fn a_level_saved_with_spawns_round_trips_through_its_file() {
    let path = common::test_temp_dir().join("spawn_points_round_trip.level");
    let path = path.to_string_lossy().into_owned();
    town().save(&path).unwrap();
    let back = LevelData::load(&path).unwrap();
    assert_eq!(back.spawns, town().spawns);
    assert_eq!(back.version, bristlebit_sim::level::LEVEL_FORMAT_VERSION);
}

#[test]
fn a_nested_party_roster_in_persistent_survives_a_save_file() {
    // A roster (array of maps, one holding an array) and an inventory (map
    // of ints) — the RPG demo's structured state, without a new type.
    let script = r#"
        if ctx.has_persistent("party") { return; }
        let party = [
            #{ name: "Ash", level: 5, hp: 21.5, moves: ["Tackle", "Ember"] },
            #{ name: "Misty", level: 4, hp: 18.0, moves: [] },
        ];
        ctx.set_persistent("party", party);
        ctx.set_persistent("bag", #{ potion: 3, rope: 1 });
    "#;
    let mut sim = Simulation::new(scripted_level("roster", script));
    sim.set_level_source(Box::new(FsLevelSource));
    sim.on_start();
    step(&mut sim);
    assert!(sim.state.persistent.contains_key("party"), "the script stored its roster");

    let save = sim.save();
    let file =
        common::test_temp_dir().join("spawn_points_roster.sav").to_string_lossy().into_owned();
    save.save(&file).unwrap();
    let back = SaveState::load(&file).unwrap().state.persistent;

    let party = back["party"].clone().into_array().expect("still an array");
    assert_eq!(party.len(), 2);
    let ash = party[0].clone().cast::<rhai::Map>();
    assert_eq!(ash["name"].clone().into_string().unwrap(), "Ash");
    assert_eq!(ash["level"].as_int().unwrap(), 5);
    assert_eq!(ash["hp"].as_float().unwrap(), 21.5);
    let moves = ash["moves"].clone().into_array().unwrap();
    assert_eq!(moves.iter().map(|m| m.to_string()).collect::<Vec<_>>(), ["Tackle", "Ember"]);
    assert!(party[1].clone().cast::<rhai::Map>()["moves"].clone().into_array().unwrap().is_empty());
    let bag = back["bag"].clone().cast::<rhai::Map>();
    assert_eq!((bag["potion"].as_int().unwrap(), bag["rope"].as_int().unwrap()), (3, 1));
    // And it reads back exactly as written, byte for byte.
    assert_eq!(format!("{:?}", back), format!("{:?}", sim.state.persistent));
}
