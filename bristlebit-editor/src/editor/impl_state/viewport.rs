// editor/impl_state/viewport.rs — the canvas viewport seam: mapping a mouse
// position to a grid cell, and keeping `scroll`/`target_scroll` inside the
// level's own bounds. Split out of `impl_state/mod.rs` (7D-3 checkpoint 7,
// docs/bristlebit-master-plan.md §5.4) once that file's own R70 fix and this
// checkpoint's points<->logical conversion together pushed it back over
// CLAUDE.md's 750-line hard limit — the same "own file, no room left" reason
// `export.rs` (`mod.rs`'s own header comment) already
// split out of it. This is also exactly the "one viewport seam module" this
// step's own plan called for: `mouse_to_grid`/`center_on`/`clamp_scroll`
// (`viewport_tiles`, its one private helper) are the sole place canvas code
// converts a points-space `Panel::content_rect` down to the LOGICAL pixels
// the 7C-9 decision gate (master plan §7.1) keeps the level canvas on
// forever, independent of `ui_scale`.

use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::EditorState;

/// How far the map can be zoomed out and in.
pub(in crate::editor) const SMALLEST_ZOOM: f32 = 0.25;
pub(in crate::editor) const LARGEST_ZOOM: f32 = 4.0;

impl EditorState {
    /// 7C-3 (master plan §5.3, E4): takes the mouse's true pixel position
    /// now, not `mouse.cell_x`/`cell_y` — reads the Viewport panel's own
    /// content rect (`PanelManager::viewport().content_rect()`) directly
    /// instead of the deleted `Layout.canvas_x`/`canvas_y`/`canvas_w`/
    /// `canvas_h`, which used to rebuild an independent cell-quantized copy
    /// of the same rect every frame. Using the real sub-cell pixel position
    /// (rather than pre-floored cell coordinates) also makes this agree
    /// with what `impl_render/map_marks.rs` draws around that cell at
    /// every zoom level, not just whole-number ones — see that function's
    /// own comment on E1 for why the two must never independently drift.
    pub(in crate::editor) fn mouse_to_grid(
        &self,
        mouse_px: f32,
        mouse_py: f32,
    ) -> Option<(i32, i32)> {
        // 7D-3 checkpoint 7 (master plan §5.4): every caller passes
        // `mouse.pixel_x/y` (LOGICAL, per the 7C-9 decision gate — canvas
        // math stays logical forever) but `PanelManager`/`Panel::rect` are
        // POINTS-space now (draw side went through `UiPainter` this
        // checkpoint) — `panel_at`/`contains` below need the mouse
        // converted to points to compare against them. The viewport rect
        // used for the actual grid-cell division is converted back down
        // to LOGICAL (`rect_to_logical`) and divided against the original
        // logical mouse position instead — mixing a points-space delta
        // with `CELL_W`/`CELL_H` (logical-pixel constants) would silently
        // scale the cursor position by `ui_scale`.
        if self.page != PageId::Map {
            return None;
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse_px, mouse_py);
        // 1. Block input if mouse is over any OTHER panel (except Viewport).
        if let Some(pid) = self.panels.panel_at(px, py) {
            if pid != PanelId::Viewport {
                return None;
            }
        }

        // 2. Localize to viewport content space (logical pixels).
        let viewport_pt = self.panels.viewport().content_rect();
        if !viewport_pt.contains(px, py) {
            return None;
        }
        let viewport = self.ui_space.rect_to_logical(viewport_pt.into());

        // 3. Project to grid coordinates — Step 9-5: through the same
        // `CanvasView::pixel_to_grid` the cursor highlight draws with, so
        // a non-8×16 world cell can't make the two disagree.
        let view = self.canvas_view(super::super::ui::UiRect::new(
            viewport.x, viewport.y, viewport.w, viewport.h,
        ));
        Some(view.pixel_to_grid(mouse_px, mouse_py))
    }

    /// The viewport's own content area, in level cells at zoom 1 — R66-C
    /// (§3 in the master plan): `center_on`/`clamp_scroll` below used to
    /// read `Panel::content_w()`/`content_h()` (the CELL-ROUNDED bridge) as
    /// a tile count directly, which silently changed meaning the moment a
    /// panel's real pixel size stopped being a whole-cell multiple (a
    /// theme's `row_h`/`border` rarely divide `CELL_H`/`CELL_W` evenly).
    /// Computed from the EXACT `content_rect` instead, matching
    /// `mouse_to_grid`'s own formula above.
    fn viewport_tiles(&self) -> (f32, f32) {
        // 7D-3 checkpoint 7: `content_rect` is points-space now — converted
        // to logical before dividing by the logical-pixel world cell (Step
        // 9-5: `world_cell`, 8×16 unless the project sets it), same
        // reasoning as `mouse_to_grid` above.
        let viewport_pt = self.map_panels().viewport().content_rect();
        let viewport = self.ui_space.rect_to_logical(viewport_pt.into());
        (viewport.w / self.world_cell.0, viewport.h / self.world_cell.1)
    }

    /// The cell in the middle of the part of the level that is seen. That is not the
    /// middle of the panel, which can be larger than the level.
    pub(super) fn middle_of_view(&self) -> Option<(i32, i32)> {
        let (across, down) = self.viewport_tiles();
        let grid = &self.level.grid;
        let middle = |from: f32, room: f32, size: usize| {
            ((from + (from + room / self.level.zoom).min(size as f32)) / 2.0) as i32
        };
        let x = middle(self.level.scroll.0, across, grid.width);
        let y = middle(self.level.scroll.1, down, grid.height);
        Some((x, y)).filter(|(x, y)| grid.in_bounds(*x, *y))
    }

    /// A level that was opened is shown whole, if its cells stay large enough to be
    /// read. If not, or if it is small, it is shown at its own size. That goes on while
    /// the window and the panels change, until the user moves the map or makes it larger
    /// or smaller. From then on the view is theirs.
    pub(in crate::editor) fn show_whole_level(&mut self, render_scale: u32) {
        /// The least a cell can be, in pixels of the screen.
        const READABLE: (f32, f32) = (8.0, 12.0);
        let (across, down) = self.viewport_tiles();
        let is_shown = self.page == PageId::Map && across > 1.0 && down > 1.0;
        if self.level.is_moved || self.level.front().is_none() || !is_shown {
            return;
        }
        let grid = &self.level.grid;
        let whole = (across / grid.width as f32).min(down / grid.height as f32).min(1.0);
        // Cells of whole pixels: all of them the same size, and the pictures sharp.
        let whole = (self.world_cell.0 * whole).floor() / self.world_cell.0;
        let pixels = |cell: f32| cell * whole * render_scale as f32;
        let is_readable = pixels(self.world_cell.0) >= READABLE.0
            && pixels(self.world_cell.1) >= READABLE.1
            && whole >= SMALLEST_ZOOM;
        self.level.zoom = if is_readable { whole } else { 1.0 };
        self.level.scroll = (0.0, 0.0);
        self.level.target_scroll = (0.0, 0.0);
    }

    pub(in crate::editor) fn center_on(&mut self, gx: i32, gy: i32) {
        self.level.is_moved = true;
        let (canvas_w, canvas_h) = self.viewport_tiles();
        self.level.target_scroll.0 = (gx as f32 - canvas_w / 2.0 / self.level.zoom).max(0.0);
        self.level.target_scroll.1 = (gy as f32 - canvas_h / 2.0 / self.level.zoom).max(0.0);
        self.clamp_scroll();
    }

    pub(in crate::editor) fn clamp_scroll(&mut self) {
        let (canvas_w, canvas_h) = self.viewport_tiles();
        let max_x = (self.level.grid.width as f32 - canvas_w / self.level.zoom).max(0.0);
        let max_y = (self.level.grid.height as f32 - canvas_h / self.level.zoom).max(0.0);
        self.level.target_scroll.0 = self.level.target_scroll.0.clamp(0.0, max_x);
        self.level.target_scroll.1 = self.level.target_scroll.1.clamp(0.0, max_y);
    }
}
