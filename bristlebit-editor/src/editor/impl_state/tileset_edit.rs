// editor/impl_state/tileset_edit.rs — opening, importing and saving tilesets, and
// what the page does with the names of their pictures.
//
// A tileset is `assets/tilesets/<name>.ron` with its sheet beside it. Importing a
// picture opens a tileset that has no file yet: the sheet is copied into the
// project when it is saved. The name can only be typed until then. Renaming one
// that is there would leave every tile painted from it without a picture, and
// waits for step 5-11, which can update them all.

use std::path::{Path, PathBuf};

use bristlebit::files::file_key;
use bristlebit::renderer::color::Color;
use bristlebit::renderer::texture::IMAGE_EXTENSIONS;
use bristlebit::renderer::Texture;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::tileset::{SpriteRef, TilesetData};

use super::super::documents::DocId;
use super::super::palette::TileDefinition;
use super::super::questions::{AfterSave, QuestionKind};
use super::super::sprites::SpriteAssets;
use super::super::tileset_doc::{name_for, NewName, TilesetDoc};
use super::super::{EditorMode, EditorState};

/// One line of the list of tilesets.
pub struct TilesetRow {
    pub name: String,
    pub pictures: usize,
    /// Its number in `EditorState::tileset`, when it is open.
    pub open: Option<u32>,
    pub is_front: bool,
    pub is_unsaved: bool,
}

impl EditorState {
    /// Edit > Tilesets...: the ones that are open, or else the first one there is.
    pub(in crate::editor) fn open_tilesets(&mut self) {
        if self.project_folder.is_none() {
            return self.say("Open a project first. Tilesets belong to one.");
        }
        self.mode = EditorMode::Tilesets;
        match self.tileset.front() {
            Some(n) => self.refresh_doc(DocId::Tileset(n)),
            None => {
                if let Some(first) = self.sprites.tilesets.keys().next().cloned() {
                    self.show_tileset(&first);
                }
            }
        }
    }

    /// Shows the project's tileset `name`, opening it if it is not open yet.
    pub(in crate::editor) fn show_tileset(&mut self, name: &str) {
        let folder = self.project_folder.clone().unwrap_or_default();
        self.mode = EditorMode::Tilesets;
        self.leave_tileset();
        if let Some(n) = self.open_tileset_called(&folder, name) {
            self.tileset.show(n);
            self.refresh_doc(DocId::Tileset(n));
            return;
        }
        let Some(loaded) = self.sprites.tilesets.get(name) else { return };
        match &loaded.texture {
            Some(texture) => {
                let doc = TilesetDoc::open(&loaded.data, &folder, texture.clone());
                self.tileset.open(doc);
            }
            None => {
                let news = format!("{name}: its picture, {}, cannot be read.", loaded.data.image);
                self.console_log.push(LogEntry::error(news.clone()));
                self.say(news);
            }
        }
    }

    fn open_tileset_called(&self, folder: &str, name: &str) -> Option<u32> {
        let key = file_key(SpriteAssets::tileset_path(folder, name));
        self.tileset.find(|d| d.disk.as_ref().is_some_and(|d| d.is_at(&key)))
    }

    /// Another tileset is about to be shown, or another page. One that was only
    /// looked at, and has no file, is not worth keeping.
    pub(in crate::editor) fn leave_tileset(&mut self) {
        self.tileset.look();
        self.tileset.drag_from = None;
        let untouched = self.tileset.disk.is_none() && !self.tileset.is_unsaved();
        if let Some(n) = self.tileset.front().filter(|_| untouched) {
            self.tileset.close(n);
        }
    }

    /// The list at the left: new ones first, then the project's own.
    pub(in crate::editor) fn tileset_rows(&self) -> Vec<TilesetRow> {
        let folder = self.project_folder.as_deref().unwrap_or_default();
        let front = self.tileset.front();
        let open = |n: u32, doc: &TilesetDoc| TilesetRow {
            name: doc.content.name.clone(),
            pictures: doc.content.pictures.len(),
            open: Some(n),
            is_front: front == Some(n),
            is_unsaved: doc.is_unsaved(),
        };
        let mut rows: Vec<TilesetRow> = self
            .tileset
            .iter()
            .filter(|(_, d)| d.disk.is_none())
            .map(|(n, doc)| open(n, doc))
            .collect();
        for (name, loaded) in &self.sprites.tilesets {
            let doc = self.open_tileset_called(folder, name);
            rows.push(match doc.and_then(|n| Some((n, self.tileset.get(n)?))) {
                Some((n, doc)) => open(n, doc),
                None => TilesetRow {
                    name: name.clone(),
                    pictures: loaded.data.regions.len(),
                    open: None,
                    is_front: false,
                    is_unsaved: false,
                },
            });
        }
        rows
    }

    // ── Importing ─────────────────────────────────────────────────────────────

    /// File > Import Tileset...: ask the OS for an image, then open the page with
    /// it. Cancelling the picker does nothing.
    pub(in crate::editor) fn pick_and_begin_tileset_import(&mut self) {
        if self.project_folder.is_none() {
            return self.say("Open a project first. Tilesets belong to one.");
        }
        let picked = rfd::FileDialog::new()
            .set_title("Import Tileset - Pick a Sprite Sheet")
            .add_filter("Images", &IMAGE_EXTENSIONS)
            .pick_file();
        if let Some(path) = picked {
            if let Err(e) = self.begin_tileset_import(&path) {
                self.console_log.push(LogEntry::error(format!("Import Tileset: {e}")));
                self.say(format!("Import Tileset: {e}"));
            }
        }
    }

    /// Opens the page on `image` — everything after the OS picker, `pub` so
    /// headless tests can do without one. If the project already has a tileset of
    /// this image's name, that one is opened with the picture on it: a sheet that
    /// was drawn again keeps the names of its pictures.
    pub fn begin_tileset_import(&mut self, image: &Path) -> Result<(), String> {
        let folder = self.project_folder.clone().ok_or("no project is open")?;
        let texture = Texture::load(image).map_err(|e| format!("{}: {e}", image.display()))?;
        let name = name_for(image);
        if self.sprites.tilesets.contains_key(&name) {
            self.show_tileset(&name);
            if self.open_tileset_called(&folder, &name) == self.tileset.front() {
                self.tileset.take_sheet(image.to_path_buf(), texture);
                return Ok(());
            }
        }
        self.leave_tileset();
        self.mode = EditorMode::Tilesets;
        let same = |d: &TilesetDoc| d.disk.is_none() && d.source == image;
        match self.tileset.find(same) {
            Some(n) => self.tileset.show(n), // the import that was not finished
            None => {
                self.tileset.open(TilesetDoc::import(image.to_path_buf(), texture));
            }
        }
        Ok(())
    }

    /// The X of a tab, asking first when there is something to save.
    pub(in crate::editor) fn close_tileset(&mut self, n: u32) {
        if !self.ask_to_save(AfterSave::CloseTileset(n)) {
            self.tileset.close(n);
        }
    }

    // ── Saving ────────────────────────────────────────────────────────────────

    /// Writes a tileset, with its sheet if that is a new one. Every tile painted
    /// from it is drawn with the new pictures at once. On failure the page says
    /// why, and nothing is written.
    pub(in crate::editor) fn write_tileset_doc(&mut self, n: u32) -> Result<(), String> {
        let folder = self.project_folder.clone().ok_or("no project is open")?;
        let doc = self.tileset.get_mut(n).ok_or("it is not open")?;
        let done = doc.to_tileset().and_then(|data| {
            write_tileset(&folder, &doc.source, &data)?;
            Ok(data)
        });
        match done {
            Ok(data) => {
                doc.mark_saved(&data, &folder);
                self.reload_sprites();
                Ok(())
            }
            Err(e) => {
                doc.error = Some(e.clone());
                Err(e)
            }
        }
    }

    /// `[ Add to palette ]`: the picture that is picked, or all of them. The
    /// tileset is saved first, because the palette names what is in its file.
    pub(in crate::editor) fn add_pictures(&mut self, all: bool) {
        let Some(n) = self.tileset.front() else { return };
        let id = DocId::Tileset(n);
        if self.is_unsaved(id) && !self.save_docs(vec![id], None) {
            return;
        }
        let picked = self.tileset.picked_at();
        let pictures = self.tileset.content.pictures.iter().enumerate();
        let wanted = pictures.filter(|(at, _)| all || picked == Some(*at));
        let names: Vec<String> = wanted.map(|(_, p)| p.name.clone()).collect();
        let tileset = self.tileset.content.name.clone();
        let added = self.add_tileset_regions_to_palette(&tileset, &names);
        if !matches!(self.mode, EditorMode::Question(_)) {
            self.say(match added {
                0 => "The palette has that already.".to_string(),
                1 => "1 picture is in the palette now.".to_string(),
                n => format!("{n} pictures are in the palette now."),
            });
        }
    }

    /// A palette entry per `regions` of tileset `name` not already in the
    /// palette (one undoable palette change, saved), returning how many
    /// were added. Also what dropping a tileset on the palette does (Step 8-4).
    pub(in crate::editor) fn add_tileset_regions_to_palette(
        &mut self,
        name: &str,
        regions: &[String],
    ) -> usize {
        let mut added = 0;
        for region in regions {
            let sprite = SpriteRef::new(name.to_string(), region.clone());
            if self.palette.tiles.iter().any(|t| t.sprite.as_ref() == Some(&sprite)) {
                continue;
            }
            self.palette.tiles.push(region_palette_entry(sprite));
            added += 1;
        }
        if added > 0 {
            self.save_palette();
        }
        added
    }

    // ── Names ─────────────────────────────────────────────────────────────────

    /// A name was typed for some cells. When they had another one that is used
    /// somewhere, it asks first: tiles and clips keep the old name, and would lose
    /// their picture.
    pub(in crate::editor) fn name_picture(&mut self, new: NewName) {
        let Some(doc) = self.tileset.get(new.n) else { return };
        if new.from.as_ref() == Some(&new.to) {
            return;
        }
        if let Some(why) = doc.why_not(new.from.as_deref(), &new.to) {
            return self.say(why);
        }
        let tileset = doc.content.name.clone();
        let uses = match &new.from {
            Some(from) => self.uses_of_picture(&tileset, from),
            None => Vec::new(),
        };
        if uses.is_empty() {
            self.set_picture_name(&new);
        } else {
            let picture = new.from.clone().unwrap_or_default();
            self.ask(QuestionKind::PictureInUse { picture, uses, n: new.n, rename: Some(new) });
        }
    }

    /// The name was typed, and something else is about to happen, so that nothing
    /// can be asked now. `false` when it would have to be.
    pub(in crate::editor) fn name_picture_unasked(&mut self, new: &NewName) -> bool {
        let Some(doc) = self.tileset.get(new.n) else { return true };
        if let Some(why) = doc.why_not(new.from.as_deref(), &new.to) {
            self.say(why);
            return true;
        }
        let tileset = doc.content.name.clone();
        let is_used = |e: &mut Self, from: &String| {
            *from != new.to && !e.uses_of_picture(&tileset, from).is_empty()
        };
        if new.from.as_ref().is_some_and(|from| is_used(self, from)) {
            return false;
        }
        self.set_picture_name(new);
        true
    }

    pub(in crate::editor) fn set_picture_name(&mut self, new: &NewName) {
        if let Some(doc) = self.tileset.get_mut(new.n) {
            doc.set_name(new);
        }
    }

    /// Del: takes away the name of the picture that is picked. Asks like a new
    /// name does.
    pub(in crate::editor) fn remove_picture(&mut self) {
        let (Some(n), Some(at)) = (self.tileset.front(), self.tileset.picked_at()) else {
            return self.say("Pick a picture with a name first.");
        };
        let picture = self.tileset.content.pictures[at].name.clone();
        let tileset = self.tileset.content.name.clone();
        let uses = self.uses_of_picture(&tileset, &picture);
        if uses.is_empty() {
            self.tileset.remove(&picture);
        } else {
            self.ask(QuestionKind::PictureInUse { picture, uses, n, rename: None });
        }
    }
}

/// The palette entry that paints `sprite` — non-solid, white, and with the
/// region name's first letter as its fallback glyph, so a missing tileset
/// still leaves a readable map.
pub(in crate::editor) fn region_palette_entry(sprite: SpriteRef) -> TileDefinition {
    TileDefinition {
        group: String::new(),
        name: sprite.region.clone(),
        glyph: sprite.region.chars().next().unwrap_or('#'),
        fg: Color::White,
        bg: Color::Reset,
        solid: false,
        trigger: false,
        tag: String::new(),
        sprite: Some(sprite),
        clip: None,
    }
}

/// A tileset as the text of its file.
pub(in crate::editor) fn tileset_text(data: &TilesetData) -> Result<String, String> {
    let pretty = ron::ser::PrettyConfig::new().depth_limit(3);
    ron::ser::to_string_pretty(data, pretty).map_err(|e| e.to_string())
}

/// Write tileset `data` into `<folder>/assets/tilesets/`: the sheet copied
/// from `source` as `<data.image>` (skipped when `source` already IS that
/// file — copying a file onto itself truncates it on some OSes) and
/// `<data.name>.ron` beside it. Also for an image dropped on a tile (Step 8-4).
pub(in crate::editor) fn write_tileset(
    folder: &str,
    source: &Path,
    data: &TilesetData,
) -> Result<(), String> {
    let dir = SpriteAssets::dir(folder);
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let image_dest: PathBuf = dir.join(&data.image);
    let same = std::fs::canonicalize(source).ok() == std::fs::canonicalize(&image_dest).ok()
        && image_dest.exists();
    if !same {
        std::fs::copy(source, &image_dest).map_err(|e| format!("copying the image: {e}"))?;
    }
    let ron_path = dir.join(format!("{}.ron", data.name));
    bristlebit::files::write_file(&ron_path, tileset_text(data)?)
        .map_err(|e| format!("{}: {e}", ron_path.display()))
}
