// renderer/view.rs — drawing a game at its own size, whatever the window's.
//
// Until step 1-8 a game was drawn like the editor: a bigger window showed more
// of the world. Now a project has a view size, such as 640 by 360 pixels, and
// everyone who plays it sees that much. `compute_view_layout` (geometry.rs)
// decides how big the picture is and where in the window it goes.
//
// A frame of a game has two halves (step 1-21). First comes the world. When the picture
// is not a whole number of times bigger than the view, it is drawn at the next whole
// number in a picture of its own and shrunk from there, so that all its pixels look
// the same size and nothing shimmers when the camera moves. Then, after
// `begin_text`, come the HUD, menus and dialogue. They are drawn straight on the
// window, at its own pixels, and stay sharp.

use serde::{Deserialize, Serialize};

use super::Renderer;

/// How big a game is drawn: `scaling` in Project Settings.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Scaling {
    /// As big as fits.
    #[default]
    Fill,
    /// Two times, three times, and never anything between.
    WholeNumbers,
}

/// What a game shows: how many of its own pixels, and how they fill the window.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct View {
    pub size: (u32, u32),
    pub scaling: Scaling,
}

impl Renderer {
    /// Draws for a game with this view, or, with `None`, for
    /// a screen that is as big as the window.
    pub fn set_view(&mut self, view: Option<View>) {
        if self.view != view {
            self.view = view;
            self.recompute_layout();
        }
    }

    /// Starts a new frame. All of the window has the background colour, so what is
    /// left over around a game looks like what lies outside its levels.
    pub fn clear(&mut self) {
        self.backend.clear();
    }

    /// The world is drawn, and what comes now is to be read.
    pub fn begin_text(&mut self) {
        self.backend.begin_text(self.detail.is_some());
    }

    /// How many pixels one of ours is where it is drawn first: in the window, or for the
    /// world in the picture that is shrunk afterwards.
    pub(super) fn grid(&self) -> f32 {
        match self.detail {
            Some(times) if !self.backend.draws_text() => times as f32,
            _ => self.scale,
        }
    }

    /// How many pixels of the window one pixel of ours is. Text that is made this many
    /// times bigger is as sharp as the window can show it.
    pub fn picture_scale(&self) -> f32 {
        self.scale
    }
}
