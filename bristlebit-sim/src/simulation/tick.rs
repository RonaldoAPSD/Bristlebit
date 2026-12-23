// simulation/tick.rs — `Simulation::tick`: one sixtieth of a second of the
// game, from the first key press to the last file written.
//
// This order used to be split in two. Scripts ran here, but when to run them,
// physics, collisions and the wait for an animation were decided in the crate
// that owns the window. So the rules depended on the screen: a turn-based game
// ran one step per drawn frame, and its timers went at the frame rate (R125).
// Now every caller, whether the window, a test, a replay or later a network,
// gives a tick its input and gets the same result.
//
// A tick, in order:
//   0. Before it, `read_players` turns this computer's keys into orders, and
//      runs `on_input` (simulation/players.rs).
//   1. Orders: what every player did to their menus.
//   2. Time. Animation waits, timers and animation clips move on.
//   3. Scenes, then the level's `on_update`.
//   4. The next turn, or several with `ai_turns_per_step`.
//   5. Physics and collisions.
//   6. Pushing out of walls, exits, then `on_collide`.
//   7. The camera, now that whatever it follows has moved.
//   8. Saving and loading, last, once everything above is part of the game.
//
// A scene that pauses the world leaves out the level's half: timers and clips
// in 2, and everything from the level's scripts to 6. Turn-based games never
// move things by velocity, and look for collisions only when a turn was taken.
//
// Who calls it how often is `bristlebit/src/sim.rs`'s job: 60 times a second.

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::event::EventBus;
use crate::math::Vec2;
use crate::orders::Orders;
use crate::save::SaveState;
use crate::scheduler::GameplayLoop;
use crate::scripting::{LogEntry, PassArgs, WorldSnapshot};
use crate::ui::without_menu_keys;
use crate::world::EntityId;

use super::{
    actor_has_physics, drain_diagnostics_into, is_player, Simulation, TickInput, TickOutput, SIM_DT,
};

/// What every script pass of one tick is told about the world outside.
pub(super) struct PassInfo<'a> {
    pub input: &'a InputSnapshot,
    pub mouse: MouseSnapshot,
    pub gamepad: &'a GamepadSnapshot,
    /// The top-left corner of the game's view, and its size in whole cells.
    pub camera_pos: Vec2,
    pub viewport: (usize, usize),
    /// `get_elapsed()`: the same for the whole tick.
    pub elapsed: f32,
}

impl<'a> PassInfo<'a> {
    /// `keys` is what menus left of `input`'s keys.
    pub(super) fn new(sim: &Simulation, input: &TickInput<'a>, keys: &'a InputSnapshot) -> Self {
        PassInfo {
            input: keys,
            mouse: input.mouse,
            gamepad: input.gamepad,
            camera_pos: sim.camera_top_left(),
            viewport: sim.view_cells(),
            elapsed: sim.elapsed(),
        }
    }
}

impl PassInfo<'_> {
    /// For a pass that may read the keyboard, mouse and gamepads.
    pub(super) fn args<'l>(
        &self,
        spawns: &'l BTreeMap<String, (f32, f32)>,
        commands: BTreeMap<i64, Command>,
    ) -> PassArgs<'l> {
        PassArgs {
            input: self.input.clone(),
            mouse: self.mouse,
            gamepad: self.gamepad.clone(),
            ..self.args_without_input(spawns, commands)
        }
    }

    /// For `on_turn` and `on_collide`, which must not read input: a turn is
    /// decided by commands alone, so that it can be replayed or sent.
    pub(super) fn args_without_input<'l>(
        &self,
        spawns: &'l BTreeMap<String, (f32, f32)>,
        commands: BTreeMap<i64, Command>,
    ) -> PassArgs<'l> {
        PassArgs {
            delta_time: SIM_DT,
            elapsed: self.elapsed,
            input: InputSnapshot::default(),
            mouse: MouseSnapshot::default(),
            gamepad: GamepadSnapshot::default(),
            spawns,
            camera_pos: self.camera_pos,
            commands,
            viewport_size: self.viewport,
        }
    }
}

impl Simulation {
    /// Runs one tick of a game with all its players at this computer.
    pub fn tick(&mut self, input: TickInput<'_>) -> TickOutput {
        let (orders, world_read) = self.read_players_and_world(&input);
        self.run_tick(input, &orders, world_read)
    }

    /// Runs one tick, given what every player did: `read_players`' answer here,
    /// and on the other computers of the match. See this file's header for the
    /// order, which is part of how games behave: changing it changes them.
    pub fn tick_with(&mut self, input: TickInput<'_>, orders: &Orders) -> TickOutput {
        self.run_tick(input, orders, None)
    }

    /// `world_read` is the world as `on_input` read it a moment ago, to save
    /// reading it all again. Only `tick` has one to give: between the two
    /// halves of a match's tick, the host could have changed the world.
    fn run_tick(
        &mut self,
        input: TickInput<'_>,
        orders: &Orders,
        world_read: Option<Rc<WorldSnapshot>>,
    ) -> TickOutput {
        // Starts from what `on_start` (R136) and `on_input` asked for, which
        // had no tick of their own to be answered in.
        let mut out = std::mem::take(&mut self.early_output);
        let mut logs = std::mem::take(&mut out.logs);

        // Step 9-1: decided once, here, so that closing a pause menu does not
        // hand the same key press to the level a moment later.
        let paused = self.world_paused();
        if !paused {
            // Where everything was, for pushing it back out of walls. The
            // buffer is kept from tick to tick: a level of thousands of
            // entities would otherwise allocate it again every time.
            self.state.world.snapshot_positions_into(&mut self.prev_positions);
        }

        // Step 9-3: open menus and the dialogue box get the keyboard first;
        // the keys they use are removed from what scripts see. Asked before
        // the orders, which may close the menu that takes the key.
        let widget = self.state.ui.read_keys(&self.local_players, input.input);
        let left = widget.map(|_| without_menu_keys(input.input));
        let info = PassInfo::new(self, &input, left.as_ref().unwrap_or(input.input));
        self.state.step_count += 1; // R16. After `info`, which has the time.
        self.begin_orders(orders);

        self.pass_time(paused);

        // Built once and shared by the passes below — see `WorldSnapshot`'s
        // own doc comment (scripting/state.rs) for what building it costs.
        let snapshot = self.up_to_date(world_read);
        self.run_scene_step(snapshot.clone(), &info, &mut logs, &mut out);
        if !paused {
            // A test's command for an actor replaces the actor's own.
            let commands = orders.values().flat_map(|o| &o.commands).chain(input.external_commands);
            self.run_level_scripts(snapshot, &info, commands, &mut logs, &mut out);
            if self.gameplay_loop == GameplayLoop::RealTime || out.turn_triggered {
                self.run_physics_and_collisions(&info, &mut logs, &mut out);
            }
        }
        drain_diagnostics_into(&self.state.world, &mut logs);
        self.move_camera();
        self.save_and_load(&mut logs, &mut out);
        out.logs = logs;
        out
    }

    /// `world_read` with the clips `pass_time` has moved on since, or the
    /// world read afresh.
    fn up_to_date(&self, world_read: Option<Rc<WorldSnapshot>>) -> Rc<WorldSnapshot> {
        let Some(mut snapshot) = world_read else { return self.world_snapshot() };
        match Rc::get_mut(&mut snapshot) {
            Some(read) => read.refresh_clips(&self.state.world),
            None => return self.world_snapshot(),
        }
        snapshot
    }

    /// Step 2 of a tick: everything that counts time moves on by one tick,
    /// before any script runs, so that all of them see the same moment.
    fn pass_time(&mut self, paused: bool) {
        // Also while paused: a slide or a flash goes on being drawn behind a
        // pause menu, so the wait for it goes on too.
        self.state.count_down_animations();
        if paused {
            return;
        }
        self.state.count_down_timers(SIM_DT);
        for animator in self.state.world.animators.values_mut() {
            if let Some(clip) = self.state.clips.get(&animator.clip) {
                animator.advance(clip, SIM_DT);
            } else {
                animator.just_finished = false;
            }
        }
    }

    /// Whether `actor`'s next turn has to wait for its own animation (R148).
    /// Only its own (D20): everyone else's turns, `on_update` and timers go
    /// on. Real-time games have no turn to hold up, so nothing waits there.
    pub(super) fn waits_for_animation(&self, actor: EntityId) -> bool {
        self.gameplay_loop == GameplayLoop::TurnBased && self.state.is_animating(actor)
    }

    /// The same question, asked just before the tick that counts down.
    pub(super) fn will_wait_for_animation(&self, actor: EntityId) -> bool {
        self.waits_for_animation(actor) && self.state.animations.get(&actor) > Some(&1)
    }

    /// Steps 5 and 6 of a tick: things move and touch, and scripts hear of it.
    fn run_physics_and_collisions(
        &mut self,
        info: &PassInfo<'_>,
        logs: &mut Vec<LogEntry>,
        out: &mut TickOutput,
    ) {
        // Defect D7: turn-based actors move from cell to cell with
        // `set_position`, so velocity has no meaning there.
        if self.gameplay_loop == GameplayLoop::RealTime {
            self.state.world.integrate_physics(SIM_DT);
        }
        let mut events = EventBus::new();
        self.state.world.detect_collisions(&mut events);

        let mut all_pairs = Vec::new();
        for event in events.events() {
            let world = &mut self.state.world;
            let crate::event::GameEvent::Collision { entity_a, entity_b } = event else { continue };
            let (a, b) = (*entity_a, *entity_b);
            all_pairs.push((a, b));

            // Step 7.5-6: any `Actor` with `physics` set (the default) is
            // pushed out of what it cannot enter, players and monsters alike.
            let physics_pair = if actor_has_physics(world, a) {
                Some((a, b))
            } else if actor_has_physics(world, b) {
                Some((b, a))
            } else {
                None
            };
            if let Some((mover, obstacle)) = physics_pair {
                if world.colliders.get(&obstacle).map(|c| c.solid).unwrap_or(false) {
                    world.resolve_solid_collision(mover, obstacle, &self.prev_positions);
                } else if world.tilemaps.contains_key(&obstacle) {
                    // Step 8-1: the obstacle is a whole tilemap, so push out
                    // of each solid cell it overlaps, the way the branch above
                    // pushes out of one wall entity (world/tilemap_collision.rs).
                    world.resolve_tilemap_collision(mover, obstacle);
                }
            }

            // Exits are for players only: a monster that steps onto the
            // stairs must never change the level.
            let other = if is_player(world, a) {
                b
            } else if is_player(world, b) {
                a
            } else {
                continue;
            };
            // A solid exit cannot be stood on, and a locked one does not open.
            let blocked = world.colliders.get(&other).map(|c| c.solid || c.locked).unwrap_or(false);
            if blocked {
                continue;
            }
            // Step 8-1 (R93): keyed by the exit entity's real id on `World`.
            if let Some(path) = world.exits.get(&other).cloned() {
                match self.load_transition(&path) {
                    Ok(next) => out.pending_level = Some(next),
                    Err(e) => logs.push(LogEntry::warn(format!("Exit failed: {}", e))),
                }
            }
        }

        let res = self.script_engine.run_collisions(
            &mut self.state,
            &all_pairs,
            logs,
            info.args_without_input(&self.level.spawns, BTreeMap::new()),
        );
        self.apply_script_result(res, logs, out);
    }

    /// Step 8 of a tick: writes the saves scripts asked for, then reads the
    /// one they asked to load.
    ///
    /// Last of all, because a save is the game between two ticks. Written in
    /// the middle, it lost the rest of its tick: a game saved in `on_turn` had
    /// not paid for that turn yet, and gave it again after loading (R128).
    /// Loading comes second, so that saving and loading one file in the same
    /// tick gets the new save.
    pub(super) fn save_and_load(&mut self, logs: &mut Vec<LogEntry>, out: &mut TickOutput) {
        for path in std::mem::take(&mut self.saves_asked_for) {
            let written =
                self.save().to_ron().and_then(|text| self.level_source.write_save(&path, &text));
            match written {
                Ok(()) => logs.push(LogEntry::info(format!("Game saved to {}", path))),
                Err(e) => logs.push(LogEntry::error(format!("save_game failed: {}", e))),
            }
        }
        let Some(path) = self.load_asked_for.take() else { return };
        match self.level_source.read_save(&path).and_then(|text| SaveState::from_ron(&text)) {
            // R123: the save only names its level. Without that file there is
            // nothing to load the save into, so refuse here, while this game
            // can still carry on.
            Ok(state) => match self.level_source.load_level(&state.level_path) {
                Ok(_) => out.pending_load = Some(state),
                Err(e) => logs.push(LogEntry::error(format!(
                    "load_game failed: its level '{}' can't be loaded: {e}",
                    state.level_path
                ))),
            },
            Err(e) => logs.push(LogEntry::error(format!("load_game failed: {}", e))),
        }
    }
}
