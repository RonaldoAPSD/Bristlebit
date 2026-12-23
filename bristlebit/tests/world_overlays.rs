// tests/world_overlays.rs — Step 9.6-3 (docs/bristlebit-master-plan.md
// §5.8.6): `highlight_cell`, `highlight_cells` and `draw_world` queue
// world-space overlays for this frame — cleared at the start of each
// `on_update` pass like the HUD, capped, malformed cells skipped.

mod common;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::scripting::{LogLevel, WorldOverlay, DEFAULT_TINT_ALPHA};
use bristlebit_sim::simulation::{Simulation, StepInput};
use std::collections::{BTreeMap, BTreeSet};

fn sim_with(tag: &str, src: &str) -> (Simulation, World, BTreeMap<String, rhai::Dynamic>) {
    let dir = common::test_temp_dir().join(format!("world_overlays_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("p.rhai"), src).unwrap();
    let mut data = LevelData::empty(20, 10);
    data.tiles.clear();
    data.path = dir.join("level.level").to_string_lossy().into_owned();
    data.player.script = Some("p.rhai".to_string());
    let mut sim = Simulation::new(data);
    sim.set_level_source(Box::new(FsLevelSource));
    let mut world = World::new();
    let mut persistent = BTreeMap::new();
    let logs = sim.on_start(&mut world, 40, 20, &mut persistent);
    assert!(logs.iter().all(|l| l.level == LogLevel::Info), "{logs:#?}");
    (sim, world, persistent)
}

fn step(
    sim: &mut Simulation,
    world: &mut World,
    p: &mut BTreeMap<String, rhai::Dynamic>,
    key: Option<&str>,
) {
    let keys: BTreeSet<String> = key.map(|k| [k.to_string()].into()).unwrap_or_default();
    let input = InputSnapshot { held: keys.clone(), pressed: keys };
    let out = sim.step(
        world,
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
        p,
    );
    assert!(out.logs.iter().all(|l| l.level == LogLevel::Info), "{:#?}", out.logs);
}

#[test]
fn overlays_are_queued_for_the_frame_and_redrawn_each_one() {
    let src = r##"
    fn on_update(id, ctx) {
        let n = ctx.add_global("n", 1);
        if n > 2 { return; }   // draw on the first two frames only
        ctx.highlight_cell(3, 4, "Blue");
        ctx.highlight_cell(5.7, 4.2, "Red", 0.8);
        ctx.highlight_cells([[1, 1, 0], [2, 1, 1], "junk", [3]], "#40c0ff", 2.0);
        ctx.draw_world(6, 6, "@", "Yellow", "Reset");
        ctx.draw_world(7, 6, "", "Yellow", "Reset");   // no glyph: nothing
    }
    "##;
    let (mut sim, mut world, mut p) = sim_with("queue", src);
    step(&mut sim, &mut world, &mut p, None);
    let o = sim.pending_overlays().to_vec();
    assert_eq!(o.len(), 5, "{o:#?}");
    assert_eq!(
        o[0],
        WorldOverlay::Tint { x: 3, y: 4, color: Color::Blue, alpha: DEFAULT_TINT_ALPHA }
    );
    assert_eq!(o[1], WorldOverlay::Tint { x: 5, y: 4, color: Color::Red, alpha: 0.8 });
    assert_eq!(
        o[2],
        WorldOverlay::Tint { x: 1, y: 1, color: Color::Rgb(0x40, 0xc0, 0xff), alpha: 1.0 },
        "alpha clamped to 1, and move_range-shaped cells taken as they come"
    );
    assert!(matches!(o[3], WorldOverlay::Tint { x: 2, y: 1, .. }));
    assert_eq!(
        o[4],
        WorldOverlay::Mark { x: 6, y: 6, ch: '@', fg: Color::Yellow, bg: Color::Reset }
    );
    // Redrawn each frame, not added up.
    step(&mut sim, &mut world, &mut p, None);
    assert_eq!(sim.pending_overlays().len(), 5);
    // A frame that draws nothing shows nothing.
    step(&mut sim, &mut world, &mut p, None);
    assert!(sim.pending_overlays().is_empty());
}

#[test]
fn an_overlay_drawn_outside_on_update_is_gone_before_the_frame_is_drawn() {
    // on_input runs before the frame's on_update pass, which clears.
    let src = r##"
    fn on_input(id, ctx) { ctx.highlight_cell(1, 1, "Blue"); }
    fn on_update(id, ctx) { ctx.highlight_cell(2, 2, "Green"); }
    "##;
    let (mut sim, mut world, mut p) = sim_with("on_input", src);
    step(&mut sim, &mut world, &mut p, Some("x"));
    let o = sim.pending_overlays();
    assert_eq!(o.len(), 1);
    assert!(matches!(o[0], WorldOverlay::Tint { x: 2, y: 2, .. }));
}

#[test]
fn a_frame_keeps_at_most_max_overlays() {
    let src = r##"
    fn on_update(id, ctx) {
        let cells = [];
        for y in 0..200 { for x in 0..100 { cells.push([x, y]); } }
        ctx.highlight_cells(cells, "Blue");
    }
    "##;
    let (mut sim, mut world, mut p) = sim_with("cap", src);
    step(&mut sim, &mut world, &mut p, None);
    assert_eq!(sim.pending_overlays().len(), bristlebit_sim::scripting::MAX_OVERLAYS);
}
