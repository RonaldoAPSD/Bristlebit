// simulation/step.rs — the level's scripts within one tick: `on_input`,
// `on_update`, then the turns that are due, and carrying out what each script
// pass asked for (`apply_script_result`). `tick.rs` decides when all of it
// runs. A child module, so it can use `Simulation`'s private fields.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::command::Command;
use crate::components::Controller;
use crate::scheduler::{TurnModel, ALTERNATING_COST};
use crate::scripting::{LogEntry, ScriptUpdateResult, WorldSnapshot};
use crate::world::EntityId;

use super::tick::PassInfo;
use super::{is_local_player, Simulation, TickOutput};

impl Simulation {
    /// Runs `on_input` for the local player whose turn it is, `on_update` for
    /// every scripted entity, then `on_turn` for whoever is due. The order
    /// matters: a player's command is given in the first, can be read in the
    /// second and is carried out in the third.
    pub(super) fn run_level_scripts(
        &mut self,
        snapshot: Rc<WorldSnapshot>,
        info: &PassInfo<'_>,
        external_commands: &[Command],
        logs: &mut Vec<LogEntry>,
        out: &mut TickOutput,
    ) {
        // R136: before `on_input`, the level's first pass, so that what it
        // draws is kept. Not while paused: a paused level's HUD stays up.
        self.script_engine.clear_level_hud();

        let front = self.state.scheduler.peek();
        let is_local = front.is_some_and(|f| is_local_player(&self.state.world, f));
        // R148: the actor whose turn is next may still be sliding into place.
        let waiting = front.is_some_and(|f| self.waits_for_animation(f));

        if waiting {
            // D19: a key tapped meanwhile is for the turn that is coming.
            self.state.waiting_presses.add(info.input, info.mouse, info.gamepad);
        } else if let Some(front) = front.filter(|_| is_local) {
            let mut args = info.args(&self.level.spawns, BTreeMap::new());
            std::mem::take(&mut self.state.waiting_presses).give_to(
                &mut args.input,
                &mut args.mouse,
                &mut args.gamepad,
            );
            let res = self.script_engine.run_on_input(
                &mut self.state,
                snapshot.clone(),
                logs,
                front,
                args,
            );
            self.apply_script_result(res, logs, out);
        }

        // Commands from outside count the same as an entity's own
        // `ctx.submit()`. A second one for the same actor replaces the first.
        for cmd in external_commands {
            self.state.commands.insert(cmd.actor as i64, cmd.clone());
        }

        // Taken, not copied: the passes below replace `state.commands` with
        // their own. `turn_commands` itself is read twice, by `on_update` and
        // then by the turn.
        let mut turn_commands = std::mem::take(&mut self.state.commands);
        // An order for a turn that has to wait is kept until the turn comes.
        let kept_order = front.filter(|_| waiting).and_then(|f| turn_commands.remove(&(f as i64)));

        let res = self.script_engine.run_scripts(
            &mut self.state,
            snapshot.clone(),
            logs,
            info.args(&self.level.spawns, turn_commands.clone()),
        );
        self.apply_script_result(res, logs, out);
        if let Some(order) = kept_order {
            self.state.commands.entry(order.actor as i64).or_insert(order);
        }

        // Step 9.6-1: an AI actor that held its turn this tick is done until
        // the next one, so the loop below mustn't run it again.
        let mut held = false;
        if let Some(front) = front.filter(|_| !waiting) {
            let has_command =
                turn_commands.get(&(front as i64)).map(|c| !c.action.is_empty()).unwrap_or(false);
            if !is_local || has_command {
                let consumed =
                    self.run_actor_turn(snapshot, front, is_local, turn_commands, info, logs, out);
                held = !is_local && !consumed;
            }
        }

        // Step 9.5-3: with the project's `ai_turns_per_step` above 1, keep
        // resolving turns this tick while the next actor due is AI, so that a
        // floor of forty monsters answers the player's move at once instead of
        // one monster per tick (two-thirds of a second of waiting). Each extra
        // turn gets a fresh snapshot, because the last one changed the world.
        // A level change, a pause or an animation to wait for ends it.
        let mut turns = u32::from(out.turn_triggered);
        while !held
            && turns < self.ai_turns_per_step
            && out.pending_level.is_none()
            && !self.world_paused()
        {
            let Some(next) = self.state.scheduler.peek() else { break };
            let is_ai = matches!(
                self.state.world.actors.get(&next).map(|a| a.controller),
                Some(Controller::Ai)
            );
            if !is_ai || self.waits_for_animation(next) {
                break;
            }
            let snapshot = self.world_snapshot();
            // Step 9.6-1: an AI actor that held its turn (`hold_turn`) comes
            // back next tick, not again in this one.
            if !self.run_actor_turn(snapshot, next, false, BTreeMap::new(), info, logs, out) {
                break;
            }
            turns += 1;
        }
    }

    /// The world as every script pass of one tick reads it.
    pub(super) fn world_snapshot(&self) -> Rc<WorldSnapshot> {
        Rc::new(WorldSnapshot::build(&self.state.world, &self.layers, &self.level.spawns))
    }

    /// Runs `actor`'s `on_turn`, applies the result, and — unless a `Local`
    /// actor's action was rejected, or an AI actor held its turn (Step
    /// 9.6-1, `ctx.hold_turn`) — advances `state.scheduler` and marks this
    /// step as having consumed a turn. Returns whether it did.
    #[allow(clippy::too_many_arguments)]
    fn run_actor_turn(
        &mut self,
        snapshot: Rc<WorldSnapshot>,
        actor: EntityId,
        is_local: bool,
        commands: BTreeMap<i64, Command>,
        info: &PassInfo<'_>,
        logs: &mut Vec<LogEntry>,
        out: &mut TickOutput,
    ) -> bool {
        // Step 7.5-7 (docs/bristlebit-master-plan.md §5.6): captured before
        // `commands` moves into `run_on_turn` below — `TurnModel::ActionCost`'s
        // own fallback (see the cost computation further down) needs this
        // actor's own queued command cost, if it set one.
        let command_cost = commands.get(&(actor as i64)).and_then(|c| c.cost);

        let res = self.script_engine.run_on_turn(
            &mut self.state,
            snapshot,
            logs,
            actor,
            info.args_without_input(&self.level.spawns, commands),
        );
        let act_cost = res.act_cost;
        let hold = res.hold_turn;
        self.apply_script_result(res, logs, out);

        // An AI actor's turn always counts; a Local actor's turn counts only
        // if it called `ctx.act` — see `docs/bristlebit-scripting-api.md`'s
        // "The command boundary" for why (a rejected action like a wall
        // bump costs nothing). Guarded on the scheduler's front still being
        // `actor`: `apply_script_result` above may already have removed it
        // (a self-despawn during its own on_turn).
        // Step 9.6-1: `hold_turn` gives an AI actor the same "not over yet"
        // a local actor has by not calling `act`; `act` still wins.
        let consumed = (!is_local && !hold) || act_cost.is_some();
        if consumed && self.state.scheduler.peek() == Some(actor) {
            let controller =
                self.state.world.actors.get(&actor).map(|a| a.controller).unwrap_or(Controller::Ai);
            // Step 7.5-7: `ctx.act(cost)` always wins when a script calls
            // it (unchanged); this is only the FALLBACK when it doesn't —
            // see `TurnModel`'s own doc comment (scheduler.rs) for what
            // each model means. R135: a cost that is not a number a turn
            // can take (`1.0/0.0`) counts as not given.
            if act_cost.is_some_and(|c| !c.is_finite()) {
                logs.push(LogEntry::warn(
                    "act(cost): the cost is not a finite number, so this counts as a normal turn",
                ));
            }
            let usable = |c: &f64| c.is_finite();
            let model_default = match self.turn_model {
                TurnModel::Alternating => ALTERNATING_COST as f64,
                TurnModel::Energy => {
                    let speed =
                        self.state.world.actors.get(&actor).map(|a| a.speed).unwrap_or(100).max(1);
                    ALTERNATING_COST as f64 * 100.0 / speed as f64
                }
                TurnModel::ActionCost => {
                    command_cost.filter(usable).unwrap_or(ALTERNATING_COST as f64)
                }
            };
            let cost = act_cost.filter(usable).unwrap_or(model_default).max(1.0) as u64;
            self.state.scheduler.advance(actor, controller, cost);
            out.turn_triggered = true;
            if is_local {
                self.state.turn_number += 1;
            }
        }
        consumed
    }

    /// Carries out what one script pass asked for, where that takes more than
    /// `ScriptEngine::apply_ctx` could do on its own (the turn order, files,
    /// scenes, menus), and adds to the `out`/`logs` a caller is building
    /// up across however many passes one `tick` or `on_start` makes. A level is
    /// loaded right here, so that a bad path is reported by the pass that gave
    /// it; the host changes level after the tick.
    pub(super) fn apply_script_result(
        &mut self,
        mut res: ScriptUpdateResult,
        logs: &mut Vec<LogEntry>,
        out: &mut TickOutput,
    ) {
        // Step 9-1: scene requests and flow requests from this pass.
        if !res.scene_ops.is_empty() {
            let ops = std::mem::take(&mut res.scene_ops);
            self.apply_scene_ops(ops, logs);
        }
        if res.flow.is_some() {
            out.flow = res.flow;
        }
        // Step 9-3: menu/dialogue requests.
        if !res.ui_ops.is_empty() {
            self.state.ui.apply(std::mem::take(&mut res.ui_ops));
            self.script_engine.set_ui_view(self.state.ui.clone());
        }
        // A despawned actor must not keep cycling a dead turn slot forever.
        for &id in &res.despawned {
            self.state.scheduler.remove(id);
            self.state.graph_scripts.remove(&super::graph_scripts::graph_key(id));
        }
        // Step 9.5-3: a `make_actor` joins the turn order — due now, like
        // every actor at level start. Step 9.6-1: under whoever controls it
        // by now (a `set_controller` in the same pass already applied), and
        // an actor that changed hands keeps its place but not its rank.
        for &id in &res.actors_added {
            let c =
                self.state.world.actors.get(&id).map(|a| a.controller).unwrap_or(Controller::Ai);
            self.state.scheduler.insert(id, c);
        }
        for &(id, c) in &res.controllers_changed {
            if !res.actors_added.contains(&id) {
                self.state.scheduler.set_controller(id, c);
            }
        }
        if let Some(level_path) = res.pending_level {
            match self.load_transition(&level_path) {
                Ok(next) => {
                    out.pending_level = Some(next);
                }
                Err(e) => {
                    logs.push(LogEntry::warn(format!("load_level failed: {}", e)));
                }
            }
        }
        // Step 9-7: regions and project clips, which need a file found.
        let sprite_requests = std::mem::take(&mut res.sprite_requests);
        self.apply_sprite_requests(sprite_requests, logs);
        // Step 9.5-1: tile placements, applied to the level's tilemap now,
        // so this step's physics already collides with them.
        let tile_ops = std::mem::take(&mut res.tile_ops);
        self.apply_tile_ops(tile_ops, logs);
        // Step 9.5-2: after the tiles, so a view computed in the same pass
        // that carved the floor sees that floor.
        let fov_ops = std::mem::take(&mut res.fov_ops);
        self.apply_fov_ops(fov_ops, logs);
        self.state.commands = res.commands;
        res.camera.apply_to(&mut self.state.camera);

        // Step 9.5-5: `save_data` values, each to its own small file.
        for (path, value) in std::mem::take(&mut res.data_saves) {
            if let Err(e) = crate::save::write_data_file(&path, &value) {
                logs.push(LogEntry::error(format!("save_data(\"{path}\") failed: {e}")));
            }
        }

        // R128: only noted here. `save_and_load` does them at the end of the
        // tick, once the turn is paid for and everything has moved.
        if let Some(path) = res.pending_save {
            if !self.saves_asked_for.contains(&path) {
                self.saves_asked_for.push(path);
            }
        }
        if res.pending_load.is_some() {
            self.load_asked_for = res.pending_load;
        }

        if let Some(shake) = res.shake_state {
            out.shake_state = Some(shake);
        }
        out.particles.extend(res.particles);
        // R148: counted in the game's own state, so the wait is the same on
        // every machine. Drawing the animation is up to the host.
        for animation in &res.animations {
            self.state.start_animation(animation);
        }
        out.animations.extend(res.animations);
    }
}
