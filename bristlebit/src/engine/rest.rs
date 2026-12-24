// engine/rest.rs — `Rest`: not drawing while there is nothing new to draw.
//
// A game moves all the time, so it is drawn for every frame of the screen. An
// editor mostly waits. Drawing the same picture 60 times a second keeps the
// graphics card awake for nothing, and a laptop warm.
//
// A state says it is still with `GameState::is_still`. Then a frame is drawn
// only after something happened: a key, the mouse, the window being resized or
// uncovered. The last picture stays on the screen meanwhile. Steps of the logic
// go on, so a state notices what changes by itself and stops being still.

use std::time::Duration;

/// Frames drawn after the last thing that happened. The UI kit may be one
/// frame behind (kit/mod.rs), and what a step changes shows one later.
const AFTER: u8 = 3;
/// How long to wait for something to happen before looking at the state again.
const NAP: Duration = Duration::from_millis(50);

#[derive(Debug)]
pub(super) struct Rest {
    left: u8,
}

impl Rest {
    pub(super) fn new() -> Self {
        Rest { left: AFTER }
    }

    /// Whether to draw this frame. `stirred` is whether anything happened, or
    /// is still going on.
    pub(super) fn draws(&mut self, stirred: bool) -> bool {
        if stirred {
            self.left = AFTER;
        }
        let draws = self.left > 0;
        self.left = self.left.saturating_sub(1);
        draws
    }

    /// How long to wait for events. Not at all while frames are drawn: the
    /// screen sets the pace then.
    pub(super) fn nap(&self) -> Duration {
        if self.left > 0 {
            Duration::ZERO
        } else {
            NAP
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_still_state_is_drawn_a_few_times_more_and_then_not_at_all() {
        let mut rest = Rest::new();
        assert_eq!(rest.nap(), Duration::ZERO);
        let drawn = (0..100).filter(|_| rest.draws(false)).count();
        assert_eq!(drawn, AFTER as usize);
        assert!(rest.nap() > Duration::ZERO, "it waits, and does not run in circles");
        // One key press.
        assert!(rest.draws(true));
        assert_eq!((0..100).filter(|_| rest.draws(false)).count(), AFTER as usize - 1);
        // Something that moves.
        assert_eq!((0..100).filter(|_| rest.draws(true)).count(), 100);
    }
}
