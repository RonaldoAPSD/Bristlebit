// scripting/writes.rs — `Write`: one change a script asked for, and carrying a
// list of them out.
//
// Scripts never change the world while they run. They read a snapshot, and
// every change waits until the whole pass is over, so that each script in it
// sees the same world. Until step 1-10 each kind of change waited in a list of
// its own: all colours were applied, then all images, then all clips, and so
// on. The order a script made its calls in was lost between two kinds (R149):
// `set_tint` right after `play_project_clip` lost the tint, because the clip was
// always set last, and setting a clip clears the tint.
//
// Now there is one list, and changes are carried out in the order of the calls,
// across all the scripts of the pass.
//
// Some calls are kept apart, because nothing in this list can tell in which
// order the two happened:
//   - globals and persistent values: only the last value of each key counts;
//   - tiles and the field of view (`MapOp`), in their own order. A generated
//     level sets thousands of tiles, and those are cheapest in one go;
//   - scenes, menus and dialogue (`StackOp`), in their own order;
//   - what only the screen or the speakers get.

use std::collections::VecDeque;

use crate::color::Color;
use crate::components::{
    Actor, AnimationClip, Animator, Collider, Controller, Script, Sprite, SpriteSource, Tag,
    Transform,
};
use crate::layers::CollisionMask;
use crate::state::SimState;
use crate::ui::UiOp;
use crate::world::{EntityId, World};

use super::engine::ScriptEngine;
use super::fov_api::FovOp;
use super::scene::SceneOp;
use super::sprite::SpriteOp;
use super::tiles::TileOp;
use super::types::*;

/// One change to the world. The number in front is the entity it is for, as
/// the script gave it: it may not exist, and then nothing happens.
#[derive(Debug)]
pub(crate) enum Write {
    Spawn(Box<SpawnRequest>),
    Despawn(i64),
    Velocity(i64, f32, f32),
    Position(i64, f32, f32),
    /// The new parent, or a negative number for none, and whether to stay in
    /// the same place on the map.
    Parent(i64, i64, bool),
    Glyph(i64, char),
    Tint(i64, Color, Color),
    Visible(i64, bool),
    LayerOrder(i64, i32),
    Texture(i64, String),
    Sprite(SpriteOp),
    DefineClip(String, AnimationClip),
    /// The clip's name, and whether to stop on its last frame.
    PlayClip(i64, String, bool),
    StopClip(i64),
    ClipSpeed(i64, f32),
    Frame(i64, usize),
    Tag(i64, String),
    Var(i64, String, PendingWrite),
    Script(i64, String),
    ColliderSize(i64, f32, f32),
    ColliderSolid(i64, bool),
    ColliderLayer(i64, String),
    ColliderLocked(i64, bool),
    ColliderMask(i64, CollisionMask),
    MakeActor(i64, u32),
    Controller(i64, Controller),
    Speed(i64, u32),
    Timer(EntityId, String, TimerWrite),
    /// Only the wait for it (`SimState::animations`). Drawing it is up to the
    /// host, which gets `ScriptUpdateResult::animations`.
    Animate(AnimationEvent),
}

/// A change to the level's tilemap or to what can be seen of it.
#[derive(Debug, Clone, PartialEq)]
pub enum MapOp {
    Tile(TileOp),
    Fov(FovOp),
}

/// A scene, menu or dialogue call.
#[derive(Debug, Clone)]
pub enum StackOp {
    Scene(SceneOp),
    Ui(UiOp),
}

impl Write {
    /// What a script author calls it, for the warning that it does nothing in
    /// `on_input` (input_pass.rs).
    pub(super) fn call(&self) -> &'static str {
        match self {
            Write::Spawn(_) => "spawn_entity()",
            Write::Despawn(_) => "despawn()",
            Write::Velocity(..) => "set_velocity()",
            Write::Position(..) => "set_position()",
            Write::Parent(..) => "set_parent()",
            Write::Glyph(..) => "set_glyph()",
            Write::Tint(..) => "set_tint()",
            Write::Visible(..) => "set_visible()",
            Write::LayerOrder(..) => "set_layer_order()",
            Write::Texture(..) => "set_texture()",
            Write::Sprite(_) => "a sprite call",
            Write::DefineClip(..)
            | Write::PlayClip(..)
            | Write::StopClip(_)
            | Write::ClipSpeed(..)
            | Write::Frame(..) => "an animation clip call",
            Write::Tag(..) => "set_tag()",
            Write::Var(..) => "set_var() or another _var call",
            Write::Script(..) => "set_script()",
            Write::ColliderSize(..)
            | Write::ColliderSolid(..)
            | Write::ColliderLayer(..)
            | Write::ColliderLocked(..)
            | Write::ColliderMask(..) => "a set_collider_ call",
            Write::MakeActor(..) => "make_actor()",
            Write::Controller(..) => "set_controller()",
            Write::Speed(..) => "set_speed()",
            Write::Timer(..) => "a timer call",
            Write::Animate(_) => "an animate_ call",
        }
    }

    /// Whether it takes a tileset or clip file, which only `Simulation` can
    /// find (simulation/sprites.rs).
    fn needs_a_file(&self) -> bool {
        matches!(self, Write::Sprite(SpriteOp::Region(..) | SpriteOp::ProjectClip(..)))
    }
}

/// Whether `id` can be given something new. Without this, `set_tag` or
/// `play_clip` on an entity that is gone left a component that belonged to
/// nothing (R10).
fn exists(world: &World, id: i64) -> bool {
    world.transforms.contains_key(&(id as EntityId))
}

impl ScriptEngine {
    /// Carries `writes` out in order, and removes them. Stops in front of one
    /// that takes a file; `Simulation::apply_writes` does that one, and then
    /// calls this again for the rest.
    pub(crate) fn apply_writes(
        &mut self,
        writes: &mut VecDeque<Write>,
        sim: &mut SimState,
        log: &mut Vec<LogEntry>,
    ) {
        while let Some(write) = writes.pop_front() {
            if write.needs_a_file() {
                writes.push_front(write);
                return;
            }
            self.apply_write(write, sim, log);
        }
    }

    fn apply_write(&mut self, write: Write, sim: &mut SimState, log: &mut Vec<LogEntry>) {
        let world = &mut sim.world;
        match write {
            Write::Spawn(new) => {
                let id = new.id;
                world.transforms.insert(id, Transform::new(new.x, new.y));
                world.sprites.insert(id, Sprite::new(new.glyph, new.fg, new.bg, new.z));
                if !new.tag.is_empty() {
                    world.add_tag(id, Tag::new(&new.tag));
                }
                let mut col = Collider::new(new.w, new.h);
                col.solid = new.solid;
                col.set_layer(&self.layers, new.layer);
                world.add_collider(id, col);
            }
            Write::Despawn(id) => {
                let id = id as EntityId;
                world.despawn(id);
                sim.forget_entity(id);
            }

            Write::Velocity(id, vx, vy) => {
                if let Some(tf) = world.transforms.get_mut(&(id as EntityId)) {
                    tf.velocity.x = vx;
                    tf.velocity.y = vy;
                }
            }
            Write::Position(id, x, y) => {
                if let Some(tf) = world.transforms.get_mut(&(id as EntityId)) {
                    tf.position.x = x;
                    tf.position.y = y;
                }
            }
            Write::Parent(id, parent, keep_world) => {
                if parent < 0 {
                    world.set_parent(id as EntityId, None, keep_world);
                } else if exists(world, parent) {
                    // Not to one that is gone, perhaps by a call just before
                    // this one: its place on the map would be lost.
                    world.set_parent(id as EntityId, Some(parent as EntityId), keep_world);
                }
            }

            // Only means something for a sprite that shows a character. For
            // any other it does nothing, like every setter on the wrong thing.
            Write::Glyph(id, new) => {
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    if let SpriteSource::Glyph { ch, .. } = &mut sp.source {
                        *ch = new;
                    }
                }
            }
            Write::Tint(id, fg, back) => {
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    sp.tint = fg;
                    if let SpriteSource::Glyph { bg, .. } = &mut sp.source {
                        *bg = back;
                    }
                }
            }
            Write::Visible(id, on) => {
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    sp.visible = on;
                }
            }
            Write::LayerOrder(id, z) => {
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    sp.layer = z;
                }
            }
            Write::Texture(id, path) => {
                // Step 9-6: project-relative, like a tile's own texture.
                let path = self.resolve_path(&path);
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    sp.source = SpriteSource::Texture { path, src: None };
                }
            }
            Write::Sprite(op) => super::sprite::apply_sprite_op(world, op),

            Write::DefineClip(name, clip) => {
                sim.clips.insert(name, clip);
            }
            // Points the sprite at the clip and starts it from the beginning.
            Write::PlayClip(id, name, oneshot) => {
                if !exists(world, id) {
                    return;
                }
                let animator = world
                    .animators
                    .entry(id as EntityId)
                    .or_insert_with(|| Animator::new(name.clone()));
                animator.clip = name.clone();
                animator.frame = 0;
                animator.elapsed = 0.0;
                animator.playing = true;
                animator.oneshot = oneshot;
                if let Some(sp) = world.sprites.get_mut(&(id as EntityId)) {
                    sp.source = SpriteSource::Clip { name };
                }
            }
            Write::StopClip(id) => {
                if let Some(a) = world.animators.get_mut(&(id as EntityId)) {
                    a.playing = false;
                }
            }
            // R5: kept finite and in bounds before it reaches the animator.
            Write::ClipSpeed(id, speed) => {
                if let Some(a) = world.animators.get_mut(&(id as EntityId)) {
                    a.speed = if speed.is_finite() { speed.clamp(0.0, 64.0) } else { 0.0 };
                }
            }
            Write::Frame(id, frame) => {
                if let Some(a) = world.animators.get_mut(&(id as EntityId)) {
                    a.frame = frame;
                    a.elapsed = 0.0;
                }
            }

            Write::Tag(id, name) => {
                if exists(world, id) {
                    world.add_tag(id as EntityId, Tag::new(&name));
                }
            }
            Write::Var(id, key, value) => {
                if !exists(world, id) {
                    return;
                }
                let vars = &mut world.vars.entry(id as EntityId).or_default().values;
                match value {
                    PendingWrite::Set(v) => vars.insert(key, v),
                    PendingWrite::Remove => vars.remove(&key),
                };
            }
            // A file that does not compile is reported by `compile` and never
            // attached. One that does gets its `on_start` at the beginning of
            // the next step (`run_scripts`).
            Write::Script(id, path) => {
                if !exists(world, id) {
                    return;
                }
                // Step 9-6: project-relative, like the level's own scripts.
                let path = self.resolve_path(&path);
                if self.compile(&path, log) {
                    let id = id as EntityId;
                    world.scripts.insert(id, Script::new(path));
                    sim.stopped_entities.remove(&id);
                    sim.waiting_for_on_start.push(id);
                }
            }

            Write::ColliderSize(id, w, h) => {
                if let Some(col) = world.colliders.get_mut(&(id as EntityId)) {
                    col.width = w;
                    col.height = h;
                }
            }
            Write::ColliderSolid(id, on) => {
                if let Some(col) = world.colliders.get_mut(&(id as EntityId)) {
                    col.solid = on;
                }
            }
            Write::ColliderLayer(id, layer) => {
                if let Some(col) = world.colliders.get_mut(&(id as EntityId)) {
                    col.set_layer(&self.layers, layer);
                }
            }
            Write::ColliderLocked(id, on) => {
                if let Some(col) = world.colliders.get_mut(&(id as EntityId)) {
                    col.locked = on;
                }
            }
            Write::ColliderMask(id, mask) => {
                if let Some(col) = world.colliders.get_mut(&(id as EntityId)) {
                    col.set_mask(&self.layers, mask);
                }
            }

            // Step 9.5-3: it joins the turn order, due now, like every actor
            // at the start of a level.
            Write::MakeActor(id, speed) => {
                let id = id as EntityId;
                if world.transforms.contains_key(&id) && !world.actors.contains_key(&id) {
                    world.add_actor(id, Actor::ai(speed));
                    sim.scheduler.insert(id, Controller::Ai);
                }
            }
            // Step 9.6-1: an actor that changes hands keeps its place in the
            // turn order, but not its rank among those due at the same time.
            Write::Controller(id, controller) => {
                if let Some(actor) = world.actors.get_mut(&(id as EntityId)) {
                    actor.controller = controller;
                    sim.scheduler.set_controller(id as EntityId, controller);
                }
            }
            Write::Speed(id, speed) => {
                if let Some(actor) = world.actors.get_mut(&(id as EntityId)) {
                    actor.speed = speed;
                }
            }

            Write::Timer(id, name, change) => {
                // Not for an entity that despawned itself a moment ago: nobody
                // would ever ask for that timer or throw it away.
                if !world.transforms.contains_key(&id) && !world.scripts.contains_key(&id) {
                    return;
                }
                let state = match change {
                    TimerWrite::Start(seconds) => TimerState::Running(seconds),
                    TimerWrite::Cancel => TimerState::Cancelled,
                    TimerWrite::Consume => TimerState::Consumed,
                };
                sim.timers.entry(id).or_default().insert(name, state);
            }
            Write::Animate(event) => sim.start_animation(&event),
        }
    }
}
