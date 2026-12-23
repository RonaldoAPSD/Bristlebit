// editor/impl_state/level_files.rs — what New Level, Rename Level and Save As
// do once a name has been typed (step 1-2, docs/roadmap.md, R164). All three
// put a level under a name that may already belong to another one, so they
// share one check: a name in use is never taken without asking first.

use bristlebit::files::OnDisk;
use std::path::Path;

use super::super::grid::LevelGrid;
use super::super::questions::{NameAction, QuestionKind};
use super::super::{UndoStack, DEFAULT_LEVEL_H, DEFAULT_LEVEL_W};
use super::EditorState;
use bristlebit_sim::scripting::LogEntry;

/// Two spellings of one file. A rename that only changes capitals is one of
/// these on Windows, where the new name already "exists".
fn same_file(a: &str, b: &str) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(a), Ok(b)) => a == b,
        _ => false,
    }
}

/// `cave` → `cave_2`, `cave_2` → `cave_3`, keeping any folder and `.level`.
fn numbered(name: &str, n: usize) -> String {
    let (stem, ext) = match name.strip_suffix(".level") {
        Some(stem) => (stem, ".level"),
        None => (name, ""),
    };
    let base = match stem.rsplit_once('_') {
        Some((base, digits)) if !base.is_empty() && digits.parse::<usize>().is_ok() => base,
        _ => stem,
    };
    format!("{base}_{n}{ext}")
}

impl EditorState {
    /// A name was typed: use it, or ask when it is another level's.
    pub(in crate::editor) fn request_level_name(&mut self, action: NameAction, typed: String) {
        if !self.is_name_taken(action, &typed) {
            self.use_level_name(action, typed);
            return;
        }
        let free = (2..)
            .map(|n| numbered(&typed, n))
            .find(|name| !self.is_name_taken(action, name))
            .expect("some number is free");
        self.ask(QuestionKind::NameTaken { action, typed, free });
    }

    fn is_name_taken(&self, action: NameAction, typed: &str) -> bool {
        let path = self.level_path_for(action, typed);
        // Keeping a level's own file is not taking someone else's.
        let own = action != NameAction::NewLevel && same_file(&path, &self.save_path);
        Path::new(&path).exists() && !own
    }

    /// The file `typed` means: Save As takes a path, the others a bare name.
    fn level_path_for(&self, action: NameAction, typed: &str) -> String {
        match (action, &self.project_folder) {
            (NameAction::SaveAs, _) => typed.to_string(),
            (NameAction::NewLevel, Some(folder)) => format!("{folder}/{typed}.level"),
            (NameAction::NewLevel, None) => format!("{typed}.level"),
            (NameAction::RenameLevel, _) => Path::new(&self.save_path)
                .with_file_name(format!("{typed}.level"))
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// Puts a level under `typed`, replacing whatever has that name. Only for
    /// a name that is free, or that the user has said to replace.
    pub(in crate::editor) fn use_level_name(&mut self, action: NameAction, typed: String) {
        let path = self.level_path_for(action, &typed);
        match action {
            NameAction::NewLevel => self.create_level(typed, path),
            NameAction::RenameLevel => self.rename_level(typed, path),
            NameAction::SaveAs => {
                let old = std::mem::replace(&mut self.save_path, path);
                if !self.save() {
                    self.save_path = old; // still the level it was
                }
            }
        }
    }

    /// Saves the open level, then starts an empty one at `path`.
    fn create_level(&mut self, name: String, path: String) {
        // `save` has already said why it failed. Going on would drop the
        // level that could not be saved.
        if !self.save() {
            return;
        }
        let mut new_grid = LevelGrid::new(DEFAULT_LEVEL_W, DEFAULT_LEVEL_H);
        new_grid.name = name;
        match new_grid.to_level_data().save(&path) {
            Ok(()) => {
                self.grid = new_grid;
                self.undo = UndoStack::new();
                self.save_message = Some(format!("New level: {}", path));
                self.save_path = path;
                self.unsaved = false;
                // Found live by the user (2026-09-12): the new level was
                // written to disk but never appeared in the File Browser
                // until something else happened to refresh it.
                self.refresh_project_files();
            }
            Err(e) => self.save_message = Some(format!("Error: {}", e)),
        }
        self.save_message_timer = 0;
    }

    /// Renames the open level and its file together. Found live by the user
    /// (2026-09-12): changing only the name left the File Browser and the
    /// title bar disagreeing. A level that has never been saved has no file
    /// yet, so only where it will be saved changes.
    fn rename_level(&mut self, name: String, path: String) {
        if path != self.save_path && Path::new(&self.save_path).exists() {
            if let Err(e) = std::fs::rename(&self.save_path, &path) {
                // Nothing moved, so the level keeps its old name as well.
                self.console_log
                    .push(LogEntry::error(format!("Failed to rename level file: {}", e)));
                return;
            }
        }
        self.grid.name = name;
        self.unsaved = true;
        self.save_path = path;
        self.refresh_project_files();
    }
}

#[cfg(test)]
mod tests {
    use super::numbered;

    #[test]
    fn a_taken_name_counts_up() {
        assert_eq!(numbered("cave", 2), "cave_2");
        assert_eq!(numbered("cave_2", 3), "cave_3");
        assert_eq!(numbered("deep_cave", 2), "deep_cave_2");
        assert_eq!(numbered("game/cave.level", 2), "game/cave_2.level");
        assert_eq!(numbered("_7", 2), "_7_2");
    }
}
