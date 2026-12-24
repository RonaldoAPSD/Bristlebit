// editor/documents/disk.rs — the file of a document, and what the editor knows
// of it.
//
// A file can be changed by another program while it is open here: a script in
// another text editor, anything at all when git brings in someone else's work.
// So the editor remembers what the file held when it last read or wrote it, and
// looks again before it writes over it.

use std::hash::Hasher;
use std::path::Path;

use bristlebit::files::{file_key, write_file};

#[derive(Debug, Clone)]
pub struct DiskCopy {
    path: String,
    /// One spelling per file: see `file_key`.
    key: String,
    /// A number made from what the file held. `None`: there was no file.
    held: Option<u64>,
}

impl DiskCopy {
    /// The file at `path`, just read.
    pub fn read(path: &str) -> Self {
        DiskCopy { held: contents(path), ..Self::unread(path) }
    }

    /// The file a new document will go in. If there turns out to be one, it is
    /// someone else's.
    pub fn unread(path: &str) -> Self {
        DiskCopy { path: path.to_string(), key: file_key(path), held: None }
    }

    pub fn path(&self) -> &str {
        &self.path
    }

    pub fn is_at(&self, key: &str) -> bool {
        self.key == key
    }

    /// Whether the editor has read or written the file at all.
    pub fn was_read(&self) -> bool {
        self.held.is_some()
    }

    /// Whether the file holds something the editor has not read or written.
    /// A file that is gone does not count: saving puts it back.
    pub fn changed_outside(&self) -> bool {
        let now = contents(&self.path);
        now.is_some() && now != self.held
    }

    /// Writes the file, whatever is in it. The caller has asked.
    pub fn write(&mut self, text: &str) -> Result<(), String> {
        write_file(&self.path, text).map_err(|e| e.to_string())?;
        *self = DiskCopy { held: Some(number_of(text.as_bytes())), ..Self::unread(&self.path) };
        Ok(())
    }

    /// The file has another name now, and holds the same.
    pub fn moved_to(&mut self, path: &str) {
        *self = DiskCopy { held: self.held, ..Self::unread(path) };
    }
}

fn contents(path: impl AsRef<Path>) -> Option<u64> {
    std::fs::read(path).ok().map(|bytes| number_of(&bytes))
}

fn number_of(bytes: &[u8]) -> u64 {
    let mut hasher = std::collections::hash_map::DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_change_by_another_program_is_noticed_and_ones_own_is_not() {
        let dir = std::env::temp_dir().join(format!("bristlebit-disk-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("a.rhai").to_string_lossy().into_owned();
        let mut disk = DiskCopy::unread(&path);
        assert!(!disk.changed_outside(), "there is no file");
        disk.write("mine").unwrap();
        assert!(!disk.changed_outside());
        std::fs::write(&path, "theirs").unwrap();
        assert!(disk.changed_outside());
        assert!(!DiskCopy::read(&path).changed_outside());
        assert!(DiskCopy::unread(&path).changed_outside(), "a new one's file is already there");
        std::fs::remove_file(&path).unwrap();
        assert!(!disk.changed_outside(), "a file that is gone holds nothing to lose");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
