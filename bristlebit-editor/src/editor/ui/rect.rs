// editor/ui/rect.rs — UiRect: a rectangle in the editor's older points, for where
// panels are and what can be clicked (`UiFrame`). The UI kit has units of its own,
// and `kit_rect` goes from one to the other (impl_render/kit_host.rs).

/// A pixel-space rectangle. `f32` for layout math; rounding to whole pixels
/// happens at draw time, in the renderer primitives that consume one
/// (`fill_rect_px`/`draw_texture_px`) — not here,
/// so intermediate layout math never accumulates
/// rounding error before the final draw call snaps it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct UiRect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl UiRect {
    pub fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        UiRect { x, y, w, h }
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }
    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    /// Half-open: the far edge (`right()`/`bottom()`) is excluded, matching
    /// `bristlebit_sim::math::Rect::contains_point`'s own convention.
    pub fn contains(self, px: f32, py: f32) -> bool {
        px >= self.x && px < self.right() && py >= self.y && py < self.bottom()
    }

    /// Shrink by `by` pixels on every side. A rect too small to hold the
    /// inset clamps to zero size (staying centered) rather than flipping to
    /// a negative width/height.
    pub fn inset(self, by: f32) -> Self {
        let w = (self.w - by * 2.0).max(0.0);
        let h = (self.h - by * 2.0).max(0.0);
        UiRect::new(self.x + by, self.y + by, w, h)
    }
}

/// `UiRect` is this crate's own pixel-rect type; `bristlebit_sim::math::Rect`
/// is what `DrawSurface`'s pixel-native methods (`fill_rect_px`,
/// `draw_texture_px`) take, since they're defined at
/// the `bristlebit`/`bristlebit_sim` level and know nothing about `ui::UiRect`.
/// Identical `{x, y, w, h}` shape — this is the one place that fact is
/// load-bearing, so a panel's own `content_rect()` (`UiRect`) can feed
/// straight into a themed draw call with `.into()` instead of every call
/// site re-typing the same four-field copy (docs/bristlebit-master-plan.md
/// §5.4, the `UiRect::from_cells` removal).
impl From<UiRect> for bristlebit_sim::math::Rect {
    fn from(r: UiRect) -> Self {
        bristlebit_sim::math::Rect::new(r.x, r.y, r.w, r.h)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn contains_is_a_half_open_rect() {
        let r = UiRect::new(10.0, 10.0, 5.0, 5.0);
        assert!(r.contains(10.0, 10.0));
        assert!(r.contains(14.9, 14.9));
        assert!(!r.contains(15.0, 15.0), "the far edge is exclusive");
        assert!(!r.contains(9.9, 10.0));
    }

    #[test]
    fn inset_shrinks_symmetrically_and_clamps_at_zero() {
        let r = UiRect::new(0.0, 0.0, 20.0, 10.0).inset(2.0);
        assert_eq!(r, UiRect::new(2.0, 2.0, 16.0, 6.0));

        let tiny = UiRect::new(0.0, 0.0, 2.0, 2.0).inset(5.0);
        assert_eq!(
            (tiny.w, tiny.h),
            (0.0, 0.0),
            "an inset larger than the rect must clamp to zero, not go negative"
        );
    }
}
