// save.rs — Save/Load system for Bristlebit.

use crate::components::AnimationClip;
use crate::world::{EntityId, World};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fs;
use std::io::{self, Write};
use std::path::Path;

/// Encapsulates the entire serializable state of a game session.
#[derive(Serialize, Deserialize)]
pub struct SaveState {
    /// The current state of the ECS world.
    pub world: World,
    /// Persistent script variables. `BTreeMap`, not `HashMap` (Step 5b,
    /// docs/bristlebit-phase5-plan.md) — RON serializes a `HashMap` in
    /// whatever order its per-process-random hash state produces, so the
    /// same logical save could write out as different bytes on different
    /// runs. A `BTreeMap` always serializes key-sorted, so a save file's
    /// content is a pure function of the data — old RON saves still load
    /// unchanged either way, since RON's map syntax doesn't encode which
    /// Rust collection produced it.
    pub persistent: BTreeMap<String, rhai::Dynamic>,
    /// Level-scoped script state kept via `ctx.set_global`/`get_global`.
    /// Must survive a *mid-run* save/load or that state silently vanishes.
    /// **Defect D17** (docs/bristlebit-refactor-plan.md §3), fixed in Phase 5
    /// Step 5c (docs/bristlebit-phase5-plan.md) — before this field existed,
    /// `SaveState` held only `world` + `persistent`, so globals were
    /// dropped on every save. `#[serde(default)]` means a save file written
    /// before this field existed still loads, as an empty map — the same
    /// starting point a script sees on a fresh level load. The roguelike's
    /// per-enemy combat state (`hp`, `aware`) used to live here too, keyed
    /// by `"hp_" + id`/`"aware_" + id` — Step 7.5-3 (docs/bristlebit-master-
    /// plan.md §5.6) moved that onto a real `Vars` component instead
    /// (`components/vars.rs`), which needs no entry in `SaveState` at all:
    /// it lives directly on `World`, which already serializes it as part of
    /// the `world` field below.
    #[serde(default)]
    pub globals: BTreeMap<String, rhai::Dynamic>,
    /// Script-registered animation clip definitions — see
    /// `PlayState::clips`'s doc comment. Lost on save/load for the same
    /// reason `globals` was, fixed the same way and in the same step.
    #[serde(default)]
    pub clips: BTreeMap<String, AnimationClip>,
    /// Path to the level file this session belongs to.
    pub level_path: String,
    /// R7 (7A-3, docs/bristlebit-master-plan.md): how many turns the local
    /// player had completed at save time — `ctx.get_turn_number()`'s value.
    /// Without this, a load always resumed counting from 0. `#[serde(default)]`
    /// so a save from before this field existed still loads (resuming at 0,
    /// same as it always did).
    #[serde(default)]
    pub turn_number: u64,
    /// R7: the turn scheduler's exact (actor, due) state at save time —
    /// see `TurnScheduler::snapshot`'s own doc comment for why a full
    /// rebuild (`Simulation::rebuild_scheduler`, which resets every actor
    /// to the same due time) isn't a faithful round trip for a save taken
    /// mid-round. `#[serde(default)]` for the same reason `turn_number`
    /// has it — an older save falls back to the pre-7A-3 rebuild-from-
    /// scratch behavior (`Simulation::on_start`'s loading-save branch).
    #[serde(default)]
    pub scheduler: Vec<(EntityId, u64)>,
    /// Step 9-1 (docs/bristlebit-master-plan.md §5.8): the scene stack at the
    /// moment of saving (their entities are in `world`). Empty for a save
    /// from before scenes existed.
    #[serde(default)]
    pub scenes: Vec<crate::simulation::scenes::SceneFrame>,
    /// Step 9-3: open menus and the dialogue box at the moment of saving.
    #[serde(default)]
    pub ui: crate::ui::UiModel,
}

impl SaveState {
    /// Create a new SaveState from the current engine components.
    #[allow(clippy::too_many_arguments)]
    pub fn new(
        world: World,
        persistent: BTreeMap<String, rhai::Dynamic>,
        globals: BTreeMap<String, rhai::Dynamic>,
        clips: BTreeMap<String, AnimationClip>,
        level_path: String,
        turn_number: u64,
        scheduler: Vec<(EntityId, u64)>,
    ) -> Self {
        SaveState {
            world,
            persistent,
            globals,
            clips,
            level_path,
            turn_number,
            scheduler,
            scenes: Vec::new(),
            ui: Default::default(),
        }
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
    /// below are the save format's real, permanent load/save entry points,
    /// called only between simulation runs (`bristlebit-app`'s save/load
    /// menu), never reachable mid-step from a running `Simulation`, the
    /// actual hazard that lint exists to catch — same exemption
    /// `level.rs`'s `save`/`load` already document.
    #[allow(clippy::disallowed_methods)]
    pub fn save_to_file(&self, path: &str) -> Result<(), String> {
        let ron = self.to_ron()?;
        write_file(path, ron).map_err(|e| e.to_string())
    }

    // (Step 9.5-5's `write_data_file` is below, outside this impl.)

    /// Load a state from a RON string.
    pub fn from_ron(ron_str: &str) -> Result<Self, String> {
        ron::de::from_str(ron_str).map_err(|e| e.to_string())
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

    #[test]
    fn a_save_from_before_globals_and_clips_existed_still_loads() {
        // Defect D17 fix (Phase 5 Step 5c, docs/bristlebit-phase5-plan.md)
        // added `globals`/`clips` to SaveState; #[serde(default)] is what
        // keeps an older save file (missing both fields entirely) loading
        // instead of erroring out — same convention as World's own
        // `animators` field (Step 3c, see world.rs's own such test).
        let pre_step_5c_ron = "(world:(next_id:1,transforms:{},sprites:{},colliders:{},tags:{},scripts:{}),persistent:{},level_path:\"x.level\")";
        let restored: SaveState = ron::de::from_str(pre_step_5c_ron)
            .expect("a SaveState RON with no globals/clips keys must still deserialize");
        assert!(restored.globals.is_empty());
        assert!(restored.clips.is_empty());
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
