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

use std::collections::BTreeSet;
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
use super::writes::{MapOp, StackOp, Write};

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
        let entity_ctx = ctx.with_entity(actor as i64);
        let args = (actor as i64, entity_ctx);
        let failed = self.call(state, actor, &path, "on_input", "on_input", args, log).is_err();

        let mut guard = ctx.inner.borrow_mut();
        let pass = &mut *guard;
        pass.give_back(state);
        for call in refused_calls(pass, &state.random) {
            if self.say_once(&path, call) {
                log.push(LogEntry::warn(format!(
                    "on_input '{path}': {call} does nothing in on_input. Send a command with \
                     submit() instead, and do this in on_turn or on_update, where \
                     command_action() reads it"
                )));
            }
        }
        // Said already, just above: here the value is not stored either way.
        pass.warn_once.clear();
        self.show_and_play(pass, log);
        let ui_ops = std::mem::take(&mut pass.stack_ops).into_iter().filter_map(|op| match op {
            StackOp::Ui(op) => Some(op),
            StackOp::Scene(_) => None,
        });

        InputPass {
            commands: std::mem::take(&mut pass.pending_commands),
            ui_ops: ui_ops.collect(),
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
fn refused_calls(pass: &ScriptState, random_before: &RandomStream) -> BTreeSet<&'static str> {
    let changes = pass.writes.iter().map(Write::call);
    let maps = pass.map_ops.iter().map(|op| match op {
        MapOp::Tile(_) => "a tile call",
        MapOp::Fov(_) => "a field-of-view call",
    });
    let scenes = pass.stack_ops.iter().any(|op| matches!(op, StackOp::Scene(_)));
    let others = [
        ("set_global() or another _global call", !pass.pending_globals.is_empty()),
        (
            "set_persistent() or another _persistent call",
            !pass.pending_persistent.is_empty() || pass.pending_persistent_clear_all,
        ),
        ("a random_ call", pass.random != *random_before),
        ("load_level()", pass.pending_level.is_some()),
        ("save_game()", pass.pending_save.is_some()),
        ("load_game()", pass.pending_load.is_some()),
        ("save_data()", !pass.pending_data_saves.is_empty()),
        ("push_scene() or pop_scene()", scenes),
        ("act()", pass.pending_act_cost.is_some()),
        ("hold_turn()", pass.players.hold_turn),
    ];
    let others = others.into_iter().filter(|(_, made)| *made).map(|(name, _)| name);
    changes.chain(maps).chain(others).collect()
}
