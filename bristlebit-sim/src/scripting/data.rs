// scripting/data.rs — small named values a game keeps on disk between
// runs: `save_data(path, value)` and `load_data(path)`.
//
// Step 9.5-5 (docs/bristlebit-master-plan.md §5.8.5), for the shooter's high
// score and options. `save_game`/`load_game` store a whole game — world,
// scenes, everything — which is the wrong tool for "the best score anyone
// has reached on this machine": that has to survive starting a NEW game.
// These store one script value (a number, a string, a map of them) in its
// own small RON file instead.
//
// Paths work exactly as `save_game`'s do: the host decides which folder they
// mean (`LevelSource::read_save` and `write_save`), which is the project's.
// Writing happens after the pass (`Simulation::apply_script_result`); reading
// happens at once. A missing or unreadable file reads as `()`.
//
// Not replay-safe, by nature: a loaded value is whatever is on this disk.
// Use it for what a replay needn't reproduce — a high score, an option.

use rhai::Dynamic;

use super::api::ScriptCtx;
use super::numbers::Functions;

impl ScriptCtx {
    /// Store `value` in the file at `path` (written after this pass).
    pub fn save_data(&mut self, path: String, value: Dynamic) {
        if self.can_keep("save_data", &path, &value) {
            self.inner.borrow_mut().pending_data_saves.push((path, value));
        }
    }

    /// The value stored at `path`, or `()` if there's none (or it can't be
    /// read). Reads the file now, not the version a `save_data` earlier in
    /// this same pass is about to write.
    pub fn load_data(&mut self, path: String) -> Dynamic {
        let source = self.inner.borrow().data_source.clone();
        let Some(source) = source else { return Dynamic::UNIT };
        source
            .read_save(&path)
            .ok()
            .and_then(|text| ron::de::from_str::<Dynamic>(&text).ok())
            .unwrap_or(Dynamic::UNIT)
    }
}

/// `value` as the text `save_data` keeps.
pub(crate) fn data_to_ron(value: &Dynamic) -> Result<String, String> {
    ron::ser::to_string_pretty(value, ron::ser::PrettyConfig::default()).map_err(|e| e.to_string())
}

pub(super) fn register(to: &mut Functions) {
    to.add("save_data", ScriptCtx::save_data);
    to.add("load_data", ScriptCtx::load_data);
}
