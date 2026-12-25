// editor/impl_state/asset_drop.rs — dragging a file out of the Files panel, or a
// tile out of the palette, and dropping it on the palette or on the map.
//
// What can be dragged, and the drag's own state, are in `editor/assets.rs`. This
// file is what a drop DOES.
//
//   ON THE PALETTE it adds entries: a tileset one for each picture that is not
//     there yet, a clip its own. A picture file that is some tileset's sheet counts
//     as that tileset. Any other opens the importer, since only the user knows how
//     a sheet should be cut.
//   ON THE MAP it is about an object (step 1-19), and never about the ground:
//       a cell without an object: a new one, that looks like the picture, clip or
//         tile, or that cannot be seen and has the script
//       an object: a picture or a clip changes its look, and a script is attached.
//         If it has another script already, a question comes first
//     A tileset with several pictures cannot say which one is meant. They go into
//     the palette, from where one can be dragged.
//
// `plan_drop` says what a drop would do before anything is done. The words beside
// the mouse and the drop itself both ask it, so they cannot disagree.

use std::path::Path;

use bristlebit::renderer::Texture;
use bristlebit_sim::level::ObjectRecord;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::tileset::{valid_name, SpriteRef, TilesetData, TilesetRegion};

use super::super::assets::{self, AssetDrag, AssetRef, DRAG_THRESHOLD_PT};
use super::super::commands::Command;
use super::super::grid::ObjectId;
use super::super::layers::layer_name;
use super::super::panel::PanelId;
use super::super::questions::QuestionKind;
use super::super::ui::HierarchySelection;
use super::super::{EditorMode, EditorState};
use super::tileset_edit::write_tileset;

/// What a drop on the map would do.
#[derive(Debug, Clone, PartialEq)]
pub enum DropPlan {
    /// A new object.
    New,
    /// This object looks like it from now on.
    Look(ObjectId),
    /// This object runs the script. It `asks` first when it has another one.
    Attach { id: ObjectId, asks: bool },
    /// The pictures of a tileset go into the palette.
    ToPalette,
    /// Nothing, and why.
    No(String),
}

/// `talk` from `scripts/talk.rhai`.
fn file_name(path: &str) -> String {
    let stem = Path::new(path).file_stem().map(|stem| stem.to_string_lossy().into_owned());
    stem.unwrap_or_else(|| path.to_string())
}

/// Gives an object the picture or the clip of `like`. Its own character and colours
/// stay, for when the picture cannot be shown, unless it had none.
fn take_look(object: &mut ObjectRecord, like: ObjectRecord) {
    if object.glyph.is_whitespace() {
        (object.glyph, object.fg) = (like.glyph, like.fg);
    }
    (object.sprite, object.clip, object.texture) = (like.sprite, like.clip, None);
}

impl EditorState {
    /// A press on a row of the Files panel or of the palette: remember it. It
    /// becomes a drag only once the mouse moves (`update_asset_drag`).
    pub(in crate::editor) fn begin_asset_drag(
        &mut self,
        asset: AssetRef,
        px: f32,
        py: f32,
        opens: bool,
    ) {
        self.asset_drag = Some(AssetDrag { asset, start_pt: (px, py), active: false, opens });
    }

    /// Runs first in `handle_panel_input` every frame. While a press that
    /// started on such a row is held, it owns the mouse (`true` — nothing
    /// else in the panels runs); on release, an active drag drops; Escape
    /// cancels. `false` when there's no such press.
    pub(in crate::editor) fn update_asset_drag(
        &mut self,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) -> bool {
        let Some(drag) = self.asset_drag.as_mut() else { return false };
        if input.just_pressed(bristlebit::input::Key::Escape) {
            self.asset_drag = None;
            self.flash("Drag cancelled.");
            return true;
        }
        if mouse.left_held() {
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            let (dx, dy) = (px - drag.start_pt.0, py - drag.start_pt.1);
            if !drag.active && (dx * dx + dy * dy).sqrt() >= DRAG_THRESHOLD_PT {
                drag.active = true;
            }
            return true;
        }
        let drag = self.asset_drag.take().expect("checked above");
        if drag.active {
            self.drop_asset(drag.asset, mouse);
        } else if drag.opens {
            self.open_file(self.file_browser_cursor);
        }
        true
    }

    /// Where a drag released at the mouse would land — `Some(None)` for the
    /// palette, `Some(Some(cell))` for a canvas cell, `None` for nowhere.
    /// Also what the drag ghost uses to show the target while dragging.
    pub(in crate::editor) fn asset_drop_target(
        &self,
        mouse: &bristlebit::mouse::MouseState,
    ) -> Option<Option<(i32, i32)>> {
        if !mouse.in_bounds {
            return None;
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        match self.panels.panel_at(px, py) {
            Some(PanelId::Palette) if self.can_go_in_palette() => Some(None),
            Some(PanelId::Viewport) => self
                .mouse_to_grid(mouse.pixel_x, mouse.pixel_y)
                .filter(|&(gx, gy)| self.level.grid.in_bounds(gx, gy))
                .map(Some),
            _ => None,
        }
    }

    /// Whether what is dragged could be an entry of the palette: not a script, nor
    /// what comes from there.
    fn can_go_in_palette(&self) -> bool {
        let dragged = self.asset_drag.as_ref().map(|drag| &drag.asset);
        !matches!(dragged, Some(AssetRef::Script(_) | AssetRef::Entry(..)))
    }

    fn drop_asset(&mut self, asset: AssetRef, mouse: &bristlebit::mouse::MouseState) {
        let on_palette = !matches!(asset, AssetRef::Script(_) | AssetRef::Entry(..));
        match self.asset_drop_target(mouse) {
            Some(None) if on_palette => {
                let asset = self.imported_form(asset);
                self.drop_on_palette(asset);
            }
            Some(Some(cell)) => self.drop_on_map(asset, cell),
            _ if on_palette => self.flash("Drop it on the palette or on the map."),
            _ => {}
        }
    }

    /// An image that's already some tileset's sheet drags as that tileset:
    /// the sheet file itself (`assets/tilesets/<image>`), or — so dropping
    /// the same loose picture twice paints the tileset the first drop made
    /// instead of failing on the name — a file with the same name and the
    /// same bytes as tileset `<stem>`'s sheet.
    fn imported_form(&self, asset: AssetRef) -> AssetRef {
        let AssetRef::Image(rel) = &asset else { return asset };
        if let Some(name) = assets::tileset_for_image(&self.sprites, rel) {
            return AssetRef::Tileset(name);
        }
        let Some(folder) = self.project_folder.as_deref() else { return asset };
        let source = Path::new(folder).join(rel);
        let stem = source.file_stem().and_then(|f| f.to_str()).unwrap_or_default();
        let Some(t) = self.sprites.tilesets.get(stem) else { return asset };
        let sheet = super::super::sprites::SpriteAssets::dir(folder).join(&t.data.image);
        let same_name = source.file_name() == sheet.file_name();
        match (same_name, std::fs::read(&source), std::fs::read(&sheet)) {
            (true, Ok(a), Ok(b)) if a == b => AssetRef::Tileset(stem.to_string()),
            _ => asset,
        }
    }

    /// Drop on the palette: add entries (see the header comment).
    pub(in crate::editor) fn drop_on_palette(&mut self, asset: AssetRef) {
        self.clicked_in_palette = true;
        match asset {
            AssetRef::Tileset(name) => {
                let Some(regions) = self.tileset_regions(&name) else { return };
                let added = self.add_tileset_regions_to_palette(&name, &regions);
                if let Some(first) = regions.first() {
                    self.select_sprite_entry(&SpriteRef::new(name.clone(), first.clone()));
                }
                self.flash(&format!(
                    "Tileset '{name}': {added} new palette entr{}.",
                    if added == 1 { "y" } else { "ies" }
                ));
            }
            AssetRef::Clip(name) => match self.ensure_clip_in_palette(&name) {
                Some((i, added)) => {
                    self.palette.select(i);
                    self.flash(&if added {
                        format!("Added clip '{name}' to the palette.")
                    } else {
                        format!("Clip '{name}' is already in the palette.")
                    });
                }
                None => self.drop_error(format!("clip '{name}' isn't loaded (see the console)")),
            },
            AssetRef::Script(_) | AssetRef::Entry(..) => {}
            AssetRef::Image(rel) => {
                let Some(folder) = self.project_folder.clone() else { return };
                if let Err(e) = self.begin_tileset_import(&Path::new(&folder).join(&rel)) {
                    self.drop_error(e);
                }
            }
        }
    }

    /// What letting go of `asset` over a cell of the map would do.
    pub(in crate::editor) fn plan_drop(&self, asset: &AssetRef, cell: (i32, i32)) -> DropPlan {
        let sheet = match asset {
            AssetRef::Tileset(name) => Some(name.clone()),
            AssetRef::Image(rel) => assets::tileset_for_image(&self.sprites, rel),
            _ => None,
        };
        if let Some(name) = sheet {
            if self.sprites.tilesets.get(&name).is_some_and(|t| t.data.regions.len() != 1) {
                return DropPlan::ToPalette;
            }
        }
        // What the user sees there, on whatever layer it is.
        let object = self.things_at(cell).into_iter().find_map(|what| match what {
            HierarchySelection::Object(id) => Some(id),
            _ => None,
        });
        let is_entry = matches!(asset, AssetRef::Entry(..));
        if let Some(id) = object.filter(|_| !is_entry) {
            let object = &self.level.grid.objects[&id];
            return match (self.why_not_layer(object.layer), asset, &object.script) {
                (Some(why), ..) => DropPlan::No(why),
                (None, AssetRef::Script(new), Some(old)) if new == old => {
                    DropPlan::No(format!("{} runs it already.", object.name))
                }
                (None, AssetRef::Script(_), old) => DropPlan::Attach { id, asks: old.is_some() },
                _ => DropPlan::Look(id),
            };
        }
        // A new one goes on the layer in use, and never in the place of another.
        let layer = self.active_layer;
        if let Some(why) = self.why_not_layer(layer) {
            return DropPlan::No(why);
        }
        match self.level.grid.object_at(cell, layer) {
            Some(id) => {
                let (name, layer) = (self.object_name(id), layer_name(layer));
                DropPlan::No(format!("{name} is in that cell already, on {layer}."))
            }
            None => DropPlan::New,
        }
    }

    /// Lets go of `asset` over a cell of the map. What it does to the level is one
    /// step to undo.
    pub(in crate::editor) fn drop_on_map(&mut self, asset: AssetRef, cell: (i32, i32)) {
        let asset = self.imported_form(asset);
        let plan = self.plan_drop(&asset, cell);
        match plan {
            DropPlan::No(why) => return self.say(why),
            DropPlan::ToPalette => {
                if let AssetRef::Tileset(name) = asset {
                    let Some(regions) = self.tileset_regions(&name) else { return };
                    let added = self.add_tileset_regions_to_palette(&name, &regions);
                    self.flash(&format!(
                        "Tileset '{name}' has {} pictures ({added} added to the palette). Drag \
                         one from there.",
                        regions.len()
                    ));
                }
                return;
            }
            DropPlan::Attach { id, asks: true } => {
                if let AssetRef::Script(script) = asset {
                    self.ask(QuestionKind::ReplaceScript {
                        object: self.object_name(id),
                        old: self.level.grid.objects[&id].script.clone().unwrap_or_default(),
                        new: script,
                        id,
                    });
                }
                return;
            }
            _ => {}
        }
        let (x, y) = cell;
        let mut object = match &asset {
            AssetRef::Script(script) => ObjectRecord {
                name: file_name(script),
                script: Some(script.clone()),
                ..ObjectRecord::new(x as f32, y as f32, self.active_layer)
            },
            _ => {
                let Some(n) = self.entry_of(asset) else { return };
                self.palette.select(n);
                self.palette.tiles[n].to_object(x, y, self.active_layer)
            }
        };
        self.clicked_in_palette = false;
        let id = match plan {
            DropPlan::Look(id) => {
                self.edit_object(id, |o| take_look(o, object));
                id
            }
            DropPlan::Attach { id, .. } => {
                self.edit_object(id, |o| o.script = object.script);
                id
            }
            _ => {
                object.name = self.level.grid.free_object_name(&object.name);
                let id = self.level.grid.next_id();
                self.level.change(Command::object(id, None, Some(object)));
                id
            }
        };
        self.mode = EditorMode::Inspect;
        self.select(HierarchySelection::Object(id));
    }

    /// The place in the palette of the tile that looks like `asset`. A picture that
    /// was never imported is imported, and one that is not in the palette yet is
    /// added.
    fn entry_of(&mut self, asset: AssetRef) -> Option<usize> {
        match asset {
            AssetRef::Entry(n, _) => Some(n).filter(|n| *n < self.palette.tiles.len()),
            AssetRef::Script(_) => None,
            AssetRef::Clip(name) => {
                let found = self.ensure_clip_in_palette(&name);
                if found.is_none() {
                    self.drop_error(format!("clip '{name}' isn't loaded (see the console)"));
                }
                found.map(|(n, _)| n)
            }
            AssetRef::Tileset(name) => self.single_region_entry(&name),
            AssetRef::Image(rel) => match self.import_single_sprite(&rel) {
                Ok(name) => self.single_region_entry(&name),
                Err(why) => {
                    self.drop_error(why);
                    None
                }
            },
        }
    }

    /// Tileset `name`'s region names, or `None` (with a console error) if
    /// the project has no such tileset loaded.
    fn tileset_regions(&mut self, name: &str) -> Option<Vec<String>> {
        match self.sprites.tilesets.get(name) {
            Some(t) => Some(t.data.regions.iter().map(|r| r.name.clone()).collect()),
            None => {
                self.drop_error(format!("tileset '{name}' isn't loaded (see the console)"));
                None
            }
        }
    }

    /// The palette entry for one-region tileset `name`'s region, added if
    /// missing.
    fn single_region_entry(&mut self, name: &str) -> Option<usize> {
        let regions = self.tileset_regions(name)?;
        self.add_tileset_regions_to_palette(name, &regions);
        let sprite = SpriteRef::new(name.to_string(), regions.first()?.clone());
        self.palette
            .tiles
            .iter()
            .position(|t| t.sprite.as_ref() == Some(&sprite) && t.clip.is_none())
    }

    fn select_sprite_entry(&mut self, sprite: &SpriteRef) {
        if let Some(i) = self
            .palette
            .tiles
            .iter()
            .position(|t| t.sprite.as_ref() == Some(sprite) && t.clip.is_none())
        {
            self.palette.select(i);
        }
    }

    /// A picture was dropped on the map: import project image `rel` as a
    /// tileset of ONE region covering the whole picture, both named after
    /// the file (`hero.png` -> tileset `hero`, region `hero`). Refuses a
    /// file name that isn't a valid tileset name, a name an existing
    /// tileset already uses, and a sheet file that would overwrite a
    /// different file already in `assets/tilesets/`. Returns the tileset's
    /// name.
    pub(in crate::editor) fn import_single_sprite(&mut self, rel: &str) -> Result<String, String> {
        let folder = self.project_folder.clone().ok_or("no project is open")?;
        let source = Path::new(&folder).join(rel);
        let file = source.file_name().and_then(|f| f.to_str()).unwrap_or_default().to_string();
        let stem = source.file_stem().and_then(|f| f.to_str()).unwrap_or_default().to_string();
        if !valid_name(&stem) {
            return Err(format!(
                "'{file}' can't name a tileset (letters, digits, '_' or '-' only) - rename it, or drop it on the palette to import it under another name"
            ));
        }
        if self.sprites.tilesets.contains_key(&stem) {
            return Err(format!(
                "a tileset named '{stem}' already exists - drop the image on the palette to re-slice it instead"
            ));
        }
        let dest = super::super::sprites::SpriteAssets::dir(&folder).join(&file);
        if dest.exists() && std::fs::canonicalize(&dest).ok() != std::fs::canonicalize(&source).ok()
        {
            return Err(format!("assets/tilesets/{file} already exists and is a different file"));
        }
        let (w, h) = match self.file_thumbs.get(rel) {
            Some(t) => (t.width, t.height),
            None => {
                let t = Texture::load(&source).map_err(|e| format!("{rel}: {e}"))?;
                (t.width, t.height)
            }
        };
        let data = TilesetData {
            name: stem.clone(),
            image: file,
            cell_w: w,
            cell_h: h,
            margin: 0,
            spacing: 0,
            columns: 1,
            rows: 1,
            regions: vec![TilesetRegion { name: stem.clone(), col: 0, row: 0, w: 1, h: 1 }],
        };
        data.validate()?;
        write_tileset(&folder, &source, &data)?;
        self.reload_sprites();
        self.refresh_project_files();
        self.console_log.push(LogEntry::info(format!(
            "Imported '{rel}' as one-sprite tileset '{stem}' (assets/tilesets/{stem}.ron)"
        )));
        Ok(stem)
    }

    /// A short message in the title bar's flash slot and the console.
    fn flash(&mut self, msg: &str) {
        self.save_message = Some(msg.to_string());
        self.save_message_timer = 0;
        self.console_log.push(LogEntry::info(msg.to_string()));
    }

    fn drop_error(&mut self, msg: String) {
        self.save_message = Some(format!("Drop failed: {msg}"));
        self.save_message_timer = 0;
        self.console_log.push(LogEntry::error(format!("Drop failed: {msg}")));
    }
}
