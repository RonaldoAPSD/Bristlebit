// editor/documents/saving.rs — decides what happens to the files of documents:
// saving, reading again, opening, replacing and deleting. Giving a level a name
// is next door, in naming.rs.
//
// Nothing here writes over something the user has not seen. Saving stops with a
// question when another program has changed the file, or when the name belongs
// to something else, and goes on when it is answered (`Pending`).

use bristlebit::files::file_key;
use bristlebit::level_source::UnsavedFiles;
use bristlebit::project::ProjectData;
use bristlebit::renderer::Texture;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::tileset::TilesetData;

use super::super::clip_editor::ClipEditor;
use super::super::impl_state::tileset_text;
use super::super::palette::TilePalette;
use super::super::questions::{AfterSave, NameAction, Outside, QuestionKind};
use super::super::sprites::SpriteAssets;
use super::super::tileset_doc::{TilesetDoc, TilesetField};
use super::super::ui::ToolKind;
use super::super::{EditorMode, EditorState};
use super::{short_name, DocId, LevelDoc, ScriptDoc};

/// Files that are being saved, and what to do afterwards. A question in
/// between carries it along.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pending {
    /// The one being saved first.
    pub docs: Vec<DocId>,
    /// How many are done.
    pub saved: usize,
    pub then: Option<AfterSave>,
}

/// `cave` → `cave_2`, `cave_2` → `cave_3`, keeping any folder and `.level`.
pub(in crate::editor) fn numbered(name: &str, n: usize) -> String {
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

/// The first numbered name that is free.
pub(in crate::editor) fn free_name(name: &str, is_taken: impl Fn(&str) -> bool) -> String {
    (2..).map(|n| numbered(name, n)).find(|n| !is_taken(n)).expect("some number is free")
}

// ── Saving ────────────────────────────────────────────────────────────────────

impl EditorState {
    /// Saves these, then goes on with `then`. `false` when something is not
    /// saved: it could not be written, and the message bar says why, or a
    /// question is open now. `then` waits for the answer.
    pub(in crate::editor) fn save_docs(
        &mut self,
        docs: Vec<DocId>,
        then: Option<AfterSave>,
    ) -> bool {
        // A node that is still being dragged belongs in the file where it is now.
        self.end_node_drag();
        self.go_on_saving(Pending { docs, saved: 0, then }, false)
    }

    /// `is_answered`: the user has said to write the first one over whatever is
    /// in its file.
    pub(in crate::editor) fn go_on_saving(
        &mut self,
        mut pending: Pending,
        mut is_answered: bool,
    ) -> bool {
        let mut last = None;
        while let Some(&id) = pending.docs.first() {
            if !std::mem::take(&mut is_answered) {
                if let Some((action, typed, free)) = self.name_in_use(id) {
                    let is_open = self.is_open_unsaved_as(action, &typed);
                    self.ask(QuestionKind::NameTaken { action, typed, free, is_open, pending });
                    return false;
                }
                if self.disk(id).is_some_and(|d| d.changed_outside()) {
                    let was_read = self.disk(id).is_some_and(|d| d.was_read());
                    if !was_read || self.is_unsaved(id) {
                        let label = self.doc_label(id);
                        let why = match was_read {
                            true => Outside::Changed,
                            false if self.is_unreadable(id) => Outside::Unreadable,
                            false => Outside::New,
                        };
                        self.ask(QuestionKind::ChangedOutside { label, why, pending });
                        return false;
                    }
                    // Nothing of the user's is in it, so theirs is the one to keep.
                    if !self.reload_doc(id) {
                        return false;
                    }
                    pending.docs.remove(0);
                    continue;
                }
            }
            let label = self.doc_label(id);
            if let Err(why) = self.write_doc(id) {
                self.say(format!("Save FAILED: {label}: {why}"));
                self.console_log.push(LogEntry::error(format!("Failed to save {label}: {why}")));
                if matches!(id, DocId::Clip(_) | DocId::Tileset(_)) {
                    self.show_doc(id); // it says there what is missing
                }
                return false;
            }
            last = Some(label);
            pending.docs.remove(0);
            pending.saved += 1;
        }
        match (pending.saved, last) {
            (0, _) | (_, None) => {}
            (1, Some(label)) => self.say(format!("Saved {label}")),
            (n, _) => self.say(format!("Saved {n} files")),
        }
        if matches!(self.mode, EditorMode::Question(_)) {
            // An import saves the palette too, and that may have to ask.
            return false;
        }
        if let Some(then) = pending.then {
            self.go_on(then);
        }
        true
    }

    /// Saves the level in front.
    pub(in crate::editor) fn save(&mut self) -> bool {
        let level = self.level.front().map(DocId::Level);
        self.save_docs(level.into_iter().collect(), None)
    }

    pub(in crate::editor) fn save_all(&mut self) {
        self.finish_edits();
        let docs = self.unsaved_docs();
        if docs.is_empty() {
            self.say("Everything is saved already");
        } else {
            self.save_docs(docs, None);
        }
    }

    /// Saves the palette, if there is a project to save it in.
    pub(in crate::editor) fn save_palette(&mut self) {
        if self.palette_doc.disk.is_some() {
            self.save_docs(vec![DocId::Palette], None);
        }
    }

    /// Writes one file, over whatever is in it.
    fn write_doc(&mut self, id: DocId) -> Result<(), String> {
        match id {
            DocId::Level(n) => self.level.get_mut(n).ok_or("it is not open")?.write()?,
            DocId::Script(n) => {
                self.script.get_mut(n).ok_or("it is not open")?.write()?;
                self.check_script_syntax();
            }
            DocId::Clip(n) => self.write_clip(n)?,
            DocId::Tileset(n) => self.write_tileset_doc(n)?,
            DocId::Palette => {
                let text = self.palette.to_ron()?;
                self.palette_doc.disk.as_mut().ok_or("no project is open")?.write(&text)?;
                self.palette_doc.watch.mark_saved(&self.palette.tiles);
            }
            DocId::Settings => {
                let s = self.settings.as_mut().ok_or("they are not open")?;
                s.disk.write(&s.data.to_ron().map_err(|e| e.to_string())?)?;
                s.watch.mark_saved(&s.data);
            }
        }
        // It may be a file the Files panel does not know yet.
        self.refresh_project_files();
        Ok(())
    }

    /// Whether there is something in its file that the editor cannot use. The
    /// palette is the one that is shown all the same, with the built-in tiles.
    fn is_unreadable(&self, id: DocId) -> bool {
        let path = self.disk(id).map(|d| d.path().to_string());
        id == DocId::Palette && path.is_some_and(|path| TilePalette::load(&path).is_err())
    }

    /// Whether the name typed for a clip or a tileset is another one's: that
    /// name and a free one. A level's name is checked when it is typed
    /// (`request_level_name`), and nothing else has a name to type.
    fn name_in_use(&self, id: DocId) -> Option<(NameAction, String, String)> {
        let folder = self.project_folder.as_deref()?;
        let own = |path: &str| self.disk(id).is_some_and(|d| d.is_at(&file_key(path)));
        match id {
            DocId::Clip(n) => {
                let name = self.clip.get(n)?.to_clip().ok()?.name;
                let is_taken = |name: &str| {
                    let path = SpriteAssets::clip_path(folder, name);
                    std::path::Path::new(&path).exists() && !own(&path)
                };
                is_taken(&name)
                    .then(|| (NameAction::Clip, name.clone(), free_name(&name, is_taken)))
            }
            DocId::Tileset(n) => {
                let import = self.tileset.get(n)?;
                let name = import.to_tileset().ok()?.name;
                let is_taken = |name: &str| {
                    let path = SpriteAssets::tileset_path(folder, name);
                    // The picture is copied to a file of that name too, and
                    // may not take another one's place (R205).
                    let sheet = import.sheet_path(folder, name);
                    let is_same =
                        || std::fs::read(&sheet).ok() == std::fs::read(&import.source).ok();
                    std::path::Path::new(&path).exists() && !own(&path)
                        || sheet.exists() && !is_same()
                };
                is_taken(&name)
                    .then(|| (NameAction::Tileset, name.clone(), free_name(&name, is_taken)))
            }
            _ => None,
        }
    }

    /// The answer to "That name is taken" for a clip or a tileset.
    pub(in crate::editor) fn rename_asset(&mut self, id: DocId, name: String) {
        match id {
            DocId::Clip(n) => {
                if let Some(clip) = self.clip.get_mut(n) {
                    clip.content.name = name;
                }
            }
            DocId::Tileset(n) => {
                if let Some(doc) = self.tileset.get_mut(n) {
                    // Under another name it is another tileset, with a file of its own.
                    doc.content.name = name;
                    doc.disk = None;
                }
            }
            _ => {}
        }
    }

    /// Goes to a document. A tileset gets the keyboard on its name, if that can be
    /// typed.
    pub(in crate::editor) fn show_doc(&mut self, id: DocId) {
        match id {
            DocId::Clip(n) => {
                self.clip.show(n);
                self.mode = EditorMode::ClipEditor;
            }
            DocId::Tileset(n) => {
                self.tileset.show(n);
                if self.tileset.new_sheet {
                    // It is to be another tileset, with a name of its own.
                    self.tileset.disk = None;
                }
                self.tileset.wanted = Some(TilesetField::Name);
                self.mode = EditorMode::Tilesets;
            }
            DocId::Level(n) if self.level.get(n).is_some() => {
                self.finish_edits();
                self.level.show(n);
                self.refresh_doc(id);
                self.arrive_in_level();
            }
            _ => {}
        }
    }

    // ── Reading again ─────────────────────────────────────────────────────────

    /// Reads a document's file again and drops what is here. `false`, and
    /// nothing has changed, when the file cannot be read.
    pub(in crate::editor) fn reload_doc(&mut self, id: DocId) -> bool {
        let label = self.doc_label(id);
        match self.read_doc(id) {
            Ok(()) => {
                let news = format!("{label} was changed by another program and read again");
                self.console_log.push(LogEntry::info(news.clone()));
                self.say(news);
                true
            }
            Err(why) => {
                let news = format!("{label} was changed by another program, but: {why}");
                self.console_log.push(LogEntry::error(news.clone()));
                self.say(news);
                false
            }
        }
    }

    fn read_doc(&mut self, id: DocId) -> Result<(), String> {
        let path = self.disk(id).ok_or("it has no file")?.path().to_string();
        match id {
            DocId::Level(n) => {
                self.level.get_mut(n).ok_or("it is not open")?.reload()?;
                if self.level.front() == Some(n) {
                    self.forget_selection();
                    self.clamp_scroll();
                }
            }
            DocId::Script(n) => {
                self.script.get_mut(n).ok_or("it is not open")?.reload()?;
                self.check_script_syntax();
            }
            DocId::Palette => {
                let tiles = TilePalette::load(&path)?.tiles;
                self.set_palette_tiles(tiles);
                self.start_palette_doc();
            }
            DocId::Settings => {
                let folder = self.project_folder.clone().ok_or("no project is open")?;
                self.settings = Some(Self::read_settings(&folder)?);
                self.use_project_settings();
            }
            DocId::Clip(n) => {
                let folder = self.project_folder.clone().ok_or("no project is open")?;
                self.reload_sprites();
                let name = short_name(&path);
                let name = name.strip_suffix(".ron").unwrap_or(&name);
                let clip = self.sprites.clips.get(name).ok_or("it cannot be read")?;
                let read = ClipEditor::open(clip, &folder);
                *self.clip.get_mut(n).ok_or("it is not open")? = read;
            }
            DocId::Tileset(n) => {
                let folder = self.project_folder.clone().ok_or("no project is open")?;
                let text = bristlebit::files::read_text(&path)?;
                let data: TilesetData = ron::de::from_str(&text).map_err(|e| e.to_string())?;
                data.validate()?;
                let sheet = SpriteAssets::dir(&folder).join(&data.image);
                let texture = Texture::load(&sheet)?;
                self.reload_sprites();
                let doc = self.tileset.get_mut(n).ok_or("it is not open")?;
                *doc = TilesetDoc::open(&data, &folder, texture);
            }
        }
        Ok(())
    }

    /// Reads a document again if another program has changed its file and the
    /// user has changed nothing here.
    pub(in crate::editor) fn refresh_doc(&mut self, id: DocId) {
        let disk = self.disk(id);
        if disk.is_some_and(|d| d.was_read() && d.changed_outside()) && !self.is_unsaved(id) {
            self.reload_doc(id);
        }
    }

    // ── Opening ───────────────────────────────────────────────────────────────

    /// Shows the level at `path`, opening it if it is not open yet. The one
    /// that was in front stays open, with its changes and its undo.
    pub(in crate::editor) fn open_level(&mut self, path: &str) {
        self.finish_edits();
        let key = file_key(path);
        match self.level.find(|d| d.disk.is_at(&key)) {
            Some(n) => return self.show_doc(DocId::Level(n)),
            None => match LevelDoc::load(path) {
                Ok(doc) => {
                    self.level.open(doc);
                }
                Err(e) => {
                    self.say(e.clone());
                    self.console_log.push(LogEntry::error(e));
                    return;
                }
            },
        }
        self.arrive_in_level();
    }

    /// Takes levels away, with what was not saved in them. The last one stays:
    /// there is always a level on the map page.
    pub(in crate::editor) fn close_levels(&mut self, levels: &[u32]) {
        let front = self.level.front();
        for n in levels {
            if self.level.iter().count() > 1 {
                self.level.close(*n);
            }
        }
        if self.level.front() != front {
            self.arrive_in_level();
        }
    }

    /// Another level is in front: nothing on the screen may still mean the one
    /// before it.
    pub(in crate::editor) fn arrive_in_level(&mut self) {
        self.forget_selection();
        self.mode = EditorMode::Paint(ToolKind::Paint);
        self.clicked_in_palette = false;
        self.clamp_scroll();
        // R104: the click that led here may still be held for a few frames,
        // and it must not paint on the level that has just come up.
        self.ignore_drag = true;
    }

    fn forget_selection(&mut self) {
        self.rect_anchor = None;
        self.line_anchor = None;
        self.selected_pos = None;
        self.inspected_pos = None;
        self.hierarchy_sel = None;
        self.map_drag = None;
        self.typing = None;
    }

    /// Shows the script called `name` in the project, opening it if it is not
    /// open yet.
    pub(in crate::editor) fn open_script(&mut self, name: &str) {
        let Some(folder) = self.project_folder.as_deref() else { return };
        let path = format!("{folder}/{name}");
        let key = file_key(&path);
        match self.script.find(|d| d.disk.is_at(&key)) {
            Some(n) => {
                self.script.show(n);
                self.refresh_doc(DocId::Script(n));
            }
            None => match ScriptDoc::load(name, &path) {
                Ok(doc) => {
                    self.script.open(doc);
                }
                Err(e) => {
                    self.console_log
                        .push(LogEntry::error(format!("Failed to load script: {name}: {e}")));
                    return;
                }
            },
        }
        // What was looked for stays: it may well be in this one too.
        self.script_page.finding = false;
        self.mode = EditorMode::Script;
        self.check_script_syntax();
    }

    // ── Files that go away ────────────────────────────────────────────────────

    /// Deletes a file. The user has been asked (`QuestionKind::Delete`).
    pub(in crate::editor) fn delete_file(&mut self, path: &str) {
        let key = file_key(path);
        if let Err(e) = std::fs::remove_file(path) {
            let news = format!("Could not delete {}: {e}", short_name(path));
            self.console_log.push(LogEntry::error(news.clone()));
            self.say(news);
            return;
        }
        for id in self.documents() {
            if !self.disk(id).is_some_and(|d| d.is_at(&key)) {
                continue;
            }
            // What is on the screen, or has changes, stays: saving brings the
            // file back. The rest closes with its file.
            let is_seen = self.level.front().map(DocId::Level) == Some(id)
                || matches!(id, DocId::Palette | DocId::Settings);
            if is_seen || self.is_unsaved(id) {
                self.forget_saved(id);
            } else {
                self.close_doc(id);
            }
        }
        self.refresh_project_files();
    }

    fn forget_saved(&mut self, id: DocId) {
        match id {
            DocId::Level(n) => {
                if let Some(d) = self.level.get_mut(n) {
                    d.history.forget_saved();
                }
            }
            DocId::Script(n) => {
                if let Some(d) = self.script.get_mut(n) {
                    d.forget_saved();
                }
            }
            DocId::Clip(n) => {
                if let Some(d) = self.clip.get_mut(n) {
                    d.watch.forget_saved();
                }
            }
            DocId::Tileset(n) => {
                if let Some(d) = self.tileset.get_mut(n) {
                    d.watch.forget_saved();
                }
            }
            DocId::Palette => self.palette_doc.watch.forget_saved(),
            DocId::Settings => {
                if let Some(d) = self.settings.as_mut() {
                    d.watch.forget_saved();
                }
            }
        }
    }

    /// Closes a document without asking: its file was replaced or deleted.
    fn close_doc(&mut self, id: DocId) {
        match id {
            DocId::Level(n) => self.level.close(n),
            DocId::Script(n) => self.script.close(n),
            DocId::Clip(n) => self.clip.close(n),
            DocId::Tileset(n) => self.tileset.close(n),
            DocId::Palette | DocId::Settings => {}
        }
    }

    /// Closes the other documents whose file is the one at `path`, because `id`
    /// is about to take it.
    pub(in crate::editor) fn close_others_at(&mut self, path: &str, id: DocId) {
        let key = file_key(path);
        for other in self.documents() {
            if other != id && self.disk(other).is_some_and(|d| d.is_at(&key)) {
                self.close_doc(other);
            }
        }
    }

    // ── Playing ───────────────────────────────────────────────────────────────

    /// Everything open that differs from its file, as F5 should play it. The
    /// level in front is not in it: it goes with the order to play.
    pub(in crate::editor) fn files_to_play(&mut self) -> UnsavedFiles {
        let mut files = UnsavedFiles::default();
        for id in self.unsaved_docs() {
            let as_file = match id {
                DocId::Level(n) if self.level.front() == Some(n) => continue,
                // The game never reads it.
                DocId::Palette => continue,
                _ => self.as_file(id),
            };
            match as_file {
                Ok((path, text)) => files.add(&path, text),
                Err(why) => {
                    let label = self.doc_label(id);
                    self.console_log.push(LogEntry::warn(format!(
                        "Playing {label} as it was last saved: {why}"
                    )));
                }
            }
        }
        files
    }

    /// The path and the text a document would be saved with.
    fn as_file(&self, id: DocId) -> Result<(String, String), String> {
        let path = || self.disk(id).map(|d| d.path().to_string()).ok_or("it has no file");
        match id {
            DocId::Level(n) => {
                let level = self.level.get(n).ok_or("it is not open")?;
                Ok((path()?, level.grid.to_level_data().to_ron()?))
            }
            DocId::Script(n) => Ok((path()?, self.script.get(n).ok_or("it is not open")?.text())),
            DocId::Clip(n) => {
                let folder = self.project_folder.as_deref().ok_or("no project is open")?;
                let clip = self.clip.get(n).ok_or("it is not open")?.to_clip()?;
                Ok((SpriteAssets::clip_path(folder, &clip.name), clip_text(&clip)?))
            }
            DocId::Settings => {
                let settings = &self.settings.as_ref().ok_or("they are not open")?.data;
                Ok((path()?, settings.to_ron().map_err(|e| e.to_string())?))
            }
            DocId::Tileset(n) => {
                let doc = self.tileset.get(n).ok_or("it is not open")?;
                if doc.new_sheet || doc.disk.is_none() {
                    return Err("its picture is not in the project yet".into());
                }
                Ok((path()?, tileset_text(&doc.to_tileset()?)?))
            }
            DocId::Palette => Err("the game does not read it".into()),
        }
    }

    // ── Project settings ──────────────────────────────────────────────────────

    /// The settings in `folder`, or fresh ones when it has no `project.ron`.
    /// One that cannot be read is an error, and nothing may be written over it
    /// (R153).
    pub(in crate::editor) fn read_settings(folder: &str) -> Result<super::SettingsDoc, String> {
        let path = ProjectData::path_in(folder);
        let (data, disk) = match ProjectData::load(folder) {
            Ok(data) => (data, super::DiskCopy::read(&path)),
            Err(e) if ProjectData::exists_in(folder) => return Err(e.to_string()),
            Err(_) => {
                let name = ProjectData::name_for(folder);
                let data = ProjectData::new(name, bristlebit::project::GameplayLoop::RealTime);
                (data, super::DiskCopy::unread(&path))
            }
        };
        Ok(super::SettingsDoc { watch: super::Watched::new(data.clone()), data, disk })
    }
}

/// A clip as the text of its file.
pub(in crate::editor) fn clip_text(
    clip: &bristlebit_sim::clip_asset::ClipData,
) -> Result<String, String> {
    ron::ser::to_string_pretty(clip, ron::ser::PrettyConfig::new()).map_err(|e| e.to_string())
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
