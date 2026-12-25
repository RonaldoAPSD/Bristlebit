// editor/input/canvas.rs — Canvas interaction, painting, tools, and scrolling.

use super::super::impl_render::zone_name;
use super::super::impl_state::{LARGEST_ZOOM, SMALLEST_ZOOM};
use super::super::panel::PanelId;
use super::super::ui::ToolKind;
use super::super::{EditorMode, EditorState};
use bristlebit::input::Key;

impl EditorState {
    /// Only ever called while `mode` is `Paint`/`Inspect`/`Select`/`Paste`
    /// (`handle_update`'s dispatch handles every other mode itself) — see
    /// `EditorMode`'s own doc comment (7C-4, master plan §5.3). `Paste` and
    /// `Select` are fully self-contained (own Escape/click handling,
    /// `return` before ever reaching canvas scrolling — matching the
    /// original code's own early-return shape); `Paint` and `Inspect`
    /// share the "which tile is the mouse over, and scroll/zoom" tracking
    /// below, then diverge (`Inspect` stops there; `Paint` goes on to its
    /// own tool-specific dispatch).
    pub(super) fn handle_canvas_input(
        &mut self,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        let shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);
        let alt = input.is_held(Key::LeftAlt) || input.is_held(Key::RightAlt);

        // Everything that ends when a button comes up asks whether it is still
        // down, and never `left_just_released` and the like: those are true in
        // one step only, and another page may have had that step (R195, R206).

        // ── The end of a stroke ───────────────────────────────────────────────
        // Before anything below can return, so that it does not matter which
        // tool drew the stroke, or which mode the editor is in by now.
        if !mouse.left_held() && !mouse.right_held() {
            self.level.end_stroke();
        }
        // Down now, or down and up again since the last step, as a tap on a
        // touchpad can be (R214).
        let left = mouse.left_held() || mouse.left_just_pressed();
        let right = mouse.right_held() || mouse.right_just_pressed();

        // ── Middle-mouse drag pan ─────────────────────────────────────────────
        if mouse.middle_just_pressed() {
            self.pan_anchor = Some((
                mouse.cell_x,
                mouse.cell_y,
                self.level.target_scroll.0.round() as i32,
                self.level.target_scroll.1.round() as i32,
            ));
        }
        if mouse.middle_held() {
            self.level.is_moved = true;
            if let Some((ax, ay, sx, sy)) = self.pan_anchor {
                let dx = (mouse.cell_x as i32 - ax as i32) as f32 / self.level.zoom;
                let dy = (mouse.cell_y as i32 - ay as i32) as f32 / self.level.zoom;
                self.level.target_scroll.0 = sx as f32 - dx;
                self.level.target_scroll.1 = sy as f32 - dy;
                self.clamp_scroll();
            }
        }
        if !mouse.middle_held() {
            self.pan_anchor = None;
        }

        match std::mem::take(&mut self.mode) {
            EditorMode::Paste => {
                self.handle_paste_input(mouse);
                return;
            }
            EditorMode::Select { start, cutting } => {
                self.handle_select_input(start, cutting, mouse);
                return;
            }
            mode @ (EditorMode::Paint(_) | EditorMode::Inspect) => {
                self.mode = mode;
            }
            // Defensive: `handle_update` only reaches `handle_canvas_input`
            // for the four variants above.
            other => {
                self.mode = other;
                return;
            }
        }

        // ── Track inspected tile (last canvas cell the mouse was over) ────────
        // R66-B (§3 in the master plan): was `mouse.cell_x`/`cell_y`
        // (viewport cells) against `vp.content_x()`/etc (the CELL-ROUNDED
        // bridge) — an independent re-derivation of the viewport rect that
        // could disagree with `mouse_to_grid`'s own exact-pixel gate at the
        // same edges after a sub-cell panel resize. Uses the exact pixel
        // `content_rect` and `mouse.pixel_x/y` now, matching
        // `mouse_to_grid` exactly.
        let click = mouse.left_just_pressed();
        // 7D-3 checkpoint 7 (master plan §5.4): `content_rect` is
        // points-space now — converted to LOGICAL before comparing against
        // `mouse.pixel_x/y` (canvas math stays logical forever, 7C-9).
        // `is_point_on_panel` compares against
        // OTHER panels' own points-space rects, so it gets the points-space
        // mouse position instead.
        let viewport_rect =
            self.ui_space.rect_to_logical(self.panels.viewport().content_rect().into());
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let on_canvas = mouse.in_bounds
            && mouse.pixel_x >= viewport_rect.x
            && mouse.pixel_x < viewport_rect.x + viewport_rect.w
            && mouse.pixel_y >= viewport_rect.y
            && mouse.pixel_y < viewport_rect.y + viewport_rect.h
            // Pixel-space hit test (Phase 7 Part 1c, docs/bristlebit-phase7-plan.md).
            && !self.panels.is_point_on_panel(px, py);

        // While something is typed in the Inspector, the mouse passing over the
        // map must not change what it is about.
        let in_inspector = self.kit.has_focus_in(zone_name(PanelId::Inspector));
        if on_canvas && (click || !in_inspector) {
            self.inspected_pos = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
            let selecting = matches!(self.mode, EditorMode::Inspect);
            if (click || mouse.right_just_pressed()) && !selecting {
                self.hierarchy_sel = None;
            }
        }

        let inspecting = matches!(self.mode, EditorMode::Inspect);
        if inspecting && click && on_canvas {
            if let Some(cell) = self.inspected_pos {
                self.press_on_map(cell);
            }
        }
        if self.map_drag.is_some() {
            let over = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
            self.update_map_drag(over, mouse.left_held());
            return;
        }
        if inspecting && click && on_canvas {
            return;
        }

        // ── Canvas scrolling (Arrow keys + Wheel) ──────────────────────────────

        // Arrow keys — scroll canvas (smooth: fire on frame 1, then every 2 frames after a 12-frame delay).
        let any_arrow = input.is_held(Key::Left)
            || input.is_held(Key::Right)
            || input.is_held(Key::Up)
            || input.is_held(Key::Down);
        if any_arrow {
            self.scroll_repeat = self.scroll_repeat.saturating_add(1);
        } else {
            self.scroll_repeat = 0;
        }
        let do_scroll = self.scroll_repeat == 1
            || (self.scroll_repeat > 12 && self.scroll_repeat.is_multiple_of(2));
        if do_scroll {
            self.level.is_moved = true;
            let scroll_speed = if shift { 5.0f32 } else { 1.0f32 };
            if input.is_held(Key::Left) {
                self.level.target_scroll.0 -= scroll_speed;
            }
            if input.is_held(Key::Right) {
                self.level.target_scroll.0 += scroll_speed;
            }
            if input.is_held(Key::Up) {
                self.level.target_scroll.1 -= scroll_speed;
            }
            if input.is_held(Key::Down) {
                self.level.target_scroll.1 += scroll_speed;
            }
            self.clamp_scroll();
        }

        // Mouse wheel — zoom canvas (ctrl+wheel for faster zoom).
        if on_canvas && mouse.wheel_y != 0.0 {
            self.level.is_moved = true;
            let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);

            // 1. Capture grid position under mouse before zoom — 7C-3
            // (master plan §5.3, E4): the pivot now uses the mouse's true
            // pixel position against the Viewport panel's own content rect,
            // not `mouse.cell_x`/`cell_y` against the deleted `Layout`'s
            // cell-quantized origin. Reuses `viewport_rect` computed above
            // (same exact value `on_canvas`'s own gate just used).
            // Step 9-5: in level cells (the project's world cell), so the
            // pivot stays under the mouse whatever the cell's shape.
            let mx = (mouse.pixel_x - viewport_rect.x) / self.world_cell.0;
            let my = (mouse.pixel_y - viewport_rect.y) / self.world_cell.1;

            let gx_before = mx / self.level.zoom + self.level.target_scroll.0;
            let gy_before = my / self.level.zoom + self.level.target_scroll.1;

            // 2. Apply multiplicative zoom
            // By how far it was turned: two turns in one step are two, and a
            // touchpad sends many small ones (R242).
            let factor = if ctrl { 1.5f32 } else { 1.1f32 };
            self.level.zoom *= factor.powf(mouse.wheel_y.clamp(-10.0, 10.0));
            self.level.zoom = self.level.zoom.clamp(SMALLEST_ZOOM, LARGEST_ZOOM);

            // 3. Adjust scroll to keep the same grid point under the mouse
            self.level.target_scroll.0 = gx_before - mx / self.level.zoom;
            self.level.target_scroll.1 = gy_before - my / self.level.zoom;

            self.clamp_scroll();
        }
        if mouse.wheel_x != 0.0 {
            self.level.is_moved = true;
            self.level.target_scroll.0 += 3.0 * mouse.wheel_x;
            self.clamp_scroll();
        }

        // In Inspect mode, no painting or erasing — only selection (above).
        if inspecting {
            return;
        }
        let tool = match self.mode {
            EditorMode::Paint(t) => t,
            _ => return, // unreachable given the match above, but no unwrap needed
        };

        // ── The right button erases, with every tool that draws ───────────────
        let cell = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
        if right && !self.ignore_drag {
            if let Some(at) = cell {
                self.erase_stroke(at);
            }
        }
        if tool == ToolKind::Erase {
            if let (true, false, Some(at)) = (left, self.ignore_drag, cell) {
                self.erase_stroke(at);
            }
            return;
        }

        // R13: a press that only closed something sets `ignore_drag`, and must
        // not start anything here.
        let pressed = cell.filter(|_| mouse.left_just_pressed() && !self.ignore_drag);
        // Shift+drag draws a rectangle with every tool.
        if shift || tool == ToolKind::Rect && !alt {
            if pressed.is_some() {
                self.rect_anchor = pressed;
            }
            self.finish_rect(mouse);
            return;
        }
        self.rect_anchor = None;
        match tool {
            ToolKind::Line if !alt => {
                let Some(at) = pressed else { return };
                match self.line_anchor.take() {
                    None => self.line_anchor = Some(at),
                    Some(from) => {
                        self.stamp_line(from, at);
                        self.mode = EditorMode::Paint(ToolKind::Paint);
                        self.ignore_drag = true;
                    }
                }
            }
            ToolKind::Fill if !alt => {
                if let Some((x, y)) = pressed {
                    self.flood_fill(x, y);
                }
            }
            _ => {
                let Some(at) = cell.filter(|_| left && !self.ignore_drag) else { return };
                // Alt+drag scatters: a coin for every step the brush is there.
                if !alt || rand::random::<bool>() {
                    self.paint_stroke(at);
                }
            }
        }
    }

    /// Fills the rectangle being drawn, once the button is up. Let go away from
    /// the map, it is dropped.
    fn finish_rect(&mut self, mouse: &bristlebit::mouse::MouseState) {
        if mouse.left_held() {
            return;
        }
        let Some(anchor) = self.rect_anchor.take() else { return };
        if let Some(current) = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y) {
            self.stamp_rect(anchor, current);
        }
    }

    /// Was the `self.pasting` branch of `handle_canvas_input` — see that
    /// function's own doc comment (7C-4, master plan §5.3).
    fn handle_paste_input(&mut self, mouse: &bristlebit::mouse::MouseState) {
        self.mode = EditorMode::Paste;
        if self.ignore_drag {
            return;
        }
        if mouse.left_just_pressed() {
            if let Some(cursor) = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y) {
                self.stamp_paste(cursor);
                self.mode = EditorMode::Paint(ToolKind::Paint);
                self.ignore_drag = true;
            }
        }
    }

    /// Was the `self.selecting || self.cutting` branch of
    /// `handle_canvas_input` — see that function's own doc comment (7C-4,
    /// master plan §5.3). `start`/`cutting` are `EditorMode::Select`'s own
    /// fields, replacing the deleted `sel_anchor`/`selecting`/`cutting`.
    fn handle_select_input(
        &mut self,
        mut start: Option<(i32, i32)>,
        cutting: bool,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        self.mode = EditorMode::Select { start, cutting };

        if self.ignore_drag {
            return;
        }

        if mouse.left_just_pressed() {
            if let Some(pos) = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y) {
                start = Some(pos);
                self.mode = EditorMode::Select { start, cutting };
            }
        }
        if !mouse.left_held() {
            // Nothing to do while no corner has been pressed yet.
            let Some(anchor) = start else { return };
            if let Some(current) = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y) {
                if cutting {
                    self.cut_selection(anchor, current);
                } else {
                    self.copy_selection(anchor, current);
                }
            }
            self.mode = EditorMode::Paint(ToolKind::Paint);
        }
    }
}
