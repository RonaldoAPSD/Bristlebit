// tests/tactics_demo.rs — Step 9.6-4 (docs/ember2d-master-plan.md §5.8.6):
// Ember Front, the tactics demo (`demos/tactics/`), played headlessly by
// ORDERS — the commands a commander submits (`move`, `build`, `end`), fed in
// as external commands, exactly as Phase 10 will feed a remote player's.
// The rules are checked on small boards built here with the demo's own
// scripts and tileset; the shipped map is checked to load and play.

mod common;

use ember2d::level_source::FsLevelSource;
use ember2d::prelude::*;
use ember2d_sim::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use ember2d_sim::level::{ActorRecord, TileRecord};
use ember2d_sim::scripting::{LogEntry, LogLevel};
use ember2d_sim::simulation::{Simulation, StepInput};
use ember2d_sim::tileset::SpriteRef;
use std::collections::BTreeMap;

const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/tactics");

struct H {
    sim: Simulation,
    world: World,
    persistent: BTreeMap<String, rhai::Dynamic>,
    logs: Vec<LogEntry>,
    frame: u32,
}

fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
    std::fs::create_dir_all(to).unwrap();
    for e in std::fs::read_dir(from).unwrap().flatten() {
        let p = e.path();
        if p.is_dir() {
            copy_dir(&p, &to.join(e.file_name()));
        } else {
            std::fs::copy(&p, to.join(e.file_name())).unwrap();
        }
    }
}

/// A project dir with the demo's scripts and tileset, fog switched off
/// (so every unit is visible to the rules' fog check) unless `fog` — the
/// choice is handed in as the persistent "fog", as the title screen does.
fn project(tag: &str, fog: bool) -> std::path::PathBuf {
    let dir = common::test_temp_dir().join(format!("tactics_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&std::path::Path::new(DEMO).join("scripts"), &dir.join("scripts"));
    copy_dir(&std::path::Path::new(DEMO).join("assets"), &dir.join("assets"));
    // The title screen hands the game its options as persistent values.
    std::fs::write(dir.join("fog"), if fog { "on" } else { "off" }).unwrap();
    dir
}

/// A board from rows of terrain (`.` plain, `%` forest, `n` neutral city,
/// `b`/`r` owned cities, `P`/`Q` factories, `H`/`K` HQs) and units.
fn board(dir: &std::path::Path, rows: &[&str], units: &[(i32, i32, &str)]) -> LevelData {
    let (w, h) = (rows[0].len(), rows.len());
    let mut data = LevelData::empty(w, h);
    data.tiles.clear();
    for (y, row) in rows.iter().enumerate() {
        for (x, c) in row.chars().enumerate() {
            let (x, y) = (x as i32, y as i32);
            let tag = if c == '%' { "forest" } else { "plain" };
            data.tiles.push(TileRecord::new(
                x,
                y,
                0,
                c,
                Color::White,
                Color::Reset,
                false,
                false,
                tag,
            ));
            let b = match c {
                'n' => Some(("city", "neutral_city")),
                'b' => Some(("city_blue", "blue_city")),
                'r' => Some(("city_red", "red_city")),
                'P' => Some(("factory_blue", "blue_factory")),
                'Q' => Some(("factory_red", "red_factory")),
                'H' => Some(("hq_blue", "blue_hq")),
                'K' => Some(("hq_red", "red_hq")),
                _ => None,
            };
            if let Some((tag, region)) = b {
                let mut t =
                    TileRecord::new(x, y, 1, 'B', Color::White, Color::Reset, false, false, tag);
                t.sprite = Some(SpriteRef::new("battle", region));
                data.tiles.push(t);
            }
        }
    }
    for &(x, y, tag) in units {
        let mut t = TileRecord::new(x, y, 2, 'u', Color::White, Color::Reset, false, false, tag);
        t.sprite = Some(SpriteRef::new("battle", tag));
        data.tiles.push(t);
    }
    let mut d = TileRecord::new(0, 0, 2, ' ', Color::White, Color::Reset, false, false, "director");
    d.script = Some("scripts/game.rhai".into());
    data.tiles.push(d);
    let mut r = TileRecord::new(
        w as i32 - 1,
        0,
        2,
        ' ',
        Color::White,
        Color::Reset,
        false,
        false,
        "red_cmd",
    );
    r.script = Some("scripts/commander.rhai".into());
    r.actor = Some(ActorRecord { player: Some(1), physics: false, ..ActorRecord::default() });
    data.tiles.push(r);
    data.player.script = Some("scripts/commander.rhai".into());
    data.player.tag = "player".into();
    data.spawns.insert("player".into(), (0.0, h as f32 - 1.0));
    data.path = dir.join("board.level").to_string_lossy().into_owned();
    data
}

impl H {
    fn load(data: LevelData) -> Self {
        let fog = std::path::Path::new(&data.path).with_file_name("fog");
        let fog = std::fs::read_to_string(fog).map(|s| s == "on").unwrap_or(true);
        let mut sim = Simulation::new(data);
        sim.set_level_source(Box::new(FsLevelSource));
        let mut world = World::new();
        let mut persistent = BTreeMap::new();
        persistent.insert("fog".to_string(), rhai::Dynamic::from(fog));
        let logs = sim.on_start(&mut world, 89, 26, &mut persistent);
        let mut h = H { sim, world, persistent, logs, frame: 0 };
        h.run(3);
        h
    }

    fn step(&mut self, cmds: &[Command]) {
        let input = InputSnapshot::default();
        let out = self.sim.step(
            &mut self.world,
            StepInput {
                input: &input,
                mouse: MouseSnapshot::default(),
                gamepad: &GamepadSnapshot::default(),
                external_commands: cmds,
                animating: &[],
                camera_origin: Vec2::ZERO,
                sim_dt: 1.0 / 60.0,
                elapsed: self.frame as f32 / 60.0,
                viewport_w: 89,
                viewport_h: 26,
            },
            &mut self.persistent,
        );
        self.frame += 1;
        self.logs.extend(out.logs);
    }

    fn run(&mut self, n: usize) {
        for _ in 0..n {
            self.step(&[]);
        }
    }

    fn commander(&self, side: &str) -> EntityId {
        let tag = if side == "blue" { "player" } else { "red_cmd" };
        self.world.find_by_tag(tag).unwrap()
    }

    /// Submit an order as `side`'s commander, then let it play out.
    fn order(&mut self, side: &str, action: &str, params: &[f64]) {
        let actor = self.commander(side);
        let c = Command { actor, action: action.into(), params: params.to_vec(), cost: None };
        self.step(&[c]);
        self.run(60);
    }

    fn unit_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.world.tags.iter().find_map(|(&id, t)| {
            let p = self.world.get_global_position(id);
            (t.name == "unit" && (p.x.round() as i32, p.y.round() as i32) == (x, y)).then_some(id)
        })
    }

    fn var(&self, id: EntityId, key: &str) -> rhai::Dynamic {
        self.world.vars[&id].values.get(key).cloned().unwrap_or(rhai::Dynamic::UNIT)
    }

    fn hp(&self, id: EntityId) -> i64 {
        let v = self.var(id, "hp");
        v.as_int().unwrap_or_else(|_| v.as_float().unwrap() as i64)
    }

    fn g(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_default()
    }

    fn num(&self, key: &str) -> i64 {
        let v = self.sim.globals().get(key).cloned().unwrap_or(rhai::Dynamic::UNIT);
        v.as_int().ok().or(v.as_float().ok().map(|f| f as i64)).unwrap_or(-1)
    }

    fn units(&self) -> usize {
        self.world.tags.values().filter(|t| t.name == "unit").count()
    }

    fn clean(&self) {
        let bad: Vec<_> = self
            .logs
            .iter()
            .filter(|l| l.level != LogLevel::Info)
            .map(|l| l.text.clone())
            .collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

fn mv(
    h: &mut H,
    side: &str,
    from: (i32, i32),
    to: (i32, i32),
    act: i64,
    target: Option<(i32, i32)>,
) {
    let u = h.unit_at(from.0, from.1).expect("a unit to move") as f64;
    let t = target.and_then(|(x, y)| h.unit_at(x, y)).map(|t| t as f64).unwrap_or(-1.0);
    h.order(side, "move", &[u, to.0 as f64, to.1 as f64, act as f64, t]);
}

#[test]
fn the_shipped_map_loads_and_blue_moves_first() {
    let dir = project("shipped", true);
    let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
    data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
    let h = H::load(data);
    assert_eq!(h.units(), 14, "seven units a side");
    assert_eq!(h.g("side"), "blue");
    assert_eq!(h.num("funds_blue"), 6000, "an HQ, two factories and three cities pay 1000 each");
    assert_eq!(h.num("funds_red"), 0, "red is paid at the start of its own turn");
    let fov = h.world.fov.as_ref().expect("fog of war is on");
    assert!(fov.terrain_shown());
    assert!(!fov.is_visible(20, 4) && fov.is_visible(3, 4), "blue sees its side only");
    h.clean();
}

#[test]
fn a_move_walks_the_route_and_a_unit_moves_once_a_turn() {
    let dir = project("move", false);
    let mut h = H::load(board(&dir, &["H.%....K"], &[(1, 0, "blue_tank"), (6, 0, "red_infantry")]));
    // Treads pay 2 for the forest at x = 2: tank move 6 reaches x = 5.
    mv(&mut h, "blue", (1, 0), (5, 0), 0, None);
    let tank = h.unit_at(5, 0).expect("the tank arrived");
    assert_eq!(h.var(tank, "moved").to_string(), "true");
    // A second order for it this turn is refused.
    mv(&mut h, "blue", (5, 0), (4, 0), 0, None);
    assert!(h.unit_at(5, 0).is_some(), "still there");
    // Out of range or onto the enemy: refused too (orders are checked).
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (5, 0), (6, 0), 0, None);
    assert!(h.unit_at(5, 0).is_some(), "can't stop on an enemy");
    h.clean();
}

#[test]
fn an_attack_deals_the_formula_and_takes_a_counter() {
    let dir = project("attack", false);
    let mut h = H::load(board(&dir, &["H..%..K"], &[(1, 0, "blue_tank"), (3, 0, "red_infantry")]));
    let inf = h.unit_at(3, 0).unwrap();
    // Tank on infantry in a forest (2 stars): 75 x 10/10 x (100 - 2x10) / 100
    // = 60. The infantry (40 HP left, shows 4) hits back from the forest at
    // a tank on plains: 5 x 4/10 x (100 - 1x10)/100 = 1.8 -> 1.
    mv(&mut h, "blue", (1, 0), (2, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(inf), 40);
    let tank = h.unit_at(2, 0).unwrap();
    assert_eq!(h.hp(tank), 99);
    h.clean();
}

#[test]
fn artillery_fires_from_range_only_if_it_stayed_put() {
    let dir = project("artillery", false);
    let mut h =
        H::load(board(&dir, &["H......K"], &[(1, 0, "blue_artillery"), (3, 0, "red_tank")]));
    let tank = h.unit_at(3, 0).unwrap();
    // Moved first: refused.
    mv(&mut h, "blue", (1, 0), (0, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(tank), 100);
    assert!(h.unit_at(1, 0).is_some());
    // From where it stands, two cells away: 70 x (100 - 10) / 100 = 63, and
    // no counter at range.
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(tank), 37);
    assert_eq!(h.hp(h.unit_at(1, 0).unwrap()), 100);
    h.clean();
}

#[test]
fn a_city_is_captured_over_two_turns_and_then_pays() {
    let dir = project("capture", false);
    let mut h =
        H::load(board(&dir, &["Hn.....K"], &[(1, 0, "blue_infantry"), (6, 0, "red_infantry")]));
    assert_eq!(h.num("funds_blue"), 1000, "the HQ alone");
    mv(&mut h, "blue", (1, 0), (1, 0), 2, None);
    assert_eq!(h.num("cap_1_0"), 10, "20 points less the infantry's 10 HP");
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (1, 0), (1, 0), 2, None);
    assert_eq!(h.g("own_1_0"), "blue");
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    assert_eq!(h.num("funds_blue"), 1000 + 1000 + 2000, "two buildings now");
    h.clean();
}

#[test]
fn a_factory_builds_with_the_funds_there_are() {
    let dir = project("build", false);
    let mut h =
        H::load(board(&dir, &["HP....QK"], &[(0, 0, "blue_infantry"), (7, 0, "red_infantry")]));
    assert_eq!(h.num("funds_blue"), 2000);
    h.order("blue", "build", &[1.0, 0.0, 3.0]); // a tank: 7000, can't afford
    assert!(h.unit_at(1, 0).is_none());
    h.order("blue", "build", &[1.0, 0.0, 0.0]); // infantry: 1000
    let new = h.unit_at(1, 0).expect("built");
    assert_eq!(h.var(new, "moved").to_string(), "true", "a new unit waits a turn");
    assert_eq!(h.num("funds_blue"), 1000);
    h.order("blue", "build", &[1.0, 0.0, 0.0]); // occupied now
    assert_eq!(h.units(), 3);
    h.clean();
}

#[test]
fn taking_the_hq_or_the_last_unit_wins() {
    let dir = project("win", false);
    let mut h = H::load(board(&dir, &["H....K."], &[(4, 0, "blue_infantry"), (6, 0, "red_mech")]));
    // Two captures of the red HQ (20 points, 10 a time).
    mv(&mut h, "blue", (4, 0), (5, 0), 2, None);
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (5, 0), (5, 0), 2, None);
    assert_eq!(h.g("winner"), "blue");

    let dir = project("rout", false);
    let mut h =
        H::load(board(&dir, &["H....K"], &[(1, 0, "blue_artillery"), (3, 0, "red_infantry")]));
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0))); // 90 x 0.9 = 81
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0)));
    assert_eq!(h.units(), 1, "the infantry is gone");
    assert_eq!(h.g("winner"), "blue", "red has nothing left");
    h.clean();
}

#[test]
fn the_same_orders_make_the_same_game() {
    let play = |tag: &str| {
        let dir = project(tag, true);
        let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
        data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
        let mut h = H::load(data);
        mv(&mut h, "blue", (3, 7), (7, 7), 0, None);
        mv(&mut h, "blue", (3, 4), (6, 4), 0, None);
        h.order("blue", "build", &[2.0, 6.0, 0.0]);
        h.order("blue", "end", &[]);
        mv(&mut h, "red", (20, 7), (16, 7), 0, None);
        h.order("red", "end", &[]);
        let mut state: Vec<String> = h
            .world
            .tags
            .iter()
            .filter(|(_, t)| t.name == "unit")
            .map(|(&id, _)| {
                let p = h.world.get_global_position(id);
                format!("{id} {} {} {}", p.x, p.y, h.hp(id))
            })
            .collect();
        state.sort();
        state.push(format!("{} {} {}", h.g("side"), h.num("funds_blue"), h.num("funds_red")));
        h.clean();
        state
    };
    let a = play("det_a");
    assert_eq!(a, play("det_b"));
    // Blue: 6000, less 1000 for the infantry, plus day 2's 6000. Red: 6000.
    assert!(a.iter().any(|s| s.ends_with("blue 11000 6000")), "{a:#?}");
}
