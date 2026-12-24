// editor/impl_state/clip_edit.rs — opening and saving animation clips, and the
// palette entry that plays one.
//
// A clip is `assets/clips/<name>.ron`. Several can be open at once, and the page
// shows the one in front. The name can only be typed until it has a file, as with
// tilesets: under a new name it would be a second clip, and every tile and script
// would go on playing the old one. Renaming them all is step 5-11.

use bristlebit::files::file_key;
use bristlebit::renderer::color::Color;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::tileset::SpriteRef;

use super::super::clip_editor::ClipEditor;
use super::super::documents::{clip_text, free_name, DiskCopy, DocId};
use super::super::palette::TileDefinition;
use super::super::panel::PanelId;
use super::super::sprites::SpriteAssets;
use super::super::{EditorMode, EditorState};

/// One line of the list of clips.
pub(in crate::editor) struct ClipRow {
    pub name: String,
    /// Its number in `EditorState::clip`, when it is open.
    pub open: Option<u32>,
    pub is_front: bool,
    pub is_unsaved: bool,
}

impl EditorState {
    /// Edit > Animation Clips...: the clips as they were left, or else the first one
    /// there is. Without any it begins a new one. `pub` so that headless tests open
    /// it directly.
    pub fn open_clip_editor(&mut self) {
        if self.project_folder.is_none() {
            return self.say("Open a project first. Animation clips belong to one.");
        }
        match (self.clip.front(), self.sprites.clips.keys().next().cloned()) {
            (Some(n), _) => self.refresh_doc(DocId::Clip(n)),
            (None, Some(first)) => self.show_clip(&first),
            (None, None) => self.new_clip(),
        }
        self.mode = EditorMode::ClipEditor;
    }

    /// `[ + New clip ]`: an empty one, with pictures from the tileset that is shown.
    pub(in crate::editor) fn new_clip(&mut self) {
        let tilesets = &self.sprites.tilesets;
        let now = self.clip.content.tileset.clone().filter(|t| tilesets.contains_key(t));
        let tileset = now.or_else(|| tilesets.keys().next().cloned());
        self.leave_clip();
        let mut name = "new_clip".to_string();
        if self.is_clip_name_taken(&name) {
            name = free_name(&name, |name| self.is_clip_name_taken(name));
        }
        self.clip.open(ClipEditor::new(&name, tileset));
    }

    /// Whether a clip has this name, saved or not. Or its file, whatever is in that.
    fn is_clip_name_taken(&self, name: &str) -> bool {
        let folder = self.project_folder.as_deref().unwrap_or_default();
        self.clip.find(|c| c.content.name == name).is_some()
            || self.sprites.clips.contains_key(name)
            || std::path::Path::new(&SpriteAssets::clip_path(folder, name)).exists()
    }

    /// Duplicate, in the menu of a clip in the list: another one like it, as it is on
    /// the screen now, with a free name that can be typed over at once. The clip it
    /// is made from stays as it is, and nothing is written.
    pub(in crate::editor) fn duplicate_clip(&mut self, open: Option<u32>, name: &str) {
        let folder = self.project_folder.as_deref().unwrap_or_default();
        let content = match open.and_then(|n| self.clip.get(n)) {
            Some(clip) => Some(clip.content.clone()),
            None => self.sprites.clips.get(name).map(|c| ClipEditor::open(c, folder).content),
        };
        let Some(content) = content else {
            return self.say(format!("{name} cannot be read. The Console says why."));
        };
        let name = free_name(&content.name, |name| self.is_clip_name_taken(name));
        if self.clip.front() != open {
            // Not when it is the one that is copied: an empty new one would go.
            self.leave_clip();
        }
        self.clip.open(ClipEditor::copy_of(content, &name));
        // Its name is typed there.
        self.panels.show(PanelId::Inspector);
    }

    /// Another clip is about to be shown, or another page. A new one that nobody
    /// touched is not worth keeping.
    pub(in crate::editor) fn leave_clip(&mut self) {
        self.clip.look();
        self.clip.refused = None;
        let untouched = self.clip.disk.is_none() && !self.clip.is_unsaved();
        if let Some(n) = self.clip.front().filter(|_| untouched) {
            self.clip.close(n);
        }
    }

    fn open_clip_called(&self, name: &str) -> Option<u32> {
        let folder = self.project_folder.as_deref().unwrap_or_default();
        let key = file_key(SpriteAssets::clip_path(folder, name));
        self.clip.find(|c| c.disk.as_ref().is_some_and(|d| d.is_at(&key)))
    }

    /// The list at the left: new ones first, then the project's own.
    pub(in crate::editor) fn clip_rows(&self) -> Vec<ClipRow> {
        let front = self.clip.front();
        let row = |name: &str, open: Option<u32>| ClipRow {
            name: name.to_string(),
            open,
            is_front: open.is_some() && open == front,
            is_unsaved: open.is_some_and(|n| self.is_unsaved(DocId::Clip(n))),
        };
        let new = self.clip.iter().filter(|(_, c)| c.disk.is_none());
        let mut rows: Vec<ClipRow> = new.map(|(n, c)| row(&c.content.name, Some(n))).collect();
        rows.extend(self.sprites.clips.keys().map(|name| row(name, self.open_clip_called(name))));
        rows
    }

    /// Shows the project's clip `name`, opening it if it is not open yet.
    pub(in crate::editor) fn show_clip(&mut self, name: &str) {
        if let Some(n) = self.open_clip_called(name) {
            self.show_open_clip(n);
        } else if let Some(clip) = self.sprites.clips.get(name) {
            let folder = self.project_folder.as_deref().unwrap_or_default();
            let doc = ClipEditor::open(clip, folder);
            self.leave_clip();
            self.clip.open(doc);
        } else {
            return self.say(format!("{name} cannot be read. The Console says why."));
        }
        self.mode = EditorMode::ClipEditor;
    }

    pub(in crate::editor) fn show_open_clip(&mut self, n: u32) {
        if self.clip.front() != Some(n) {
            self.leave_clip();
            self.clip.show(n);
        }
        self.refresh_doc(DocId::Clip(n));
    }

    /// Writes an open clip to its file. The map and the palette pick up the change
    /// at once. On failure the page says why, and nothing is written.
    pub(in crate::editor) fn write_clip(&mut self, n: u32) -> Result<(), String> {
        let folder = self.project_folder.clone().ok_or("no project is open")?;
        let clip = self.clip.get_mut(n).ok_or("it is not open")?;
        let write = |clip: &ClipEditor| -> Result<DiskCopy, String> {
            let data = clip.to_clip()?;
            let dir = SpriteAssets::clip_dir(&folder);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            let mut disk = DiskCopy::unread(&SpriteAssets::clip_path(&folder, &data.name));
            disk.write(&clip_text(&data)?)?;
            Ok(disk)
        };
        match write(clip) {
            Ok(disk) => {
                clip.mark_saved(disk);
                self.reload_sprites();
                Ok(())
            }
            Err(why) => {
                clip.set_error(why.clone());
                Err(why)
            }
        }
    }

    /// Reads the project's tilesets and clips again.
    pub(in crate::editor) fn reload_sprites(&mut self) {
        for problem in self.sprites.reload(self.project_folder.as_deref()) {
            self.console_log.push(LogEntry::warn(problem));
        }
    }

    /// `[ Add to palette ]`: a tile that plays this clip. The clip is saved first,
    /// because the palette names its file.
    pub(in crate::editor) fn add_clip_to_palette(&mut self) {
        let Some(n) = self.clip.front() else { return };
        let id = DocId::Clip(n);
        let is_saved = self.clip.disk.is_some() && !self.is_unsaved(id);
        if !is_saved && !self.save_docs(vec![id], None) {
            return;
        }
        let name = self.clip.content.name.clone();
        let added = self.ensure_clip_in_palette(&name);
        if !matches!(self.mode, EditorMode::Question(_)) {
            self.say(match added {
                Some((_, true)) => format!("{name} is in the palette now."),
                Some((_, false)) => "The palette has that already.".to_string(),
                None => format!("{name} cannot be read. The Console says why."),
            });
        }
    }

    /// The index of a palette entry that paints project clip `name`, adding
    /// one (one undoable palette change, saved) if there isn't one yet; the
    /// `bool` says whether it was added. `None` if the project has no such
    /// clip. Its still `sprite` is the clip's first frame — what a tile
    /// shows if the clip itself can't be found. Shared by [ Add to Palette ]
    /// and by dropping a clip file on the palette or a tile (Step 8-4).
    pub(in crate::editor) fn ensure_clip_in_palette(
        &mut self,
        name: &str,
    ) -> Option<(usize, bool)> {
        if let Some(i) = self.palette.tiles.iter().position(|t| t.clip.as_deref() == Some(name)) {
            return Some((i, false));
        }
        let clip = self.sprites.clips.get(name)?.clone();
        self.palette.tiles.push(TileDefinition {
            group: String::new(),
            name: name.to_string(),
            glyph: name.chars().next().unwrap_or('*'),
            fg: Color::White,
            bg: Color::Reset,
            solid: false,
            trigger: false,
            tag: String::new(),
            sprite: clip.frames.first().map(|r| SpriteRef::new(clip.tileset.clone(), r.clone())),
            clip: Some(name.to_string()),
        });
        self.save_palette();
        Some((self.palette.tiles.len() - 1, true))
    }
}
