// simulation/spawn.rs — how a game begins: `Simulation::on_start`.
//
// A new game makes the level (`do_on_start`): the baked ground as one entity,
// then the tiles of the ground that need one each, then the objects, in the
// order of the level. That order is part of how a game plays, because it gives
// every entity its number. Then all scripts are compiled and run `on_start`.
//
// No player is made here. A player is an object like the others (step 1-19), and
// a level without one, such as a title screen, starts the same way.
//
// A saved game only gets back what a save does not hold (`resume_save`).

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::components::{
    Actor, Animator, Collider, Script, Sprite, SpriteSource, Tag, Tilemap, Transform,
};
use crate::level::{layer_order, LevelData, ObjectRecord, SOLID};
use crate::math::Vec2;
use crate::scripting::{LogEntry, PassArgs, ScriptUpdateResult};
use crate::state::GraphScript;
use crate::world::EntityId;

use super::graph_scripts::graph_key;
use super::tilesets::TilesetResolver;
use super::{drain_diagnostics_into, resolve_exit_path, Simulation, TickOutput};

impl Simulation {
    /// Begins the game: a new one by spawning the level, a saved one by
    /// getting everything ready that a save does not hold. Returns whatever
    /// got logged.
    pub fn on_start(&mut self) -> Vec<LogEntry> {
        let mut logs = Vec::new();
        if self.is_loading_save {
            self.resume_save(&mut logs);
        } else {
            self.do_on_start(&mut logs);
            self.rebuild_scheduler();
        }
        drain_diagnostics_into(&self.state.world, &mut logs);
        // A save asked for in `on_start` waits for the turn order, made just
        // above. Written any earlier, it opened as a game with no turns.
        let mut out = std::mem::take(&mut self.early_output);
        self.save_and_load(&mut logs, &mut out);
        self.early_output = out;
        logs
    }

    /// Goes on with the game in `self.state`, which came from a save. All that
    /// is missing is what can be made again: compiled scripts, the copies
    /// scripts read, and a few numbers worked out from the level.
    fn resume_save(&mut self, logs: &mut Vec<LogEntry>) {
        self.compile_saved_scripts(logs);
        // Step 9-1: scenes the save had open come back already started.
        self.restore_scenes(logs);
        self.script_engine.set_ui_view(self.state.ui.clone());
        // `Collider`'s layer bits and a tilemap's caches are left out of
        // saves. With the bits at zero every collider would touch everything,
        // which nothing on the screen would show — see `Collider`'s own header
        // comment (components/collider.rs).
        self.state.world.refresh_collider_bits(&self.layers);

        // Step 7.5-5: `on_load`, once, for every scripted entity. Never
        // `on_start`: that is where a script sets its starting values.
        let view = self.view_cells();
        let args = start_args(&self.level, self.elapsed(), self.camera_top_left(), view);
        let res = self.script_engine.run_on_load_all(&mut self.state, logs, args);
        self.keep_start_output(res, logs);
    }

    /// R136: the first tick carries out what `on_start` or `on_load` asked
    /// for. It used to be thrown away, so `load_level` there did nothing.
    fn keep_start_output(&mut self, res: ScriptUpdateResult, logs: &mut Vec<LogEntry>) {
        let mut out = TickOutput::default();
        self.apply_script_result(res, logs, &mut out);
        self.early_output = out;
    }

    /// Makes the level, compiles every script and runs every `on_start`.
    fn do_on_start(&mut self, logs: &mut Vec<LogEntry>) {
        if let Err(name) = self.level.enter() {
            logs.push(LogEntry::warn(format!(
                "Level '{}' has no spawn point named '{name}'; starting where the player stands",
                self.level.name
            )));
        }

        let (tilemap, ground) = self.level.split_static();
        let objects = self.level.objects.clone();
        // Step 8-2: one resolver for the whole load, so each tileset file is
        // read once however many tiles (cells or entities) use it. Cloned
        // path so the resolver's borrow of it doesn't pin `self`.
        let level_path = self.level.path.clone();
        let source = Rc::clone(&self.level_source);
        let mut making = Making {
            sprites: TilesetResolver::new(&level_path, &*source),
            scripts_ok: 0,
            scripts_fail: 0,
        };
        if let Some(map) = tilemap {
            self.make_tilemap(map, &mut making, logs);
        }
        for tile in ground {
            // Just under the objects that stand in the same place.
            let order = layer_order(tile.layer) - 1;
            let on_solid = tile.solid && tile.collider_layer.is_empty();
            let mut tile = ObjectRecord::from(tile);
            tile.draw_order = Some(order);
            if on_solid {
                tile.collider_layer = SOLID.into();
            }
            self.make_object(&tile, &mut making, logs);
        }
        for object in &objects {
            self.make_object(object, &mut making, logs);
        }

        let Making { scripts_ok, scripts_fail, .. } = making;
        if scripts_ok + scripts_fail > 0 {
            let msg = format!("{} script(s) compiled, {} failed", scripts_ok, scripts_fail);
            if scripts_fail > 0 {
                logs.push(LogEntry::warn(msg));
            } else {
                logs.push(LogEntry::info(msg));
            }
        }

        let view = self.view_cells();
        let args = start_args(&self.level, 0.0, self.camera_top_left(), view);
        let res = self.script_engine.run_on_start_all(&mut self.state, logs, args);
        self.keep_start_output(res, logs);
    }

    /// The full path of a file the level names.
    pub(super) fn in_level(&self, path: &str) -> String {
        resolve_exit_path(path, &self.level.path, &|p| self.level_source_exists(p))
    }

    /// The baked ground, as one entity (step 8-1).
    fn make_tilemap(&mut self, mut map: Tilemap, making: &mut Making, logs: &mut Vec<LogEntry>) {
        for def in &mut map.palette {
            if let Some(ref path) = def.texture {
                def.texture = Some(self.in_level(path));
            }
            // Step 8-2: a picture of a tileset, in place of a whole one. When it
            // is missing the glyph is drawn, and the Console says so once.
            if let Some(ref sprite) = def.sprite {
                if let Some((image, rect)) = making.sprites.resolve_or_warn(sprite, logs) {
                    def.texture = Some(image);
                    def.src = Some(rect);
                }
            }
        }
        map.refresh(&self.layers);
        let id = self.state.world.spawn();
        // At the corner of the grid, so that `get_x` and `get_y` of the id a
        // query finds make sense. Moving the entity does not move the walls
        // (`is_tilemap` in docs/bristlebit-scripting-api.md).
        self.state
            .world
            .add_transform(id, Transform::new(map.origin.0 as f32, map.origin.1 as f32));
        self.state.world.add_tilemap(id, map);
    }

    /// One object, or one tile that needs to be an entity.
    fn make_object(&mut self, o: &ObjectRecord, making: &mut Making, logs: &mut Vec<LogEntry>) {
        let id = self.state.world.spawn();
        if let Some(ref path) = o.next_level {
            self.state.world.add_exit(id, path.clone());
        }
        self.state.world.add_transform(id, Transform::new(o.x, o.y));
        self.give_look(id, o, making, logs);

        if o.solid || o.trigger {
            let (w, h) = o.size;
            let mut col = if o.solid { Collider::new(w, h) } else { Collider::trigger(w, h) };
            col.set_layer(&self.layers, o.collider_layer.clone());
            col.set_mask(&self.layers, o.collider_mask.clone());
            self.state.world.add_collider(id, col);
        }
        if !o.tag.is_empty() {
            self.state.world.add_tag(id, Tag::new(&o.tag));
        }
        if let Some(ref ar) = o.actor {
            let mut actor = Actor::ai(ar.speed);
            actor.stats = ar.stats.clone();
            actor.tint_aware = ar.tint_aware;
            actor.tint_asleep = ar.tint_asleep;
            actor.physics = ar.physics;
            // A number past the last player is the computer's.
            if let Some(n) = ar.player.filter(|&n| n < crate::orders::MAX_PLAYERS) {
                actor.controller = crate::components::Controller::Player(n);
            }
            self.state.world.add_actor(id, actor);
        }
        match self.give_script(id, o, logs) {
            Some(true) => making.scripts_ok += 1,
            Some(false) => making.scripts_fail += 1,
            None => {}
        }
        if o.camera_follow && self.state.camera_entity.is_none() {
            self.state.camera_entity = Some(id);
        }
    }

    fn give_look(
        &mut self,
        id: EntityId,
        o: &ObjectRecord,
        making: &mut Making,
        logs: &mut Vec<LogEntry>,
    ) {
        let mut sprite = Sprite::new(o.glyph, o.fg, o.bg, o.order());
        if let Some(ref path) = o.texture {
            sprite = sprite.with_texture(self.in_level(path));
        }
        // Step 8-2: a picture of a tileset fills exactly one cell, as the glyph
        // did, and not the size it has in the sheet.
        if let Some(ref sref) = o.sprite {
            if let Some((image, rect)) = making.sprites.resolve_or_warn(sref, logs) {
                sprite.source = SpriteSource::Texture { path: image, src: Some(rect) };
                sprite.size = Some(Vec2::new(1.0, 1.0));
            }
        }
        // Step 8-3: the clip goes into the game's table, where a script's
        // `register_clip` puts one too, and plays as if by `play_clip`. When it
        // is missing the object stays what it was above.
        if let Some(ref clip_name) = o.clip {
            if let Some(clip) = making.sprites.resolve_clip_or_warn(clip_name, logs) {
                self.state.clips.insert(clip_name.clone(), clip);
                sprite.source = SpriteSource::Clip { name: clip_name.clone() };
                sprite.size = Some(Vec2::new(1.0, 1.0));
                self.state.world.add_animator(id, Animator::new(clip_name.clone()));
            }
        }
        self.state.world.add_sprite(id, sprite);
    }

    /// Its script, its node graph, or the two joined (`graph_scripts.rs`).
    /// Returns whether that compiled, or `None` if it has neither.
    fn give_script(
        &mut self,
        id: EntityId,
        o: &ObjectRecord,
        logs: &mut Vec<LogEntry>,
    ) -> Option<bool> {
        let graph = o.graph.as_ref().and_then(|graph| {
            let g = crate::graph::generate_graph(graph);
            logs.extend(g.warnings.iter().map(|w| LogEntry::warn(format!("{}: {w}", called(o)))));
            let defined_fns = g.defined_fns.iter().map(|f| f.to_string()).collect();
            let file = o.script.as_deref().map(|path| self.in_level(path));
            (!g.source.is_empty()).then_some(GraphScript { source: g.source, defined_fns, file })
        });
        if let Some(graph) = graph {
            let is_ok = self.compile_graph_script(id, &called(o), &graph, logs);
            if is_ok {
                let key = graph_key(id);
                self.state.world.add_script(id, Script::new(&key));
                self.state.graph_scripts.insert(key, graph);
            }
            return Some(is_ok);
        }
        let full = self.in_level(o.script.as_deref()?);
        self.state.world.add_script(id, Script::new(&full));
        Some(self.script_engine.compile(&full, logs))
    }
}

/// What is needed while a level is being made, and the counts for the log.
struct Making<'a> {
    sprites: TilesetResolver<'a>,
    scripts_ok: u32,
    scripts_fail: u32,
}

/// An object in a message: its name, if it has one, and where it is.
pub(super) fn called(o: &ObjectRecord) -> String {
    let (x, y) = o.cell();
    match o.name.as_str() {
        "" => format!("Object ({x}, {y}) layer {}", o.layer),
        name => format!("{name} ({x}, {y})"),
    }
}

/// A pass with no input and no time passing: the level is only starting.
fn start_args(
    level: &LevelData,
    elapsed: f32,
    camera_pos: Vec2,
    viewport_size: (usize, usize),
) -> PassArgs<'_> {
    PassArgs {
        delta_time: 0.0,
        elapsed,
        devices: Default::default(),
        spawns: &level.spawns,
        camera_pos,
        commands: BTreeMap::new(),
        viewport_size,
    }
}

#[cfg(test)]
#[path = "spawn_tests.rs"]
mod spawn_tests;

#[cfg(test)]
#[path = "tilemap_spawn_tests.rs"]
mod tilemap_spawn_tests;

#[cfg(test)]
#[path = "tileset_spawn_tests.rs"]
mod tileset_spawn_tests;
