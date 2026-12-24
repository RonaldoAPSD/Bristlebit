// editor/documents/mod.rs — everything that is open in the editor and has a file.
//
// ── WHAT IS A DOCUMENT? ───────────────────────────────────────────────────────
//
// A level, a script, an animation clip, a tileset, the tile palette and the
// project's settings. Each has its own file, its own undo, its own unsaved mark
// and its own save (step 1-15, docs/roadmap.md). Before that the editor had one
// "unsaved" flag, which 65 places set by hand, and one undo list for the map
// and the palette together.
//
//   history.rs — undo, and which state is the saved one
//   disk.rs    — the file, and whether another program has changed it
//   open.rs    — several open files of one kind, one of them in front
//   level.rs, script.rs — those two kinds. The others are too small for a file
//                of their own: what they hold is in clip_editor.rs, importer.rs,
//                palette.rs and project_settings.rs
//   saving.rs  — saves, reads again and deletes, and decides what happens on
//                close and when a file is in the way
//   naming.rs  — what New Level, Rename and Save As do with a name
//
// The last two are the ONE place that touches these files. The exceptions make
// something new and never replace anything: New Script and New Scene
// (`create_project_file`), and a picture dropped on the map
// (`import_single_sprite`).
//
// Several levels, scripts and clips can be open at once. Going to another one
// asks nothing and loses nothing; only closing the project or the window asks.

mod disk;
mod history;
mod level;
mod naming;
mod open;
mod saving;
mod script;

pub use disk::DiskCopy;
pub use history::{History, TypedIn, Watched};
pub use level::LevelDoc;
pub use open::Open;
pub use saving::Pending;
pub(super) use saving::{clip_text, free_name};
pub use script::{ScriptDoc, ScriptEditGroup};

use bristlebit::project::ProjectData;

use super::palette::TileDefinition;
use super::{EditorMode, EditorState};

/// Names one open document. The numbers are `Open`'s.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DocId {
    Level(u32),
    Script(u32),
    Clip(u32),
    Tileset,
    Palette,
    Settings,
}

/// The palette's file, undo and mark. What is in it is `EditorState::palette`,
/// which also knows what does not get saved: the search, for one.
pub struct PaletteDoc {
    /// `None` without a project: then there is nowhere to save a palette, and
    /// nothing to ask about.
    pub disk: Option<DiskCopy>,
    pub watch: Watched<Vec<TileDefinition>>,
}

/// The project's settings, from the first time they are looked at.
pub struct SettingsDoc {
    pub data: ProjectData,
    pub disk: DiskCopy,
    pub watch: Watched<ProjectData>,
}

/// The file name in a path, without its folder and without `.level`.
pub fn short_name(path: &str) -> String {
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| path.to_string());
    name.strip_suffix(".level").unwrap_or(&name).to_string()
}

impl EditorState {
    /// Every open document, in the order the save question lists them.
    pub(super) fn documents(&self) -> Vec<DocId> {
        let mut docs: Vec<DocId> = self.level.iter().map(|(n, _)| DocId::Level(n)).collect();
        docs.extend(self.script.iter().map(|(n, _)| DocId::Script(n)));
        docs.extend(self.clip.iter().map(|(n, _)| DocId::Clip(n)));
        docs.extend(self.tileset_import.iter().map(|_| DocId::Tileset));
        docs.push(DocId::Palette);
        docs.extend(self.settings.iter().map(|_| DocId::Settings));
        docs
    }

    pub(super) fn unsaved_docs(&self) -> Vec<DocId> {
        self.documents().into_iter().filter(|&id| self.is_unsaved(id)).collect()
    }

    /// Whether saving `id` would change its file.
    pub(super) fn is_unsaved(&self, id: DocId) -> bool {
        match id {
            DocId::Level(n) => self.level.get(n).is_some_and(LevelDoc::is_unsaved),
            DocId::Script(n) => self.script.get(n).is_some_and(ScriptDoc::is_unsaved),
            DocId::Clip(n) => self.clip.get(n).is_some_and(|c| c.is_unsaved()),
            DocId::Tileset => self.tileset_import.as_ref().is_some_and(|t| t.is_unsaved()),
            DocId::Palette => {
                self.palette_doc.disk.is_some()
                    && self.palette_doc.watch.is_unsaved(&self.palette.tiles)
            }
            DocId::Settings => self.settings.as_ref().is_some_and(|s| s.watch.is_unsaved(&s.data)),
        }
    }

    /// Its file. `None` when it has never had one.
    fn disk(&self, id: DocId) -> Option<&DiskCopy> {
        match id {
            DocId::Level(n) => self.level.get(n).map(|d| &d.disk),
            DocId::Script(n) => self.script.get(n).map(|d| &d.disk),
            DocId::Clip(n) => self.clip.get(n)?.disk.as_ref(),
            DocId::Tileset => self.tileset_import.as_ref()?.disk.as_ref(),
            DocId::Palette => self.palette_doc.disk.as_ref(),
            DocId::Settings => self.settings.as_ref().map(|s| &s.disk),
        }
    }

    /// What questions and messages call it.
    pub(super) fn doc_label(&self, id: DocId) -> String {
        match id {
            DocId::Level(n) => self.level.get(n).map(LevelDoc::label).unwrap_or_default(),
            DocId::Script(n) => self.script.get(n).and_then(|s| s.name.clone()).unwrap_or_default(),
            DocId::Clip(n) => {
                self.clip.get(n).map(|c| format!("{} clip", c.name)).unwrap_or_default()
            }
            DocId::Tileset => {
                let import = self.tileset_import.as_ref();
                import.map(|t| format!("{} tileset", t.name)).unwrap_or_default()
            }
            DocId::Palette => "tile palette".to_string(),
            DocId::Settings => "project settings".to_string(),
        }
    }

    /// Whether the file called `key` (`file_key`) is open with changes: the `*`
    /// in the Files panel.
    pub(super) fn is_file_unsaved(&self, key: &str) -> bool {
        self.documents()
            .into_iter()
            .any(|id| self.disk(id).is_some_and(|d| d.is_at(key)) && self.is_unsaved(id))
    }

    /// The document on the screen. With the map that is whichever was clicked in
    /// last, the map or the palette.
    pub(super) fn working_on(&self) -> DocId {
        let level = DocId::Level(self.level.front().unwrap_or_default());
        match &self.mode {
            EditorMode::Script => DocId::Script(self.script.front().unwrap_or_default()),
            EditorMode::ClipEditor => DocId::Clip(self.clip.front().unwrap_or_default()),
            EditorMode::TilesetImport => DocId::Tileset,
            EditorMode::ProjectSettings => DocId::Settings,
            EditorMode::PaletteEditor | EditorMode::ColorPicker { .. } => DocId::Palette,
            EditorMode::Graph { .. } => level,
            _ if self.clicked_in_palette => DocId::Palette,
            _ => level,
        }
    }

    /// How many steps can be undone and redone in `id`.
    pub(super) fn steps(&self, id: DocId) -> (usize, usize) {
        match id {
            DocId::Level(n) => self.level.get(n).map(|d| d.history.steps()),
            DocId::Script(n) => self.script.get(n).map(|d| d.history.steps()),
            DocId::Clip(n) => self.clip.get(n).map(|d| d.watch.steps()),
            DocId::Tileset => self.tileset_import.as_ref().map(|d| d.watch.steps()),
            DocId::Palette => Some(self.palette_doc.watch.steps()),
            DocId::Settings => self.settings.as_ref().map(|d| d.watch.steps()),
        }
        .unwrap_or_default()
    }

    /// The document that Undo, or Redo when `forward`, is for. When there is
    /// nothing to undo in the palette it is for the map: to click the map first
    /// would paint on it.
    fn next_step_in(&self, forward: bool) -> DocId {
        let id = self.working_on();
        let (undo, redo) = self.steps(id);
        let count = if forward { redo } else { undo };
        if id == DocId::Palette && count == 0 && !self.is_palette_editor() {
            return DocId::Level(self.level.front().unwrap_or_default());
        }
        id
    }

    fn is_palette_editor(&self) -> bool {
        matches!(self.mode, EditorMode::PaletteEditor | EditorMode::ColorPicker { .. })
    }

    /// The counts in the title bar: what Undo and Redo would go through.
    pub(super) fn steps_shown(&self) -> (usize, usize) {
        (self.steps(self.next_step_in(false)).0, self.steps(self.next_step_in(true)).1)
    }

    pub(super) fn undo(&mut self) {
        self.step_in_history(false);
    }

    pub(super) fn redo(&mut self) {
        self.step_in_history(true);
    }

    fn step_in_history(&mut self, forward: bool) {
        /// `undo` or `redo` of a watched thing, and the thing put in place.
        fn step<T: Clone + PartialEq>(watch: &mut Watched<T>, now: &T, forward: bool) -> Option<T> {
            if forward {
                watch.redo(now)
            } else {
                watch.undo(now)
            }
        }

        let id = self.next_step_in(forward);
        let done = match id {
            DocId::Level(_) if forward => self.level.redo(),
            DocId::Level(_) => self.level.undo(),
            DocId::Script(_) => {
                let done = if forward { self.script.redo() } else { self.script.undo() };
                if done {
                    self.check_script_syntax();
                }
                done
            }
            DocId::Clip(_) => {
                let now = self.clip.content();
                let other = step(&mut self.clip.watch, &now, forward);
                other.map(|c| self.clip.set_content(c)).is_some()
            }
            DocId::Tileset => {
                let Some(import) = self.tileset_import.as_mut() else { return };
                let now = import.content();
                let other = step(&mut import.watch, &now, forward);
                other.map(|c| import.set_content(c)).is_some()
            }
            DocId::Palette => {
                let other = step(&mut self.palette_doc.watch, &self.palette.tiles, forward);
                other.map(|tiles| self.set_palette_tiles(tiles)).is_some()
            }
            DocId::Settings => {
                let Some(s) = self.settings.as_mut() else { return };
                let other = step(&mut s.watch, &s.data, forward);
                let done = other.map(|data| s.data = data).is_some();
                self.use_project_settings();
                done
            }
        };
        // On the map screen it may not be plain which of the two it was.
        if id == DocId::Palette && done && !self.is_palette_editor() {
            self.say(if forward { "Redone in the palette" } else { "Undone in the palette" });
        }
    }

    pub(super) fn set_palette_tiles(&mut self, tiles: Vec<TileDefinition>) {
        let last = tiles.len().saturating_sub(1);
        self.palette.tiles = tiles;
        self.palette.selected = self.palette.selected.min(last);
        self.palette_editing_idx = self.palette_editing_idx.min(last);
    }

    /// Notes what changed in the small documents. Once after every update step.
    pub(super) fn look_at_documents(&mut self) {
        let typing = self.palette_editor_focus.map(|field| (field as u8, self.palette_editing_idx));
        self.palette_doc.watch.look(&self.palette.tiles, typing);
        if let Some(s) = self.settings.as_mut() {
            s.watch.look(&s.data, None);
        }
        // These two change only while they are on the screen.
        if matches!(self.mode, EditorMode::ClipEditor) {
            self.clip.look();
        }
        if let Some(import) = self.tileset_import.as_mut() {
            import.look();
        }
    }

    /// A short message in the title bar.
    pub(super) fn say(&mut self, message: impl Into<String>) {
        self.save_message = Some(message.into());
        self.save_message_timer = 0;
    }
}
