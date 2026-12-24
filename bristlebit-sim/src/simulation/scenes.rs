// simulation/scenes.rs — the scene stack itself: pushing and popping scenes,
// running scene scripts each step, and telling the rest of the step whether
// the world is paused.
//
// Step 9-1 (docs/bristlebit-master-plan.md §5.8). The scripting half (requests,
// reads, the pass that calls scene scripts) is `scripting/scene.rs`; this is
// the half that owns state. The stack is simulation state — deterministic,
// saved with the game (`SimState::scenes`) — never presentation.
//
// The per-step rules, in `run_scene_step`:
//   1. A scene pushed since the last step gets `on_start(id, ctx)`.
//   2. The TOP scene gets `on_input(id, ctx)` — unless it was pushed this
//      same step, so the key press that opened a scene (Esc, Enter on an
//      NPC) can never also act inside it.
//   3. `on_update(id, ctx)` runs for every scene from the topmost
//      world-pausing one upward (bottom to top); scenes beneath a pausing
//      scene are paused along with the level. Not for a scene whose
//      `on_start` ran this step (R110): the pass reads one snapshot taken
//      before it, so `on_update` couldn't see a var `on_start` had just
//      set — a scene's first `on_update` is the step after its `on_start`.
//   4. With no scene left, the scene HUD is cleared (R112).
//   5. A scene whose script has failed (and so been disabled) is removed
//      from the stack with an error logged (R111) — otherwise a broken
//      world-pausing scene could never pop itself and the game would be
//      stuck behind it for good.
// The level itself runs only when no scene on the stack pauses the world —
// decided once at the START of the step, so popping a pause scene with a
// key press doesn't hand that same press to the level a moment later.

use std::collections::BTreeMap;
use std::rc::Rc;

use rhai::Dynamic;
use serde::{Deserialize, Serialize};

use crate::components::Transform;
use crate::scripting::{
    HudDraw, LogEntry, SceneInfo, SceneOp, StackOp, WorldSnapshot, BUILTIN_PAUSE_KEY,
    BUILTIN_PAUSE_SOURCE,
};
use crate::world::EntityId;

use super::tick::PassInfo;
use super::{resolve_exit_path, Simulation, TickOutput};

/// One scene on the stack. Also what a save file stores for it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SceneFrame {
    pub name: String,
    /// The script's file path, or `BUILTIN_PAUSE_KEY`.
    pub script: String,
    pub pauses_world: bool,
    #[serde(default)]
    pub data: Dynamic,
    /// The scene's own hidden entity (a bare `Transform`, nothing drawn) —
    /// the `id` its script functions receive.
    pub entity: EntityId,
    /// `on_start` has run. A loaded save restores scenes already started.
    #[serde(default = "started_default")]
    pub started: bool,
}

fn started_default() -> bool {
    true
}

impl Simulation {
    /// Whether any scene on the stack pauses the world right now.
    pub fn world_paused(&self) -> bool {
        self.state.scenes.iter().any(|s| s.pauses_world)
    }

    /// The stack's scene names, bottom to top.
    pub fn scene_names(&self) -> Vec<String> {
        self.state.scenes.iter().map(|s| s.name.clone()).collect()
    }

    /// The HUD scene scripts drew — drawn above `pending_hud_draws`.
    pub fn scene_hud_draws(&self) -> &[HudDraw] {
        &self.script_engine.pending_scene_hud_draws
    }

    /// Marks this run as an editor preview (F5): `is_editor_preview()` reads
    /// it, and `return_to_editor()` only works when it's set.
    pub fn set_editor_preview(&mut self, on: bool) {
        self.editor_preview = on;
        self.sync_scene_view();
    }

    /// Esc in play mode: opens the pause scene when no scene is open (a
    /// scene that is open handles Esc in its own `on_input`). The project's
    /// `scenes/pause.rhai` if it has one, else the built-in menu.
    pub fn request_pause(&mut self, logs: &mut Vec<LogEntry>) {
        if self.state.scenes.is_empty() && !self.state.ui.escape_closes_menu(&self.local_players) {
            self.push_scene_frame("pause".to_string(), None, true, Dynamic::UNIT, logs);
        }
    }

    /// Recompiles every restored scene's script (loading-save branch of
    /// `on_start`) and republishes the stack to scripts.
    pub(super) fn restore_scenes(&mut self, logs: &mut Vec<LogEntry>) {
        for i in 0..self.state.scenes.len() {
            let key = self.state.scenes[i].script.clone();
            if key == BUILTIN_PAUSE_KEY {
                self.script_engine.compile_str(BUILTIN_PAUSE_KEY, BUILTIN_PAUSE_SOURCE, logs);
            } else {
                self.script_engine.compile(&key, logs);
            }
        }
        self.sync_scene_view();
    }

    pub(super) fn sync_scene_view(&mut self) {
        let view = self
            .state
            .scenes
            .iter()
            .map(|s| SceneInfo {
                name: s.name.clone(),
                entity: s.entity as i64,
                pauses_world: s.pauses_world,
                data: s.data.clone(),
            })
            .collect();
        self.script_engine.set_scene_view(view, self.editor_preview);
    }

    /// Carries out one pass's scene, menu and dialogue calls, in order.
    pub(super) fn apply_stack_ops(&mut self, ops: Vec<StackOp>, logs: &mut Vec<LogEntry>) {
        let mut closed = Vec::new();
        for op in ops {
            match op {
                StackOp::Scene(SceneOp::Push { name, script, pauses_world, data }) => {
                    self.push_scene_frame(name, script, pauses_world, data, logs);
                }
                StackOp::Scene(SceneOp::Pop) => {
                    if let Some(top) = self.state.scenes.len().checked_sub(1) {
                        closed.push(self.remove_scene_at(top));
                    }
                }
                StackOp::Ui(op) => self.state.ui.apply(vec![op]),
            }
        }
        // A menu a scene opened after closing itself would have nobody to
        // answer it, and would keep the keyboard for good.
        for scene in closed {
            self.state.ui.close_owned_by(scene as i64);
        }
        self.sync_scene_view();
        self.script_engine.set_ui_view(self.state.ui.clone());
    }

    /// Removes the scene at `index`: despawns its entity and closes the
    /// menus/dialogue its script opened (Step 9-3). The caller syncs the
    /// scene view. Returns the entity.
    fn remove_scene_at(&mut self, index: usize) -> EntityId {
        let frame = self.state.scenes.remove(index);
        self.state.world.despawn(frame.entity);
        self.state.forget_entity(frame.entity);
        self.state.ui.close_owned_by(frame.entity as i64);
        self.script_engine.set_ui_view(self.state.ui.clone());
        frame.entity
    }

    /// The scenes that are running: the topmost one that pauses the world, and
    /// whatever is on top of it. The ones below are paused like the level.
    pub(super) fn active_scenes(&self) -> &[SceneFrame] {
        let first = self.state.scenes.iter().rposition(|s| s.pauses_world).unwrap_or(0);
        &self.state.scenes[first..]
    }

    /// Finds and compiles scene `name`'s script and pushes it. Logs a
    /// warning and pushes nothing if the script can't be found.
    fn push_scene_frame(
        &mut self,
        name: String,
        script: Option<String>,
        pauses_world: bool,
        data: Dynamic,
        logs: &mut Vec<LogEntry>,
    ) {
        let explicit = script.is_some();
        let wanted = script.unwrap_or_else(|| format!("scenes/{name}.rhai"));
        let full = resolve_exit_path(&wanted, &self.level.path, &|p| self.level_source_exists(p));
        let key = if self.level_source_exists(&full) {
            if !self.script_engine.compile(&full, logs) {
                return;
            }
            full
        } else if name == "pause" && !explicit {
            self.script_engine.compile_str(BUILTIN_PAUSE_KEY, BUILTIN_PAUSE_SOURCE, logs);
            BUILTIN_PAUSE_KEY.to_string()
        } else {
            logs.push(LogEntry::warn(format!("push_scene('{name}'): no script at {wanted}")));
            return;
        };
        let entity = self.state.world.spawn();
        self.state.world.add_transform(entity, Transform::new(0.0, 0.0));
        self.state.scenes.push(SceneFrame {
            name,
            script: key,
            pauses_world,
            data,
            entity,
            started: false,
        });
        self.sync_scene_view();
    }

    /// The scene half of a tick — see this file's header for the rules.
    pub(super) fn run_scene_step(
        &mut self,
        snapshot: Rc<WorldSnapshot>,
        info: &PassInfo,
        logs: &mut Vec<LogEntry>,
        outcome: &mut TickOutput,
    ) {
        if self.state.scenes.is_empty() {
            // R112: the scene HUD queue is otherwise cleared only by a scene
            // `on_update` — with no scene left, the last one's HUD would
            // stay on screen forever.
            self.script_engine.pending_scene_hud_draws.clear();
            return;
        }
        let mut calls: Vec<(EntityId, String, &'static str)> = Vec::new();
        let top_was_started = self.state.scenes.last().map(|s| s.started).unwrap_or(false);
        let mut starting = Vec::new();
        for frame in self.state.scenes.iter_mut().filter(|f| !f.started) {
            calls.push((frame.entity, frame.script.clone(), "on_start"));
            starting.push(frame.entity);
            frame.started = true;
        }
        if top_was_started {
            if let Some(top) = self.state.scenes.last() {
                calls.push((top.entity, top.script.clone(), "on_input"));
            }
        }
        for frame in self.active_scenes().iter().filter(|f| !starting.contains(&f.entity)) {
            calls.push((frame.entity, frame.script.clone(), "on_update"));
        }

        let res = self.script_engine.run_scene_pass(
            &mut self.state,
            snapshot,
            logs,
            info.args(&self.level.spawns, BTreeMap::new()),
            &calls,
        );
        self.apply_script_result(res, logs, outcome);

        // R111: drop every scene whose script is now disabled, top first.
        let mut removed = false;
        for i in (0..self.state.scenes.len()).rev() {
            let SceneFrame { entity, script, .. } = &self.state.scenes[i];
            if self.script_engine.is_stopped(&self.state, *entity, script) {
                // Opened again, it is to say again what is wrong.
                self.script_engine.forget_messages(script);
                logs.push(LogEntry::error(format!(
                    "Scene '{}' closed: its script failed (see the error above)",
                    self.state.scenes[i].name
                )));
                self.remove_scene_at(i);
                removed = true;
            }
        }
        if removed {
            self.sync_scene_view();
        }
    }
}
