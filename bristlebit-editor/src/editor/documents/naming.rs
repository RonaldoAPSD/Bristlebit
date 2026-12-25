// editor/documents/naming.rs — what New Level, Rename Level and Save As
// do once a name has been typed (step 1-2, docs/roadmap.md, R164). All three
// put a level under a name that may already belong to another one, so they
// share one check: a name in use is never taken without asking first.
//
// All three take a plain name, such as `town` (R236). It goes beside the level it
// is about, and a new level in the project's own folder. A folder of the project
// can stand in front: `caves/deep`. Nothing that is typed leads out of the project,
// see `why_no_level`.
//
// A level that others lead to is not renamed without a question either (R235).

use bristlebit::files::file_key;
use std::path::Path;

use super::super::grid::LevelGrid;
use super::super::projects::names::{is_a_file_name, is_a_path_inside};
use super::super::questions::{NameAction, QuestionKind};
use super::super::sprites::SpriteAssets;
use super::super::EditorState;
use super::{free_name, short_name, DiskCopy, DocId, LevelDoc, Pending};
use bristlebit_sim::scripting::LogEntry;

impl EditorState {
    /// A name was typed: use it, or ask when it is another level's.
    pub(in crate::editor) fn request_level_name(&mut self, action: NameAction, typed: String) {
        let path = self.level_path_for(action, &typed);
        if action == NameAction::SaveAs && self.level.disk.is_at(&file_key(path)) {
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

    /// The file a level called `typed` goes in: see the top of this file.
    fn level_path_for(&self, action: NameAction, typed: &str) -> String {
        let is_new = matches!(action, NameAction::NewLevel { .. });
        match &self.project_folder {
            Some(folder) if is_new || typed.contains('/') => format!("{folder}/{typed}.level"),
            None if is_new => format!("{typed}.level"),
            _ => Path::new(self.level.disk.path())
                .with_file_name(format!("{typed}.level"))
                .to_string_lossy()
                .into_owned(),
        }
    }

    /// Why a level cannot be called `name`.
    pub(in crate::editor) fn why_no_level(&self, name: &str) -> Option<String> {
        if name.contains("..") || name.contains(['\\', ':']) || name.starts_with('/') {
            return Some("A level stays in its project. Type a name, such as town.".to_string());
        }
        let is_fine = match self.project_folder {
            Some(_) => is_a_path_inside(name),
            None => is_a_file_name(name),
        };
        (!is_fine).then(|| format!("A level cannot be called {name}."))
    }

    /// Puts a level under `typed`, replacing whatever has that name. Only for
    /// a name that is free, or that the user has said to replace. Asks first when
    /// that takes a level away from the exits that lead to it.
    pub(in crate::editor) fn use_level_name(&mut self, action: NameAction, typed: String) {
        let old = self.level.disk.path().to_string();
        let moves = self.level_path_for(action, &typed) != old;
        if action == NameAction::RenameLevel && moves {
            let uses = self.uses_of_file(&old);
            if !uses.is_empty() {
                let from = short_name(&old);
                self.ask(QuestionKind::LevelInUse { from, typed, uses });
                return;
            }
        }
        self.use_level_name_now(action, typed);
    }

    /// The same, and everything has been asked.
    pub(in crate::editor) fn use_level_name_now(&mut self, action: NameAction, typed: String) {
        let path = self.level_path_for(action, &typed);
        // The folder in front of it is no part of its name.
        let name = typed.rsplit('/').next().unwrap_or(&typed).to_string();
        if let Some(folder) = Path::new(&path).parent().filter(|_| typed.contains('/')) {
            // If this fails, so does what comes next, and that says why.
            let _ = std::fs::create_dir_all(folder);
        }
        let done = match action {
            NameAction::NewLevel { w, h } => self.create_level(name, &path, (w, h)),
            NameAction::RenameLevel => self.rename_level(name, &path),
            _ => self.save_level_as(name, &path),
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
        if !is_a_file_name(name) {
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

    /// The level goes on as another one, with a name and a file of its own. The one
    /// it was stays as it was last saved. It kept the old name once, and then two
    /// tabs were called the same (R253).
    fn save_level_as(&mut self, name: String, path: &str) -> Result<(), String> {
        let old = self.level.disk.clone();
        let old_name = std::mem::replace(&mut self.level.grid.name, name);
        self.level.disk.moved_to(path);
        if let Err(e) = self.level.write() {
            self.level.disk = old; // still the level it was
            self.level.grid.name = old_name;
            return Err(format!("Save FAILED: {e}"));
        }
        self.say(format!("Saved {}", self.level.disk.path()));
        Ok(())
    }
}
