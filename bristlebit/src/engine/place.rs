// engine/place.rs — where the window is on the screen (R252).
//
// The system put it wherever it liked, and at a fixed size: on a laptop its lower edge
// and once its close button were off the screen. Now a new window is as big as fits,
// in the middle, and the editor's comes back where it was left (`WindowPlace`).
//
// winit does not say how much of a screen the taskbar takes, so a strip as high as
// that of Windows is kept free at the bottom.

use serde::{Deserialize, Serialize};
use winit::dpi::{PhysicalPosition, PhysicalSize};

use super::Engine;

/// The taskbar and the title bar of a window, at 100%.
const TASKBAR: f64 = 48.0;
const TITLE_BAR: f64 = 32.0;

/// A rectangle on the desktop, in pixels: x, y, width, height.
type Area = (i32, i32, u32, u32);

/// Where the window was when the program ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct WindowPlace {
    pub maximized: bool,
    /// Its corner, and the size of its inside. While it is maximized, those from before.
    pub x: i32,
    pub y: i32,
    pub w: u32,
    pub h: u32,
}

/// What a window can have of a screen: without the taskbar.
fn room(screen: Area, scale: f64) -> Area {
    let (x, y, w, h) = screen;
    (x, y, w, h.saturating_sub((TASKBAR * scale) as u32))
}

/// The inside of a new window, that would like to be `wanted` big: no more than there
/// is room for below a title bar.
pub(super) fn size_for(wanted: (u32, u32), screen: Area, scale: f64) -> (u32, u32) {
    let (_, _, w, h) = room(screen, scale);
    let h = h.saturating_sub((TITLE_BAR * scale) as u32);
    (wanted.0.min(w).max(1), wanted.1.min(h).max(1))
}

/// The corner that puts a window of this size, frame and all, in the middle of the
/// screen. One that is too big keeps its title bar on it.
fn middle(outer: (u32, u32), screen: Area, scale: f64) -> (i32, i32) {
    let (x, y, w, h) = room(screen, scale);
    let half = |room: u32, size: u32| (room.saturating_sub(size) / 2) as i32;
    (x + half(w, outer.0), y + half(h, outer.1))
}

/// Whether somebody could take hold of the title bar there: a screen that was
/// connected then may be gone.
fn can_be_reached(place: WindowPlace, screens: &[Area]) -> bool {
    /// How much of the title bar has to be on a screen.
    const ENOUGH: i32 = 100;
    screens.iter().any(|&(x, y, w, h)| {
        let (right, bottom) = (x + w as i32, y + h as i32);
        let across = right.min(place.x + place.w as i32) - x.max(place.x);
        across >= ENOUGH && place.y >= y - 8 && place.y + ENOUGH <= bottom
    })
}

fn area(monitor: &winit::monitor::MonitorHandle) -> Area {
    let (at, size) = (monitor.position(), monitor.size());
    (at.x, at.y, size.width, size.height)
}

pub(super) fn area_of(monitor: Option<winit::monitor::MonitorHandle>) -> Option<(Area, f64)> {
    monitor.filter(|m| m.size().height > 0).map(|m| (area(&m), m.scale_factor()))
}

impl Engine {
    /// Puts the window in the middle of its screen. Some systems do not let a program
    /// do that, and then it stays where it is.
    pub fn center_window(&self) {
        let Some((screen, scale)) = area_of(self.window.current_monitor()) else { return };
        let outer = self.window.outer_size();
        let (x, y) = middle((outer.width, outer.height), screen, scale);
        self.window.set_outer_position(PhysicalPosition::new(x, y));
    }

    /// Puts the window where it was left, if that is still on a screen.
    pub fn put_window(&self, place: WindowPlace) {
        let screens: Vec<Area> = self.window.available_monitors().map(|m| area(&m)).collect();
        if can_be_reached(place, &screens) {
            let _ = self.window.request_inner_size(PhysicalSize::new(place.w, place.h));
            self.window.set_outer_position(PhysicalPosition::new(place.x, place.y));
        }
        // Whatever the place: it is maximized on a screen that is there.
        self.window.set_maximized(place.maximized);
    }

    /// Where the window is, for the next time. `before` is what was remembered: a
    /// maximized window does not say how big it would be otherwise. `None` while it is
    /// minimized or fills the screen as a game does.
    pub fn window_place(&self, before: Option<WindowPlace>) -> Option<WindowPlace> {
        let (at, size) = (self.window.outer_position().ok()?, self.window.inner_size());
        if size.width == 0 || size.height == 0 || self.window.fullscreen().is_some() {
            return None;
        }
        if self.window.is_minimized() == Some(true) {
            return None;
        }
        let now = WindowPlace { maximized: false, x: at.x, y: at.y, w: size.width, h: size.height };
        Some(match self.window.is_maximized() {
            true => WindowPlace { maximized: true, ..before.unwrap_or(now) },
            false => now,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The laptop of the playtest: 1440 by 900 at 100%.
    const LAPTOP: Area = (0, 0, 1440, 900);

    #[test]
    fn r252_a_new_window_fits_on_the_screen_with_its_edges() {
        for (wanted, scale) in [((1280, 768), 1.0), ((2560, 1536), 1.0), ((1280, 768), 1.5)] {
            let (w, h) = size_for(wanted, LAPTOP, scale);
            // With a frame around it, as Windows draws one.
            let outer = (w + 2, h + (31.0 * scale) as u32);
            let (x, y) = middle(outer, LAPTOP, scale);
            assert!(x >= 0 && y >= 0, "{x},{y}");
            assert!(x + outer.0 as i32 <= 1442 && y + outer.1 as i32 <= 900, "{x},{y} {outer:?}");
        }
        assert_eq!(size_for((1280, 768), LAPTOP, 1.0), (1280, 768), "it is not made smaller");
        assert_eq!(size_for((640, 384), (0, 0, 0, 0), 1.0), (1, 1));
        // On a second screen, at the left of the first.
        assert_eq!(middle((1000, 852), (-1440, 0, 1440, 900), 1.0), (-1220, 0));
    }

    #[test]
    fn r252_a_place_that_is_on_no_screen_any_more_is_not_used() {
        let at = |x, y| WindowPlace { maximized: false, x, y, w: 1000, h: 700 };
        assert!(can_be_reached(at(100, 50), &[LAPTOP]));
        assert!(can_be_reached(at(-8, -8), &[LAPTOP]), "the frame of a window at the edge");
        assert!(can_be_reached(at(1300, 100), &[LAPTOP]), "half outside, as somebody put it");
        assert!(!can_be_reached(at(1500, 100), &[LAPTOP]), "the other screen is gone");
        assert!(can_be_reached(at(1500, 100), &[LAPTOP, (1440, 0, 1920, 1080)]));
        assert!(!can_be_reached(at(100, 880), &[LAPTOP]), "no title bar to take hold of");
        assert!(!can_be_reached(at(100, -300), &[LAPTOP]));
    }
}
