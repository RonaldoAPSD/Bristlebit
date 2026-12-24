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
//     how far an animation has been drawn, where a player's own `on_input`
//     has moved the camera.

use std::collections::BTreeMap;

use rand::SeedableRng;
use rhai::Dynamic;
use serde::{Deserialize, Serialize};

use crate::command::Command;
use crate::components::AnimationClip;
use crate::math::Vec2;
use crate::random::RandomStream;
use crate::scheduler::TurnScheduler;
use crate::scripting::{AnimationEvent, CameraSettings, TimerState};
use crate::simulation::graph_scripts::graph_key;
use crate::simulation::scenes::SceneFrame;
use crate::simulation::SIM_DT;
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
    /// How many turns players have finished: `get_turn_number()`.
    pub turn_number: i64,
    /// How many ticks have run. `get_elapsed()` is this times the length of
    /// one tick, never a clock, so it comes out the same on every machine and
    /// at every frame rate (R16).
    pub step_count: u64,
    /// Where `random_*` has got to.
    pub random: RandomStream,
    /// `start_timer` timers, by the entity that started them.
    pub timers: BTreeMap<EntityId, BTreeMap<String, TimerState>>,
    /// Entities whose `animate_…` is still playing, and for how many more
    /// ticks. In a turn-based game their next turn waits for it (R148), so it
    /// belongs to the game and not to the screen that draws it. New in step
    /// 1-6; a save from before it has nothing playing.
    #[serde(default)]
    pub animations: BTreeMap<EntityId, u32>,
    /// Entities given a script by `set_script`, whose `on_start` runs at the
    /// beginning of the next step. A list, not a set: `set_script` twice in
    /// one pass means two calls.
    pub waiting_for_on_start: Vec<EntityId>,
    /// Objects whose script stopped with an error and is not run for them any
    /// more (R137), each with a number for the text that failed. A script that
    /// has been corrected since gets another chance.
    #[serde(default)]
    pub stopped_entities: BTreeMap<EntityId, u64>,
    /// Scripts that stopped for every object, by path (D9): the ones that ran
    /// for too long. Before save format 3, every error did this.
    pub stopped_scripts: BTreeMap<String, u64>,
    /// The scripts made from the level's node graphs, by script name (R127).
    pub graph_scripts: BTreeMap<String, GraphScript>,
    /// The scene stack, bottom to top (`simulation/scenes.rs`).
    pub scenes: Vec<SceneFrame>,
    /// Every player's open menus and dialogue box.
    pub ui: UiModel,
    /// The camera as scripts have set it: target, zoom, bounds and speed.
    pub camera: CameraSettings,
    /// What the camera follows when no script says otherwise.
    pub camera_entity: Option<EntityId>,
    /// The middle of the camera's view, on its way to what it follows
    /// (`simulation/camera.rs`). `None` until the first tick puts it there, and
    /// in saves from before step 1-8.
    #[serde(default)]
    pub camera_position: Option<Vec2>,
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
            animations: BTreeMap::new(),
            waiting_for_on_start: Vec::new(),
            stopped_entities: BTreeMap::new(),
            stopped_scripts: BTreeMap::new(),
            graph_scripts: BTreeMap::new(),
            scenes: Vec::new(),
            ui: UiModel::default(),
            camera: CameraSettings::default(),
            camera_entity: None,
            camera_position: None,
        }
    }

    /// Drops what is kept about `id` outside the world, once it is gone from
    /// there. Left in the turn order, it would go on having turns.
    pub(crate) fn forget_entity(&mut self, id: EntityId) {
        self.scheduler.remove(id);
        self.graph_scripts.remove(&graph_key(id));
        self.timers.remove(&id);
        self.animations.remove(&id);
        self.stopped_entities.remove(&id);
    }

    /// Whether an `animate_…` of `id` is still playing: `is_animating(id)`.
    pub fn is_animating(&self, id: EntityId) -> bool {
        self.animations.contains_key(&id)
    }

    /// Starts counting an animation a script asked for. A shorter one does not
    /// cut a longer one off: a flash during a slide leaves the slide's wait.
    pub(crate) fn start_animation(&mut self, event: &AnimationEvent) {
        let (id, ticks) = (event.entity(), ticks_in(event.duration()));
        if ticks > 0 && self.world.transforms.contains_key(&id) {
            let left = self.animations.entry(id).or_insert(0);
            *left = ticks.max(*left);
        }
    }

    /// One tick less to wait for every animation.
    pub(crate) fn count_down_animations(&mut self) {
        self.animations.retain(|_, left| {
            *left = left.saturating_sub(1);
            *left > 0
        });
    }

    /// Moves every running timer on by `seconds`. One that reaches zero has
    /// fired, and stays that way until a script asks `timer_done` (D22).
    ///
    /// While a scene holds up the world, only the scenes that are running have
    /// time: `whose` names their entities (R181). `None` is everyone.
    pub(crate) fn count_down_timers(&mut self, seconds: f32, whose: Option<&[EntityId]>) {
        let timers = self
            .timers
            .iter_mut()
            .filter(|(id, _)| whose.is_none_or(|whose| whose.contains(id)))
            .flat_map(|(_, of_entity)| of_entity.values_mut());
        for timer in timers {
            if let TimerState::Running(left) = timer {
                *left -= seconds;
                if *left <= 0.0 {
                    *timer = TimerState::Fired;
                }
            }
        }
    }
}

/// How many whole ticks an animation of `seconds` takes, rounded up. The
/// little bit taken off is for lengths like `5.0 / 60.0`, which come out a
/// hair above 5. Zero, below zero and not-a-number are no wait at all.
fn ticks_in(seconds: f32) -> u32 {
    // A cast from float to int stops at the limits and turns NaN into 0.
    (seconds / SIM_DT - 0.001).ceil() as u32
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn animations_last_whole_ticks_rounded_up() {
        assert_eq!(ticks_in(5.0 / 60.0), 5);
        assert_eq!(ticks_in(0.06), 4); // 3.6 ticks
        assert_eq!(ticks_in(1.0), 60);
        assert_eq!([ticks_in(0.0), ticks_in(-1.0), ticks_in(f32::NAN)], [0, 0, 0]);
        assert_eq!(ticks_in(f32::INFINITY), u32::MAX);
    }
}
