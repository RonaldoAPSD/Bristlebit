// engine/fullscreen.rs — how big the window is while a game is played.
//
// Only games fill the screen. The editor's F11 is left free, and coming back
// to the editor from a game that filled the screen brings the window back.

use winit::dpi::PhysicalSize;
use winit::window::Fullscreen;

use super::Engine;
use crate::renderer::MIN_UI_SCALE;

/// How many times `view` a new window should be: `wanted`, or less if the
/// screen has no room for that, but always at least once. A little of the
/// screen is kept free for the title bar and the taskbar.
fn window_times(view: (u32, u32), wanted: u32, screen: Option<(u32, u32)>) -> u32 {
    let fits = |times: u32| {
        screen.is_none_or(|(w, h)| {
            view.0 * times <= w && u64::from(view.1 * times) * 10 <= u64::from(h) * 9
        })
    };
    (1..=wanted.max(1)).rev().find(|&times| fits(times)).unwrap_or(1)
}

impl Engine {
    /// Makes the window exactly as big as a game with this view, some whole
    /// number of times. For a game that is started by itself: a preview from
    /// the editor stays in the editor's window.
    pub fn fit_window_to(&mut self, view: (u32, u32)) {
        let wanted = self.window.scale_factor().round().max(f64::from(MIN_UI_SCALE)) as u32;
        let screen = self.window.current_monitor().map(|m| (m.size().width, m.size().height));
        let times = window_times(view, wanted, screen);
        // Some systems do it at once, and others send `Resized` when it is done.
        let size = PhysicalSize::new(view.0 * times, view.1 * times);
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
        let view = (640, 360);
        assert_eq!(window_times(view, 2, Some((1920, 1080))), 2);
        assert_eq!(window_times(view, 2, Some((1280, 720))), 1, "the title bar needs room");
        assert_eq!(window_times(view, 4, Some((3840, 2160))), 4);
        assert_eq!(window_times((4000, 4000), 2, Some((1280, 720))), 1, "never less than one");
        assert_eq!(window_times(view, 2, None), 2);
    }
}
