// editor/impl_state/mod.rs — Implementation of non-update/render methods for EditorState.
//
// Split into `mod.rs` + `tests.rs` in Phase 7 Part 1f (docs/bristlebit-phase7-plan.md)
// — this file was already past CLAUDE.md's 600-line hard limit before this
// phase touched it, and 1f's undo-batching tests would have pushed it well
// further over. The production code below is unchanged from the single-file
// version; only the `#[cfg(test)] mod tests { ... }` block moved out to its
// own file.

use super::commands::Command;
use super::palette::same_paint;
use super::panel::PanelId;
use super::questions::AfterSave;
use super::ui::{bresenham, transform_offset, ToolbarAction};
use super::EditorMode;
use super::EditorState;
use bristlebit::engine::Transition;
use bristlebit_sim::scripting::LogEntry;
use std::collections::VecDeque;

impl EditorState {
    // `mouse_to_grid`/`center_on`/`clamp_scroll` (and their shared private
    // `viewport_tiles` helper) live in `viewport.rs` now (7D-3 checkpoint 7,
    // master plan §5.4) — see that file's own header comment.

    pub(super) fn stamp_rect(&mut self, anchor: (i32, i32), current: (i32, i32)) {
        let x0 = anchor.0.min(current.0);
        let y0 = anchor.1.min(current.1);
        let x1 = anchor.0.max(current.0);
        let y1 = anchor.1.max(current.1);
        let mut cells = Vec::new();
        let lyr = self.active_layer;
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                if !self.level.grid.in_bounds(gx, gy) {
                    continue;
                }
                let new_tile = self.palette.current().to_tile_record(gx, gy);
                let before = self.level.grid.get(gx, gy, lyr).cloned();
                self.level.grid.place(gx, gy, lyr, new_tile.clone());
                cells.push((gx, gy, lyr, before, Some(new_tile)));
            }
        }
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    pub(super) fn stamp_line(&mut self, anchor: (i32, i32), end: (i32, i32)) {
        let mut cells = Vec::new();
        let lyr = self.active_layer;
        for (gx, gy) in bresenham(anchor, end) {
            if !self.level.grid.in_bounds(gx, gy) {
                continue;
            }
            let new_tile = self.palette.current().to_tile_record(gx, gy);
            let before = self.level.grid.get(gx, gy, lyr).cloned();
            self.level.grid.place(gx, gy, lyr, new_tile.clone());
            cells.push((gx, gy, lyr, before, Some(new_tile)));
        }
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    pub(super) fn flood_fill(&mut self, sx: i32, sy: i32) {
        let lyr = self.active_layer;
        let target_tile = self.level.grid.get(sx, sy, lyr).cloned();
        let new_def = self.palette.current();
        // R117: "same tile" is everything a palette entry paints
        // (`same_paint`) — it was glyph+solid+tag, and a tileset region's
        // glyph is only its name's first letter, so filling `grass_b` over
        // `grass` (both 'g') did nothing, and a fill spread across both.
        if let Some(t) = &target_tile {
            if same_paint(t, &new_def.to_tile_record(sx, sy)) {
                return;
            }
        }
        let mut cells = Vec::new();
        let mut queue = VecDeque::new();
        let mut visited = std::collections::HashSet::new();
        queue.push_back((sx, sy));
        visited.insert((sx, sy));
        while let Some((gx, gy)) = queue.pop_front() {
            if !self.level.grid.in_bounds(gx, gy) {
                continue;
            }
            let cell = self.level.grid.get(gx, gy, lyr).cloned();
            let matches = match (&cell, &target_tile) {
                (None, None) => true,
                (Some(a), Some(b)) => same_paint(a, b),
                _ => false,
            };
            if !matches {
                continue;
            }
            let new_tile = new_def.to_tile_record(gx, gy);
            self.level.grid.place(gx, gy, lyr, new_tile.clone());
            cells.push((gx, gy, lyr, cell, Some(new_tile)));
            for (nx, ny) in [(gx - 1, gy), (gx + 1, gy), (gx, gy - 1), (gx, gy + 1)] {
                if !visited.contains(&(nx, ny)) {
                    visited.insert((nx, ny));
                    queue.push_back((nx, ny));
                }
            }
        }
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    pub(super) fn erase_brush(&mut self, gx: i32, gy: i32) {
        let half = (self.erase_size as i32) / 2;
        let mut cells = Vec::new();
        let lyr = self.active_layer;
        for dy in -half..=half {
            for dx in -half..=half {
                let (ex, ey) = (gx + dx, gy + dy);
                if let Some(removed) = self.level.grid.erase(ex, ey, lyr) {
                    cells.push((ex, ey, lyr, Some(removed), None));
                }
            }
        }
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    pub(super) fn stamp_paste(&mut self, cursor: (i32, i32)) {
        let max_dx = self.clipboard.iter().map(|(dx, _, _)| *dx).max().unwrap_or(0);
        let max_dy = self.clipboard.iter().map(|(_, dy, _)| *dy).max().unwrap_or(0);
        let mut cells = Vec::new();
        let lyr = self.active_layer;
        let clipboard = std::mem::take(&mut self.clipboard);
        for (dx, dy, ref tile) in &clipboard {
            let (tdx, tdy) = transform_offset(
                *dx,
                *dy,
                max_dx,
                max_dy,
                self.paste_flip_x,
                self.paste_flip_y,
                self.paste_rotate,
            );
            let gx = cursor.0 + tdx;
            let gy = cursor.1 + tdy;
            if !self.level.grid.in_bounds(gx, gy) {
                continue;
            }
            let mut new_tile = tile.clone();
            new_tile.x = gx;
            new_tile.y = gy;
            new_tile.layer = lyr;
            let before = self.level.grid.get(gx, gy, lyr).cloned();
            self.level.grid.place(gx, gy, lyr, new_tile.clone());
            cells.push((gx, gy, lyr, before, Some(new_tile)));
        }
        self.clipboard = clipboard;
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    pub(super) fn copy_selection(&mut self, anchor: (i32, i32), current: (i32, i32)) {
        let x0 = anchor.0.min(current.0);
        let y0 = anchor.1.min(current.1);
        let x1 = anchor.0.max(current.0);
        let y1 = anchor.1.max(current.1);
        self.clipboard.clear();
        self.paste_flip_x = false;
        self.paste_flip_y = false;
        self.paste_rotate = 0;
        let lyr = self.active_layer;
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                if let Some(tile) = self.level.grid.get(gx, gy, lyr).cloned() {
                    self.clipboard.push((gx - x0, gy - y0, tile));
                }
            }
        }
    }

    pub(super) fn cut_selection(&mut self, anchor: (i32, i32), current: (i32, i32)) {
        self.copy_selection(anchor, current);
        let x0 = anchor.0.min(current.0);
        let y0 = anchor.1.min(current.1);
        let x1 = anchor.0.max(current.0);
        let y1 = anchor.1.max(current.1);
        let mut cells = Vec::new();
        let lyr = self.active_layer;
        for gy in y0..=y1 {
            for gx in x0..=x1 {
                if let Some(removed) = self.level.grid.erase(gx, gy, lyr) {
                    cells.push((gx, gy, lyr, Some(removed), None));
                }
            }
        }
        if !cells.is_empty() {
            self.level.record(Command::Batch { cells });
        }
    }

    /// Live syntax check for the currently open script buffer (7C-7,
    /// master plan §5.3, R18) — a throwaway `rhai::Engine`, deliberately
    /// NOT `bristlebit-sim`'s `ScriptEngine::compile_str`: that one caches an
    /// AST by key, so re-checking the same path after an in-place edit
    /// would just keep returning the FIRST compile's cached result forever
    /// (`compile_str` compiles each key only once). This only
    /// ever needs a parse result, never a cached AST to actually run, so a
    /// disposable `Engine` sidesteps that entirely. Also needs
    /// `rhai::ParseError`'s structured `Position` (line/column) directly —
    /// `compile_str` only ever produces a pre-formatted `LogEntry` string,
    /// which has nowhere for a line number to go.
    pub(super) fn check_script_syntax(&mut self) {
        let source = self.script.buffer.join("\n");
        // R116: the game's own limits, so the checker agrees with the game.
        let mut engine = rhai::Engine::new();
        bristlebit_sim::scripting::apply_script_limits(&mut engine);
        self.script.error = match engine.compile(&source) {
            Ok(_) => None,
            Err(e) => {
                let line = e.1.line().map(|l| l.saturating_sub(1)).unwrap_or(0);
                Some((line, e.to_string()))
            }
        };
    }

    // `make_player_tile_record` (a `TileRecord` copy of the player for
    // the Inspector to draw) was removed at Step 9-6 — the Inspector shows
    // the `PlayerRecord` itself now (`ui::InspSubject::Player`).

    pub(super) fn start_text_input(&mut self, purpose: super::TextInputPurpose) {
        self.prompt_buffer = match &purpose {
            super::TextInputPurpose::LevelName => self.level.grid.name.clone(),
            super::TextInputPurpose::SaveAs => self.level.disk.path().to_string(),
            _ => String::new(),
        };
        self.mode = EditorMode::Prompt(purpose);
    }

    /// A fresh `Paint`/`Inspect`/`Select`/`Paste` mode transition clears
    /// `rect_anchor`/`line_anchor` (7C-4, master plan §5.3: the rest of
    /// what this used to reset — `select_mode`/`selecting`/`cutting`/
    /// `pasting`/`sel_anchor` — is `EditorMode`'s job now, since replacing
    /// the enum IS the reset). Cross-tool state (shift+drag rect works
    /// under any `Paint` tool, not just the sticky `Rect` one), so it
    /// can't fold into the enum itself — see `rect_anchor`'s own doc
    /// comment on `EditorState`.
    fn reset_paint_anchors(&mut self) {
        self.rect_anchor = None;
        self.line_anchor = None;
    }

    pub(super) fn dispatch_toolbar_action(&mut self, action: ToolbarAction) {
        use super::TextInputPurpose;
        match action {
            ToolbarAction::SetTool(tool) => {
                self.reset_paint_anchors();
                self.mode = EditorMode::Paint(tool);
            }
            ToolbarAction::EnterInspect => {
                self.reset_paint_anchors();
                self.mode = EditorMode::Inspect;
            }
            ToolbarAction::EnterCopy => {
                self.reset_paint_anchors();
                self.mode = EditorMode::Select { start: None, cutting: false };
            }
            ToolbarAction::EnterCut => {
                self.reset_paint_anchors();
                self.mode = EditorMode::Select { start: None, cutting: true };
            }
            ToolbarAction::EnterPaste => {
                if !self.clipboard.is_empty() {
                    self.reset_paint_anchors();
                    self.mode = EditorMode::Paste;
                }
            }
            ToolbarAction::Undo => self.undo(),
            ToolbarAction::Redo => self.redo(),
            ToolbarAction::ToggleGrid => {
                self.show_grid = !self.show_grid;
            }
            ToolbarAction::ToggleInspector => {
                self.panels.toggle(PanelId::Inspector);
            }
            ToolbarAction::ToggleConsole => {
                self.panels.toggle(PanelId::Console);
            }
            ToolbarAction::TogglePalette => {
                self.panels.toggle(PanelId::Palette);
            }
            ToolbarAction::ToggleHierarchy => {
                self.panels.toggle(PanelId::Hierarchy);
            }
            // Scripts open only full screen. There is no script panel beside
            // the map, by decision.
            ToolbarAction::ShowScript => {
                if !self.script.is_empty() {
                    self.mode = EditorMode::Script;
                } else {
                    self.save_message =
                        Some("No script is open. Click one in the Files panel.".to_string());
                    self.save_message_timer = 0;
                }
            }
            ToolbarAction::ResetLayout => {
                self.panels.reset();
            }
            ToolbarAction::ToggleFileBrowser => {
                self.panels.toggle(PanelId::FileBrowser);
            }
            ToolbarAction::TogglePhysics => {
                self.show_physics = !self.show_physics;
            }
            ToolbarAction::ToggleHelp => {
                self.show_help = !self.show_help;
            }
            ToolbarAction::Save => {
                self.save();
            }
            ToolbarAction::SaveAll => self.save_all(),
            ToolbarAction::SaveAs => self.start_text_input(TextInputPurpose::SaveAs),
            // The game is copied from the files, so they are saved first.
            ToolbarAction::Export => {
                if !self.ask_to_save(AfterSave::Export) {
                    self.export_game();
                }
            }
            // Step 8-2 — see impl_state/tileset_import.rs.
            ToolbarAction::ImportTileset => {
                self.pick_and_begin_tileset_import();
            }
            // Step 8-3 — see impl_state/clip_edit.rs.
            ToolbarAction::OpenClipEditor => {
                self.open_clip_editor();
            }
            // Step 9-6 — see project_settings.rs.
            ToolbarAction::ProjectSettings => {
                self.open_project_settings();
            }
            ToolbarAction::NewScript => {
                self.prompt_buffer.clear();
                self.mode = EditorMode::Prompt(TextInputPurpose::NewScriptName);
            }
            ToolbarAction::NewScene => {
                self.prompt_buffer.clear();
                self.mode = EditorMode::Prompt(TextInputPurpose::NewSceneName);
            }
            ToolbarAction::Play => self.play(None),
            ToolbarAction::OpenDocs => {
                #[cfg(target_os = "windows")]
                {
                    let _ = std::process::Command::new("cmd")
                        .args(["/C", "start", "index.html"])
                        .spawn();
                }
                #[cfg(target_os = "macos")]
                {
                    let _ = std::process::Command::new("open").arg("index.html").spawn();
                }
                #[cfg(not(any(target_os = "windows", target_os = "macos")))]
                {
                    let _ = std::process::Command::new("xdg-open").arg("index.html").spawn();
                }
                self.save_message = Some("Opening documentation...".to_string());
                self.save_message_timer = 0;
            }
            ToolbarAction::SetLayer(l) => {
                self.active_layer = l;
                let name = match l {
                    0 => "Background",
                    1 => "Main",
                    2 => "Foreground",
                    _ => "Unknown",
                };
                self.save_message = Some(format!("LAYER: {}", name));
                self.save_message_timer = 0;
            }
            _ => {}
        }
    }

    /// Plays the level in front, as it is on the screen, from `start` or from
    /// the player's own spawn. The other open files go along when the game
    /// asks for them (`files_to_play`).
    pub(super) fn play(&mut self, start: Option<(f32, f32)>) {
        self.finish_edits();
        // A script saved in another program is played as that program saved it.
        for id in self.documents() {
            self.refresh_doc(id);
        }
        let mut data = self.level.grid.to_level_data();
        data.path = self.level.disk.path().to_string();
        if let Some(start) = start {
            data.set_player_spawn(start);
        }
        self.pending_transition = Some(Transition::ToPlay(data));
    }

    pub fn receive_log(&mut self, entries: Vec<LogEntry>) {
        self.console_log.extend(entries);
        if self.console_log.len() > 200 {
            let drain = self.console_log.len() - 200;
            self.console_log.drain(..drain);
        }
    }
}

// "Export Standalone Game" (`export_game`) lives in its own file — see
// `export.rs`'s own header comment for why (Phase 7 Part 1f, this file's
// 600-line budget).
mod export;

// New Level, Rename Level and Save As: see `level_files.rs`.
mod level_files;

// The canvas viewport seam (`mouse_to_grid`/`center_on`/`clamp_scroll`)
// lives in its own file too (7D-3 checkpoint 7, master plan §5.4) — see
// `viewport.rs`'s own header comment.
mod viewport;

// Step 8-2: the tileset importer's file side (picker, writing the tileset,
// palette entries) — see `tileset_import.rs`'s own header comment.
mod tileset_import;

// Step 8-3: the clip editor's file side (save a clip, add it to the
// palette) — see `clip_edit.rs`'s own header comment.
mod clip_edit;
pub use clip_edit::ClipRow;
// Step 8-4: the File Browser's listing (moved out of this file, which 8-4
// would have pushed to the 750-line limit) and asset drag-and-drop.
mod asset_drop;
mod project_files;

#[cfg(test)]
mod tests;
