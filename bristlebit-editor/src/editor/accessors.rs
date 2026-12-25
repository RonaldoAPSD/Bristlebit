// editor/accessors.rs — `EditorState`'s read-only accessors (7C-5, master
// plan §5.3), split out of `editor/mod.rs` (7D-3, master plan §5.4) once
// that file had no room left under the 750-line hard limit (CLAUDE.md) for
// the new `EditorPrefs`/`UiSpace`/`code_font`/`ScriptLayout` fields this
// step adds. Purely a location move — every method here is unchanged from
// `mod.rs`'s own copy; see the original "Read-only accessors" comment
// below, preserved verbatim, for why these exist and why they're `pub`
// while most of `EditorState`'s fields stay `pub(super)`.

use super::grid::LevelGrid;
use super::panel::PanelManager;
use super::ui::{MenuKind, UiFrame};
use super::{EditorFocus, EditorMode, EditorState};
use bristlebit::renderer::UiSpace;
use bristlebit_sim::scripting::LogEntry;

impl EditorState {
    // ── Read-only accessors (7C-5, master plan §5.3) ───────────────────────
    //
    // `EditorState`'s fields are `pub(super)` — deliberately narrow, since
    // most of them are mutated through dozens of call sites that all rely
    // on `EditorMode`/undo/panel invariants holding. `EditorHarness`
    // (`bristlebit-editor/tests/common/mod.rs`) is a genuinely external crate
    // (an integration test binary), so it can only see `pub` items —
    // these are exactly the read-only observations that step's own tests
    // need to assert on, and no more: what mode is active, what got
    // painted, which widget frame a click would see, and the current
    // panel layout. None of these exist to be mutated from outside; there
    // is no `pub fn set_mode` or similar alongside them.

    pub fn mode(&self) -> &EditorMode {
        &self.mode
    }

    pub fn ui_frame(&self) -> &UiFrame {
        &self.ui_frame
    }

    pub fn panels(&self) -> &PanelManager {
        &self.panels
    }

    pub fn active_menu(&self) -> Option<MenuKind> {
        self.active_menu
    }

    /// Which row of the open menu is marked, as it was drawn last (R89).
    pub fn hovered_menu_item(&self) -> Option<usize> {
        self.kit.popup_at().filter(|_| self.active_menu.is_some())
    }

    // `theme()`/`available_themes()` moved to `theme_loader.rs` (7D-4,
    // same accessor contract) purely to keep this file under 750 lines.

    /// The active `UiSpace` (points<->logical<->physical conversion, 7D-3,
    /// master plan §5.4) as of the last real draw — see
    /// `EditorState::ui_space`'s own doc comment (field, `mod.rs`) for why
    /// it's captured at draw time and read here, not recomputed on demand.
    /// The scripts of the project, as its files name them.
    pub fn project_scripts(&self) -> &[String] {
        &self.project_scripts
    }
    /// Picks a tile of the palette to paint with.
    pub fn pick_tile(&mut self, n: usize) {
        self.palette.select(n);
    }

    /// How large the map is shown.
    pub fn zoom(&self) -> f32 {
        self.level.zoom
    }

    pub fn ui_space(&self) -> UiSpace {
        self.ui_space
    }

    pub fn grid(&self) -> &LevelGrid {
        &self.level.grid
    }

    /// `true` when global shortcuts apply — `false` while the script
    /// editor owns the keyboard. A
    /// plain `bool` rather than exposing `EditorFocus` itself, which is
    /// `pub(crate)` (see its own doc comment) — this is the one bit of it
    /// a test actually needs.
    pub fn focus_is_canvas(&self) -> bool {
        self.focus() == EditorFocus::Canvas
    }

    pub fn script_buffer(&self) -> &[String] {
        &self.script.buffer
    }

    /// `(character, line)`, both from 0.
    pub fn script_cursor(&self) -> (usize, usize) {
        self.script.cursor
    }

    pub fn script_scroll(&self) -> usize {
        self.script.scroll
    }

    pub fn file_browser_files(&self) -> &[String] {
        &self.file_browser_files
    }

    /// Step 8-4: the File Browser's selected row.
    pub fn file_browser_cursor(&self) -> usize {
        self.file_browser_cursor
    }

    /// Step 8-4: the drag in progress from a File Browser asset row, if any.
    pub fn asset_drag(&self) -> Option<&super::assets::AssetDrag> {
        self.asset_drag.as_ref()
    }

    /// What is typed so far in the window that asks for something.
    pub fn prompt_buffer(&self) -> &str {
        match &self.mode {
            EditorMode::Prompt(p) => &p.text,
            _ => "",
        }
    }

    pub fn rect_anchor(&self) -> Option<(i32, i32)> {
        self.rect_anchor
    }

    pub fn show_physics(&self) -> bool {
        self.show_physics
    }

    pub fn palette_tile_count(&self) -> usize {
        self.palette.tiles.len()
    }

    /// Which tile the brush paints.
    pub fn palette_selected(&self) -> usize {
        self.palette.selected
    }

    pub fn palette_tile(&self, idx: usize) -> &super::palette::TileDefinition {
        &self.palette.tiles[idx]
    }

    /// How many rows the Palette has, groups included. `WidgetId::PaletteRow`
    /// counts the same rows.
    pub fn palette_layout_len(&self) -> usize {
        self.palette.build_layout().len()
    }

    pub fn show_grid(&self) -> bool {
        self.show_grid
    }

    pub fn active_layer(&self) -> u8 {
        self.active_layer
    }

    pub fn unsaved(&self) -> bool {
        self.level.is_unsaved()
    }

    /// Everything open that has changes, as the save question would list it.
    pub fn unsaved_labels(&self) -> Vec<String> {
        self.unsaved_docs().into_iter().map(|id| self.doc_label(id)).collect()
    }

    /// The names in the Files panel that have the `*` of an unsaved file.
    pub fn starred_files(&self) -> Vec<String> {
        let rows = self.file_browser_files.iter().zip(&self.file_browser_keys);
        let starred = rows.filter(|(_, key)| self.is_file_unsaved(key));
        starred.filter_map(|(row, _)| Some(row.get(3..)?.trim().to_string())).collect()
    }

    pub fn script_unsaved(&self) -> bool {
        self.script.is_unsaved()
    }

    /// The current script buffer's first live-compile error, if any (7C-7,
    /// master plan §5.3, R18).
    pub fn script_error(&self) -> Option<(usize, &str)> {
        self.script.error.as_ref().map(|(line, msg)| (*line, msg.as_str()))
    }

    pub fn console_log(&self) -> &[LogEntry] {
        &self.console_log
    }

    /// How many steps Undo would go through, as the title bar shows it.
    pub fn undo_len(&self) -> usize {
        self.steps_shown().0
    }

    pub fn redo_len(&self) -> usize {
        self.steps_shown().1
    }

    /// The script buffer's own selection, normalized `(start, end)` with
    /// `start <= end` in reading order — `None` when nothing is selected
    /// (7C-8, master plan §5.3).
    pub fn script_selection(&self) -> Option<((usize, usize), (usize, usize))> {
        let anchor = self.script.selection_anchor?;
        let cursor = self.script.cursor;
        if anchor == cursor {
            return None; // made with Shift and taken back again
        }
        // Compare `(line, char)`, not `(char, line)` — line order first
        // matches reading order; `script_cursor`/`script_selection_anchor`
        // are stored `(char, line)` for consistency with `script_cursor`
        // everywhere else, so the tuple itself can't be compared directly.
        if (anchor.1, anchor.0) <= (cursor.1, cursor.0) {
            Some((anchor, cursor))
        } else {
            Some((cursor, anchor))
        }
    }

    /// For a test: a clipboard that is not the user's.
    pub fn use_own_clipboard(&mut self) {
        self.system_clipboard = super::system_clipboard::SystemClipboard::own();
    }
    pub fn clipboard_text(&self) -> Option<String> {
        self.system_clipboard.text()
    }
    /// As another program does.
    pub fn put_on_clipboard(&mut self, text: &str) {
        self.system_clipboard.copy(text);
    }
    /// What is selected on the map.
    pub fn selected(&self) -> Option<super::ui::HierarchySelection> {
        self.selected_thing()
    }
    /// The middle of a letter of the script on the page, in logical pixels.
    pub fn script_letter(&mut self, col: usize, line: usize) -> Option<(f32, f32)> {
        let (layout, k) = (self.script_layout(), self.kit_pixels());
        let row = layout.place_of(line)?;
        Some((layout.x_of(col) * k + 1.0, (row.y + row.h / 2.0) * k))
    }

    pub fn script_hscroll(&self) -> usize {
        self.script.hscroll
    }

    pub fn script_undo_len(&self) -> usize {
        self.script.history.steps().0
    }

    pub fn script_redo_len(&self) -> usize {
        self.script.history.steps().1
    }

    pub fn script_find_active(&self) -> bool {
        self.script_page.finding
    }

    /// The names on the tabs of the scripts, and which one is in front.
    pub fn script_tab_names(&self) -> Vec<(u32, String, bool)> {
        self.script_tabs()
    }

    /// The project's settings as they are here, saved or not, once looked at.
    pub fn settings(&self) -> Option<&bristlebit::project::ProjectData> {
        self.settings.as_ref().map(|s| &s.data)
    }
    /// The animation clip in front.
    pub fn clip(&self) -> &super::clip_editor::ClipEditor {
        &self.clip
    }
    /// The tileset in front, if one is open.
    pub fn tileset(&self) -> Option<&super::tileset_doc::TilesetDoc> {
        self.tileset.front().map(|_| &*self.tileset)
    }

    /// Whether the picture changes by itself right now. While it does not, no
    /// frames are drawn (`GameState::is_still`).
    pub fn is_moving(&self) -> bool {
        let script_check_due = matches!(self.mode, EditorMode::Script)
            && self.script.idle_timer <= super::input::script_editor::SCRIPT_IDLE_CHECK_FRAMES;
        self.save_message.is_some()
            || self.asked.is_some()
            || self.pending_transition.is_some()
            || self.level.scroll != self.level.target_scroll
            || matches!(self.mode, EditorMode::ClipEditor) && self.clip.is_playing()
            || self.asset_drag.is_some()
            || self.map_drag.is_some()
            || self.kit.wakes_in().is_some()
            || self.kit.waiting.is_behind()
            || script_check_due
            || self.sprites.has_moved(self.anim_time)
    }
    /// The UI kit's memory: which part of the Inspector has the keyboard.
    pub fn kit(&self) -> &bristlebit::kit::KitState {
        &self.kit
    }
}
