// tests/wrong_behaviour.rs — the script-facing defects fixed in step 1-3
// (R129, R131, R134, R135, R136). Each test is named after its defect and
// failed before the fix. The editor's half of the step (R132, R133) is in
// bristlebit-editor/tests/, R130 is in the renderer and R138 in project.rs.

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::math::Vec2;
use bristlebit_sim::scripting::{HudDraw, LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, StepInput, StepOutcome};
use std::collections::{BTreeMap, BTreeSet};
use std::path::PathBuf;

mod common;

/// An empty 40x20 level whose player runs one script.
struct Game {
    dir: PathBuf,
    world: World,
    sim: Simulation,
    persistent: BTreeMap<String, rhai::Dynamic>,
    logs: Vec<LogEntry>,
}

impl Game {
    fn new(tag: &str, script: &str) -> Self {
        let dir = common::test_temp_dir().join(format!("wrong_behaviour_{tag}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("level.rhai");
        std::fs::write(&file, script).unwrap();
        // Somewhere for `load_level` to go.
        LevelData::empty(7, 7).save(&dir.join("next.level").to_string_lossy()).unwrap();

        let mut data = LevelData::empty(40, 20);
        data.path = dir.join("start.level").to_string_lossy().into_owned();
        data.player.script = Some(file.to_string_lossy().into_owned());
        let mut sim = Simulation::new(data);
        sim.set_level_source(Box::new(FsLevelSource));
        let (mut world, mut persistent) = (World::new(), BTreeMap::new());
        let logs = sim.on_start(&mut world, 80, 24, &mut persistent);
        Game { dir, world, sim, persistent, logs }
    }

    fn step(&mut self, pressed: &[&str]) -> StepOutcome {
        let keys: BTreeSet<String> = pressed.iter().map(|k| k.to_string()).collect();
        let input = InputSnapshot { held: keys.clone(), pressed: keys };
        let mut out = self.sim.step(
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
                viewport_w: 80,
                viewport_h: 24,
            },
            &mut self.persistent,
        );
        self.logs.append(&mut out.logs);
        out
    }

    /// What play mode does with an Escape press: the pause menu is asked
    /// for first, then the step runs with the key in it.
    fn press_escape(&mut self) {
        self.sim.request_pause(&mut self.world, &mut self.logs);
        self.step(&["escape"]);
    }

    /// A global the script set, as text.
    fn global(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_default()
    }

    /// The texts on the level's HUD, in the order they are drawn.
    fn hud(&self) -> Vec<String> {
        let text = |d: &HudDraw| match d {
            HudDraw::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        self.sim.pending_hud_draws().iter().filter_map(text).collect()
    }

    fn assert_no_errors(&self) {
        let errors: Vec<_> = self.logs.iter().filter(|l| l.level == LogLevel::Error).collect();
        assert!(errors.is_empty(), "script errors: {errors:?}");
    }
}

impl Drop for Game {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

// ── R129: spatial queries used a child's position relative to its parent ─────

#[test]
fn r129_queries_find_an_attached_entity_where_it_really_is() {
    // A sword one cell right of a knight at (10, 5), so at (11, 5) on the
    // map. Its own position, (1, 0), is where the queries used to look.
    let mut g = Game::new(
        "r129",
        r##"
        fn on_start(id, ctx) {
            let knight = ctx.spawn_entity("K", 10.0, 5.0, "knight", "White", "Reset", 5, false, 1.0, 1.0, "");
            let sword = ctx.spawn_entity("/", 1.0, 0.0, "sword", "White", "Reset", 5, true, 1.0, 1.0, "");
            ctx.set_parent(sword, knight);
        }
        fn on_update(id, ctx) {
            let knight = ctx.find_by_tag("knight");
            let sword = ctx.find_by_tag("sword");
            if ctx.get_parent(sword) != knight { return; }
            ctx.set_global("distance", ctx.get_distance(knight, sword));
            ctx.set_global("angle", ctx.get_angle_to(knight, sword));
            ctx.set_global("at", ctx.get_entity_at(11.5, 5.5) == sword);
            ctx.set_global("at_offset", ctx.get_entity_at(1.5, 0.5) == sword);
            ctx.set_global("solid", ctx.is_solid_at(11.5, 5.5));
            ctx.set_global("in_rect", ctx.find_entities_in_rect(11.2, 5.2, 0.5, 0.5).contains(sword));
            let hit = ctx.raycast(15.0, 5.5, 8.0, 5.5, []);
            ctx.set_global("ray", hit.len() == 3 && hit[0] == sword && hit[1] == 12.0);
            // Straight through the sword would be 4 steps.
            ctx.set_global("path", ctx.get_path(9.0, 5.0, 13.0, 5.0, []).len());
            ctx.set_global("reach", ctx.reachable_within(sword, 1).contains([12.0, 5.0]));
        }
        "##,
    );
    g.step(&[]);
    g.step(&[]);
    g.assert_no_errors();
    for (key, want) in [
        ("distance", "1.0"),
        ("angle", "0.0"),
        ("at", "true"),
        ("at_offset", "false"),
        ("solid", "true"),
        ("in_rect", "true"),
        ("ray", "true"),
        ("path", "6"),
        ("reach", "true"),
    ] {
        assert_eq!(g.global(key), want, "{key}");
    }
}

// ── R131: Escape closed a menu and opened the pause menu too ─────────────────

#[test]
fn r131_escape_that_closes_a_menu_does_not_open_the_pause_menu() {
    let mut g = Game::new(
        "r131",
        r#"
        fn on_start(id, ctx) { ctx.set_global("menu", ctx.menu_open(["Potion", "Leave"])); }
        fn on_update(id, ctx) { ctx.set_global("closed", ctx.menu_closed(ctx.get_global("menu"))); }
        "#,
    );
    g.step(&[]);
    assert_eq!(g.global("closed"), "false");

    g.press_escape();
    assert!(g.sim.scene_names().is_empty(), "the pause menu opened over the closing menu");
    assert_eq!(g.global("closed"), "true");

    g.press_escape();
    assert_eq!(g.sim.scene_names(), vec!["pause"], "with no menu open, Escape pauses again");
    g.assert_no_errors();
}

#[test]
fn r131_escape_still_pauses_where_no_menu_can_take_it() {
    for (tag, open) in [
        ("fixed_menu", r#"ctx.menu_open(["Yes", "No"], #{ cancelable: false });"#),
        ("dialogue", r#"ctx.draw_dialogue("Hello.", "Guard");"#),
    ] {
        let script = format!("fn on_start(id, ctx) {{ {open} }}");
        let mut g = Game::new(&format!("r131_{tag}"), &script);
        g.step(&[]);
        g.press_escape();
        assert_eq!(g.sim.scene_names(), vec!["pause"], "{tag}: the player must be able to pause");
        g.assert_no_errors();
    }
}

// ── R134: `reachable_within` had no limit ────────────────────────────────────

#[test]
fn r134_reachable_within_stops_at_the_nearest_cells() {
    let mut g = Game::new(
        "r134",
        r#"
        fn on_update(id, ctx) {
            let cells = ctx.reachable_within(id, 800);
            ctx.set_global("count", cells.len());
            // Nearest first: every cell 100 steps away comes before the end.
            ctx.set_global("near", cells.contains([ctx.get_x(id) + 100.0, ctx.get_y(id)]));
        }
        "#,
    );
    // 800 steps of open ground is 1.3 million cells, which took 766 ms.
    g.step(&[]);
    g.assert_no_errors();
    assert_eq!(g.global("count"), bristlebit_sim::movement::MAX_CELLS.to_string());
    assert_eq!(g.global("near"), "true");
}

// ── R135: an infinite cost or huge coordinates overflowed ────────────────────

#[test]
fn r135_an_infinite_turn_cost_counts_as_a_normal_turn() {
    let mut g = Game::new(
        "r135_act",
        r#"
        fn on_input(id, ctx) { ctx.submit(id, "wait", []); }
        fn on_turn(id, ctx) {
            if ctx.command_action() != "wait" { return; }
            ctx.act(if ctx.get_turn_number() == 2 { 1.0 / 0.0 } else { 100.0 });
        }
        fn on_update(id, ctx) { ctx.set_global("turns", ctx.get_turn_number()); }
        "#,
    );
    for _ in 0..6 {
        g.step(&[]);
    }
    g.assert_no_errors();
    assert_eq!(g.global("turns"), "5", "turns must keep coming after the infinite one");
    let warned = g.logs.iter().filter(|l| l.text.contains("act(cost)")).count();
    assert_eq!(warned, 1, "the script's author is told once: {:?}", g.logs);
}

#[test]
fn r135_a_huge_turn_cost_does_not_overflow_the_turn_order() {
    let mut scheduler = bristlebit_sim::scheduler::TurnScheduler::new();
    scheduler.insert(1, Controller::Ai);
    scheduler.advance(1, Controller::Ai, 100);
    scheduler.advance(1, Controller::Ai, u64::MAX);
    assert_eq!(scheduler.snapshot(), vec![(1, u64::MAX)]);
}

#[test]
fn r135_paths_to_impossible_places_are_empty() {
    let mut g = Game::new(
        "r135_path",
        r#"
        fn on_update(id, ctx) {
            let inf = 1.0 / 0.0;
            let nan = 0.0 / 0.0;
            let found = 0;
            for far in [1.0e30, -1.0e30, inf, -inf, nan, 2147483647.0, -2147483648.0] {
                for diagonal in [false, true] {
                    found += ctx.get_path(0.0, 0.0, far, 0.0, [], diagonal).len();
                    found += ctx.get_path(far, far, 0.0, 0.0, [], diagonal).len();
                    found += ctx.get_path(far, 0.0, -far, far, [], diagonal).len();
                }
            }
            ctx.set_global("found", found);
            ctx.set_global("edge", ctx.get_path(2147483647.0, 0.0, 2147483645.0, 0.0, []).len());
        }
        "#,
    );
    g.step(&[]);
    g.assert_no_errors();
    assert_eq!(g.global("found"), "0");
    assert_eq!(g.global("edge"), "2", "the last cells of the grid still work");
}

// ── R136: calls that did nothing in a level script ───────────────────────────

#[test]
fn r136_clear_hud_removes_what_was_drawn_before_it() {
    let mut g = Game::new(
        "r136_clear",
        r#"
        fn on_input(id, ctx) { ctx.draw_hud(0, 0, "from on_input", "White", "Reset"); }
        fn on_update(id, ctx) {
            ctx.draw_hud(0, 1, "before", "White", "Reset");
            ctx.clear_hud();
            ctx.draw_hud(0, 2, "after", "White", "Reset");
        }
        "#,
    );
    g.step(&[]);
    g.assert_no_errors();
    assert_eq!(g.hud(), ["after"]);
}

#[test]
fn r136_what_on_input_draws_stays_for_that_step_only() {
    let mut g = Game::new(
        "r136_input",
        r#"
        fn on_input(id, ctx) {
            if ctx.just_pressed("h") { ctx.draw_hud(0, 0, "help", "White", "Reset"); }
        }
        fn on_update(id, ctx) { ctx.draw_hud(0, 1, "hp", "White", "Reset"); }
        "#,
    );
    g.step(&["h"]);
    assert_eq!(g.hud(), ["help", "hp"]);
    g.step(&[]);
    assert_eq!(g.hud(), ["hp"], "the next step starts from an empty HUD");

    // R136's fix moved where the HUD is emptied; a paused level keeps its.
    g.sim.request_pause(&mut g.world, &mut g.logs);
    g.step(&[]);
    g.step(&[]);
    assert_eq!(g.hud(), ["hp"], "the HUD stays on screen under the pause menu");
    g.assert_no_errors();
}

#[test]
fn r136_load_level_in_on_start_changes_level() {
    let mut g = Game::new("r136_load", r#"fn on_start(id, ctx) { ctx.load_level("next.level"); }"#);
    let next = g.step(&[]).pending_level.expect("on_start's load_level did nothing");
    assert_eq!((next.width, next.height), (7, 7));
    assert!(g.step(&[]).pending_level.is_none(), "it is asked for once");
    g.assert_no_errors();
}

#[test]
fn r136_quit_game_in_on_start_quits() {
    let mut g = Game::new("r136_quit", "fn on_start(id, ctx) { ctx.quit_game(); }");
    assert!(g.step(&[]).flow.is_some(), "on_start's quit_game did nothing");
    g.assert_no_errors();
}
