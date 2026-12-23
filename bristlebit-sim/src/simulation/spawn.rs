// simulation/spawn.rs — Simulation::do_on_start: spawns the level's static
// tiles as one Tilemap entity (Step 8-1), every other tile plus the player
// as entities, compiles every script, and runs every on_start.
//
// Split into its own file rather than left in simulation.rs — Phase 6 Step 7
// (docs/bristlebit-phase6-plan.md) pushed simulation.rs past the project's
// 600-line hard limit (CLAUDE.md), and `do_on_start` (moved near-verbatim
// from `bristlebit::play::spawn::do_on_start` back when this type was created)
// is the single largest, most self-contained method in the file — spawning
// is its own concern, cleanly separable from the step/turn/collision
// machinery the rest of `simulation.rs` owns. Same second-`impl
// Simulation`-in-a-sibling-file pattern `apply.rs`/`api_spatial.rs` already
// established for `ScriptEngine`/`ScriptCtx` in Phase 6 Steps 2 and 7 —
// except here the sibling is a genuine CHILD module (`simulation::spawn`,
// declared via `mod spawn;` in simulation.rs, resolving to this file
// because `simulation.rs` and `simulation/` coexist — Rust 2018+'s
// non-`mod.rs` layout), not a module-tree sibling: that's what lets this
// file read `Simulation`'s private fields with no visibility bump at all.
// `on_start`, its one caller, moved here too in step 1-3, for the same
// reason: simulation.rs was full.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::components::{Actor, Collider, Script, Sprite, Tag, Transform};
use crate::level::LevelData;
use crate::math::Vec2;
use crate::scripting::{LogEntry, PassArgs, ScriptUpdateResult};
use crate::state::GraphScript;

use super::graph_scripts::graph_key;
use super::{drain_diagnostics_into, resolve_exit_path, Simulation, TickOutput};

impl Simulation {
    /// Begins the game: a new one by spawning the level, a saved one by
    /// getting everything ready that a save does not hold. Returns whatever
    /// got logged.
    pub fn on_start(&mut self, viewport_w: usize, viewport_h: usize) -> Vec<LogEntry> {
        let mut logs = Vec::new();
        if self.is_loading_save {
            self.resume_save(viewport_w, viewport_h, &mut logs);
        } else {
            self.do_on_start(viewport_w, viewport_h, &mut logs);
            self.rebuild_scheduler();
        }
        drain_diagnostics_into(&self.state.world, &mut logs);
        // A save asked for in `on_start` waits for the turn order, made just
        // above. Written any earlier, it opened as a game with no turns.
        let mut out = std::mem::take(&mut self.start_output);
        self.save_and_load(&mut logs, &mut out);
        self.start_output = out;
        logs
    }

    /// Goes on with the game in `self.state`, which came from a save. All that
    /// is missing is what can be made again: compiled scripts, the copies
    /// scripts read, and a few numbers worked out from the level.
    fn resume_save(&mut self, viewport_w: usize, viewport_h: usize, logs: &mut Vec<LogEntry>) {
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
        let camera = self.start_camera_origin(viewport_w, viewport_h);
        let args = start_args(&self.level, self.elapsed(), camera, (viewport_w, viewport_h));
        let res = self.script_engine.run_on_load_all(&mut self.state, logs, args);
        self.keep_start_output(res, logs);
    }

    /// R136: the first tick carries out what `on_start` or `on_load` asked
    /// for. It used to be thrown away, so `load_level` there did nothing.
    fn keep_start_output(&mut self, res: ScriptUpdateResult, logs: &mut Vec<LogEntry>) {
        let mut out = TickOutput::default();
        self.apply_script_result(res, logs, &mut out);
        self.start_output = out;
    }

    /// The camera's top-left corner before the first frame, for scripts that
    /// ask in `on_start` or `on_load`.
    fn start_camera_origin(&self, viewport_w: usize, viewport_h: usize) -> Vec2 {
        let centre = self
            .state
            .camera_entity
            .map(|id| self.state.world.get_global_position(id))
            .unwrap_or(Vec2::ZERO);
        // Step 9-5: the viewport is in glyph cells; a world unit spans
        // `world_cell_scale` of them.
        let (kx, ky) = self.world_cell_scale;
        let x = centre.x - viewport_w as f32 / 2.0 / kx;
        let y = centre.y - viewport_h.max(1) as f32 / 2.0 / ky;
        Vec2::new(x.max(0.0).round(), y.max(0.0).round())
    }

    /// Spawns every tile plus the player, compiles every script, and runs
    /// `on_start` for all of them. Moved near-verbatim from
    /// `bristlebit::play::spawn::do_on_start`.
    fn do_on_start(&mut self, viewport_w: usize, viewport_h: usize, logs: &mut Vec<LogEntry>) {
        let mut scripts_ok = 0u32;
        let mut scripts_fail = 0u32;

        // Step 8-1 (docs/bristlebit-master-plan.md §5.7): every static tile —
        // from a v4 file's baked `tilemap` section or a v3 file's plain
        // `tiles` list alike — goes into ONE `Tilemap`, on one entity,
        // spawned first. `entity_tiles` is everything else, in level order;
        // the loop below spawns those exactly as every tile used to be.
        let (tilemap, entity_tiles) = self.level.split_static();
        // Step 8-2: one resolver for the whole load, so each tileset file is
        // read once however many tiles (cells or entities) use it. Cloned
        // path so the resolver's borrow of it doesn't pin `self`.
        let level_path = self.level.path.clone();
        let source = Rc::clone(&self.level_source);
        let mut sprites = super::tilesets::TilesetResolver::new(&level_path, &*source);
        if let Some(mut map) = tilemap {
            // A level file stores a texture path relative to itself; the
            // renderer needs it resolved — the same `resolve_exit_path` an
            // entity tile's own texture goes through below.
            for def in &mut map.palette {
                if let Some(ref path) = def.texture {
                    def.texture = Some(resolve_exit_path(path, &self.level.path, &|p| {
                        self.level_source_exists(p)
                    }));
                }
            }
            // Step 8-2: a def drawn from a tileset region gets the sheet's
            // image + the region's rect — overriding any whole-image
            // `texture` resolved just above. A broken reference leaves the
            // def as a plain glyph (and warns once).
            for def in &mut map.palette {
                if let Some(ref sprite) = def.sprite {
                    if let Some((image, rect)) = sprites.resolve_or_warn(sprite, logs) {
                        def.texture = Some(image);
                        def.src = Some(rect);
                    }
                }
            }
            map.refresh(&self.layers);
            let id = self.state.world.spawn();
            // The tilemap entity's `Transform` sits at the grid's origin so
            // `entity_exists`/`get_x`/`get_y` answer sensibly for the id a
            // spatial query returns on a cell hit. It's informational only:
            // cell geometry is `Tilemap::origin`, fixed at load — moving
            // the entity does not move the walls (documented on
            // `is_tilemap`, docs/bristlebit-scripting-api.md).
            self.state
                .world
                .add_transform(id, Transform::new(map.origin.0 as f32, map.origin.1 as f32));
            self.state.world.add_tilemap(id, map);
        }

        for tile in &entity_tiles {
            let id = self.state.world.spawn();
            // R7/R93: recorded against the id `spawn()` just returned, on
            // `World` itself — see `World.exits`' own doc comment for why
            // this replaced `index_exits`' "id = tile index + 1" rebuild.
            if let Some(ref path) = tile.next_level {
                self.state.world.add_exit(id, path.clone());
            }
            self.state.world.add_transform(id, Transform::new(tile.x as f32, tile.y as f32));

            let z = tile.layer as i32 * 10;
            let mut sprite = Sprite::new(tile.glyph, tile.fg, tile.bg, z);
            if let Some(ref path) = tile.texture {
                let full =
                    resolve_exit_path(path, &self.level.path, &|p| self.level_source_exists(p));
                sprite = sprite.with_texture(full);
            }
            // Step 8-2: a tileset-region sprite replaces the glyph (and any
            // whole-image texture), drawn at exactly one cell — the same
            // footprint the glyph had — not at the sheet's natural size.
            if let Some(ref sref) = tile.sprite {
                if let Some((image, rect)) = sprites.resolve_or_warn(sref, logs) {
                    sprite.source =
                        crate::components::SpriteSource::Texture { path: image, src: Some(rect) };
                    sprite.size = Some(Vec2::new(1.0, 1.0));
                }
            }
            // Step 8-3: an animated tile plays its project clip on loop —
            // the clip goes into this simulation's clip table (what
            // `SpriteSource::Clip` names resolve through, the same table a
            // script's `register_clip` writes), and the tile gets the same
            // `Clip` source + `Animator` a script's `play_clip` would give
            // it. One cell, like a sprite tile. A broken clip leaves the
            // tile as whatever it was above (sprite or glyph) and warns once.
            if let Some(ref clip_name) = tile.clip {
                if let Some(clip) = sprites.resolve_clip_or_warn(clip_name, logs) {
                    self.state.clips.insert(clip_name.clone(), clip);
                    sprite.source =
                        crate::components::SpriteSource::Clip { name: clip_name.clone() };
                    sprite.size = Some(Vec2::new(1.0, 1.0));
                    self.state
                        .world
                        .add_animator(id, crate::components::Animator::new(clip_name.clone()));
                }
            }
            self.state.world.add_sprite(id, sprite);

            if tile.solid {
                let mut col = Collider::unit();
                let layer = if tile.collider_layer.is_empty() {
                    "solid".to_string()
                } else {
                    tile.collider_layer.clone()
                };
                col.set_layer(&self.layers, layer);
                col.set_mask(&self.layers, tile.collider_mask.clone());
                self.state.world.add_collider(id, col);
            } else if tile.trigger {
                let mut col = Collider::trigger(1.0, 1.0);
                col.set_layer(&self.layers, tile.collider_layer.clone());
                col.set_mask(&self.layers, tile.collider_mask.clone());
                self.state.world.add_collider(id, col);
            }

            if !tile.tag.is_empty() {
                self.state.world.add_tag(id, Tag::new(&tile.tag));
            }
            if let Some(ref ar) = tile.actor {
                let mut actor = Actor::ai(ar.speed);
                // Step 7.5-4: the authored stats/tint pair live on
                // `ActorRecord` (level data); copy them onto the runtime
                // `Actor` here, same as `speed` above but not foldable into
                // `Actor::ai`'s own constructor without dragging `level`'s
                // `ActorRecord` type into `components` for no reason.
                actor.stats = ar.stats.clone();
                actor.tint_aware = ar.tint_aware;
                actor.tint_asleep = ar.tint_asleep;
                // Step 7.5-6: same copy-not-fold reasoning as the three
                // fields above.
                actor.physics = ar.physics;
                // Step 9.6-1: a tile actor a local player drives (a second
                // side's commander). Slots past the last are the computer's.
                if let Some(n) =
                    ar.player.filter(|&n| i64::from(n) < crate::scripting::MAX_LOCAL_PLAYERS)
                {
                    actor.controller = crate::components::Controller::Local(n);
                }
                self.state.world.add_actor(id, actor);
            }

            // A node graph becomes a script here, joined with the object's own
            // script file if it has one (`graph_scripts.rs`).
            let graph = tile.graph.as_ref().and_then(|graph| {
                let g = crate::graph::generate_graph(graph);
                for w in &g.warnings {
                    logs.push(LogEntry::warn(format!(
                        "Tile ({}, {}) layer {}: {}",
                        tile.x, tile.y, tile.layer, w
                    )));
                }
                let file = tile.script.as_deref().map(|path| {
                    resolve_exit_path(path, &self.level.path, &|p| self.level_source_exists(p))
                });
                let defined_fns = g.defined_fns.iter().map(|f| f.to_string()).collect();
                (!g.source.is_empty()).then_some(GraphScript {
                    source: g.source,
                    defined_fns,
                    file,
                })
            });
            if let Some(graph) = graph {
                let object = format!("Tile ({}, {}) layer {}", tile.x, tile.y, tile.layer);
                if self.compile_graph_script(id, &object, &graph, logs) {
                    scripts_ok += 1;
                    let key = graph_key(id);
                    self.state.world.add_script(id, Script::new(&key));
                    self.state.graph_scripts.insert(key, graph);
                } else {
                    scripts_fail += 1;
                }
            } else if let Some(script_path) = &tile.script {
                let full = resolve_exit_path(script_path, &self.level.path, &|p| {
                    self.level_source_exists(p)
                });
                self.state.world.add_script(id, Script::new(&full));
                if self.script_engine.compile(&full, logs) {
                    scripts_ok += 1;
                } else {
                    scripts_fail += 1;
                }
            }

            if tile.camera_follow && self.state.camera_entity.is_none() {
                self.state.camera_entity = Some(id);
            }
        }

        // Step 9-4: the spawn the transition into this level named
        // (`LevelData::entry_spawn`), else the level's `"player"` spawn.
        let ((sx, sy), found) = self.level.entry_point();
        if !found {
            logs.push(LogEntry::warn(format!(
                "Level '{}' has no spawn point named '{}'; starting at the player spawn",
                self.level.name,
                self.level.entry_spawn.as_deref().unwrap_or_default()
            )));
        }
        let player = self.state.world.spawn();
        self.state.world.add_transform(player, Transform::new(sx, sy));

        let pr = &self.level.player;
        let mut p_sprite = Sprite::new(pr.glyph, pr.fg, pr.bg, pr.layer);
        if let Some(ref path) = pr.texture {
            let full = resolve_exit_path(path, &self.level.path, &|p| self.level_source_exists(p));
            p_sprite = p_sprite.with_texture(full);
        }
        self.state.world.add_sprite(player, p_sprite);
        let mut p_col = Collider::new(pr.collider_w, pr.collider_h);
        p_col.set_layer(&self.layers, pr.collider_layer.clone());
        p_col.set_mask(&self.layers, pr.collider_mask.clone());
        self.state.world.add_collider(player, p_col);
        self.state.world.add_tag(player, Tag::new(&pr.tag));
        self.state.world.add_actor(player, Actor::local(0));

        if let Some(ref script_path) = pr.script.clone() {
            let full =
                resolve_exit_path(script_path, &self.level.path, &|p| self.level_source_exists(p));
            self.state.world.add_script(player, Script::new(&full));
            if self.script_engine.compile(&full, logs) {
                scripts_ok += 1;
            } else {
                scripts_fail += 1;
            }
        }

        if pr.camera_follow && self.state.camera_entity.is_none() {
            self.state.camera_entity = Some(player);
        }

        if scripts_ok + scripts_fail > 0 {
            let msg = format!("{} script(s) compiled, {} failed", scripts_ok, scripts_fail);
            if scripts_fail > 0 {
                logs.push(LogEntry::warn(msg));
            } else {
                logs.push(LogEntry::info(msg));
            }
        }

        let camera = self.start_camera_origin(viewport_w, viewport_h);
        let args = start_args(&self.level, 0.0, camera, (viewport_w, viewport_h));
        let res = self.script_engine.run_on_start_all(&mut self.state, logs, args);
        self.keep_start_output(res, logs);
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
        input: InputSnapshot::default(),
        mouse: MouseSnapshot::default(),
        gamepad: GamepadSnapshot::default(),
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
