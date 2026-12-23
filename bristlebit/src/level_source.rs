// level_source.rs — the files of a running game, on disk.
//
// `bristlebit-sim` opens no files. It asks a `LevelSource` for every level,
// script, tileset and saved game, and these are the two that read the disk:
//
// - `ProjectFiles` is what every game people play uses (`session.rs`). It
//   keeps saves in the project's folder, and knows the level as it is in the
//   editor when that has not been saved.
// - `FsLevelSource` takes every path as it is. Tests and tools use it.

use std::path::{Path, PathBuf};
use std::rc::Rc;

use bristlebit_sim::level::LevelData;
use bristlebit_sim::level_source::LevelSource;

use crate::files::{read_text, write_file, OnDisk};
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

/// The files of one project. Cheap to copy: each level of a session has one.
#[derive(Clone)]
pub struct ProjectFiles {
    /// Where saves are kept.
    folder: PathBuf,
    /// The level being edited, as it was when the preview began. It stands in
    /// for its file, so that a restart or a way back into the level plays what
    /// is on the editor's screen, saved or not (R186).
    edited: Option<Rc<LevelData>>,
}

impl ProjectFiles {
    /// The files of the project that the level at `level_path` belongs to.
    pub fn of_level(level_path: &str) -> Self {
        ProjectFiles { folder: ProjectData::folder_of(level_path).into(), edited: None }
    }

    /// The same, with `level` standing in for the file it will be saved to.
    pub fn with_edited(level: &LevelData) -> Self {
        ProjectFiles { edited: Some(Rc::new(level.clone())), ..Self::of_level(&level.path) }
    }

    /// Where a save called `path` goes: a script's `"game.sav"` is in the
    /// project's folder. A full path stays what it is.
    fn save_path(&self, path: &str) -> PathBuf {
        self.folder.join(path)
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
    }

    fn read_to_string(&self, path: &str) -> Result<String, String> {
        read_text(path)
    }

    fn load_level(&self, path: &str) -> Result<LevelData, String> {
        match &self.edited {
            Some(level) if same_file(&level.path, path) => {
                let mut level = LevelData::clone(level);
                level.path = path.to_string();
                Ok(level)
            }
            _ => LevelData::load(path),
        }
    }

    /// R187: saves used to go in the folder the program was started from, so
    /// one that is not in the project's folder is still looked for there.
    fn read_save(&self, path: &str) -> Result<String, String> {
        let kept = self.save_path(path);
        if kept.exists() {
            read_text(kept)
        } else {
            read_text(path)
        }
    }

    fn write_save(&self, path: &str, text: &str) -> Result<(), String> {
        write_file(self.save_path(path), text).map_err(|e| e.to_string())
    }
}
