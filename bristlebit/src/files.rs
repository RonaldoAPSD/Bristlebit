// files.rs — reading and writing the engine's own files on disk.
//
// `bristlebit-sim` turns a level or a saved game into text and back, and opens
// no files (R141). The disk half is here, for everything that does: play mode,
// the editor, tools and tests. A running game goes through a `LevelSource`
// instead (level_source.rs), which knows which folder its project is in.

use std::fs;
use std::io::{self, Write};
use std::path::Path;

use bristlebit_sim::level::LevelData;
use bristlebit_sim::save::SaveState;

/// What is kept as one file of text: a level, or a saved game. In the
/// prelude, so that `LevelData::load(path)` and `level.save(path)` just work.
pub trait OnDisk: Sized {
    /// Reads the file at `path`. A file that is missing, damaged or from a
    /// newer version of the engine is an error that says so.
    fn load(path: &str) -> Result<Self, String>;
    /// Writes the file at `path`, over any that is there (`write_file`).
    fn save(&self, path: &str) -> Result<(), String>;
}

impl OnDisk for LevelData {
    fn load(path: &str) -> Result<Self, String> {
        LevelData::from_ron(path, &read_text(path)?)
    }
    fn save(&self, path: &str) -> Result<(), String> {
        write_file(path, self.to_ron()?).map_err(|e| e.to_string())
    }
}

impl OnDisk for SaveState {
    fn load(path: &str) -> Result<Self, String> {
        SaveState::from_ron(&read_text(path)?)
    }
    fn save(&self, path: &str) -> Result<(), String> {
        write_file(path, self.to_ron()?).map_err(|e| e.to_string())
    }
}

/// A whole text file, or why it cannot be read.
pub fn read_text(path: impl AsRef<Path>) -> Result<String, String> {
    fs::read_to_string(path).map_err(|e| e.to_string())
}

/// One spelling for each file, so that `game/a.level`, `./game/a.level` and the
/// full path count as the same one. A file that does not exist yet has one too.
pub fn file_key(path: impl AsRef<Path>) -> String {
    let path = path.as_ref();
    let through_folder = || {
        let folder = path.parent().filter(|p| !p.as_os_str().is_empty());
        let folder = fs::canonicalize(folder.unwrap_or(Path::new("."))).ok()?;
        Some(folder.join(path.file_name()?))
    };
    let full = fs::canonicalize(path).ok().or_else(through_folder);
    full.unwrap_or_else(|| path.to_path_buf()).to_string_lossy().replace('\\', "/")
}

/// Writes a whole file so that a crash or a full disk part-way through can
/// never cost the old one (R140). The new contents go to a temporary file in
/// the same folder first; only when they are safely on disk does that file
/// take the real one's name, which the system does in a single step.
///
/// Every file the engine and the editor save goes through here. On an error
/// the old file is untouched and the temporary one is removed.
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
    fn a_file_has_one_key_however_its_path_is_written() {
        let dir = std::env::temp_dir().join(format!("bristlebit-key-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("in")).unwrap();
        let (plain, round) = (dir.join("a.level"), dir.join("in").join("..").join("a.level"));
        assert_eq!(file_key(&plain), file_key(&round), "before there is a file");
        let before = file_key(&plain);
        std::fs::write(&plain, "").unwrap();
        assert_eq!(file_key(&round), before, "and the same when there is one");
        assert_ne!(file_key(dir.join("b.level")), before);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// R140: a file is replaced whole, never emptied and refilled. A second
    /// name for the same file (a hard link) shows which one happened: the old
    /// contents survive under it only if the old file was left alone.
    #[test]
    fn r140_saving_replaces_the_file_instead_of_writing_over_it() {
        let dir = std::env::temp_dir().join(format!("bristlebit-r140-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let (file, old) = (dir.join("a.sav"), dir.join("old.sav"));
        let path = file.to_string_lossy().into_owned();
        write_file(&path, "first").unwrap();
        std::fs::hard_link(&file, &old).unwrap();
        write_file(&path, "second").unwrap();
        assert!(std::fs::read_to_string(&file).unwrap().contains("second"));
        assert!(std::fs::read_to_string(&old).unwrap().contains("first"), "written over in place");
        let names = std::fs::read_dir(&dir).unwrap().count();
        assert_eq!(names, 2, "the temporary copy is gone");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
