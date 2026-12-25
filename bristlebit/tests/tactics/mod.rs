// tests/tactics/mod.rs — the harness both tactics test files share
// (tactics_demo.rs, tactics_ai.rs): a project folder with Ember Front's
// scripts and tileset, small boards built in code, and `H`, which steps a
// `Simulation` and feeds it ORDERS as external commands — one
// per tick, as they come from a player's `on_input`.
#![allow(dead_code)]

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::level::{ActorRecord, ObjectRecord, TileRecord};
use bristlebit_sim::save::SaveState;
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, TickInput};
use bristlebit_sim::tileset::SpriteRef;

pub const DEMO: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/tactics");

/// The demo's 640x360 view, in text cells.
pub const VIEW: (f32, f32) = (80.0, 22.5);

pub struct H {
    pub sim: Simulation,
    pub logs: Vec<LogEntry>,
}

pub fn copy_dir(from: &std::path::Path, to: &std::path::Path) {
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
pub fn project(tag: &str, fog: bool) -> std::path::PathBuf {
    let dir = super::common::test_temp_dir().join(format!("tactics_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    copy_dir(&std::path::Path::new(DEMO).join("scripts"), &dir.join("scripts"));
    copy_dir(&std::path::Path::new(DEMO).join("assets"), &dir.join("assets"));
    // The title screen hands the game its options as persistent values.
    std::fs::write(dir.join("fog"), if fog { "on" } else { "off" }).unwrap();
    dir
}

/// A board from rows of terrain (`.` plain, `%` forest, `n` neutral city,
/// `b`/`r` owned cities, `P`/`Q` factories, `H`/`K` HQs) and units.
pub fn board(dir: &std::path::Path, rows: &[&str], units: &[(i32, i32, &str)]) -> LevelData {
    let (w, h) = (rows[0].len(), rows.len());
    let mut data = LevelData::with_player(w, h);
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
    let mut d = ObjectRecord::from(TileRecord::new(
        0,
        0,
        2,
        ' ',
        Color::White,
        Color::Reset,
        false,
        false,
        "director",
    ));
    d.script = Some("scripts/game.rhai".into());
    data.objects.push(d);
    let mut r = ObjectRecord::from(TileRecord::new(
        w as i32 - 1,
        0,
        2,
        ' ',
        Color::White,
        Color::Reset,
        false,
        false,
        "red_cmd",
    ));
    r.script = Some("scripts/commander.rhai".into());
    r.actor = Some(ActorRecord { player: Some(1), physics: false, ..ActorRecord::default() });
    data.objects.push(r);
    data.player_mut().unwrap().script = Some("scripts/commander.rhai".into());
    data.player_mut().unwrap().tag = "player".into();
    data.move_player((0.0, h as f32 - 1.0));
    data.path = dir.join("board.level").to_string_lossy().into_owned();
    data
}

impl H {
    pub fn load(data: LevelData) -> Self {
        Self::load_mode(data, "hotseat")
    }

    /// As the title starts a match: `mode` is "hotseat", "cpu" (red is the
    /// computer) or "watch" (both are).
    pub fn load_mode(data: LevelData, mode: &str) -> Self {
        Self::load_days(data, mode, None)
    }

    /// `load_mode`, with the title's day limit (`None`: the director's
    /// default, 30).
    pub fn load_days(data: LevelData, mode: &str, days: Option<i64>) -> Self {
        let fog = std::path::Path::new(&data.path).with_file_name("fog");
        let fog = std::fs::read_to_string(fog).map(|s| s == "on").unwrap_or(true);
        let mut sim = Simulation::new(data);
        sim.set_level_source(Box::new(FsLevelSource));
        sim.set_gameplay_loop(GameplayLoop::TurnBased);
        sim.state.persistent.insert("fog".to_string(), rhai::Dynamic::from(fog));
        sim.state.persistent.insert("mode".to_string(), rhai::Dynamic::from(mode.to_string()));
        if let Some(d) = days {
            sim.state.persistent.insert("days".to_string(), rhai::Dynamic::from(d));
        }
        sim.set_view_size(VIEW);
        let logs = sim.on_start();
        let mut h = H { sim, logs };
        h.run(3);
        h
    }

    /// Saves the match as text, reads that back and goes on with it, as
    /// `save_game` and then `load_game` do.
    pub fn save_and_reload(&self) -> Self {
        let text = self.sim.save().to_ron().expect("the match must save");
        let save = SaveState::from_ron(&text).expect("the save must load");
        let mut sim = Simulation::from_save(self.sim.level().clone(), save);
        sim.set_level_source(Box::new(FsLevelSource));
        sim.set_gameplay_loop(GameplayLoop::TurnBased);
        sim.set_view_size(VIEW);
        let logs = sim.on_start();
        H { sim, logs }
    }

    pub fn step(&mut self, cmds: &[Command]) {
        let input = InputSnapshot::default();
        let out = self.sim.tick(TickInput {
            input: &input,
            mouse: MouseSnapshot::default(),
            gamepad: &GamepadSnapshot::default(),
            external_commands: cmds,
        });
        self.logs.extend(out.logs);
    }

    pub fn run(&mut self, n: usize) {
        for _ in 0..n {
            self.step(&[]);
        }
    }

    pub fn commander(&self, side: &str) -> EntityId {
        let tag = if side == "blue" { "player" } else { "red_cmd" };
        self.sim.state.world.find_by_tag(tag).unwrap()
    }

    /// Submit an order as `side`'s commander, then let it play out.
    pub fn order(&mut self, side: &str, action: &str, params: &[f64]) {
        let actor = self.commander(side);
        let c = Command { actor, action: action.into(), params: params.to_vec(), cost: None };
        self.step(&[c]);
        self.run(60);
    }

    pub fn unit_at(&self, x: i32, y: i32) -> Option<EntityId> {
        self.sim.state.world.tags.iter().find_map(|(&id, t)| {
            let p = self.sim.state.world.get_global_position(id);
            (t.name == "unit" && (p.x.round() as i32, p.y.round() as i32) == (x, y)).then_some(id)
        })
    }

    pub fn var(&self, id: EntityId, key: &str) -> rhai::Dynamic {
        self.sim.state.world.vars[&id].values.get(key).cloned().unwrap_or(rhai::Dynamic::UNIT)
    }

    pub fn hp(&self, id: EntityId) -> i64 {
        let v = self.var(id, "hp");
        v.as_int().unwrap_or_else(|_| v.as_float().unwrap() as i64)
    }

    pub fn g(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_default()
    }

    pub fn num(&self, key: &str) -> i64 {
        let v = self.sim.globals().get(key).cloned().unwrap_or(rhai::Dynamic::UNIT);
        v.as_int().ok().or(v.as_float().ok().map(|f| f as i64)).unwrap_or(-1)
    }

    pub fn units(&self) -> usize {
        self.sim.state.world.tags.values().filter(|t| t.name == "unit").count()
    }

    pub fn clean(&self) {
        let bad: Vec<_> = self
            .logs
            .iter()
            .filter(|l| l.level != LogLevel::Info)
            .map(|l| l.text.clone())
            .collect();
        assert!(bad.is_empty(), "{bad:#?}");
    }
}

pub fn mv(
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
