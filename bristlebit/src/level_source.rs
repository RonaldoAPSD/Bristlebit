// level_source.rs — the files of a running game, on disk.
//
// `bristlebit-sim` opens no files. It asks a `LevelSource` for every level,
// script, tileset and saved game, and these are the two that read the disk:
//
// - `ProjectFiles` is what every game people play uses (`session.rs`). It
//   keeps saves in the project's folder, and in a preview it knows the files
//   as they are in the editor, saved or not.
// - `FsLevelSource` takes every path as it is. Tests and tools use it.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use bristlebit_sim::level::LevelData;
use bristlebit_sim::level_source::{with_slashes, LevelSource};
use bristlebit_sim::save::SaveState;

use crate::files::{file_key, read_text, write_file, OnDisk};
use crate::project::ProjectData;

/// The disk, with every path taken as it is.
pub struct FsLevelSource;

impl LevelSource for FsLevelSource {
    fn exists(&self, path: &str) -> bool {
        Path::new(path).exists()
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        read_text(path)
    }
    fn write_save(&self, path: &str, text: &str) -> Result<(), String> {
        write_file(path, text).map_err(|e| e.to_string())
    }
}

/// Files as they are in the editor, for those that differ from the disk: what
/// F5 plays (step 1-15). Nothing here has been saved.
#[derive(Clone, Default, Debug)]
pub struct UnsavedFiles {
    /// By `file_key`: the path as the editor writes it, and the text.
    files: BTreeMap<String, (PathBuf, String)>,
}

impl UnsavedFiles {
    pub fn add(&mut self, path: &str, text: String) {
        self.files.insert(file_key(path), (PathBuf::from(path), text));
    }

    /// What the editor has for the file at `path`, if that is not saved.
    pub fn text(&self, path: &str) -> Option<&str> {
        // Asking the system for a key costs time, and mostly there is nothing.
        if self.files.is_empty() {
            return None;
        }
        self.files.get(&file_key(path)).map(|(_, text)| text.as_str())
    }

    /// Whether `path` is one of these, going by how it is written.
    fn is_written_as(&self, path: &str) -> bool {
        self.files.values().any(|(p, _)| p == Path::new(path))
    }
}

/// The files of one project. Cheap to copy: each level of a session has one.
#[derive(Clone)]
pub struct ProjectFiles {
    /// Where saves are kept.
    folder: PathBuf,
    /// The level being edited, as it was when the preview began. It stands in
    /// for its file, so that a restart or a way back into the level plays what
    /// is on the editor's screen, saved or not (R186).
    edited: Option<Rc<LevelData>>,
    /// Everything else in the editor that has not been saved.
    unsaved: Rc<UnsavedFiles>,
}

impl ProjectFiles {
    /// The files of the project that the level at `level_path` belongs to.
    pub fn of_level(level_path: &str) -> Self {
        ProjectFiles {
            folder: ProjectData::folder_of(level_path).into(),
            edited: None,
            unsaved: Rc::default(),
        }
    }

    /// The same, with `level` and `unsaved` standing in for the files they
    /// will be saved to.
    pub fn with_edited(level: &LevelData, unsaved: UnsavedFiles) -> Self {
        ProjectFiles {
            edited: Some(Rc::new(level.clone())),
            unsaved: Rc::new(unsaved),
            ..Self::of_level(&level.path)
        }
    }

    /// Whether the game plays something else than the file at `path` holds.
    pub(crate) fn is_unsaved(&self, path: &str) -> bool {
        self.unsaved.text(path).is_some()
    }

    /// Where a save called `path` goes: a script's `"game.sav"` is in the
    /// project's folder. A full path stays what it is.
    fn save_path(&self, path: &str) -> PathBuf {
        self.folder.join(with_slashes(path))
    }

    /// Whether a save in the old place can be from this project (R230). Every
    /// project used that one folder, and copies of a demo all give their saves
    /// the same name, so a new copy would go on with somebody else's game.
    fn can_be_ours(&self, save: &Path, text: &str) -> bool {
        // A project that was made after the save cannot have written it.
        let made = std::fs::metadata(&self.folder).and_then(|m| m.created()).ok();
        let written = std::fs::metadata(save).and_then(|m| m.modified()).ok();
        if made.zip(written).is_some_and(|(made, written)| written < made) {
            return false;
        }
        // A saved game knows its level. What `save_data` wrote does not.
        SaveState::from_ron(text).map_or(true, |game| {
            same_file(&ProjectData::folder_of(&game.level_path), &self.folder.to_string_lossy())
        })
    }
}

/// Whether two paths, which may be written differently, name the same file.
fn same_file(a: &str, b: &str) -> bool {
    let real = |p: &str| std::fs::canonicalize(p).ok();
    Path::new(a) == Path::new(b) || real(a).is_some_and(|a| real(b) == Some(a))
}

impl LevelSource for ProjectFiles {
    fn exists(&self, path: &str) -> bool {
        // A level that was never saved is in no file, but it can be played.
        // This is asked for every tile of a level, so `same_file`, which goes
        // to the disk, is left to `load_level`.
        Path::new(path).exists()
            || self.edited.as_ref().is_some_and(|l| Path::new(&l.path) == Path::new(path))
            || self.unsaved.is_written_as(path)
    }

    fn read_to_string(&self, path: &str) -> Result<String, String> {
        self.unsaved.text(path).map_or_else(|| read_text(path), |text| Ok(text.to_string()))
    }

    fn load_level(&self, path: &str) -> Result<LevelData, String> {
        match &self.edited {
            Some(level) if same_file(&level.path, path) => {
                let mut level = LevelData::clone(level);
                level.path = path.to_string();
                Ok(level)
            }
            _ => match self.unsaved.text(path) {
                Some(text) => LevelData::from_ron(path, text),
                None => LevelData::load(path),
            },
        }
    }

    /// R187: saves used to go in the folder the program was started from, so
    /// one that is not in the project's folder is still looked for there.
    fn read_save(&self, path: &str) -> Result<String, String> {
        let kept = self.save_path(path);
        if kept.exists() {
            return read_text(kept);
        }
        let text = read_text(path)?;
        if self.can_be_ours(Path::new(path), &text) {
            Ok(text)
        } else {
            Err("there is none in this project".to_string())
        }
    }

    fn write_save(&self, path: &str, text: &str) -> Result<(), String> {
        write_file(self.save_path(path), text).map_err(|e| e.to_string())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Looked at as it is written: Windows would find the file either way.
    #[test]
    fn r264_a_save_named_with_backslashes_is_the_same_save() {
        let files = ProjectFiles::of_level("game/town.level");
        let written = files.save_path("slots\\one.sav").to_string_lossy().into_owned();
        assert!(written.ends_with("slots/one.sav"), "{written}");
    }
}
