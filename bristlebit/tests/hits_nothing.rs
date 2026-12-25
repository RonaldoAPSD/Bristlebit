// tests/hits_nothing.rs — R210: a collider that hits nothing, which until level
// format 10 and save format 4 could not be said. An empty list of layers meant
// everything, and still does wherever a plain list is read: in scripts, and in
// older levels and saves.
//
// `fixtures/level_format_9` was written by the engine from before the change:
// a level in format 9, and a save in format 3 of the game begun in it.

use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::save::SAVE_FORMAT_VERSION;
use bristlebit_sim::simulation::{Simulation, TickInput};

const OLD: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/level_format_9");

fn only(names: &[&str]) -> CollisionMask {
    CollisionMask::Only(names.iter().map(|n| n.to_string()).collect())
}

/// The scripts of these tests, by file name.
#[derive(Clone)]
struct Scripts(Vec<(&'static str, String)>);

impl LevelSource for Scripts {
    fn exists(&self, path: &str) -> bool {
        self.read_to_string(path).is_ok()
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        let found = self.0.iter().find(|(name, _)| path.ends_with(name));
        found.map(|(_, text)| text.clone()).ok_or_else(|| format!("no file {path}"))
    }
}

/// The player starts at (1, 5) and walks to the right. A wall fills column 5
/// from top to bottom, and an object of the same shape fills column 9. Both are
/// solid. `player` and `object` are what those two hit.
fn corridor(player: CollisionMask, object: CollisionMask) -> LevelData {
    let mut level = LevelData::with_player(40, 10);
    level.move_player((1.0, 5.0));
    level.player_mut().unwrap().script = Some("walk.rhai".into());
    level.player_mut().unwrap().collider_mask = player;
    for y in 0..10 {
        let tile =
            |x, tag| TileRecord::new(x, y, 1, '#', Color::White, Color::Reset, true, false, tag);
        level.tiles.push(tile(5, "wall"));
        // Its script makes it an object of its own and not a part of the map.
        let mut door = ObjectRecord::from(tile(9, "door"));
        door.script = Some("idle.rhai".into());
        door.collider_mask = object.clone();
        level.objects.push(door);
    }
    level
}

fn begin(mut sim: Simulation, on_start: &str) -> Simulation {
    sim.set_level_source(Box::new(Scripts(vec![
        (
            "walk.rhai",
            format!("fn on_start(id, ctx) {{ {on_start} }} fn on_update(id, ctx) {{ ctx.set_velocity(id, 6.0, 0.0); }}"),
        ),
        ("idle.rhai", String::new()),
    ])));
    sim.set_gameplay_loop(GameplayLoop::RealTime);
    let logs = sim.on_start();
    assert!(logs.iter().all(|l| !l.text.contains("rror")), "{logs:#?}");
    sim
}

/// How far to the right the player is after three seconds.
fn walk(sim: &mut Simulation) -> f32 {
    for _ in 0..180 {
        let out = sim.tick(TickInput {
            input: &InputSnapshot::default(),
            mouse: MouseSnapshot::default(),
            gamepad: &GamepadSnapshot::default(),
            external_commands: &[],
        });
        assert!(out.logs.is_empty(), "{:#?}", out.logs);
    }
    let world = &sim.state.world;
    world.transforms[&world.find_by_tag("player").unwrap()].position.x
}

fn reached(player: CollisionMask, object: CollisionMask) -> f32 {
    walk(&mut begin(Simulation::new(corridor(player, object)), ""))
}

#[test]
fn r210_what_hits_nothing_goes_through_walls_and_objects() {
    use CollisionMask::Everything;
    let at_wall = reached(Everything, Everything);
    assert!(at_wall < 5.0, "the wall stops it: {at_wall}");
    // Without the wall it would reach the object, and that stops it as well.
    let mut level = corridor(Everything, Everything);
    level.tiles.retain(|t| t.tag != "wall");
    let at_object = walk(&mut begin(Simulation::new(level.clone()), ""));
    assert!((5.0..9.0).contains(&at_object), "{at_object}");

    let free = reached(only(&[]), Everything);
    assert!(free > 15.0, "through both: {free}");
    // It takes two: an object that hits nothing is not hit either.
    for t in level.objects.iter_mut().filter(|o| o.driven_by().is_none()) {
        t.collider_mask = only(&[]);
    }
    let free = walk(&mut begin(Simulation::new(level), ""));
    assert!(free > 15.0, "{free}");
}

#[test]
fn r210_a_level_remembers_what_hits_nothing() {
    let mut level = corridor(only(&[]), only(&[]));
    level.bake_tilemap();
    let text = level.to_ron().unwrap();
    assert!(text.contains(r#"collider_mask: "nothing""#), "{text}");
    let mut back = LevelData::from_ron("x.level", &text).unwrap();
    assert_eq!(back.player().unwrap().collider_mask, only(&[]));
    assert!(back.objects.iter().all(|t| t.collider_mask == only(&[])));
    assert_eq!(back.to_ron().unwrap(), text);
    assert!(walk(&mut begin(Simulation::new(back.clone()), "")) > 15.0);

    // The other two kinds, too. A list of every layer stays a list.
    for mask in [CollisionMask::Everything, only(&["solid"]), only(&["a", "b"])] {
        back.player_mut().unwrap().collider_mask = mask.clone();
        let again = LevelData::from_ron("x.level", &back.to_ron().unwrap()).unwrap();
        assert_eq!(again.player().unwrap().collider_mask, mask);
    }
}

#[test]
fn r210_a_saved_game_remembers_what_hits_nothing() {
    let level = corridor(only(&[]), CollisionMask::Everything);
    let sim = begin(Simulation::new(level.clone()), "");
    let text = sim.save().to_ron().unwrap();
    let save = SaveState::from_ron(&text).unwrap();
    assert_eq!(save.version, SAVE_FORMAT_VERSION);
    let mut loaded = begin(Simulation::from_save(level, save), "");
    let player = loaded.state.world.find_by_tag("player").unwrap();
    assert_eq!(*loaded.state.world.colliders[&player].mask(), only(&[]));
    assert!(walk(&mut loaded) > 15.0);
}

/// An empty list becomes everything, and any other list only what it names.
#[test]
fn r210_a_level_and_a_save_from_before_open_unchanged() {
    let file = format!("{OLD}/masks.level");
    let text = std::fs::read_to_string(&file).unwrap();
    assert!(text.contains("version: 9,"), "this test is about an older level");
    let level = LevelData::load(&file).unwrap();
    // The last object is the player.
    let masks: Vec<_> = level.objects.iter().take(3).map(|t| t.collider_mask.clone()).collect();
    let expected = [CollisionMask::Everything, only(&["pickup"]), only(&["solid"])];
    assert_eq!(masks, expected);
    assert_eq!(level.player().unwrap().collider_mask, only(&["solid", "enemy"]));
    let again = LevelData::from_ron("x.level", &level.to_ron().unwrap()).unwrap();
    assert_eq!(
        again.player().unwrap().collider_mask,
        level.player().unwrap().collider_mask.clone()
    );
    let empty = r#"(name: "x", width: 4, height: 4, tiles: [], player: (collider_mask: []))"#;
    let empty = LevelData::from_ron("x.level", empty).unwrap();
    assert_eq!(empty.player().unwrap().collider_mask, CollisionMask::Everything);

    let save = SaveState::load(&format!("{OLD}/save.ron")).unwrap();
    assert_eq!(save.version, 3, "and about an older save");
    let sim = Simulation::from_save(level, save);
    let world = &sim.state.world;
    let mask = |tag| world.colliders[&world.find_by_tag(tag).unwrap()].mask().clone();
    assert_eq!([mask("sign"), mask("rat"), mask("gold")], expected);
    assert_eq!(mask("player"), only(&["solid", "enemy"]));
    assert_eq!(sim.save().version, SAVE_FORMAT_VERSION, "saved again, it is one of today's");
}

/// A word that is neither must not quietly turn into everything.
#[test]
fn r210_a_level_with_another_word_is_an_error() {
    let level = |mask: &str| {
        let text = format!(
            "(name: \"x\", width: 4, height: 4, tiles: [], player: (collider_mask: {mask}))"
        );
        LevelData::from_ron("x.level", &text).map(|l| l.player().unwrap().collider_mask.clone())
    };
    assert_eq!(level(r#""everything""#), Ok(CollisionMask::Everything));
    assert_eq!(level(r#""nothing""#), Ok(only(&[])));
    assert_eq!(level(r#"["nothing"]"#), Ok(only(&["nothing"])), "a layer may be called that");
    for wrong in [r#""nothin""#, "Nothing", "None", "3"] {
        assert!(level(wrong).is_err(), "{wrong}");
    }
    let error = level(r#""nothin""#).unwrap_err();
    assert!(error.contains("nothin") && error.contains("everything"), "{error}");
}

/// What scripts could do before is the same, and there are two new calls.
#[test]
fn r210_scripts_can_make_an_object_hit_nothing_and_ask() {
    let run = |on_start: &str| {
        let mut sim =
            begin(Simulation::new(corridor(CollisionMask::Everything, only(&[]))), on_start);
        let x = walk(&mut sim);
        (x, sim)
    };
    let (x, sim) = run(r#"ctx.set_global("before", ctx.collider_hits_nothing(id));
           ctx.set_global("door", ctx.collider_hits_nothing(ctx.find_by_tag("door")));
           ctx.set_global("nobody", ctx.collider_hits_nothing(9999));
           ctx.set_global("list", ctx.get_collider_mask(ctx.find_by_tag("door")).len());
           ctx.set_collider_hits_nothing(9999);
           ctx.set_collider_hits_nothing(id);"#);
    assert!(x > 15.0, "{x}");
    let global = |key: &str| sim.globals()[key].to_string();
    assert_eq!(
        [global("before"), global("door"), global("nobody"), global("list")],
        ["false", "true", "false", "0"]
    );
    // An empty list still means everything, also right after the new call.
    let (x, _) = run("ctx.set_collider_hits_nothing(id); ctx.set_collider_mask(id, []);");
    assert!(x < 5.0, "{x}");
    // So it does for a ray and a path. They ask what is on a layer, and not
    // what that hits, so they still find the door.
    let (_, sim) = run(r#"ctx.set_global("wall", ctx.raycast(1.5, 5.5, 8.0, 5.5, []).len());
           ctx.set_global("door", ctx.raycast(7.5, 5.5, 12.0, 5.5, []).len());
           ctx.set_global("path", ctx.get_path(1.0, 5.0, 7.0, 5.0, []).len());
           ctx.set_global("open", ctx.get_path(1.0, 5.0, 7.0, 5.0, ["water"]).len());"#);
    let global = |key: &str| sim.globals()[key].to_string();
    assert_eq!([global("wall"), global("door")], ["3", "3"]);
    // Straight on it is 6 steps. The wall sends it around the end of itself.
    assert_eq!(global("path"), "16");
    assert_eq!(global("open"), "6");
}
