// editor/impl_state/actions.rs — carrying out what was chosen in a menu, on a
// tab or with a key. The one place that does: a key and the menu line it is
// shown beside cannot do different things.

use super::super::documents::DocId;
use super::super::grid::ObjectId;
use super::super::impl_render::zone_name;
use super::super::impl_render::BIGGEST_BRUSH;
use super::super::layers::layer_name;
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::questions::{AfterSave, QuestionKind};
use super::super::ui::{HierarchySelection, InspectorField, ToolKind, ToolbarAction};
use super::super::{EditorMode, EditorState, TextInputPurpose};
use bristlebit::engine::Transition;
use bristlebit_sim::level::TileRecord;

/// How an action was asked for. A key can be about the cell the mouse is on, which
/// means nothing when a menu was clicked. But what is selected always comes first,
/// because that is what the Inspector shows (R237): see `EditorState::meant`.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(in crate::editor) enum By {
    Click,
    Key { cell: Option<(i32, i32)> },
}

impl EditorState {
    pub(in crate::editor) fn run_action(&mut self, action: ToolbarAction, by: By) {
        use ToolbarAction::*;
        let by_key = by != By::Click;
        // On the map, a key that can do nothing says why, below.
        if !(by_key && self.is_on_map()) && !self.can_do(&action) {
            return;
        }
        let cell = match by {
            By::Click => None,
            By::Key { cell } => cell,
        };
        match action {
            // ── Tools ────────────────────────────────────────────────────────
            SetTool(tool) => self.enter(EditorMode::Paint(tool)),
            EnterInspect => self.enter(EditorMode::Inspect),
            EnterCopy => self.enter(EditorMode::Select { start: None, cutting: false }),
            EnterCut => self.enter(EditorMode::Select { start: None, cutting: true }),
            EnterPaste => {
                if !self.clipboard.is_empty() {
                    self.enter(EditorMode::Paste);
                }
            }
            PasteFlipX => self.paste_flip_x = !self.paste_flip_x,
            PasteFlipY => self.paste_flip_y = !self.paste_flip_y,
            PasteTurnLeft => self.paste_rotate = (self.paste_rotate + 3) % 4,
            PasteTurnRight => self.paste_rotate = (self.paste_rotate + 1) % 4,
            Cancel => self.cancel(),
            PickTile(n) => self.palette.select(n),
            EditTile(n) => {
                self.palette.select(n);
                self.mode = EditorMode::PaletteEditor;
            }
            CopyTile => {
                let mut copy = self.palette.current().clone();
                copy.name = self.palette.free_name(&copy.name);
                let at = (self.palette.selected + 1).min(self.palette.len());
                self.palette.tiles.insert(at, copy);
                self.palette.selected = at;
            }
            // Undo brings it back, and nothing is saved yet. What is placed on the
            // maps stays there.
            DeleteTile => {
                let at = self.palette.selected.min(self.palette.len() - 1);
                let gone = self.palette.tiles.remove(at);
                self.palette.selected = at.min(self.palette.len() - 1);
                self.say(format!("{} is deleted. Ctrl+Z brings it back.", gone.name));
            }
            NewGroup => self.start_text_input(TextInputPurpose::NewGroupName),
            SetLayer(layer) => {
                self.active_layer = layer;
                self.ignore_drag = true;
                self.say(format!("LAYER: {}", layer_name(layer)));
            }
            SetBrushSize(size) => self.brush_size = size.clamp(1, BIGGEST_BRUSH),
            ToggleLayerShown(layer) => self.toggle_layer_shown(layer),
            ToggleLayerLocked(layer) => self.toggle_layer_locked(layer),
            // ── Edit ─────────────────────────────────────────────────────────
            Undo => self.undo(),
            Redo => self.redo(),
            Duplicate => match self.selected_thing() {
                Some(what) => self.duplicate(what),
                None => self.say_why_not("duplicated"),
            },
            Delete => match (self.selected_thing(), cell) {
                (Some(what), _) => self.remove(what),
                // Only a tool that draws is about the cell under the mouse (R220).
                (None, Some(at)) if matches!(self.mode, EditorMode::Paint(_)) => {
                    match self.thing_under(at) {
                        Some(object @ HierarchySelection::Object(_)) => self.remove(object),
                        _ => self.erase_brush(at.0, at.1),
                    }
                }
                (None, None) if matches!(self.mode, EditorMode::Paint(_)) => {}
                (None, _) => self.say_why_not("deleted"),
            },
            ToggleSolid => match self.meant(cell) {
                Some(HierarchySelection::Object(id)) => {
                    self.edit_object(id, |o| o.solid = !o.solid);
                }
                what => self.edit_ground_of(what, |t| t.solid = !t.solid),
            },
            ToggleTrigger => match self.meant(cell) {
                Some(HierarchySelection::Object(id)) => {
                    self.edit_object(id, |o| o.trigger = !o.trigger);
                }
                what => self.edit_ground_of(what, |t| t.trigger = !t.trigger),
            },
            EditTag => self.edit_in_inspector(cell, InspectorField::Tag),
            AttachScript => self.edit_in_inspector(cell, InspectorField::Script),
            EditExit => self.edit_in_inspector(cell, InspectorField::Exit),

            EditScriptOf(what) => self.edit_script_of(what),
            EditGraphOf(what) => self.edit_graph_of(what),
            FocusOn(what) => {
                if let Some((x, y)) = self.place_of(what) {
                    self.center_on(x, y);
                }
            }
            DuplicateOf(what) => self.duplicate(what),
            Remove(what) => self.remove(what),
            MakeObject(x, y) => self.make_object(x, y),
            AddObjectAt(new, x, y) => self.add_object_at(new, (x, y)),
            AddSpawnAt(x, y) => self.ask_spawn_name(x, y),
            PasteAt(x, y) => self.stamp_paste((x, y)),
            PlayAt(x, y) => self.play(Some((x as f32, y as f32))),

            // ── Level ────────────────────────────────────────────────────────
            AddObject(new) => self.add_object_somewhere(new),
            AddNamedSpawn => self.start_text_input(TextInputPurpose::NamedSpawn),
            RenameLevel => self.start_text_input(TextInputPurpose::LevelName),
            ResizeLevel => self.start_text_input(TextInputPurpose::ResizeLevel),
            // Step 9.5-5: the names collider layers and masks resolve against,
            // starting with the level's current list.
            CollisionLayers => self.start_text_input(TextInputPurpose::CollisionLayers),

            // ── View ─────────────────────────────────────────────────────────
            ShowMap => {
                if PageId::of(&self.mode) != Some(PageId::Map) {
                    self.mode = EditorMode::Paint(ToolKind::Paint);
                }
            }
            AddNode { key, at } => self.add_graph_node(key, at),
            TidyGraph => self.tidy_graph(),
            ShowGraph => {
                if let Some(id) = self.graph_target() {
                    self.open_graph(id);
                } else if self.can_go_back_to_graph() {
                    self.go_back_to_graph();
                } else {
                    self.say("Select an object with a graph first. The Inspector makes one.");
                }
            }
            // Scripts have a page of their own. There is no script panel beside the
            // map, by decision.
            ShowScript => self.show_scripts(),
            ShowOpenScript(n) => self.show_open_script(n),
            ShowScriptFile(path) => self.open_script(&path),
            CloseScript(n) => self.close_script(n),
            // Its key first shows it, then gives it the keyboard, then hides it.
            ToggleInspector if by_key => {
                let zone = zone_name(PanelId::Inspector);
                if self.panels.is_drawn(PanelId::Inspector) && self.kit.has_focus_in(zone) {
                    self.enter_typed_text();
                    self.kit.blur();
                    self.panels.hide(PanelId::Inspector);
                } else {
                    self.panels.show(PanelId::Inspector);
                    self.kit.focus_first_in(zone);
                }
            }
            ToggleInspector => self.panels.toggle(PanelId::Inspector),
            ToggleConsole => self.panels.toggle(PanelId::Console),
            TogglePalette => self.panels.toggle(PanelId::Palette),
            ToggleHierarchy => self.panels.toggle(PanelId::Hierarchy),
            ToggleFileBrowser => self.panels.toggle(PanelId::FileBrowser),
            ClearConsole => self.console_log.clear(),
            ResetLayout => self.panels.reset(),
            MovePanel(id, side) => self.panels.move_to_side(id, side),
            FloatPanel(id) => self.panels.float(id),
            ShrinkPanel(id) => self.panels.shrink(id),
            ClosePanel(id) => self.panels.hide(id),
            CloseOtherPanels(id) => self.panels.hide_others(id),
            ReopenPanels => self.panels.reopen_closed(),
            ToggleGrid => self.show_grid = !self.show_grid,
            TogglePhysics => self.show_physics = !self.show_physics,
            ResetView => {
                // Where the player starts, or else the middle of the level.
                let grid = &self.level.grid;
                let player = grid.player().map(|id| grid.objects[&id].cell());
                let middle = (grid.width as i32 / 2, grid.height as i32 / 2);
                let (x, y) = player.unwrap_or(middle);
                self.center_on(x, y);
                self.level.zoom = 1.0;
            }
            ToggleHelp => self.show_help = !self.show_help,
            OpenDocs => self.open_script_functions(),
            EditorSettings => self.mode = EditorMode::EditorSettings,
            // 7D-4 (old master plan §5.4): loads the theme again in place.
            SetTheme(name) => self.switch_theme(&name),
            // Takes effect with the next frame, which makes the letters again.
            SetUiScale(choice) => self.set_ui_scale(choice),

            // ── File ─────────────────────────────────────────────────────────
            // What the page shows. On the map that is the level, also when the
            // palette was clicked in last.
            Save if self.page == PageId::Map => {
                self.save();
            }
            Save => {
                self.save_docs(vec![self.working_on()], None);
            }
            SaveAll => self.save_all(),
            SaveAs => self.start_text_input(TextInputPurpose::SaveAs),
            OpenLevel => self.start_open_level(),
            OpenFile(n) => self.open_file(n),
            ShowLevel(path) => {
                self.mode = EditorMode::Paint(ToolKind::Paint);
                self.open_level(&path);
            }
            ShowOpenLevel(n) => self.show_doc(DocId::Level(n)),
            CloseLevel(n) => {
                if !self.ask_to_save(AfterSave::CloseLevel(n)) {
                    self.go_on(AfterSave::CloseLevel(n));
                }
            }
            CloseOtherLevels(n) => {
                if !self.ask_to_save(AfterSave::CloseOtherLevels(n)) {
                    self.go_on(AfterSave::CloseOtherLevels(n));
                }
            }
            NewLevel => self.start_text_input(TextInputPurpose::NewLevelName),
            NewScript => self.start_text_input(TextInputPurpose::NewScriptName),
            NewScene => self.start_text_input(TextInputPurpose::NewSceneName),
            NewFolder => self.start_text_input(TextInputPurpose::NewFolderName),
            DeleteFile(path) => {
                let is_open = self.is_file_unsaved(&bristlebit::files::file_key(&path));
                let uses = self.uses_of_file(&path);
                self.ask(QuestionKind::Delete { path, is_open, uses });
            }
            // Step 8-2 — see impl_state/tileset_edit.rs.
            ImportTileset => self.pick_and_begin_tileset_import(),
            OpenTilesets => self.open_tilesets(),
            ShowTileset(name) => self.show_tileset(&name),
            ShowOpenTileset(n) => {
                self.leave_tileset();
                self.tileset.show(n);
                self.refresh_doc(DocId::Tileset(n));
            }
            CloseTileset(n) => self.close_tileset(n),
            NamePicture(new) => self.name_picture(new),
            RemovePicture => self.remove_picture(),
            AddPictures { all } => self.add_pictures(all),
            // Step 8-3 — see impl_state/clip_edit.rs.
            OpenClipEditor => self.open_clip_editor(),
            NewClip => self.new_clip(),
            ShowClip(name) => self.show_clip(&name),
            ShowOpenClip(n) => self.show_open_clip(n),
            AddClipToPalette => self.add_clip_to_palette(),
            DuplicateClip { open, name } => self.duplicate_clip(open, &name),
            // Step 9-6 — see project_settings.rs.
            ProjectSettings => self.open_project_settings(),
            // The game is copied from the files, so they are saved first. That is only
            // worth asking if there is a player to export with.
            Export => {
                if self.player_to_export().is_some() && !self.ask_to_save(AfterSave::Export) {
                    self.export_game();
                }
            }
            Play => self.play(None),
            // "Here" is what is selected. Without that it is the cell under the
            // mouse for a key, and the middle of what the map shows for the menu.
            PlayFromHere => {
                let selected = self.selected_thing().and_then(|what| self.place_of(what));
                let cell_picked =
                    self.selected_pos.filter(|_| matches!(self.mode, EditorMode::Inspect));
                let selected = selected.or(cell_picked);
                let here = selected.or(if by_key { cell } else { self.middle_of_view() });
                self.play(here.map(|(x, y)| (x as f32, y as f32)));
            }
            CloseProject => {
                if !self.ask_to_save(AfterSave::CloseProject) {
                    self.pending_transition = Some(Transition::ToStart);
                }
            }
        }
    }

    /// Another tool or mode. What was half done with the one before is dropped.
    fn enter(&mut self, mode: EditorMode) {
        self.rect_anchor = None;
        self.line_anchor = None;
        self.mode = mode;
    }

    /// Escape: closes the "?" page, or else drops what is half done.
    fn cancel(&mut self) {
        if std::mem::take(&mut self.show_help) || self.cancel_map_drag() {
            return;
        }
        let busy = self.rect_anchor.is_some()
            || self.line_anchor.is_some()
            || matches!(self.mode, EditorMode::Select { .. } | EditorMode::Paste);
        if busy {
            self.enter(EditorMode::Paint(ToolKind::Paint));
            // The button may still be down, and must not go on to paint (R215).
            self.ignore_drag = true;
        }
    }

    /// The tile of the ground that is selected, if there is one on this layer.
    pub(in crate::editor) fn selected_tile(&self) -> Option<HierarchySelection> {
        let at = self.selected_pos.filter(|_| matches!(self.mode, EditorMode::Inspect))?;
        self.shown_ground(at)
    }

    /// The tile in a cell of the layer in use, unless that layer is hidden.
    pub(in crate::editor) fn shown_tile(&self, (x, y): (i32, i32)) -> Option<&TileRecord> {
        let shown = !self.is_layer_hidden(self.active_layer);
        self.level.grid.get(x, y, self.active_layer).filter(|_| shown)
    }

    /// The object whose graph the Graph tab would show: the one the Inspector is
    /// about, if it has one.
    pub(in crate::editor) fn graph_target(&self) -> Option<ObjectId> {
        let id = match self.selected_thing() {
            Some(HierarchySelection::Object(id)) => id,
            None if !matches!(self.mode, EditorMode::Inspect) => {
                match self.thing_under(self.inspected_pos?)? {
                    HierarchySelection::Object(id) => id,
                    _ => return None,
                }
            }
            _ => return None,
        };
        self.level.grid.objects.get(&id)?.graph.as_ref().map(|_| id)
    }

    /// The cell in the middle of what the map shows, if the level goes that far.
    pub(super) fn middle_of_view(&self) -> Option<(i32, i32)> {
        let r = self.ui_space.rect_to_logical(self.panels.viewport().content_rect().into());
        self.mouse_to_grid(r.x + r.w / 2.0, r.y + r.h / 2.0)
            .filter(|(x, y)| self.level.grid.in_bounds(*x, *y))
    }

    /// What a key is about: what is selected, or else what the mouse is on. Never
    /// the second while there is a first, because only that one is shown (R237).
    fn meant(&self, cell: Option<(i32, i32)>) -> Option<HierarchySelection> {
        self.selected_thing().or_else(|| self.thing_under(cell?))
    }

    fn edit_ground_of(
        &mut self,
        what: Option<HierarchySelection>,
        change: impl FnOnce(&mut TileRecord),
    ) {
        let Some(HierarchySelection::Ground { x, y, layer }) = what else {
            if what.is_some() {
                self.say("A spawn is only a place. It is neither solid nor a trigger.");
            }
            return;
        };
        self.edit_ground((x, y, layer), |tile| {
            let mut tile = tile.clone();
            change(&mut tile);
            Some(tile)
        });
    }

    /// Goes to a field of the Inspector, about what is selected or under the mouse.
    fn edit_in_inspector(&mut self, cell: Option<(i32, i32)>, field: InspectorField) {
        let is_selected = self.selected_thing().is_some();
        let what = self.meant(cell);
        let Some((at, what)) = what.and_then(|what| Some((self.place_of(what)?, what))) else {
            return;
        };
        let layer = match what {
            HierarchySelection::Object(id) => self.level.grid.objects[&id].layer,
            HierarchySelection::Spawn(_) => {
                return self.say("A spawn is only a place. It has a name, and nothing else.");
            }
            _ if field != InspectorField::Tag => {
                return self.say(
                    "The ground only stands there. Right-click it with Select and choose Make \
                     Object, or add an object.",
                );
            }
            _ => self.active_layer,
        };
        if !self.may_change(layer) {
            return;
        }
        if !is_selected {
            self.inspected_pos = Some(at);
            if matches!(self.mode, EditorMode::Inspect) {
                self.select(what);
            }
        }
        self.panels.show(PanelId::Inspector);
        self.inspector_memory.wanted = Some(field);
    }
}
