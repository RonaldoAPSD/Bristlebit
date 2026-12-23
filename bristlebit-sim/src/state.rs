// state.rs — SimState: the whole of a running game, in one place.
//
// A running game used to be spread over five owners: `World`, `Simulation`,
// `ScriptEngine`, `Engine` and `PlayState`. Saving copied some of it by hand,
// so whatever nobody had thought of was lost: the random stream, the clock,
// timers, the camera (R126) and the scripts made from node graphs (R127).
//
// THE RULE: a value that can change what happens in the game belongs here.
// Then it is saved without anyone having to remember it, and later the same
// struct serves reconnecting and comparing two computers (Phase 6).
// `tests/save_and_continue.rs` in the `bristlebit` crate checks the rule: a
// saved and loaded game must stay identical to one that was never saved.
//
// What is NOT here, and why:
//   - What the project or the level file says (the level itself, layers, the
//     turn model, the world cell). It is read again when a game is loaded.
//   - Compiled scripts and copies made for scripts to read. `ScriptEngine`
//     builds them again from this.
//   - What only this screen sees: `set_local` values, HUD drawings, sounds,
//     animations being played back, the camera's smoothed position.

use std::collections::BTreeMap;

use rand::SeedableRng;
use rhai::Dynamic;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::components::AnimationClip;
use crate::random::RandomStream;
use crate::scheduler::TurnScheduler;
use crate::scripting::{CameraSettings, TimerState};
use crate::simulation::scenes::SceneFrame;
use crate::ui::UiModel;
use crate::world::{EntityId, World};

/// Everything that decides how the game goes on. See this file's header.
///
/// Maps are `BTreeMap`, never `HashMap`: they are looped over in the rules,
/// and the same state must always be written as the same text.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SimState {
    /// Entities and their components, tilemaps, fog of war and exits.
    pub world: World,
    /// `set_persistent` values: the only part that goes on to the next level.
    pub persistent: BTreeMap<String, Dynamic>,
    /// `set_global` values, which last as long as the level.
    pub globals: BTreeMap<String, Dynamic>,
    /// Animation clips the level's tiles use or a script registered.
    pub clips: BTreeMap<String, AnimationClip>,
    /// What actors have asked to do (`ctx.submit`) and not yet done.
    pub commands: BTreeMap<i64, Command>,
    /// Whose turn it is, and when everyone else's comes.
    pub scheduler: TurnScheduler,
    /// How many turns local players have finished: `get_turn_number()`.
    pub turn_number: i64,
    /// How many steps have run. `get_elapsed()` is this times the length of
    /// one step, never a clock, so it comes out the same on every machine and
    /// at every frame rate (R16).
    pub step_count: u64,
    /// Where `random_*` has got to.
    pub random: RandomStream,
    /// `start_timer` timers, by the entity that started them.
    pub timers: BTreeMap<EntityId, BTreeMap<String, TimerState>>,
    /// Entities given a script by `set_script`, whose `on_start` runs at the
    /// beginning of the next step. A list, not a set: `set_script` twice in
    /// one pass means two calls.
    pub waiting_for_on_start: Vec<EntityId>,
    /// Scripts that stopped with an error and are not called any more (D9),
    /// each with the fingerprint of the text that failed. A script whose file
    /// has changed since gets another chance.
    pub stopped_scripts: BTreeMap<String, u64>,
    /// The scripts made from the level's node graphs, by script name (R127).
    pub graph_scripts: BTreeMap<String, GraphScript>,
    /// The scene stack, bottom to top (`simulation/scenes.rs`).
    pub scenes: Vec<SceneFrame>,
    /// Open menus and the dialogue box.
    pub ui: UiModel,
    /// The camera as scripts have set it: target, zoom, bounds and speed.
    pub camera: CameraSettings,
    /// What the camera follows when no script says otherwise.
    pub camera_entity: Option<EntityId>,
}

/// A script made from a node graph. The save has to hold it, because no file
/// does: other scripts are read from their own files again after a load.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GraphScript {
    pub source: String,
    /// The event functions `source` defines.
    pub defined_fns: Vec<String>,
    /// The object's own script file, if it has one too. Only its path: the
    /// file is read again after a load, like any other script file.
    pub file: Option<String>,
}

impl SimState {
    /// An empty game that has not started. `seed` starts the random stream.
    pub fn new(seed: u64) -> Self {
        SimState {
            world: World::new(),
            persistent: BTreeMap::new(),
            globals: BTreeMap::new(),
            clips: BTreeMap::new(),
            commands: BTreeMap::new(),
            scheduler: TurnScheduler::new(),
            turn_number: 0,
            step_count: 0,
            random: RandomStream::seed_from_u64(seed),
            timers: BTreeMap::new(),
            waiting_for_on_start: Vec::new(),
            stopped_scripts: BTreeMap::new(),
            graph_scripts: BTreeMap::new(),
            scenes: Vec::new(),
            ui: UiModel::default(),
            camera: CameraSettings::default(),
            camera_entity: None,
        }
    }
}
