// tests/tactics_queries.rs — Step 9.6-2 (docs/bristlebit-master-plan.md
// §5.8.6): weighted movement (`move_range`, `move_path`) priced by tile
// tags, with enemy (`block`) and ally (`pass`) cells; an army's combined
// view (`compute_fov_from`); terrain fog (`set_fov_terrain`); and (Step
// 9.6-5) the region a tile shows (`get_tile_sprite`). Driven through
// `Simulation` on a map the script paints with 9.5-1's tile API.

mod common;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, StepInput};
use std::collections::BTreeMap;

/// A 7x3 field, row by row (p plain, f forest, m mountain, r river,
/// # wall):
///
///   p p f p p p p
///   p m r p p p p
///   p p p p # p p
///
/// `query` runs once, in the first `on_update` (the painted map is only
/// readable from the next pass), and should store its answers in globals.
fn script(query: &str) -> String {
    format!(
        r##"fn on_start(id, ctx) {{
            for t in ["plain", "forest", "mountain", "river"] {{
                ctx.tile_def(t, #{{ glyph: t.sub_string(0, 1), tag: t }});
            }}
            ctx.tile_def("wall", #{{ glyph: "#", solid: true, tag: "wall" }});
            ctx.tilemap_resize(7, 3);
            ctx.tile_fill(0, 0, 7, 3, "plain");
            ctx.tile_set(2, 0, "forest");
            ctx.tile_set(1, 1, "mountain");
            ctx.tile_set(2, 1, "river");
            ctx.tile_set(4, 2, "wall");
        }}
        fn on_update(id, ctx) {{
            if ctx.has_global("done") {{ return; }}
            ctx.set_global("done", true);
            let costs = #{{ plain: 1, forest: 2, mountain: 3, river: 0 }};
            {query}
        }}"##
    )
}

struct H {
    sim: Simulation,
    world: World,
    persistent: BTreeMap<String, rhai::Dynamic>,
    logs: Vec<LogEntry>,
}

fn project(tag: &str, src: &str) -> H {
    project_with(tag, src, &[])
}

/// `project`, with more files in the project folder: `(path, contents)`.
fn project_with(tag: &str, src: &str, files: &[(&str, &str)]) -> H {
    let dir = common::test_temp_dir().join(format!("tactics_queries_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("player.rhai"), src).unwrap();
    for (path, contents) in files {
        let p = dir.join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, contents).unwrap();
    }
    let mut data = LevelData::empty(7, 3);
    data.tiles.clear();
    data.seed = 3;
    data.path = dir.join("level.level").to_string_lossy().into_owned();
    data.player.script = Some("player.rhai".to_string());
    let mut sim = Simulation::new(data);
    sim.set_level_source(Box::new(FsLevelSource));
    let mut world = World::new();
    let mut persistent = BTreeMap::new();
    let logs = sim.on_start(&mut world, 40, 20, &mut persistent);
    let mut h = H { sim, world, persistent, logs };
    for _ in 0..3 {
        h.step();
    }
    h
}

impl H {
    fn step(&mut self) {
        let input = InputSnapshot::default();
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

    fn s(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_else(|| "<unset>".into())
    }

    fn problems(&self) -> Vec<String> {
        self.logs.iter().filter(|l| l.level != LogLevel::Info).map(|l| l.text.clone()).collect()
    }
}

#[test]
fn a_range_prices_each_terrain_and_stops_at_the_budget() {
    let h = project(
        "range",
        &script(
            r#"
            let r = ctx.move_range(0, 0, 3, costs);
            let s = "";
            for c in r { s += c[0] + "," + c[1] + "=" + c[2] + " "; }
            ctx.set_global("range", s);
            "#,
        ),
    );
    // Row by row: (0,0) the start; forest at (2,0) costs 1+2; the mountain
    // at (1,1) costs 1+3 (over budget) and the river can't be entered.
    assert_eq!(h.s("range"), "0,0=0 1,0=1 2,0=3 0,1=1 0,2=2 1,2=3 ");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn enemies_block_and_allies_are_crossed_but_not_stopped_on() {
    let h = project(
        "opts",
        &script(
            r#"
            let all = #{ plain: 1, forest: 1, mountain: 1, river: 1 };
            let opts = #{ block: [[1, 0]], pass: [[0, 1]] };
            let r = ctx.move_range(0, 0, 2, all, opts);
            let s = "";
            for c in r { s += c[0] + "," + c[1] + " "; }
            ctx.set_global("range", s);
            ctx.set_global("onto_ally", ctx.move_path(0, 0, 0, 1, 2, all, opts).len());
            let p = ctx.move_path(0, 0, 0, 2, 2, all, opts);
            ctx.set_global("through_ally", p[0][0] + "," + p[0][1] + " " + p[1][0] + "," + p[1][1]);
            "#,
        ),
    );
    // The enemy at (1,0) blocks the way east; the ally at (0,1) is walked
    // through to (0,2) and (1,1) but isn't itself a place to stop.
    assert_eq!(h.s("range"), "0,0 1,1 0,2 ");
    assert_eq!(h.s("onto_ally"), "0");
    assert_eq!(h.s("through_ally"), "0,1 0,2");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn a_path_takes_the_cheapest_way_and_an_unreachable_one_is_empty() {
    let h = project(
        "path",
        &script(
            r#"
            let p = ctx.move_path(0, 0, 3, 0, 10, costs);
            let s = "";
            for c in p { s += c[0] + "," + c[1] + " "; }
            ctx.set_global("path", s);
            ctx.set_global("short", ctx.move_path(0, 0, 3, 0, 3, costs).len());
            ctx.set_global("river", ctx.move_path(0, 0, 2, 1, 10, costs).len());
            // Floats are cells too (a unit's get_x), and an unlisted solid
            // tag can't be entered unless "*" prices it.
            ctx.set_global("float", ctx.move_path(0.4, 0.9, 1.0, 0.0, 2, costs).len());
            ctx.set_global("wall", ctx.move_path(4, 1, 4, 2, 5, costs).len());
            let star = #{ plain: 1, "*": 1 };
            ctx.set_global("wall_star", ctx.move_path(4, 1, 4, 2, 5, star).len());
            "#,
        ),
    );
    // Through the forest costs 1+2+1 = 4; round the mountain and river
    // along the bottom costs far more.
    assert_eq!(h.s("path"), "1,0 2,0 3,0 ");
    assert_eq!(h.s("short"), "0", "4 > budget 3");
    assert_eq!(h.s("river"), "0", "the river can't be entered");
    assert_eq!(h.s("float"), "1");
    assert_eq!(h.s("wall"), "0");
    assert_eq!(h.s("wall_star"), "1");
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn an_armys_view_is_every_units_view_together() {
    // Two viewers, each seeing its own end of a corridor.
    let src = r##"fn on_start(id, ctx) {
        ctx.tile_def("wall", #{ glyph: "#", solid: true });
        ctx.tile_def("floor", #{ glyph: "." });
        ctx.tilemap_resize(11, 1);
        ctx.tile_fill(0, 0, 11, 1, "floor");
        ctx.tile_set(5, 0, "wall");
        ctx.compute_fov_from([[1, 0, 3], [9.0, 0.0, 3]]);
    }
    fn on_update(id, ctx) {
        let n = ctx.add_global("n", 1);
        if n == 1 {
            let s = "";
            for x in 0..11 { s += if ctx.is_in_fov(x, 0) { "v" } else { "." }; }
            ctx.set_global("both", s);
            ctx.compute_fov_from([]);
            ctx.compute_fov_from([[1, 0], "x"]);
        }
        if n == 2 {
            let s = "";
            for x in 0..11 { s += if ctx.is_in_fov(x, 0) { "v" } else { "." }; }
            ctx.set_global("none", s);
        }
    }"##;
    let h = project("army", src);
    // Each viewer sees 3 cells either way: 0..=4 from x = 1, 6..=10 from
    // x = 9. The wall at 5 is in neither disc.
    assert_eq!(h.s("both"), "vvvvv.vvvvv");
    assert_eq!(h.s("none"), "...........", "no viewers, nothing in view");
    let warns = h.problems();
    assert_eq!(warns.len(), 1, "{warns:#?}");
    assert!(warns[0].contains("2 viewer(s) skipped"));
}

/// Step 9.6-5: `get_tile_sprite` names the region a cell's tile shows on
/// one layer — how Ember Front reads a map painted with imported regions
/// that carry no tags.
#[test]
fn a_tiles_sprite_region_is_read_per_layer() {
    let src = r##"fn on_start(id, ctx) {
        ctx.tile_def("plain", #{ glyph: ".", tag: "plain" });
        ctx.tile_def("fort", #{ glyph: "c", sprite: "battle:blue_city", layer: 1 });
        ctx.tile_def("flag", #{ glyph: "f", layer: 1 });
        ctx.tilemap_resize(5, 1);
        ctx.tile_fill(0, 0, 5, 1, "plain");
        ctx.tile_set(1, 0, "fort");
        ctx.tile_set(2, 0, "flag");
    }
    fn on_update(id, ctx) {
        if ctx.has_global("done") { return; }
        ctx.set_global("done", true);
        let s = [];
        for q in [[1, 0, 1], [1, 0, 0], [2, 0, 1], [3, 0, 1], [9, 0, 1], [1, 0, 300], [1, 0, -1]] {
            s.push(ctx.get_tile_sprite(q[0], q[1], q[2]));
        }
        s.push(ctx.get_tile_sprite(1.4, 0.2, 1));
        ctx.set_global("sprites", s);
    }"##;
    // The tileset `tile_def` checks the region against (no image needed).
    let battle = r#"(name: "battle", image: "battle.png", cell_w: 16, cell_h: 16, columns: 1, rows: 1,
        regions: [(name: "blue_city", col: 0, row: 0, w: 1, h: 1)])"#;
    let h = project_with("sprite", src, &[("assets/tilesets/battle.ron", battle)]);
    // The fort's region on its own layer; nothing for the plain under it, a
    // glyph tile, an empty cell, a cell off the map or a layer that isn't
    // one; a float is the cell it falls in.
    assert_eq!(
        h.s("sprites"),
        r#"["battle:blue_city", "", "", "", "", "", "", "battle:blue_city"]"#
    );
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}

#[test]
fn terrain_fog_is_saved_on_the_view_and_survives_a_recompute() {
    let src = r##"fn on_start(id, ctx) {
        ctx.tile_def("floor", #{ glyph: "." });
        ctx.tilemap_resize(5, 1);
        ctx.tile_fill(0, 0, 5, 1, "floor");
        ctx.set_fov_terrain(true);
        ctx.compute_fov_from([[0, 0, 1]]);
    }"##;
    let h = project("terrain", src);
    let fov = h.world.fov.as_ref().expect("fog is on");
    assert!(fov.terrain_shown());
    assert!(fov.is_visible(1, 0) && !fov.is_visible(3, 0));
    let saved: bristlebit_sim::fov::FovMap =
        ron::de::from_str(&ron::to_string(&**fov).unwrap()).unwrap();
    assert!(saved.terrain_shown());
    assert!(h.problems().is_empty(), "{:#?}", h.problems());
}
