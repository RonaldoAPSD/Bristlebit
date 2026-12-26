// level_source.rs — LevelSource: the one way a running game reaches a file.
//
// This crate opens no files itself, so that the same game gives the same
// result wherever it runs. Whoever runs it hands over a `LevelSource`
// (`Simulation::set_level_source`), and everything file-shaped goes through
// that: levels, scripts, tilesets, clips and saved games (R141).
//
// - `bristlebit`'s `ProjectFiles` (bristlebit/src/level_source.rs) is the real
//   one. It knows the project's folder, and what the editor has not saved yet.
// - `NullLevelSource`, below, is what a `Simulation` has until it is given
//   one. It finds nothing, so that forgetting this shows at once.
// - Tests can use one that keeps its files in memory.

use crate::level::LevelData;

pub trait LevelSource {
    /// Whether `path` names a file. `resolve_exit_path` (simulation.rs) uses
    /// it to find out which folder a project-relative path means.
    fn exists(&self, path: &str) -> bool;
    /// The text at `path`: a script, a tileset or a clip.
    fn read_to_string(&self, path: &str) -> Result<String, String>;
    /// A whole level, for an exit, `ctx.load_level` or a saved game.
    fn load_level(&self, path: &str) -> Result<LevelData, String> {
        LevelData::from_ron(path, &self.read_to_string(path)?)
    }
    /// The text a script saved under the name `path`, with `save_game` or
    /// `save_data`. Which folder saves are kept in is the source's business.
    fn read_save(&self, path: &str) -> Result<String, String> {
        self.read_to_string(path)
    }
    /// Keeps `text` under the name `path`, for `read_save` to find.
    fn write_save(&self, path: &str, _text: &str) -> Result<(), String> {
        Err(format!("this game has nowhere to save '{path}'"))
    }
}

/// R121 (docs/bristlebit-master-plan.md §3.2): `text` without a leading UTF-8
/// byte-order mark. Some Windows editors save one; neither Rhai nor RON
/// accepts it, so a script or level saved that way failed with an error
/// that pointed at nothing visible. Every place the engine reads a script,
/// a level or `project.ron` passes the text through here first.
pub fn strip_bom(text: &str) -> &str {
    text.strip_prefix('\u{feff}').unwrap_or(text)
}

/// `path`, from a file of a project, with `/` between its folders (R264). Windows takes
/// `acts\one.level` too, so it can stand in a level, a script or `project.ron`. On every
/// other system `\` is a letter like any other, and the file would not be found.
/// Whatever reads a path from a file of a project passes it through here.
pub fn with_slashes(path: &str) -> String {
    path.replace('\\', "/")
}

/// The same for a path in a file that serde reads: `deserialize_with = "read_path"`.
pub fn read_path<'de, D: serde::Deserializer<'de>>(from: D) -> Result<String, D::Error> {
    <String as serde::Deserialize>::deserialize(from).map(|path| with_slashes(&path))
}

/// And for one that can be missing.
pub fn read_path_if_any<'de, D>(from: D) -> Result<Option<String>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    let path = <Option<String> as serde::Deserialize>::deserialize(from)?;
    Ok(path.map(|path| with_slashes(&path)))
}

/// `Simulation`'s default: finds nothing and saves nothing.
pub struct NullLevelSource;

impl LevelSource for NullLevelSource {
    fn exists(&self, _path: &str) -> bool {
        false
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        Err(format!("no LevelSource configured (wanted to read '{path}')"))
    }
}
