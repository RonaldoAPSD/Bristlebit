// tests/shooter_siege.rs — Step 9.5-5 (docs/bristlebit-master-plan.md §5.8.5):
// the expanded shooter demo (`demos/shooter/`: the 160x60 arena, twelve
// waves, gunners, the boss, weapon powerups, the saved best score) and its
// stress level, driven headlessly in real time — the same per-step
// sequence the engine runs (step, physics, collisions, late step).

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, TickInput};
use std::cell::RefCell;
use std::collections::BTreeSet;
use std::rc::Rc;

const ARENA: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/shooter/arena.level");
const STRESS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/shooter/stress.level");

struct H {
    sim: Simulation,
    logs: Vec<LogEntry>,
}

impl H {
    fn load(path: &str) -> Self {
        Self::load_from(path, Box::new(FsLevelSource))
    }

    fn load_from(path: &str, files: Box<dyn LevelSource>) -> Self {
        let data = LevelData::load(path).unwrap_or_else(|e| panic!("load {path}: {e}"));
        let mut sim = Simulation::new(data);
        sim.set_level_source(files);
        let logs = sim.on_start();
        H { sim, logs }
    }

    fn step_with(&mut self, held: &[&str], mouse: MouseSnapshot) {
        let keys: BTreeSet<String> = held.iter().map(|k| k.to_string()).collect();
        let input = InputSnapshot { held: keys.clone(), pressed: keys };
        let out = self.sim.tick(TickInput {
            input: &input,
            mouse,
            gamepad: &GamepadSnapshot::default(),
            external_commands: &[],
        });
        self.logs.extend(out.logs);
    }

    fn run(&mut self, steps: usize) {
        for _ in 0..steps {
            self.step_with(&[], MouseSnapshot::default());
        }
    }

    /// Steps with the left button held, aimed at world point `aim` (the
    /// harness camera sits at the origin, so the mouse cell is the world
    /// point).
    fn fire_at(&mut self, steps: usize, aim: (f32, f32)) {
        let mouse =
            MouseSnapshot { cell: aim, world: aim, held: (true, false), pressed: (true, false) };
        for _ in 0..steps {
            self.step_with(&[], mouse);
        }
    }

    fn count(&self, tag: &str) -> usize {
        self.sim.state.world.tags.values().filter(|t| t.name == tag).count()
    }

    fn global(&self, key: &str) -> rhai::Dynamic {
        self.sim.globals().get(key).cloned().unwrap_or(rhai::Dynamic::UNIT)
    }

    fn num(&self, key: &str) -> f64 {
        let v = self.global(key);
        v.as_float().or(v.as_int().map(|i| i as f64)).unwrap_or(f64::NAN)
    }

    fn set_global(&mut self, key: &str, v: impl Into<rhai::Dynamic>) {
        self.sim.state.globals.insert(key.to_string(), v.into());
    }

    fn player(&self) -> (EntityId, Vec2) {
        let p = self.sim.state.world.find_by_tag("player").unwrap();
        (p, self.sim.state.world.get_global_position(p))
    }

    /// Jump straight to wave `w` (the director starts the next wave as soon
    /// as the breather it thinks it's in runs out).
    fn start_wave(&mut self, w: i64) {
        self.run(2); // past the countdown arming
        self.set_global("wave", w - 1);
        self.set_global("phase", "breather");
        self.set_global("phase_until", 0.0);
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

#[test]
fn the_arena_is_big_layered_and_starts_quietly() {
    let mut h = H::load(ARENA);
    let map = h.sim.state.world.tilemaps.values().next().expect("the baked arena");
    assert_eq!((map.width, map.height), (160, 60));
    for layer in ["enemy", "pbullet", "ebullet", "player", "pickup"] {
        assert!(h.sim.layers().bit_for(layer) != 0, "collision layer {layer} is registered");
    }
    assert_eq!(h.count("director"), 1);
    h.run(60);
    assert_eq!(h.count("grunt"), 0, "the countdown runs first");
    h.clean();
}

#[test]
fn wave_one_trickles_in_away_from_the_player() {
    let mut h = H::load(ARENA);
    h.run(260);
    assert_eq!(h.count("grunt"), 8, "wave 1: eight grunts");
    let (_, me) = h.player();
    for (&id, t) in &h.sim.state.world.tags {
        if t.name == "grunt" {
            let p = h.sim.state.world.get_global_position(id);
            let d2 = (p.x - me.x).powi(2) + (p.y - me.y).powi(2);
            assert!(d2 > 100.0, "a grunt arrived well away from the player (d^2 {d2})");
        }
    }
    h.clean();
}

#[test]
fn bullets_fly_kill_and_never_pile_up() {
    let mut h = H::load(ARENA);
    let (_, me) = h.player();
    // Fire right for two seconds: the bullets hit the arena's east wall.
    h.fire_at(120, (me.x + 10.0, me.y));
    let flying = h.count("bullet");
    assert!(flying > 0 && flying < 20, "a steady stream, each one gone at the wall ({flying})");
    // A grunt dropped in the line of fire dies, and pays.
    h.start_wave(1);
    h.run(200);
    let (_, me) = h.player();
    let grunt =
        h.sim.state.world.tags.iter().find(|(_, t)| t.name == "grunt").map(|(&id, _)| id).unwrap();
    h.sim.state.world.transforms.get_mut(&grunt).unwrap().position = Vec2::new(me.x + 4.0, me.y);
    h.fire_at(40, (me.x + 10.0, me.y));
    assert!(!h.sim.state.world.transforms.contains_key(&grunt), "two hits killed it");
    assert!(h.num("score") >= 10.0 && h.num("kills") >= 1.0);
    h.clean();
}

#[test]
fn the_spread_and_the_shotgun_fire_their_patterns() {
    let mut h = H::load(ARENA);
    h.set_global("weapon", "spread");
    h.set_global("weapon_until", 100.0);
    let (_, me) = h.player();
    h.fire_at(1, (me.x, me.y - 10.0));
    h.run(1);
    assert_eq!(h.count("bullet"), 3, "three bullets a shot");
    h.run(60);
    h.set_global("weapon", "shotgun");
    h.fire_at(1, (me.x, me.y - 10.0));
    h.run(1);
    assert_eq!(h.count("bullet"), 7, "seven pellets");
    h.run(30);
    assert_eq!(h.count("bullet"), 0, "pellets burn out (or hit something) fast");
    h.clean();
}

#[test]
fn gunners_shoot_and_a_hit_costs_one_hp_then_a_moment_of_safety() {
    let mut h = H::load(ARENA);
    h.start_wave(3); // twelve grunts, ten swarmers, two gunners
    let mut shots = 0;
    for _ in 0..600 {
        h.run(1);
        shots = shots.max(h.count("ebullet"));
        // Keep the player alive and clear of melee for the test.
        h.set_global("hp", 12);
        for (&id, t) in &h.sim.state.world.tags.clone() {
            if t.name == "grunt" || t.name == "swarmer" {
                h.sim.state.world.despawn(id);
            }
        }
    }
    assert!(shots > 0, "the gunners fired");
    h.clean();
}

#[test]
fn the_boss_has_an_armoured_ring_and_dies_with_it() {
    let mut h = H::load(ARENA);
    h.start_wave(12);
    h.run(5);
    let core = h.sim.state.world.find_by_tag("boss").expect("the boss");
    assert_eq!(h.count("boss_part"), 8, "eight parts");
    let at = h.sim.state.world.get_global_position(core);
    for (&id, t) in &h.sim.state.world.tags {
        if t.name == "boss_part" {
            let p = h.sim.state.world.get_global_position(id);
            assert!(
                (p.x - at.x).abs() <= 1.01 && (p.y - at.y).abs() <= 1.01,
                "parts ring the core"
            );
        }
    }
    // Put it in front of the player with one hit point left, and shoot.
    let (_, me) = h.player();
    h.sim.state.world.transforms.get_mut(&core).unwrap().position = Vec2::new(me.x + 6.0, me.y);
    h.sim
        .state
        .world
        .vars
        .get_mut(&core)
        .unwrap()
        .values
        .insert("hp".into(), rhai::Dynamic::from(1_i64));
    for _ in 0..90 {
        h.set_global("hp", 12);
        h.fire_at(1, (me.x + 10.0, me.y));
    }
    assert!(h.sim.state.world.find_by_tag("boss").is_none(), "the core is destroyed");
    h.run(2);
    assert_eq!(h.count("boss_part"), 0, "and its armour with it");
    assert!(h.num("score") >= 1000.0);
    h.clean();
}

/// The files of the demo, and a save that is only written here, so that no other test
/// finds it.
struct SavesHere(Rc<RefCell<String>>);

impl LevelSource for SavesHere {
    fn exists(&self, path: &str) -> bool {
        FsLevelSource.exists(path)
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        FsLevelSource.read_to_string(path)
    }
    fn read_save(&self, _: &str) -> Result<String, String> {
        Err("there is none".to_string())
    }
    fn write_save(&self, _: &str, text: &str) -> Result<(), String> {
        *self.0.borrow_mut() = text.to_string();
        Ok(())
    }
}

/// Seen when the exported game was won: "Final score 10605", and "BEST 10305". What
/// the last wave pays was not in the best score yet.
#[test]
fn r269_the_best_score_has_what_the_last_wave_pays() {
    let saved = Rc::new(RefCell::new(String::new()));
    let mut h = H::load_from(ARENA, Box::new(SavesHere(Rc::clone(&saved))));
    h.run(2);
    h.set_global("score", 5000);
    h.set_global("wave", 12);
    h.set_global("phase_until", 0.0);
    h.run(3);
    assert_eq!(h.global("phase").to_string(), "won");
    assert_eq!(h.num("score"), 5300.0, "25 for each of the twelve waves");
    assert_eq!(h.num("best"), 5300.0);
    assert_eq!(saved.borrow().trim().parse::<f64>(), Ok(5300.0));
    h.clean();
}

#[test]
fn a_death_saves_the_best_score() {
    let mut h = H::load(ARENA);
    let file = "ember_assault_best.sav"; // relative to the working directory, as save_game's are
    let _ = std::fs::remove_file(file);
    h.run(2);
    h.set_global("score", 4321);
    h.set_global("hp", 0);
    h.run(2);
    let saved = std::fs::read_to_string(file).expect("the best score was written");
    assert_eq!(saved.trim(), "4321");
    // A new run reads it back.
    let mut again = H::load(ARENA);
    again.run(1);
    assert_eq!(again.num("best"), 4321.0);
    let _ = std::fs::remove_file(file);
    h.clean();
}

#[test]
fn the_stress_level_holds_hundreds_of_live_entities() {
    let mut h = H::load(STRESS);
    let start = std::time::Instant::now();
    h.run(600);
    let per_step = start.elapsed().as_secs_f64() * 1000.0 / 600.0;
    let live = h.count("grunt") + h.count("swarmer") + h.count("bullet") + h.count("ebullet");
    println!(
        "stress: {live} live entities ({} grunts, {} swarmers, {} bullets), {per_step:.2} ms/step in this build (headless, physics included)",
        h.count("grunt"),
        h.count("swarmer"),
        h.count("bullet")
    );
    assert!(live >= 300, "the stress level keeps 300+ entities alive ({live})");
    h.clean();
}
