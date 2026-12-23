// save.rs — Save/Load system for Bristlebit.

use crate::components::AnimationClip;
use crate::scheduler::TurnScheduler;
use crate::simulation::scenes::SceneFrame;
use crate::state::SimState;
use crate::ui::UiModel;
use crate::world::{EntityId, World};
use rhai::Dynamic;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// The newest save format this program writes and reads. Raise it when a
/// change to `SimState` would make an older program misread a save, and teach
/// `from_ron` to bring the previous format up to date.
///
/// Saves made before step 1-5 have no number, which counts as 0. Format 2
/// (step 1-7) gives every menu and dialogue box a player. Format 1 needs no
/// step of its own: `UiModel` and `Controller` still read the older names.
pub const SAVE_FORMAT_VERSION: u32 = 2;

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

    /// Save the state to a file.
    ///
    /// Step 7.5-9 (docs/bristlebit-master-plan.md §5.6): exempted from
    /// `clippy.toml`'s `disallowed-methods` — this and `load_from_file`
    /// below are the save format's real, permanent load/save entry points —
    /// same exemption `level.rs`'s `save`/`load` already document.
    #[allow(clippy::disallowed_methods)]
    pub fn save_to_file(&self, path: &str) -> Result<(), String> {
        let ron = self.to_ron()?;
        write_file(path, ron).map_err(|e| e.to_string())
    }

    // (Step 9.5-5's `write_data_file` is below, outside this impl.)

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

    /// Load a state from a file.
    #[allow(clippy::disallowed_methods)]
    pub fn load_from_file(path: &str) -> Result<Self, String> {
        let content = fs::read_to_string(path).map_err(|e| e.to_string())?;
        Self::from_ron(&content)
    }
}

/// Step 9.5-5: writes one script value (`save_data`) as RON. Exempt from
/// `disallowed-methods` for the same reason `SaveState::save_to_file` is:
/// it's the data format's own save entry point, run between passes.
#[allow(clippy::disallowed_methods)]
pub fn write_data_file(path: &str, value: &rhai::Dynamic) -> Result<(), String> {
    let text = ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default())
        .map_err(|e| e.to_string())?;
    write_file(path, text).map_err(|e| e.to_string())
}

/// Writes a whole file so that a crash or a full disk part-way through can
/// never cost the old one (R140). The new contents go to a temporary file in
/// the same folder first; only when they are safely on disk does that file
/// take the real one's name, which the system does in a single step.
///
/// Every file the engine and the editor save goes through here. On an error
/// the old file is untouched and the temporary one is removed.
///
/// Exempt from `disallowed-methods` like the callers above: this is a save
/// format's own entry point, never something a running step reads back.
#[allow(clippy::disallowed_methods)]
pub fn write_file(path: impl AsRef<Path>, contents: impl AsRef<[u8]>) -> io::Result<()> {
    let path = path.as_ref();
    // Through a link to the file it names, so that the link stays a link.
    let target = fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
    let name = target
        .file_name()
        .ok_or_else(|| io::Error::new(io::ErrorKind::InvalidInput, "not a file name"))?;
    let old = fs::metadata(&target).ok().map(|m| m.permissions());
    if old.as_ref().is_some_and(|p| p.readonly()) {
        // Swapping would get round the lock on some systems; respect it.
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, "the file is read-only"));
    }

    // The process number keeps two running copies out of each other's way.
    let mut temp_name = std::ffi::OsString::from(".");
    temp_name.push(name);
    temp_name.push(format!(".{}.tmp", std::process::id()));
    let temp = target.with_file_name(temp_name);

    let written = (|| {
        let mut file = fs::File::create(&temp)?;
        file.write_all(contents.as_ref())?;
        file.sync_all()?;
        drop(file);
        if let Some(permissions) = old {
            fs::set_permissions(&temp, permissions)?;
        }
        replace(&temp, &target)
    })();
    if written.is_err() {
        let _ = fs::remove_file(&temp);
    }
    written
}

/// Gives `temp` the name `target`. Windows refuses while another program has
/// the file open, which a virus scanner does for a moment after a file is
/// written, so a refusal is tried again a few times before it counts.
fn replace(temp: &Path, target: &Path) -> io::Result<()> {
    let mut result = fs::rename(temp, target);
    for _ in 0..5 {
        match &result {
            Err(e) if e.kind() == io::ErrorKind::PermissionDenied => {
                std::thread::sleep(std::time::Duration::from_millis(10));
                result = fs::rename(temp, target);
            }
            _ => break,
        }
    }
    result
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

    /// R140: a file is replaced whole, never emptied and refilled. A second
    /// name for the same file (a hard link) shows which one happened: the old
    /// contents survive under it only if the old file was left alone.
    #[test]
    #[allow(clippy::disallowed_methods)] // reading back what it wrote
    fn r140_saving_replaces_the_file_instead_of_writing_over_it() {
        let dir = std::env::temp_dir().join(format!("bristlebit-r140-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (file, old) = (dir.join("a.sav"), dir.join("old.sav"));
        let path = file.to_string_lossy().into_owned();
        write_data_file(&path, &rhai::Dynamic::from("first".to_string())).unwrap();
        std::fs::hard_link(&file, &old).unwrap();
        write_data_file(&path, &rhai::Dynamic::from("second".to_string())).unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("second"));
        assert!(std::fs::read_to_string(&old).unwrap().contains("first"), "written over in place");
        let names = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(names, 2, "the temporary copy is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
