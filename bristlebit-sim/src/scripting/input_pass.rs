// scripting/input_pass.rs — the `on_input` pass, and what a script may do in it.
//
// `on_input` runs only on the computer its player sits at, because only that
// one has the keyboard. Anything it changed in the game would be changed
// there and nowhere else, and two computers would no longer be playing the
// same game (R142). So it can read everything, but it can only:
//
//   - give orders: `submit`, and opening or closing its player's own menus and
//     dialogue. These are what the other computers are told (`orders.rs`);
//   - change this screen: HUD, sounds, music, particles, shake, the camera,
//     `set_local`, `log`, and leaving the program.
//
// Every other call does nothing here, and says so once in the log. This is a
// list of what gets through, not of what is stopped, so a script function
// added later is safe until someone decides otherwise.
//
// A scene's `on_input` is not one of these: scenes belong to the whole game,
// and run in `run_scene_pass`.

use std::rc::Rc;

use crate::command::Command;
use crate::random::RandomStream;
use crate::state::SimState;
use crate::ui::UiOp;
use crate::world::EntityId;

use super::api::ScriptCtx;
use super::engine::ScriptEngine;
use super::state::{PassArgs, ScriptState, WorldSnapshot};
use super::types::*;

/// What one player's `on_input` came to.
#[derive(Default)]
pub struct InputPass {
    /// For the game: these go into the player's `PlayerOrders`.
    pub commands: Vec<Command>,
    pub ui_ops: Vec<UiOp>,
    /// `on_input` stopped with an error just now.
    pub failed: bool,
    /// For this screen only.
    pub camera: super::camera::CameraWrites,
    pub shake_state: Option<ShakeState>,
    pub particles: Vec<ParticleRequest>,
    pub flow: Option<super::scene::FlowRequest>,
}

impl ScriptEngine {
    /// Runs `on_input` for `actor`, which `player` controls. `state` is as it
    /// was when this returns, except that its camera is up to the caller.
    pub fn run_on_input(
        &mut self,
        state: &mut SimState,
        snapshot: Rc<WorldSnapshot>,
        log: &mut Vec<LogEntry>,
        (player, actor): (u8, EntityId),
        args: PassArgs,
    ) -> InputPass {
        let Some(path) = state.world.scripts.get(&actor).map(|s| s.path.clone()) else {
            return InputPass::default();
        };
        let mut ctx_state = ScriptState::from_snapshot(state, snapshot, args);
        self.fill_pass_context(&mut ctx_state);
        ctx_state.ui.only = Some(player);
        let ctx = ScriptCtx::new(ctx_state);

        // A script that fails is stopped by the tick, on every computer
        // alike, and not here.
        let was_running = !self.is_script_stopped(state, &path);
        let stopped_before = state.stopped_scripts.get(&path).copied();
        let entity_ctx = ctx.with_entity(actor as i64);
        let args = (actor as i64, entity_ctx);
        self.call_lifecycle_fn(state, &path, "on_input", "on_input", args, log);
        let failed = was_running && self.is_script_stopped(state, &path);
        if failed {
            match stopped_before {
                Some(print) => state.stopped_scripts.insert(path.clone(), print),
                None => state.stopped_scripts.remove(&path),
            };
        }

        let mut pass = ctx.inner.borrow_mut();
        // Everything the pass was lent goes back, unchanged.
        state.globals = std::mem::take(&mut pass.globals);
        state.clips = std::mem::take(&mut pass.clips);
        state.persistent = std::mem::take(&mut pass.persistent);
        state.timers = std::mem::take(&mut pass.timers);

        for call in refused_calls(&pass, &state.random) {
            if self.refusals_logged.insert((path.clone(), call)) {
                log.push(LogEntry::warn(format!(
                    "on_input '{path}': {call} does nothing in on_input. Send a command with \
                     submit() instead, and do this in on_turn or on_update, where \
                     command_action() reads it"
                )));
            }
        }
        for text in std::mem::take(&mut pass.players.warnings) {
            log.push(LogEntry::warn(text));
        }
        for text in std::mem::take(&mut pass.pending_logs) {
            log.push(LogEntry::info(text));
        }
        if pass.clear_hud {
            self.pending_hud_draws.clear();
        }
        self.pending_hud_draws.append(&mut pass.pending_hud_draws);
        self.pending_sounds.append(&mut pass.pending_sounds);
        self.pending_spatial_sounds.append(&mut pass.pending_spatial_sounds);
        if pass.pending_music.is_some() {
            self.pending_music = pass.pending_music.take();
        }
        self.stop_music |= pass.stop_music;

        InputPass {
            commands: std::mem::take(&mut pass.pending_commands),
            ui_ops: std::mem::take(&mut pass.ui.ops),
            failed,
            camera: std::mem::take(&mut pass.pending_camera),
            shake_state: pass.pending_shake.take(),
            particles: std::mem::take(&mut pass.pending_particles),
            flow: pass.scene.flow.take(),
        }
    }
}

/// The calls this `on_input` made that would have changed the game, by the
/// name a script author knows them by.
fn refused_calls(pass: &ScriptState, random_before: &RandomStream) -> Vec<&'static str> {
    let made = [
        ("set_var() or another _var call", !pass.pending_vars.is_empty()),
        ("set_global() or another _global call", !pass.pending_globals.is_empty()),
        (
            "set_persistent() or another _persistent call",
            !pass.pending_persistent.is_empty() || pass.pending_persistent_clear_all,
        ),
        ("a random_ call", pass.random != *random_before),
        ("a timer call", !pass.pending_timers.is_empty()),
        ("set_velocity()", !pass.pending_velocities.is_empty()),
        ("set_position()", !pass.pending_positions.is_empty()),
        ("set_parent()", !pass.pending_parents.is_empty()),
        ("spawn_entity()", !pass.spawn_queue.is_empty()),
        ("despawn()", !pass.despawn_queue.is_empty()),
        ("load_level()", pass.pending_level.is_some()),
        ("save_game()", pass.pending_save.is_some()),
        ("load_game()", pass.pending_load.is_some()),
        ("save_data()", !pass.pending_data_saves.is_empty()),
        ("push_scene() or pop_scene()", !pass.scene.ops.is_empty()),
        ("set_script()", !pass.pending_set_script.is_empty()),
        ("set_tag()", !pass.pending_tags.is_empty()),
        ("set_glyph()", !pass.pending_glyphs.is_empty()),
        ("set_tint()", !pass.pending_colors.is_empty()),
        ("set_texture()", !pass.pending_textures.is_empty()),
        ("set_visible()", !pass.pending_visibility.is_empty()),
        ("set_layer_order()", !pass.pending_z_order.is_empty()),
        ("a sprite call", !pass.sprite_ops.is_empty()),
        ("a tile call", !pass.tile_ops.is_empty()),
        ("a field-of-view call", !pass.fov_ops.is_empty()),
        (
            "an animation clip call",
            !(pass.pending_clip_defs.is_empty()
                && pass.pending_play_clip.is_empty()
                && pass.pending_stop_clip.is_empty()
                && pass.pending_clip_speed.is_empty()
                && pass.pending_set_frame.is_empty()),
        ),
        ("an animate_ call", !pass.pending_animations.is_empty()),
        (
            "a set_collider_ call",
            !(pass.pending_collider_size.is_empty()
                && pass.pending_collider_solid.is_empty()
                && pass.pending_collider_layer.is_empty()
                && pass.pending_collider_locked.is_empty()
                && pass.pending_collider_mask.is_empty()),
        ),
        ("make_actor()", !pass.pending_actors.is_empty()),
        ("set_controller()", !pass.players.pending.is_empty()),
        ("set_speed()", !pass.pending_speed.is_empty()),
        ("act()", pass.pending_act_cost.is_some()),
        ("hold_turn()", pass.players.hold_turn),
    ];
    made.into_iter().filter(|(_, was_made)| *was_made).map(|(name, _)| name).collect()
}
