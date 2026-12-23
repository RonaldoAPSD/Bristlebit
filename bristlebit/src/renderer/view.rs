// renderer/view.rs — drawing a game at its own size, whatever the window's.
//
// Until step 1-8 a game was drawn like the editor: a bigger window showed more
// of the world. Now a project has a view size, such as 640 by 360 pixels, and
// everyone who plays it sees that much. `compute_view_layout` (geometry.rs)
// decides how big the picture is and where in the window it goes.

use bristlebit_sim::math::Rect;

use super::{Color, Renderer, DEFAULT_BG};

/// The background a game is drawn on, as a colour to draw with.
fn background() -> Color {
    let [_, r, g, b] = DEFAULT_BG.to_be_bytes();
    Color::Rgb(r, g, b)
}

impl Renderer {
    /// Draws for a game with a view of this many pixels, or, with `None`, for
    /// a screen that is as big as the window.
    pub fn set_view(&mut self, view: Option<(u32, u32)>) {
        if self.view != view {
            self.view = view;
            self.recompute_layout();
        }
    }

    /// Starts a new frame. The space around a game is black, and its own
    /// background is drawn first, so that the edge of the view can be seen.
    pub fn clear(&mut self) {
        self.backend.clear();
        self.backend.set_border(self.view.map(|_| wgpu::Color::BLACK));
        if let Some((w, h)) = self.view {
            self.fill_rect_px(Rect::new(0.0, 0.0, w as f32, h as f32), background());
        }
    }
}
