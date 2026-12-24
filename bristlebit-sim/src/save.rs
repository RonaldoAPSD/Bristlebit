// save.rs — SaveState: a saved game, as the text of a save file and back.
//
// Only the text. `LevelSource` keeps and finds it (level_source.rs), because
// this crate opens no files.

use crate::components::AnimationClip;
use crate::scheduler::TurnScheduler;
use crate::simulation::scenes::SceneFrame;
use crate::state::SimState;
use crate::ui::UiModel;
use crate::world::{EntityId, World};
use rhai::Dynamic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

/// The newest save format this program writes and reads. Raise it when a
/// change to `SimState` would make an older program misread a save, and teach
/// `from_ron` to bring the previous format up to date.
///
/// Saves made before step 1-5 have no number, which counts as 0. Format 2
/// (step 1-7) gives every menu and dialogue box a player. Format 1 needs no
/// step of its own: `UiModel` and `Controller` still read the older names.
/// Format 3 (step 1-10) says which objects stopped with an error, where older
/// ones name the script and mean every object that has it. Both are still read.
/// Format 4 (R210) has a word in a collider's mask where older ones have `[]`
/// (layers.rs).
pub const SAVE_FORMAT_VERSION: u32 = 4;

/// A saved game: `SimState`, and the two things needed to open it.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SaveState {
    /// First in the file, so that it can be read before the rest is trusted.
    pub version: u32,
    /// The level the game was in. Its file is read again on loading, for what
    /// `SimState` leaves out: spawn points, layers and the level's size.
    pub level_path: String,
    pub state: SimState,
}

/// Just the version, read from the front of any save.
#[derive(Deserialize)]
struct Version {
    #[serde(default)]
    version: u32,
}

/// A save from before step 1-5: a list of what was then copied by hand.
#[derive(Deserialize)]
struct UnnumberedSave {
    world: World,
    persistent: BTreeMap<String, Dynamic>,
    #[serde(default)]
    globals: BTreeMap<String, Dynamic>,
    #[serde(default)]
    clips: BTreeMap<String, AnimationClip>,
    level_path: String,
    #[serde(default)]
    turn_number: u64,
    #[serde(default)]
    scheduler: Vec<(EntityId, u64)>,
    #[serde(default)]
    scenes: Vec<SceneFrame>,
    #[serde(default)]
    ui: UiModel,
}

impl From<UnnumberedSave> for SaveState {
    fn from(old: UnnumberedSave) -> Self {
        // `Simulation::from_save` starts the random stream from the level's
        // seed, which is not known here. The rest starts afresh.
        let mut state = SimState::new(0);
        state.scheduler = TurnScheduler::from_pairs(&old.scheduler, |id| {
            old.world.actors.get(&id).map(|a| a.controller)
        });
        state.world = old.world;
        state.persistent = old.persistent;
        state.globals = old.globals;
        state.clips = old.clips;
        state.turn_number = i64::try_from(old.turn_number).unwrap_or(i64::MAX);
        state.scenes = old.scenes;
        state.ui = old.ui;
        SaveState { version: 0, level_path: old.level_path, state }
    }
}

impl SaveState {
    /// `state` as it is now, in the level at `level_path`.
    pub fn new(level_path: impl Into<String>, state: SimState) -> Self {
        SaveState { version: SAVE_FORMAT_VERSION, level_path: level_path.into(), state }
    }

    /// Serialize the state to a RON string.
    pub fn to_ron(&self) -> Result<String, String> {
        let config = ron::ser::PrettyConfig::new().depth_limit(4).new_line("\n".to_string());
        ron::ser::to_string_pretty(self, config).map_err(|e| e.to_string())
    }

    /// Load a state from a RON string. A save without a version number is
    /// brought up to date; one from a newer program is refused (R139), since
    /// guessing at it could quietly lose part of the game.
    pub fn from_ron(ron_str: &str) -> Result<Self, String> {
        let Version { version } = ron::de::from_str(ron_str).map_err(|e| e.to_string())?;
        match version {
            0 => ron::de::from_str::<UnnumberedSave>(ron_str).map(Into::into),
            v if v > SAVE_FORMAT_VERSION => {
                return Err(format!(
                    "it was saved by a newer version of Bristlebit \
                     (save format {v}; this one reads up to {SAVE_FORMAT_VERSION})"
                ))
            }
            _ => ron::de::from_str(ron_str),
        }
        .map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The oldest save there is: no version, globals, clips, turns or scenes.
    /// Players keep their games when the engine is updated.
    #[test]
    fn r139_a_save_from_before_version_numbers_still_opens() {
        let old = "(world:(next_id:1,transforms:{},sprites:{},colliders:{},tags:{},scripts:{}),persistent:{\"gold\":7},level_path:\"x.level\")";
        let save = SaveState::from_ron(old).expect("it must still open");
        assert_eq!((save.version, save.level_path.as_str()), (0, "x.level"));
        assert_eq!(save.state.persistent["gold"].as_int(), Ok(7));
        assert!(save.state.globals.is_empty() && save.state.scenes.is_empty());
    }

    #[test]
    fn r139_a_save_from_a_newer_version_is_refused_by_name() {
        let ron = SaveState::new("x.level", SimState::new(1)).to_ron().unwrap();
        let current = format!("version: {SAVE_FORMAT_VERSION}");
        assert!(ron.contains(&current), "{ron}");
        assert!(SaveState::from_ron(&ron).is_ok());
        // The rest may look like anything by then.
        let error = SaveState::from_ron("(version: 99, cartridge: [1, 2])").unwrap_err();
        assert!(error.contains("newer version of Bristlebit"), "{error}");
        assert!(error.contains("99"), "{error}");
    }
}
