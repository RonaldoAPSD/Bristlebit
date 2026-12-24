// editor/documents/naming.rs — what New Level, Rename Level and Save As
// do once a name has been typed (step 1-2, docs/roadmap.md, R164). All three
// put a level under a name that may already belong to another one, so they
// share one check: a name in use is never taken without asking first.

use bristlebit::files::file_key;
use std::path::Path;

use super::super::grid::LevelGrid;
use super::super::questions::{NameAction, QuestionKind};
use super::super::sprites::SpriteAssets;
use super::super::EditorState;
use super::{free_name, DiskCopy, DocId, LevelDoc, Pending};
use bristlebit_sim::scripting::LogEntry;

impl EditorState {
    /// A name was typed: use it, or ask when it is another level's.
    pub(in crate::editor) fn request_level_name(&mut self, action: NameAction, typed: String) {
        if action == NameAction::SaveAs && self.level.disk.is_at(&file_key(&typed)) {
            // R204: under its own name it is a save like any other, with the
            // same questions.
            self.save();
            return;
        }
        if !self.is_name_taken(action, &typed) {
            self.use_level_name(action, typed);
            return;
        }
        let free = free_name(&typed, |name| self.is_name_taken(action, name));
        let is_open = self.is_open_unsaved_as(action, &typed);
        let pending = Pending::default();
        self.ask(QuestionKind::NameTaken { action, typed, free, is_open, pending });
    }

    /// Whether there is a file of that name, or an open level that will be
    /// saved to one.
    fn is_name_taken(&self, action: NameAction, typed: &str) -> bool {
        let path = self.level_path_for(action, typed);
        let key = file_key(&path);
        // Keeping a level's own file is not taking someone else's. On Windows
        // that includes a rename that only changes capitals.
        let is_new = matches!(action, NameAction::NewLevel { .. });
        if !is_new && self.level.disk.is_at(&key) {
            return false;
        }
        Path::new(&path).exists() || self.level.find(|d| d.disk.is_at(&key)).is_some()
    }

    /// Whether what `typed` names now is open, with changes that would be lost.
    pub(in crate::editor) fn is_open_unsaved_as(&self, action: NameAction, typed: &str) -> bool {
        let path = self.asset_path(action, typed);
        let path = path.unwrap_or_else(|| self.level_path_for(action, typed));
        self.is_file_unsaved(&file_key(path))
    }

    /// The file of the clip or tileset called `name`. `None` for a level.
    pub(in crate::editor) fn asset_path(&self, action: NameAction, name: &str) -> Option<String> {
        let folder = self.project_folder.as_deref()?;
        match action {
            NameAction::Clip => Some(SpriteAssets::clip_path(folder, name)),
            NameAction::Tileset => Some(SpriteAssets::tileset_path(folder, name)),
            _ => None,
        }
    }

    /// The file `typed` means: Save As takes a path, the others a bare name.
    fn level_path_for(&self, action: NameAction, typed: &str) -> String {
        match (action, &self.project_folder) {
            (NameAction::RenameLevel, _) => Path::new(self.level.disk.path())
                .with_file_name(format!("{typed}.level"))
                .to_string_lossy()
                .into_owned(),
            (NameAction::NewLevel { .. }, Some(folder)) => format!("{folder}/{typed}.level"),
            (NameAction::NewLevel { .. }, None) => format!("{typed}.level"),
            _ => typed.to_string(),
        }
    }

    /// Puts a level under `typed`, replacing whatever has that name. Only for
    /// a name that is free, or that the user has said to replace.
    pub(in crate::editor) fn use_level_name(&mut self, action: NameAction, typed: String) {
        let path = self.level_path_for(action, &typed);
        let done = match action {
            NameAction::NewLevel { w, h } => self.create_level(typed, &path, (w, h)),
            NameAction::RenameLevel => self.rename_level(typed, &path),
            _ => self.save_level_as(&path),
        };
        match done {
            // If the level that had the name was open, its file is gone.
            Ok(()) => {
                if let Some(n) = self.level.front() {
                    self.close_others_at(&path, DocId::Level(n));
                }
                self.refresh_project_files();
            }
            Err(why) => {
                self.console_log.push(LogEntry::error(why.clone()));
                self.say(why);
            }
        }
    }

    /// Why the folder the Files panel shows cannot have one called `name`.
    pub(in crate::editor) fn why_no_folder(&self, name: &str) -> Option<String> {
        let Some(root) = &self.project_folder else {
            return Some("There is no project to make a folder in.".to_string());
        };
        // Nothing that would lead somewhere else, or that Windows cannot have.
        let bad = |c: char| c.is_control() || "/\\:*?\"<>|".contains(c);
        if name.starts_with('.') || name.ends_with('.') || name.contains(bad) {
            return Some(format!("A folder cannot be called {name}."));
        }
        let is_there = Path::new(root).join(self.in_folder(name)).exists();
        is_there.then(|| format!("There is already something called {name} here."))
    }

    /// Makes a folder in the one the Files panel shows, and goes into it (R202).
    /// The name has been looked at.
    pub(in crate::editor) fn make_folder(&mut self, name: &str) {
        let Some(root) = self.project_folder.clone() else { return };
        let inside = self.in_folder(name);
        let path = Path::new(&root).join(&inside);
        match std::fs::create_dir(&path) {
            Ok(()) => {
                self.current_folder = inside;
                self.file_browser_cursor = 0;
                self.refresh_project_files();
                self.say(format!("New folder: {name}"));
            }
            Err(e) => {
                self.console_log.push(LogEntry::error(format!("New folder {name}: {e}")));
                self.say(format!("The folder {name} could not be made: {e}"));
            }
        }
    }

    /// Starts an empty level at `path` and shows it. The one that was in front
    /// stays open.
    fn create_level(
        &mut self,
        name: String,
        path: &str,
        (w, h): (usize, usize),
    ) -> Result<(), String> {
        let mut grid = LevelGrid::new(w, h);
        grid.name = name;
        let mut doc = LevelDoc::new(path, grid);
        doc.write().map_err(|e| format!("Could not make the level: {e}"))?;
        self.finish_edits();
        self.level.open(doc);
        self.arrive_in_level();
        self.say(format!("New level: {path}"));
        Ok(())
    }

    /// Renames the level in front and its file together. Found live by the user
    /// (2026-09-12): changing only the name left the File Browser and the
    /// title bar disagreeing. A level that has never been saved has no file
    /// yet, so only where it will be saved changes.
    fn rename_level(&mut self, name: String, path: &str) -> Result<(), String> {
        let old = self.level.disk.path().to_string();
        let has_file = Path::new(&old).exists();
        if path != old && has_file {
            // When it fails nothing moved, so the level keeps its name as well.
            std::fs::rename(&old, path).map_err(|e| format!("Could not rename the level: {e}"))?;
        }
        let level = &mut *self.level;
        if has_file {
            level.disk.moved_to(path);
        } else {
            // If a file has that name, the user has said to replace it.
            level.disk = DiskCopy::read(path);
        }
        if level.grid.name != name {
            level.grid.name = name;
            // The name is in the file as well, and it has no undo.
            level.history.forget_saved();
        }
        Ok(())
    }

    fn save_level_as(&mut self, path: &str) -> Result<(), String> {
        let old = self.level.disk.clone();
        self.level.disk.moved_to(path);
        if let Err(e) = self.level.write() {
            self.level.disk = old; // still the level it was
            return Err(format!("Save FAILED: {e}"));
        }
        self.say(format!("Saved {}", self.level.disk.path()));
        Ok(())
    }
}
