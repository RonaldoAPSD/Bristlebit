// simulation/step.rs — Simulation's per-step execution: `step`/`late_step`,
// their `run_actor_turn` helper, and `apply_script_result` (split out of
// simulation.rs at R76, docs/bristlebit-master-plan.md §3.2 — simulation.rs
// was 791 real lines, over CLAUDE.md's 750-line limit; this is purely a
// file split, no behavior change). A genuine child module, same mechanics
// as `simulation/spawn.rs` (see that file's own header comment): Rust
// 2018+'s file+sibling-directory layout lets `simulation.rs` and
// `simulation/` coexist, so `mod step;` in simulation.rs resolves here.
// simulation.rs itself keeps the `Simulation` struct, its constructors,
// accessors, `rebuild_scheduler`/`restore_legacy_exits`, and `on_start` — this file
// is what a caller drives every step afterward.

use std::collections::{BTreeMap, HashMap};

use crate::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::components::Controller;
use crate::event::EventBus;
use crate::math::Vec2;
use crate::save::SaveState;
use crate::scheduler::{TurnModel, ALTERNATING_COST};
use crate::scripting::{LogEntry, PassArgs, ScriptUpdateResult, WorldSnapshot};
use crate::world::EntityId;

use super::{
    actor_has_physics, drain_diagnostics_into, is_local_player, Simulation, StepInput, StepOutcome,
};

impl Simulation {
    /// One simulation step: advance animators, run `on_input` for whichever
    /// local actor the scheduler is waiting on, merge in
    /// `external_commands` (the seam-2 fix), run the housekeeping
    /// `on_update` pass for every scripted entity, then `on_turn` for
    /// whichever single actor is due (if it has a command, or is AI).
    /// Mirrors `bristlebit::play::PlayState::update`'s former body exactly —
    /// see that history for why the pass order (on_update before on_turn,
    /// not after) is load-bearing, not arbitrary.
    pub fn step(&mut self, input: StepInput<'_>) -> StepOutcome {
        let StepInput {
            input: input_snapshot,
            mouse: mouse_snapshot,
            gamepad: gamepad_snapshot,
            external_commands,
            animating,
            camera_origin,
            sim_dt,
            elapsed,
            viewport_w,
            viewport_h,
        } = input;

        // R16: counts this call — see `SimState::step_count`.
        self.state.step_count += 1;

        // R136: starts from what the level's `on_start` or `on_load` asked
        // for, which had no step of its own to be answered in.
        let mut outcome = std::mem::take(&mut self.start_outcome);
        let mut logs = Vec::new();

        // Step 9-1 (docs/bristlebit-master-plan.md §5.8): a world-pausing scene
        // holds the level — animators, every level pass, collisions (see
        // `late_step`). Decided once, here, at the start of the step.
        let paused = self.world_paused();
        self.paused_this_step = paused;

        // Step 9-3: open menus / the dialogue box get the keyboard first;
        // the keys they use are removed from what scripts see this step.
        let filtered_input = self.state.ui.handle_input(input_snapshot);
        if filtered_input.is_some() {
            self.script_engine.set_ui_view(self.state.ui.clone());
        }
        let input_snapshot = filtered_input.as_ref().unwrap_or(input_snapshot);

        // Advance every Animator before scripts run this step, so
        // `clip_finished(id)` reflects this tick, not last step's.
        for animator in self.state.world.animators.values_mut().filter(|_| !paused) {
            if let Some(clip) = self.state.clips.get(&animator.clip) {
                animator.advance(clip, sim_dt);
            } else {
                animator.just_finished = false;
            }
        }

        // Built once per step, shared (via cheap `Rc::clone`) across
        // on_input/on_update/on_turn below — see `WorldSnapshot`'s own doc
        // comment (scripting/state.rs) for the perf regression this fixes.
        let world_snapshot = self.world_snapshot();

        // Step 9-1: scene scripts run first; a paused level stops here.
        self.run_scene_step(
            world_snapshot.clone(),
            super::scenes::SceneStepInput {
                input: input_snapshot,
                mouse: mouse_snapshot,
                gamepad: gamepad_snapshot,
                camera_origin,
                sim_dt,
                elapsed,
                viewport: (viewport_w, viewport_h),
            },
            &mut logs,
            &mut outcome,
        );
        if paused {
            drain_diagnostics_into(&self.state.world, &mut logs);
            outcome.logs = logs;
            return outcome;
        }

        // R136: before `on_input`, the level's first pass, so that what it
        // draws is kept. Not while paused: a paused level's HUD stays up.
        self.script_engine.clear_level_hud();

        let front = self.state.scheduler.peek();
        let is_local = front
            .map(|f| {
                matches!(
                    self.state.world.actors.get(&f).map(|a| a.controller),
                    Some(Controller::Local(_))
                )
            })
            .unwrap_or(false);

        if let Some(front) = front {
            if is_local {
                let input_res = self.script_engine.run_on_input(
                    &mut self.state,
                    world_snapshot.clone(),
                    &mut logs,
                    front,
                    PassArgs {
                        delta_time: sim_dt,
                        elapsed,
                        input: input_snapshot.clone(),
                        mouse: mouse_snapshot,
                        gamepad: gamepad_snapshot.clone(),
                        spawns: &self.level.spawns,
                        camera_pos: camera_origin,
                        commands: BTreeMap::new(),
                        viewport_size: (viewport_w, viewport_h),
                    },
                    animating,
                );
                self.apply_script_result(input_res, &mut logs, &mut outcome);
            }
        }

        // Seam-2 fix: merge externally-supplied commands in — same effect
        // as an entity's own `ctx.submit()` during `on_input`, just sourced
        // from outside instead. Overwrites on a matching actor id, same
        // "last write wins" rule `ScriptState::pending_commands` already has.
        for cmd in external_commands {
            self.state.commands.insert(cmd.actor as i64, cmd.clone());
        }

        // Taken, not copied: the passes below replace `state.commands` with
        // their own. `turn_commands` itself is read twice, by the
        // housekeeping pass and then by `run_actor_turn`.
        let turn_commands = std::mem::take(&mut self.state.commands);

        let res = self.script_engine.run_scripts(
            &mut self.state,
            world_snapshot.clone(),
            &mut logs,
            PassArgs {
                delta_time: sim_dt,
                elapsed,
                input: input_snapshot.clone(),
                mouse: mouse_snapshot,
                gamepad: gamepad_snapshot.clone(),
                spawns: &self.level.spawns,
                camera_pos: camera_origin,
                commands: turn_commands.clone(),
                viewport_size: (viewport_w, viewport_h),
            },
            animating,
        );
        self.apply_script_result(res, &mut logs, &mut outcome);

        // Step 9.6-1: an AI actor that held its turn this step is done until
        // the next one — the batch below mustn't run it again.
        let mut held = false;
        if let Some(front) = front {
            let has_command =
                turn_commands.get(&(front as i64)).map(|c| !c.action.is_empty()).unwrap_or(false);
            if !is_local || has_command {
                let consumed = self.run_actor_turn(
                    world_snapshot,
                    front,
                    is_local,
                    turn_commands,
                    sim_dt,
                    elapsed,
                    camera_origin,
                    viewport_w,
                    viewport_h,
                    animating,
                    &mut logs,
                    &mut outcome,
                );
                held = !is_local && !consumed;
            }
        }

        // Step 9.5-3: with the project's `ai_turns_per_step` above 1, keep
        // resolving turns this step while the next actor due is AI — so a
        // floor of forty monsters answers the player's move in the same
        // frame, instead of one monster per frame (two-thirds of a second
        // of waiting at 60 fps). Each extra turn gets a fresh snapshot: the
        // last one changed the world. A level change or a pause ends it.
        let mut turns = u32::from(outcome.turn_triggered);
        while !held
            && turns < self.ai_turns_per_step
            && outcome.pending_level.is_none()
            && !self.world_paused()
        {
            let Some(next) = self.state.scheduler.peek() else { break };
            if !matches!(
                self.state.world.actors.get(&next).map(|a| a.controller),
                Some(Controller::Ai)
            ) {
                break;
            }
            let snapshot = self.world_snapshot();
            // Step 9.6-1: an AI actor that held its turn (`hold_turn`) comes
            // back next step, not again in this one.
            let consumed = self.run_actor_turn(
                snapshot,
                next,
                false,
                BTreeMap::new(),
                sim_dt,
                elapsed,
                camera_origin,
                viewport_w,
                viewport_h,
                animating,
                &mut logs,
                &mut outcome,
            );
            if !consumed {
                break;
            }
            turns += 1;
        }

        drain_diagnostics_into(&self.state.world, &mut logs);
        outcome.logs = logs;
        outcome
    }

    /// The world as every script pass of one step reads it.
    fn world_snapshot(&self) -> std::rc::Rc<WorldSnapshot> {
        std::rc::Rc::new(WorldSnapshot::build(&self.state.world, &self.layers, &self.level.spawns))
    }

    /// Runs `actor`'s `on_turn`, applies the result, and — unless a `Local`
    /// actor's action was rejected, or an AI actor held its turn (Step
    /// 9.6-1, `ctx.hold_turn`) — advances `state.scheduler` and marks this
    /// step as having consumed a turn. Returns whether it did.
    #[allow(clippy::too_many_arguments)]
    fn run_actor_turn(
        &mut self,
        snapshot: std::rc::Rc<WorldSnapshot>,
        actor: EntityId,
        is_local: bool,
        commands: BTreeMap<i64, Command>,
        sim_dt: f32,
        elapsed: f32,
        camera_origin: Vec2,
        viewport_w: usize,
        viewport_h: usize,
        animating: &[EntityId],
        logs: &mut Vec<LogEntry>,
        outcome: &mut StepOutcome,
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
            PassArgs {
                delta_time: sim_dt,
                elapsed,
                input: InputSnapshot::default(),
                mouse: MouseSnapshot::default(),
                gamepad: GamepadSnapshot::default(),
                spawns: &self.level.spawns,
                camera_pos: camera_origin,
                commands,
                viewport_size: (viewport_w, viewport_h),
            },
            animating,
        );
        let act_cost = res.act_cost;
        let hold = res.hold_turn;
        self.apply_script_result(res, logs, outcome);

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
            outcome.turn_triggered = true;
            if is_local {
                self.state.turn_number += 1;
            }
        }
        consumed
    }

    /// The late phase: resolve solid collisions and exit triggers from this
    /// step's collision events, then run `on_collide` for every pair
    /// involving a scripted entity. `camera_origin` is the same value the
    /// preceding `step()` call already computed this step (the camera
    /// doesn't move between the two) — a small, deliberate addition beyond
    /// docs/bristlebit-phase5.5-plan.md's literal `late_step` sketch, since
    /// `ScriptEngine::run_collisions` requires one exactly like `step` does.
    pub fn late_step(
        &mut self,
        events: &EventBus,
        prev_positions: &HashMap<EntityId, Vec2>,
        camera_origin: Vec2,
        sim_dt: f32,
        elapsed: f32,
        viewport_w: usize,
        viewport_h: usize,
    ) -> StepOutcome {
        let mut outcome = StepOutcome::default();
        let mut logs = Vec::new();
        let mut all_pairs = Vec::new();
        // Step 9-1: a paused world has no collisions to resolve this step.
        if self.paused_this_step {
            return outcome;
        }

        for event in events.events() {
            let world = &mut self.state.world;
            let crate::event::GameEvent::Collision { entity_a, entity_b } = event else { continue };
            let (a, b) = (*entity_a, *entity_b);
            all_pairs.push((a, b));

            // 7.5-6 (docs/bristlebit-master-plan.md §5.6): solid-collision
            // resolution now covers any `Actor` with `physics` set
            // (default true), not just the local player — split out from
            // the exit-tile check below, which stays local-player-only (an
            // AI actor stepping onto stairs must never trigger a level
            // transition; `actor_has_physics` says nothing about who
            // should be allowed to change levels). The local player's own
            // resolution used to happen inline in the branch below; it
            // still does, just through this shared path now instead of a
            // second, duplicate call.
            let physics_pair = if actor_has_physics(world, a) {
                Some((a, b))
            } else if actor_has_physics(world, b) {
                Some((b, a))
            } else {
                None
            };
            if let Some((mover, obstacle)) = physics_pair {
                if world.colliders.get(&obstacle).map(|c| c.solid).unwrap_or(false) {
                    world.resolve_solid_collision(mover, obstacle, prev_positions);
                } else if world.tilemaps.contains_key(&obstacle) {
                    // Step 8-1: the obstacle is a whole tilemap — push out
                    // of each overlapped solid cell, the same way this
                    // branch above pushes out of one wall entity (see
                    // world/tilemap_collision.rs's header for the contract).
                    world.resolve_tilemap_collision(mover, obstacle);
                }
            }

            let other = if is_local_player(world, a) {
                b
            } else if is_local_player(world, b) {
                a
            } else {
                continue;
            };
            // Solid pairs already got their resolution above (`physics_pair`
            // covers the local player too, since `Actor::local` defaults
            // `physics: true`) — only a non-solid collider (an exit tile)
            // still needs handling here.
            if world.colliders.get(&other).map(|c| c.solid).unwrap_or(false) {
                continue;
            }
            let locked = world.colliders.get(&other).map(|c| c.locked).unwrap_or(false);
            // Step 8-1 (R93): keyed by the exit entity's real id on `World`
            // itself, not a Simulation-side map rebuilt from tile order.
            if let Some(path) = world.exits.get(&other).cloned() {
                if !locked {
                    match self.load_transition(&path) {
                        Ok(next) => {
                            outcome.pending_level = Some(next);
                        }
                        Err(e) => {
                            logs.push(LogEntry::warn(format!("Exit failed: {}", e)));
                        }
                    }
                }
            }
        }

        let res = self.script_engine.run_collisions(
            &mut self.state,
            &all_pairs,
            &mut logs,
            PassArgs {
                delta_time: sim_dt,
                elapsed,
                input: InputSnapshot::default(),
                mouse: MouseSnapshot::default(),
                gamepad: GamepadSnapshot::default(),
                spawns: &self.level.spawns,
                camera_pos: camera_origin,
                commands: BTreeMap::new(),
                viewport_size: (viewport_w, viewport_h),
            },
        );
        self.apply_script_result(res, &mut logs, &mut outcome);
        drain_diagnostics_into(&self.state.world, &mut logs);
        outcome.logs = logs;
        outcome
    }

    /// Carries out what one script pass asked for, where that takes more than
    /// `ScriptEngine::apply_ctx` could do on its own (the turn order, files,
    /// scenes, menus), and adds to the `outcome`/`logs` a caller is building
    /// up across however many passes one `step`/`late_step`/`on_start` call
    /// makes. `pending_level`/`pending_save`/`pending_load` are resolved
    /// (loaded/written) right here rather than left as raw paths — the
    /// caller only ever sees an already-loaded `LevelData`/`SaveState`.
    pub(super) fn apply_script_result(
        &mut self,
        mut res: ScriptUpdateResult,
        logs: &mut Vec<LogEntry>,
        outcome: &mut StepOutcome,
    ) {
        // Step 9-1: scene requests and flow requests from this pass.
        if !res.scene_ops.is_empty() {
            let ops = std::mem::take(&mut res.scene_ops);
            self.apply_scene_ops(ops, logs);
        }
        if res.flow.is_some() {
            outcome.flow = res.flow;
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
                    outcome.pending_level = Some(next);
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
        // Step 9-2: before the save below, so that a pass that moves the
        // camera and saves keeps the camera it asked for.
        res.camera.apply_to(&mut self.state.camera);

        // Step 9.5-5: `save_data` values, each to its own small file.
        for (path, value) in std::mem::take(&mut res.data_saves) {
            if let Err(e) = crate::save::write_data_file(&path, &value) {
                logs.push(LogEntry::error(format!("save_data(\"{path}\") failed: {e}")));
            }
        }

        if let Some(save_path) = res.pending_save {
            // Last of all, once `state` has everything this pass did. What is
            // left of the step is lost, though: R128, step 1-6.
            if let Err(e) = self.save().save_to_file(&save_path) {
                logs.push(LogEntry::error(format!("save_game failed: {}", e)));
            } else {
                logs.push(LogEntry::info(format!("Game saved to {}", save_path)));
            }
        }

        if let Some(load_path) = res.pending_load {
            match SaveState::load_from_file(&load_path) {
                // R123: the save only names its level. Without that file
                // there is nothing to load the save into, so refuse here,
                // while this game can still carry on.
                Ok(state) => match self.level_source.load_level(&state.level_path) {
                    Ok(_) => outcome.pending_load = Some(state),
                    Err(e) => logs.push(LogEntry::error(format!(
                        "load_game failed: its level '{}' can't be loaded: {e}",
                        state.level_path
                    ))),
                },
                Err(e) => {
                    logs.push(LogEntry::error(format!("load_game failed: {}", e)));
                }
            }
        }

        if let Some(shake) = res.shake_state {
            outcome.shake_state = Some(shake);
        }
        outcome.particles.extend(res.particles);
        outcome.animations.extend(res.animations);
    }
}
