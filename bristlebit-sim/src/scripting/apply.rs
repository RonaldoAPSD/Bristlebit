// scripting/apply.rs — the end of a script pass: `ScriptEngine::apply_ctx`
// carries out what the scripts asked for, and hands on the rest to its caller
// (`Simulation::apply_script_result`) as a `ScriptUpdateResult`.
//
// Changes to the world are carried out in the order they were asked for
// (writes.rs). `on_input` does not come through here: it may not change the game
// (input_pass.rs).

use std::collections::BTreeMap;

use crate::command::Command;
use crate::state::SimState;

use super::api::ScriptCtx;
use super::engine::ScriptEngine;
use super::state::ScriptState;
use super::types::*;

/// Puts one pass's globals or persistent values with the rest. Only the last
/// value of each key was kept, so their order does not matter.
fn apply_keyed(
    into: &mut BTreeMap<String, rhai::Dynamic>,
    changes: BTreeMap<String, PendingWrite>,
) {
    for (key, change) in changes {
        match change {
            PendingWrite::Set(value) => into.insert(key, value),
            PendingWrite::Remove => into.remove(&key),
        };
    }
}

impl ScriptState {
    /// Gives back what the pass was lent (`from_snapshot`). Taken and not
    /// copied, since the pass is over.
    pub(super) fn give_back(&mut self, sim: &mut SimState) {
        sim.globals = std::mem::take(&mut self.globals);
        sim.clips = std::mem::take(&mut self.clips);
        sim.persistent = std::mem::take(&mut self.persistent);
        sim.timers = std::mem::take(&mut self.timers);
    }
}

impl ScriptEngine {
    pub(super) fn apply_ctx(
        &mut self,
        ctx: ScriptCtx,
        sim: &mut SimState,
        log: &mut Vec<LogEntry>,
    ) -> ScriptUpdateResult {
        let mut guard = ctx.inner.borrow_mut();
        let state = &mut *guard;
        state.give_back(sim);
        sim.random = state.random.clone();

        apply_keyed(&mut sim.globals, std::mem::take(&mut state.pending_globals));
        // R9: first emptied, then given what was set after `clear_all_persistent`.
        if state.pending_persistent_clear_all {
            sim.persistent.clear();
        }
        apply_keyed(&mut sim.persistent, std::mem::take(&mut state.pending_persistent));

        // The ids given to scripts by `spawn_entity` are taken, whatever else
        // makes an entity while the changes below are carried out.
        sim.world.next_id = sim.world.next_id.max(state.next_spawn_id);
        let mut writes = std::mem::take(&mut state.writes);
        self.apply_writes(&mut writes, sim, log);

        // Step 9.6-3: capped across the whole frame, like one pass's.
        let room = super::overlay::MAX_OVERLAYS.saturating_sub(self.pending_overlays.len());
        state.pending_overlays.truncate(room);
        self.pending_overlays.append(&mut state.pending_overlays);
        self.show_and_play(state, log);

        // A second command for an actor replaces the first.
        let commands: BTreeMap<i64, Command> = std::mem::take(&mut state.pending_commands)
            .into_iter()
            .map(|c| (c.actor as i64, c))
            .collect();
        ScriptUpdateResult {
            writes,
            map_ops: std::mem::take(&mut state.map_ops),
            stack_ops: std::mem::take(&mut state.stack_ops),
            pending_level: state.pending_level.take(),
            pending_save: state.pending_save.take(),
            pending_load: state.pending_load.take(),
            camera: std::mem::take(&mut state.pending_camera),
            shake_state: state.pending_shake.take(),
            clear_hud: state.clear_hud,
            particles: std::mem::take(&mut state.pending_particles),
            commands,
            act_cost: state.pending_act_cost.take(),
            animations: std::mem::take(&mut state.pending_animations),
            flow: state.scene.flow.take(),
            hold_turn: state.players.hold_turn,
            data_saves: std::mem::take(&mut state.pending_data_saves),
        }
    }

    /// Takes over what a pass drew, played and logged. Shared by every kind of
    /// pass, `on_input` included.
    pub(super) fn show_and_play(&mut self, state: &mut ScriptState, log: &mut Vec<LogEntry>) {
        // R136: `clear_hud()` also removes what earlier passes drew.
        if state.clear_hud {
            self.pending_hud_draws.clear();
        }
        self.pending_hud_draws.append(&mut state.pending_hud_draws);
        self.pending_sounds.append(&mut state.pending_sounds);
        self.pending_spatial_sounds.append(&mut state.pending_spatial_sounds);
        // The host stops the old music before it starts the new. So a
        // `stop_music` cancels only what was asked for before it.
        if state.stop_music {
            self.pending_music = None;
            self.stop_music = true;
        }
        if state.pending_music.is_some() {
            self.pending_music = state.pending_music.take();
        }
        for text in std::mem::take(&mut state.players.warnings) {
            log.push(LogEntry::warn(text));
        }
        for text in std::mem::take(&mut state.warn_once) {
            if self.say_once("", &text) {
                log.push(LogEntry::warn(text));
            }
        }
        for text in std::mem::take(&mut state.pending_logs) {
            log.push(LogEntry::info(text));
        }
    }
}
