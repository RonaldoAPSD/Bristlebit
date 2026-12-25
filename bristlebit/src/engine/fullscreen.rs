// engine/fullscreen.rs — how big the window is while a game is played.
//
// Only games fill the screen. The editor's F11 is left free, and coming back
// to the editor from a game that filled the screen brings the window back.

use winit::dpi::PhysicalSize;
use winit::window::Fullscreen;

use super::Engine;
use crate::renderer::{Scaling, View, MIN_UI_SCALE};

/// How big a new window for `view` should be: `wanted` times, or less if the
/// screen has no room for that, but always at least once. A little of the
/// screen is kept free for the title bar and the taskbar. A game that fills its window
/// is then as big as there is room for (step 1-21), and one with whole numbers only as
/// many times as fit. On a screen of 1366 by 768 that was once, and very small.
fn window_size(view: View, wanted: u32, screen: Option<(u32, u32)>) -> (u32, u32) {
    let (w, h) = (f64::from(view.size.0), f64::from(view.size.1));
    let room = screen.map_or(f64::INFINITY, |(screen_w, screen_h)| {
        (f64::from(screen_w) / w).min(f64::from(screen_h) * 0.9 / h)
    });
    let times = room.min(f64::from(wanted)).max(1.0);
    let times = if view.scaling == Scaling::WholeNumbers { times.floor() } else { times };
    ((w * times).round() as u32, (h * times).round() as u32)
}

impl Engine {
    /// Makes the window as big as suits a game with this view (`window_size`). For a game that is started by itself: a preview from
    /// the editor stays in the editor's window.
    pub fn fit_window_to(&mut self, view: View) {
        let wanted = self.window.scale_factor().round().max(f64::from(MIN_UI_SCALE)) as u32;
        let screen = self.window.current_monitor().map(|m| (m.size().width, m.size().height));
        // Some systems do it at once, and others send `Resized` when it is done.
        let size = PhysicalSize::<u32>::from(window_size(view, wanted, screen));
        if self.window.request_inner_size(size).is_some() {
            self.renderer.try_handle_resize();
            (self.width, self.height) = (self.renderer.width, self.renderer.height);
        }
        self.center_window();
    }

    /// Once a frame: `toggle` when F11 was pressed.
    pub(super) fn update_fullscreen(&mut self, toggle: bool) {
        let full = self.window.fullscreen().is_some();
        let playing = self.state_stack.last().is_some_and(|top| top.view().is_some());
        let wanted = playing && (full != toggle);
        if wanted != full {
            self.window.set_fullscreen(wanted.then_some(Fullscreen::Borderless(None)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_window_is_as_big_as_wanted_if_the_screen_has_room() {
        let fill = View { size: (640, 360), scaling: Scaling::Fill };
        let whole = View { scaling: Scaling::WholeNumbers, ..fill };
        for view in [fill, whole] {
            assert_eq!(window_size(view, 2, Some((1920, 1080))), (1280, 720));
            assert_eq!(window_size(view, 4, Some((3840, 2160))), (2560, 1440));
            assert_eq!(window_size(view, 2, None), (1280, 720));
            let huge = View { size: (4000, 4000), ..view };
            assert_eq!(window_size(huge, 2, Some((1280, 720))), (4000, 4000), "at least once");
        }
        // The title bar needs room.
        assert_eq!(window_size(whole, 2, Some((1280, 720))), (640, 360));
        assert_eq!(window_size(fill, 2, Some((1280, 720))), (1152, 648));
        assert_eq!(window_size(fill, 2, Some((1366, 768))), (1229, 691));
    }
}
