// editor/impl_state/clip_edit.rs — opening and closing the clip editor,
// saving a clip to `assets/clips/<name>.ron`, and adding a palette entry
// that paints it.
//
// Step 8-3 (docs/bristlebit-master-plan.md §5.7). Another `impl EditorState`
// sibling (see tileset_import.rs, the 8-2 twin this follows); the dialog's
// pure state is `editor/clip_editor.rs`.

use bristlebit::files::file_key;
use bristlebit::renderer::color::Color;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::tileset::SpriteRef;

use super::super::clip_editor::ClipEditor;
use super::super::documents::{clip_text, DiskCopy, DocId};
use super::super::palette::TileDefinition;
use super::super::sprites::SpriteAssets;
use super::super::ui::ToolKind;
use super::super::{EditorMode, EditorState};

/// One row of the clip editor's list.
pub struct ClipRow {
    pub name: String,
    /// Its number in `EditorState::clip`, when it is open.
    pub open: Option<u32>,
    /// It is the one in the dialog.
    pub is_front: bool,
    pub is_unsaved: bool,
}

impl EditorState {
    /// File > Animation Clips...: the clips as they were left, or a new, empty
    /// one drawing from the project's first tileset. `pub` so headless tests
    /// open it directly.
    pub fn open_clip_editor(&mut self) {
        if self.project_folder.is_none() {
            self.console_log.push(LogEntry::error(
                "Animation Clips needs an open project (clips live in <project>/assets/clips/)",
            ));
            return;
        }
        match self.clip.front() {
            Some(n) => self.refresh_doc(DocId::Clip(n)),
            None => self.new_clip(),
        }
        self.mode = EditorMode::ClipEditor;
    }

    /// Back to the map. The clips stay open, with their changes.
    pub(in crate::editor) fn close_clip_editor(&mut self) {
        self.clip.focus = None;
        self.mode = EditorMode::Paint(ToolKind::Paint);
    }

    pub(in crate::editor) fn new_clip(&mut self) {
        self.leave_clip();
        let first = self.sprites.tilesets.keys().next().cloned();
        self.clip.open(ClipEditor::new(first));
    }

    /// Another clip is about to be shown. A new one that nobody touched is not
    /// worth keeping.
    fn leave_clip(&mut self) {
        self.clip.look();
        self.clip.focus = None;
        let untouched = self.clip.disk.is_none() && !self.clip.is_unsaved();
        if let Some(n) = self.clip.front().filter(|_| untouched) {
            self.clip.close(n);
        }
    }

    /// The list of clips in the dialog: open ones that have never been saved,
    /// then the project's own. Drawing and clicking both go by this.
    pub(in crate::editor) fn clip_rows(&self) -> Vec<ClipRow> {
        let folder = self.project_folder.as_deref().unwrap_or_default();
        let front = self.clip.front();
        let mut rows = Vec::new();
        for (n, clip) in self.clip.iter() {
            if clip.disk.is_none() && clip.is_unsaved() {
                rows.push(ClipRow {
                    name: clip.name.clone(),
                    open: Some(n),
                    is_front: front == Some(n),
                    is_unsaved: true,
                });
            }
        }
        for name in self.sprites.clips.keys() {
            let key = file_key(SpriteAssets::clip_path(folder, name));
            let open = self.clip.find(|c| c.disk.as_ref().is_some_and(|d| d.is_at(&key)));
            rows.push(ClipRow {
                name: name.clone(),
                open,
                is_front: open.is_some() && open == front,
                is_unsaved: open.is_some_and(|n| self.is_unsaved(DocId::Clip(n))),
            });
        }
        rows
    }

    /// The page of the clips with the project's clip `name`.
    pub(in crate::editor) fn show_clip_called(&mut self, name: &str) {
        self.open_clip_editor();
        let row = self.clip_rows().into_iter().find(|row| row.name == name);
        if let Some(row) = row {
            self.show_clip(&row);
        }
    }

    /// Shows the clip of a row, opening it if it is not open yet.
    pub(in crate::editor) fn show_clip(&mut self, row: &ClipRow) {
        if row.is_front {
            return;
        }
        self.leave_clip();
        if let Some(n) = row.open {
            self.clip.show(n);
            self.refresh_doc(DocId::Clip(n));
        } else if let Some(clip) = self.sprites.clips.get(&row.name) {
            let folder = self.project_folder.as_deref().unwrap_or_default();
            self.clip.open(ClipEditor::open(clip, folder));
        }
    }

    /// The next tileset (by name, wrapping) for frames to come from — only
    /// while the clip has no frames yet: every frame names a region of ONE
    /// tileset, so switching under existing frames would silently point
    /// them at regions that may not exist.
    pub(in crate::editor) fn cycle_clip_tileset(&mut self) {
        let names: Vec<String> = self.sprites.tilesets.keys().cloned().collect();
        let ce = &mut *self.clip;
        if !ce.frames.is_empty() {
            ce.status =
                Some((false, "remove this clip's frames before switching tileset".to_string()));
            return;
        }
        if names.is_empty() {
            return;
        }
        let next = match &ce.tileset {
            Some(cur) => {
                names.iter().position(|n| n == cur).map(|i| (i + 1) % names.len()).unwrap_or(0)
            }
            None => 0,
        };
        ce.tileset = Some(names[next].clone());
    }

    /// Writes an open clip to its file, and shows the result in the dialog. The
    /// canvas and the palette pick up the change at once.
    pub(in crate::editor) fn write_clip(&mut self, n: u32) -> Result<(), String> {
        let folder = self.project_folder.clone().ok_or("no project is open")?;
        let ce = self.clip.get_mut(n).ok_or("it is not open")?;
        let mut write = || -> Result<String, String> {
            let clip = ce.to_clip()?;
            let dir = SpriteAssets::clip_dir(&folder);
            std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            // Under a new name it becomes a new file, and the old one stays.
            let mut disk = DiskCopy::unread(&SpriteAssets::clip_path(&folder, &clip.name));
            disk.write(&clip_text(&clip)?)?;
            ce.disk = Some(disk);
            let content = ce.content();
            ce.watch.mark_saved(&content);
            Ok(clip.name)
        };
        match write() {
            Ok(name) => {
                ce.status = Some((true, format!("Saved assets/clips/{name}.ron")));
                self.reload_sprites();
                Ok(())
            }
            Err(e) => {
                ce.status = Some((false, e.clone()));
                Err(e)
            }
        }
    }

    /// Reads the project's tilesets and clips again.
    pub(in crate::editor) fn reload_sprites(&mut self) {
        for problem in self.sprites.reload(self.project_folder.as_deref()) {
            self.console_log.push(LogEntry::warn(problem));
        }
    }

    /// [ Add to Palette ]: save, then add a palette entry that paints this
    /// clip (one undoable palette change; skipped if an entry for this clip
    /// already exists).
    pub(in crate::editor) fn add_clip_to_palette(&mut self) {
        if !self.save_docs(vec![self.working_on()], None) {
            return;
        }
        let name = self.clip.name.clone();
        let status = match self.ensure_clip_in_palette(&name) {
            Some((_, true)) => format!("Saved and added '{name}' to the palette"),
            Some((_, false)) => format!("Saved; '{name}' is already in the palette"),
            None => return,
        };
        self.clip.status = Some((true, status));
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
