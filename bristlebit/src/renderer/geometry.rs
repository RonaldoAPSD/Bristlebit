// renderer/geometry.rs — pure coordinate-space math: screen<->cell mapping and
// pixel/UV conversions. Extracted from
// renderer/mod.rs (7D-3, docs/bristlebit-master-plan.md §5.4) once that file
// needed room for the new UI-points machinery (`ui_space.rs`/`ui_painter.rs`)
// — this is the same kind of "no live GPU device needed" free-function group
// `mod.rs`'s own header comments already called out as deliberately testable
// in isolation; splitting it into its own file just gives it a home that
// matches that intent instead of sharing space with `Renderer`'s wgpu setup.

use super::view::{Scaling, View};
use bristlebit_sim::math::Rect;

/// Physical-pixel <-> cell-space mapping (7B-2, docs/bristlebit-master-plan.md
/// §5.2, R21) — recomputed by `Renderer` on `new`/resize/DPI change,
/// exposed for `Engine`/`MouseState` to convert a raw physical cursor
/// position into the cell coordinates `mouse.cell_x`/`cell_y` (and the
/// pixel-space `mouse.pixel_x`/`pixel_y` the editor's `UiRect`/`UiFrame`
/// hit-testing already expects) without hardcoding `CELL_W`/`CELL_H`
/// themselves. Replaces the old single-axis, DPI-blind `scale_factor()`.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ScreenMapping {
    /// Top-left of the letterboxed drawable area, in physical pixels. Zero
    /// unless the window's physical size isn't an exact multiple of
    /// `cell_px` — the remainder is split evenly on both sides rather than
    /// stretching every cell to fill it (R21's actual bug). Always a whole
    /// physical pixel (R71, 7D-3, docs/bristlebit-master-plan.md §5.4) —
    /// `compute_layout` floors it, since an x.5 origin sampled every quad
    /// half a texel off the physical grid regardless of anything drawn on
    /// top of it being snapped correctly itself.
    pub origin_px: (f32, f32),
    /// Physical pixels per cell, per axis: `(CELL_W * scale, CELL_H *
    /// scale)`. Per-axis (not one shared scalar) because a non-square
    /// letterboxed remainder can round differently per axis even though
    /// `scale` itself is uniform.
    pub cell_px: (f32, f32),
}

impl ScreenMapping {
    /// A raw physical cursor position -> the letterbox-origin-relative,
    /// scale-descaled logical pixel position `MouseState::pixel_x`/`pixel_y`
    /// store (1 unit = 1 un-scaled `CELL_W`/`CELL_H` pixel, matching the
    /// editor's own pixel-space UI convention).
    pub fn physical_to_logical(&self, physical: (f32, f32)) -> (f32, f32) {
        let scale_x = self.cell_px.0 / super::CELL_W as f32;
        let scale_y = self.cell_px.1 / super::CELL_H as f32;
        ((physical.0 - self.origin_px.0) / scale_x, (physical.1 - self.origin_px.1) / scale_y)
    }
}

/// How a window of `physical_w`×`physical_h` pixels is drawn in at `scale`
/// physical pixels per pixel of ours: how many pixels that is, how many whole
/// cells fit, and the `ScreenMapping`.
///
/// The whole window is used. Until step 1-11 the picture was cut to whole cells
/// and put in the middle, which left dark strips along the edges of the editor.
/// A cell is still never stretched to fill what is left over (R21): what does
/// not make a whole cell is simply there for whoever draws in pixels. The left
/// top corner is always a whole physical pixel (R71).
///
/// A window smaller than 20 by 6 cells gets that many all the same, and
/// `WgpuBackend::render` cuts off what is outside it. A free function, not a
/// method, so it's testable without a live GPU-backed `Renderer`.
pub(super) fn compute_layout(
    physical_w: u32,
    physical_h: u32,
    scale: f32,
) -> ((usize, usize), (usize, usize), ScreenMapping) {
    let (cw, ch) = (super::CELL_W, super::CELL_H);
    let pixels_w = ((physical_w as f32 / scale).floor() as usize).max(20 * cw);
    let pixels_h = ((physical_h as f32 / scale).floor() as usize).max(6 * ch);
    let cell_px = (cw as f32 * scale, ch as f32 * scale);
    (
        (pixels_w, pixels_h),
        (pixels_w / cw, pixels_h / ch),
        ScreenMapping { origin_px: (0.0, 0.0), cell_px },
    )
}

/// How many pixels may be left over, or be a little too much, before it counts.
const A_PIXEL_OR_TWO: f32 = 2.0;

/// Where the picture of a game goes in a window of `physical_w` by
/// `physical_h`, and how much bigger it is drawn (step 1-8). This is what a
/// game uses, where `compute_layout` is for the editor: a bigger window makes
/// the picture bigger and never shows more of the world. What is left over is
/// a bar on both sides, in the background colour.
///
/// Since step 1-21 the picture is as big as it can be (`Scaling::Fill`). It is a whole
/// number of times bigger when that fits to within a pixel or two, because then every
/// pixel of the art is exactly as big as every other. Otherwise `detail_for` says how
/// it is made even. A window smaller than the view always shrinks it: better small
/// than with its edges missing.
pub(super) fn compute_view_layout(
    physical_w: u32,
    physical_h: u32,
    view: View,
) -> (f32, ScreenMapping) {
    let (w, h) = (physical_w.max(1) as f32, physical_h.max(1) as f32);
    let (view_w, view_h) = (view.size.0.max(1) as f32, view.size.1.max(1) as f32);
    let (across, down) = (w / view_w, h / view_h);
    let fits = across.min(down);
    let whole = fits.floor();
    // What the whole number leaves free, in the direction that is full first.
    let left = if across < down { w - view_w * whole } else { h - view_h * whole };
    let scale = if fits < 1.0 {
        fits
    } else if view.scaling == Scaling::WholeNumbers || left < A_PIXEL_OR_TWO {
        whole
    } else {
        // 1366 by 768 is not quite 16 by 9. Filling both directions cuts less than a
        // pixel of the screen off, and leaves no line of one pixel at the edge.
        let both = across.max(down);
        let too_much = (view_w * both - w).max(view_h * both - h);
        if too_much < 1.0 {
            both
        } else {
            fits
        }
    };
    // Whole pixels, for the same reason as in `compute_layout`.
    let origin = |window: f32, view: f32| ((window - view * scale) / 2.0).max(0.0).floor();
    let mapping = ScreenMapping {
        origin_px: (origin(w, view_w), origin(h, view_h)),
        cell_px: (super::CELL_W as f32 * scale, super::CELL_H as f32 * scale),
    };
    (scale, mapping)
}

/// How many times bigger than the view the world is drawn before it is shrunk to
/// `scale`: the next whole number. There every pixel of the art is as big as every
/// other, and shrinking keeps them so. `None` when `scale` is whole already. `most` is
/// how big a picture this graphics card can hold.
pub(super) fn detail_for(scale: f32, view: (u32, u32), most: u32) -> Option<u32> {
    if scale.fract() == 0.0 && scale >= 1.0 {
        return None;
    }
    let room = most / view.0.max(view.1).max(1);
    Some((scale.ceil() as u32).min(room).max(1))
}

/// Convert a screen-space cell position (as `Camera::world_to_screen`
/// returns it) into the pixel-snapped convention `draw_char_scaled_pixels`
/// and the backend's `draw_texture` expect — multiply by the cell size in
/// pixels, then round to a whole pixel. Pulled out as a free function so the
/// coordinate math (Step 2c) is testable without a live GPU-backed `Renderer`.
pub(super) fn screen_cell_to_pixel(screen: bristlebit_sim::math::Vec2) -> (i32, i32) {
    (
        (screen.x * super::CELL_W as f32).round() as i32,
        (screen.y * super::CELL_H as f32).round() as i32,
    )
}

/// A pixel size converted to the "cell units" convention
/// `SpriteInstance::size`/`WgpuBackend::draw_texture`'s own `size`
/// parameter already use (see `Renderer::draw_texture`'s `scale`
/// computation for the same divide) — pulled out so `fill_rect_px`/
/// `draw_texture_px`'s coordinate math is testable without a live
/// GPU-backed `Renderer` (Phase 7 Part 1a).
pub(super) fn pixel_size_to_cells(w: f32, h: f32) -> [f32; 2] {
    [w / super::CELL_W as f32, h / super::CELL_H as f32]
}

/// A pixel-space sub-rect of a texture, normalized to the `[x, y, w, h]`
/// (0..1) convention `WgpuBackend::draw_texture`'s `uv_rect` expects — the
/// same computation `draw_texture_world` does inline, pulled out here
/// (Phase 7 Part 1a) so it's independently testable.
pub(super) fn uv_rect_for(texture_w: u32, texture_h: u32, src: Rect) -> [f32; 4] {
    [
        src.x / texture_w as f32,
        src.y / texture_h as f32,
        src.w / texture_w as f32,
        src.h / texture_h as f32,
    ]
}

/// Snap both edges of `rect` (in some source unit) to the nearest whole
/// multiple of `1.0 / scale` — i.e. to the grid `scale` units-per-target-unit
/// produces (7D-3, docs/bristlebit-master-plan.md §5.4). Used for two distinct
/// grids: `Renderer::draw_texture_px` snaps a logical-pixel rect to the
/// PHYSICAL pixel grid (`scale` = `Renderer.scale`, R), and `UiSpace::snap`/
/// `snap_rect` snap a points rect to the same physical grid (`scale` =
/// `ui_scale`, S — points are already physical-pixel-sized by definition, so
/// snapping there means "round to the nearest whole point"). Snapping BOTH
/// edges independently (not origin-then-size) is what keeps two adjacent
/// quads sharing an edge value snapping to the same grid line instead of
/// drifting apart by rounding error and leaving a gap or overlap.
pub(super) fn snap_rect_to_scale(rect: Rect, scale: f32) -> Rect {
    let snap = |v: f32| (v * scale).round() / scale;
    let x0 = snap(rect.x);
    let y0 = snap(rect.y);
    let x1 = snap(rect.x + rect.w);
    let y1 = snap(rect.y + rect.h);
    Rect::new(x0, y0, x1 - x0, y1 - y0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screen_cell_to_pixel_scales_by_cell_size_and_rounds() {
        assert_eq!(screen_cell_to_pixel(bristlebit_sim::math::Vec2::new(0.0, 0.0)), (0, 0));
        assert_eq!(
            screen_cell_to_pixel(bristlebit_sim::math::Vec2::new(1.0, 1.0)),
            (super::super::CELL_W as i32, super::super::CELL_H as i32)
        );
        assert_eq!(screen_cell_to_pixel(bristlebit_sim::math::Vec2::new(2.5, 3.0)), (20, 48));
    }

    #[test]
    fn compute_layout_uses_the_whole_window_and_never_stretches_a_cell() {
        // An exact number of cells, some pixels more, and an odd number (R71).
        for (w, h, pixels) in
            [(1280, 768, (640, 384)), (1290, 770, (645, 385)), (1291, 771, (645, 385))]
        {
            let (got, cells, mapping) = compute_layout(w, h, 2.0);
            assert_eq!(got, pixels, "{w} by {h}");
            assert_eq!(cells, (80, 24), "what is left over does not make a cell");
            assert_eq!(mapping.cell_px, (16.0, 32.0), "cells keep their size (R21)");
            assert_eq!(mapping.origin_px, (0.0, 0.0));
        }
    }

    #[test]
    fn compute_layout_cell_px_scales_with_dpi() {
        let (_, _, at_1x) = compute_layout(2000, 2000, 1.0);
        let (_, _, at_2x) = compute_layout(2000, 2000, 2.0);
        assert_eq!(at_1x.cell_px, (super::super::CELL_W as f32, super::super::CELL_H as f32));
        assert_eq!(
            at_2x.cell_px,
            (super::super::CELL_W as f32 * 2.0, super::super::CELL_H as f32 * 2.0)
        );
    }

    #[test]
    fn compute_layout_enforces_the_minimum_grid_floor_below_a_tiny_window() {
        let (_, cells, _) = compute_layout(100, 50, 1.0);
        assert_eq!(cells, (20, 6), "same minimum floor try_handle_resize always enforced");
    }

    #[test]
    fn screen_mapping_physical_to_logical_subtracts_origin_and_descales_per_axis() {
        let mapping = ScreenMapping { origin_px: (5.0, 1.0), cell_px: (16.0, 32.0) };
        assert_eq!(mapping.physical_to_logical((5.0 + 32.0, 1.0 + 64.0)), (16.0, 32.0));
        assert_eq!(
            mapping.physical_to_logical((5.0, 1.0)),
            (0.0, 0.0),
            "the origin itself maps to (0, 0)"
        );
    }

    #[test]
    fn pixel_size_to_cells_divides_by_cell_dimensions() {
        assert_eq!(pixel_size_to_cells(8.0, 16.0), [1.0, 1.0]);
        assert_eq!(pixel_size_to_cells(16.0, 32.0), [2.0, 2.0]);
        assert_eq!(pixel_size_to_cells(4.0, 8.0), [0.5, 0.5]);
    }

    #[test]
    fn uv_rect_for_normalizes_a_pixel_sub_rect_to_0_1() {
        assert_eq!(uv_rect_for(64, 64, Rect::new(0.0, 0.0, 64.0, 64.0)), [0.0, 0.0, 1.0, 1.0]);
        assert_eq!(uv_rect_for(64, 64, Rect::new(0.0, 0.0, 32.0, 32.0)), [0.0, 0.0, 0.5, 0.5]);
        assert_eq!(uv_rect_for(100, 50, Rect::new(50.0, 25.0, 50.0, 25.0)), [0.5, 0.5, 0.5, 0.5]);
    }

    #[test]
    fn snap_rect_to_scale_rounds_both_edges_to_the_same_grid() {
        // At scale 2.0 the grid is half-unit steps.
        let r = Rect::new(0.3, 0.3, 4.4, 4.4); // spans 0.3..4.7
        let snapped = snap_rect_to_scale(r, 2.0);
        assert_eq!(snapped.x, 0.5);
        assert_eq!(snapped.y, 0.5);
        assert_eq!(snapped.x + snapped.w, 4.5);
        assert_eq!(snapped.y + snapped.h, 4.5);
    }

    #[test]
    fn snap_rect_to_scale_leaves_an_already_aligned_rect_unchanged() {
        let r = Rect::new(2.0, 4.0, 10.0, 6.0);
        assert_eq!(snap_rect_to_scale(r, 3.0), r);
    }

    const VIEW: (u32, u32) = (640, 360);
    fn fill(size: (u32, u32)) -> View {
        View { size, scaling: Scaling::Fill }
    }
    fn whole(size: (u32, u32)) -> View {
        View { size, scaling: Scaling::WholeNumbers }
    }

    /// Step 1-8's promise: a 640x360 game shows the same area on every screen,
    /// and fills these four exactly.
    #[test]
    fn a_640x360_view_fills_720p_1080p_1440p_and_4k() {
        for (screen, times) in
            [((1280, 720), 2.0), ((1920, 1080), 3.0), ((2560, 1440), 4.0), ((3840, 2160), 6.0)]
        {
            for view in [fill(VIEW), whole(VIEW)] {
                let (scale, m) = compute_view_layout(screen.0, screen.1, view);
                assert_eq!(scale, times, "{screen:?}");
                assert_eq!(detail_for(scale, VIEW, 8192), None, "drawn as it is");
                assert_eq!(m.origin_px, (0.0, 0.0), "{screen:?} has no border");
                // The corners of the screen are the corners of the view.
                assert_eq!(m.physical_to_logical((0.0, 0.0)), (0.0, 0.0));
                let corner = (screen.0 as f32, screen.1 as f32);
                assert_eq!(m.physical_to_logical(corner), (640.0, 360.0), "{screen:?}");
            }
        }
    }

    #[test]
    fn whole_numbers_only_leaves_a_border_and_shows_no_more_world() {
        // A maximised window on a 1080p screen, less its title and taskbar.
        let (scale, m) = compute_view_layout(1920, 1009, whole(VIEW));
        assert_eq!((scale, m.origin_px), (2.0, (320.0, 144.0)));
        assert_eq!(m.physical_to_logical((320.0, 144.0)), (0.0, 0.0));
        assert_eq!(m.physical_to_logical((1600.0, 864.0)), (640.0, 360.0));
        // An odd pixel left over: the border is still whole pixels.
        assert_eq!(compute_view_layout(1283, 721, whole(VIEW)).1.origin_px, (1.0, 0.0));
    }

    /// Step 1-21: one direction is always full, and the other has bars when the window
    /// has another shape.
    #[test]
    fn filling_uses_the_whole_window_in_one_direction_and_keeps_the_shape() {
        for (w, h) in [
            (1366, 768),
            (1440, 900),
            (1920, 1009),
            (3440, 1440),
            (5120, 1440),
            (1000, 1000),
            (700, 1200),
            (641, 1000),
        ] {
            let (scale, m) = compute_view_layout(w, h, fill(VIEW));
            let (wide, high) = (640.0 * scale, 360.0 * scale);
            let (left_w, left_h) = (w as f32 - wide, h as f32 - high);
            assert!(left_w.min(left_h) < A_PIXEL_OR_TWO, "{w}x{h}: {left_w} and {left_h} left");
            assert!(left_w.min(left_h) > -1.0, "{w}x{h}: nothing is cut off");
            assert_eq!(m.cell_px.1, m.cell_px.0 * 2.0, "{w}x{h}: not stretched");
            // As much on the left as on the right.
            assert!((m.origin_px.0 * 2.0 - left_w.max(0.0)).abs() < 2.0, "{w}x{h}");
            assert!((m.origin_px.1 * 2.0 - left_h.max(0.0)).abs() < 2.0, "{w}x{h}");
        }
        assert_eq!(compute_view_layout(1440, 900, fill(VIEW)).0, 2.25);
        let (scale, m) = compute_view_layout(1366, 768, fill(VIEW));
        assert_eq!((scale * 640.0, m.origin_px), (1366.0, (0.0, 0.0)), "no line at the edge");
        // A pixel or two more than a whole number stays that number.
        assert_eq!(compute_view_layout(1281, 721, fill(VIEW)).0, 2.0);
    }

    #[test]
    fn the_world_is_drawn_at_the_next_whole_number_and_never_too_big_for_the_card() {
        assert_eq!(detail_for(2.25, VIEW, 8192), Some(3));
        assert_eq!(detail_for(5.7, VIEW, 8192), Some(6));
        assert_eq!(detail_for(0.5, VIEW, 8192), Some(1), "a small window only shrinks");
        assert_eq!(detail_for(5.7, VIEW, 2048), Some(3), "a card with small textures");
        assert_eq!(detail_for(1.5, (4096, 4096), 2048), Some(1));
        assert_eq!(detail_for(3.0, VIEW, 2048), None);
    }

    #[test]
    fn a_window_smaller_than_the_view_shows_all_of_it_smaller() {
        for view in [fill(VIEW), whole(VIEW)] {
            let (scale, m) = compute_view_layout(320, 300, view);
            assert_eq!((scale, m.origin_px), (0.5, (0.0, 60.0)));
            assert_eq!(m.physical_to_logical((320.0, 240.0)), (640.0, 360.0));
            // Minimised to nothing: no division by zero.
            assert!(compute_view_layout(0, 0, view).0 > 0.0);
        }
    }
}
