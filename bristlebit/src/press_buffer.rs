// press_buffer.rs — `PressBuffer`: what was pressed and let go, handed over step by
// step. Shared by the keyboard (input.rs), the mouse (mouse.rs) and the gamepads
// (gamepad.rs).
//
// The system tells about a press when it happens. The logic runs in steps of a
// sixtieth of a second. The two do not keep time with each other: between two steps
// a key can go down and up again, and at 144 frames a second most frames have no step
// at all. So nothing is acted on when it arrives. It waits in a line, and each step
// takes from the front of it what it can tell apart:
//
//   - A key that goes down in a step is down for all of it. That it came up again is
//     told in the next one. So a tap is always seen, also by someone who only asks
//     `is_held`, and a click always has a moment in which the button is down.
//   - The same key twice is two steps.
//   - Everything behind that waits too, so the order stays: Ctrl down, S, Ctrl up is
//     Ctrl+S, however quick.
//
// Nothing is lost and nothing counts twice, at any frame rate (R241; D1 in
// docs/bristlebit-refactor-plan.md was the first half of it). The one exception is on
// purpose: a press that no step has asked for in a while is forgotten (`decay`).
//
// LETTERS that are being typed go in one step together, up to the next key that does
// something else, such as Tab. Nobody asks whether they are held, and text that
// another program sends would take a second otherwise.

use std::collections::{HashSet, VecDeque};
use std::hash::Hash;

/// What a key is to someone who types.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// It does something: Tab, or a button of the mouse.
    Plain,
    /// It types a letter.
    Letter,
    /// It only changes what others do: Shift.
    Modifier,
}

#[derive(Debug, Clone, Copy)]
enum Event<K> {
    /// With how long it still waits for a step, in seconds.
    Down(K, Kind, f32),
    Up(K),
    /// The system says that a key which is held types again.
    Repeat(K, Kind),
}

/// See this file's header.
pub struct PressBuffer<K> {
    waiting: VecDeque<Event<K>>,
    /// What is down as the device says, also when no step has seen it yet.
    down: HashSet<K>,
    /// How many events have arrived, and how many of them steps have taken. Others
    /// use the numbers to keep something else in order with them: where the mouse
    /// was, or what was typed.
    arrived: u64,
    taken: u64,

    // What the current step sees, until the next one.
    held: HashSet<K>,
    consumed: HashSet<K>,
    just_released: HashSet<K>,
    repeating: HashSet<K>,
    /// The events of this step, in order.
    now: Vec<Event<K>>,
}

impl<K: Eq + Hash + Copy> PressBuffer<K> {
    pub fn new() -> Self {
        PressBuffer {
            waiting: VecDeque::new(),
            down: HashSet::new(),
            arrived: 0,
            taken: 0,
            held: HashSet::new(),
            consumed: HashSet::new(),
            just_released: HashSet::new(),
            repeating: HashSet::new(),
            now: Vec::new(),
        }
    }

    fn arrive(&mut self, event: Event<K>) {
        self.waiting.push_back(event);
        self.arrived += 1;
    }

    /// `window` is how long the press waits if no step comes (`decay`).
    pub fn handle_pressed(&mut self, key: K, kind: Kind, window: f32) {
        if self.down.insert(key) {
            self.arrive(Event::Down(key, kind, window));
        }
    }

    pub fn handle_released(&mut self, key: K) {
        if self.down.remove(&key) {
            self.arrive(Event::Up(key));
        }
    }

    /// A repeat is never a press: something that happens once for a press must not
    /// happen again while the key is held. One for a key that is not held is ignored.
    pub fn handle_repeat(&mut self, key: K, kind: Kind) {
        if self.down.contains(&key) {
            self.arrive(Event::Repeat(key, kind));
        }
    }

    /// Goes on to the next step, which sees what `fits` in it.
    ///
    /// `typing`: letters are text now. `until`: no event with that number or a later
    /// one, because something else comes before it.
    pub fn consume_step(&mut self, typing: bool, until: Option<u64>) {
        self.consumed.clear();
        self.just_released.clear();
        self.repeating.clear();
        self.now.clear();
        while let Some(event) = self.waiting.front().copied() {
            if until.is_some_and(|n| self.taken >= n) || !self.fits(event, typing) {
                break;
            }
            self.waiting.pop_front();
            self.taken += 1;
            self.now.push(event);
            match event {
                Event::Down(key, _, left) => {
                    self.held.insert(key);
                    if left > 0.0 {
                        self.consumed.insert(key);
                    }
                }
                Event::Up(key) => {
                    self.held.remove(&key);
                    self.just_released.insert(key);
                }
                Event::Repeat(key, _) => {
                    self.repeating.insert(key);
                }
            }
        }
    }

    /// Whether the step can tell `event` apart from what it has already.
    fn fits(&self, event: Event<K>, typing: bool) -> bool {
        let is_letter = |key: &K| {
            let same = |e: &Event<K>| matches!(e, Event::Down(k, Kind::Letter, _) if k == key);
            self.now.iter().any(same)
        };
        // A letter behind a key that does something belongs in the next step: it may
        // go in another field by then.
        let done = || {
            let does = |e: &Event<K>| {
                matches!(e, Event::Down(_, Kind::Plain, _) | Event::Repeat(_, Kind::Plain))
            };
            self.now.iter().any(does)
        };
        match event {
            Event::Down(_, Kind::Letter, _) | Event::Repeat(_, Kind::Letter) if typing => !done(),
            Event::Down(key, ..) => {
                !self.consumed.contains(&key) && !self.just_released.contains(&key)
            }
            Event::Up(key) => !self.consumed.contains(&key) || typing && is_letter(&key),
            Event::Repeat(key, _) => {
                !self.consumed.contains(&key) && !self.repeating.contains(&key)
            }
        }
    }

    /// Puts everything that came after the press of `key` back in the line, for the
    /// next step. For someone who opens a window with a key: what was pressed behind
    /// it is meant for the window.
    pub fn give_back_after(&mut self, key: K) {
        let is_it = |e: &Event<K>| matches!(e, Event::Down(k, ..) if *k == key);
        let Some(at) = self.now.iter().position(is_it) else { return };
        for event in self.now.drain(at + 1..).rev() {
            match event {
                Event::Down(key, ..) => {
                    self.held.remove(&key);
                    self.consumed.remove(&key);
                }
                Event::Up(key) => {
                    self.held.insert(key);
                    self.just_released.remove(&key);
                }
                Event::Repeat(key, _) => {
                    self.repeating.remove(&key);
                }
            }
            self.waiting.push_front(event);
            self.taken -= 1;
        }
    }

    /// Time in which no step came, such as while a level is loaded. A press that is
    /// too old by then is not acted on any more, but its key still counts as held.
    pub fn decay(&mut self, dt: f32) {
        for event in &mut self.waiting {
            if let Event::Down(_, _, left) = event {
                *left -= dt;
            }
        }
    }

    pub fn arrived(&self) -> u64 {
        self.arrived
    }
    pub fn taken(&self) -> u64 {
        self.taken
    }
    /// Whether something waits for the next step.
    pub fn is_waiting(&self) -> bool {
        !self.waiting.is_empty()
    }

    /// Whether the key is down in this step.
    pub fn is_held(&self, key: K) -> bool {
        self.held.contains(&key)
    }

    /// True in exactly one step for each press.
    pub fn just_pressed(&self, key: K) -> bool {
        self.consumed.contains(&key)
    }

    /// True in exactly one step after the key came up.
    pub fn just_released(&self, key: K) -> bool {
        self.just_released.contains(&key)
    }

    /// True in a step for which the system said that the key repeats.
    pub fn is_repeating(&self, key: K) -> bool {
        self.repeating.contains(&key)
    }

    /// Whether anything is down, or was and has not been told yet.
    pub fn any_held(&self) -> bool {
        !self.down.is_empty() || !self.waiting.is_empty()
    }

    pub fn iter_held(&self) -> impl Iterator<Item = &K> {
        self.held.iter()
    }

    /// The presses of this step, in no order.
    pub fn iter_consumed(&self) -> impl Iterator<Item = &K> {
        self.consumed.iter()
    }

    /// Which of the presses of this step it was, from 0.
    pub fn place_of(&self, key: K) -> Option<usize> {
        self.now.iter().position(|e| matches!(e, Event::Down(k, ..) if *k == key))
    }

    /// Forgets every key that `keep` says no to. 7B-4, R25: a gamepad that is
    /// unplugged never says that its buttons came up.
    pub fn retain(&mut self, keep: impl Fn(&K) -> bool) {
        let kept = |event: &Event<K>| match event {
            Event::Down(key, ..) | Event::Up(key) | Event::Repeat(key, _) => keep(key),
        };
        let before = self.waiting.len();
        self.waiting.retain(&kept);
        // The numbers of what is left stay right for whoever compares them.
        self.taken += (before - self.waiting.len()) as u64;
        self.now.retain(kept);
        for set in [
            &mut self.down,
            &mut self.held,
            &mut self.consumed,
            &mut self.just_released,
            &mut self.repeating,
        ] {
            set.retain(&keep);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const WINDOW: f32 = 0.12;

    fn press(buf: &mut PressBuffer<char>, keys: &str) {
        keys.chars().for_each(|k| buf.handle_pressed(k, Kind::Plain, WINDOW));
    }
    fn step(buf: &mut PressBuffer<char>) {
        buf.consume_step(false, None);
    }

    #[test]
    fn consumed_once_even_across_multiple_steps_in_one_frame() {
        let mut buf = PressBuffer::new();
        press(&mut buf, "a");
        step(&mut buf);
        assert!(buf.just_pressed('a'));
        step(&mut buf);
        assert!(!buf.just_pressed('a'), "a second step must not see the same press again");
        assert!(buf.is_held('a'));
    }

    #[test]
    fn a_press_expires_when_no_step_comes_and_the_key_is_still_held() {
        let mut buf = PressBuffer::new();
        press(&mut buf, "a");
        buf.decay(1.0 / 240.0);
        step(&mut buf);
        assert!(buf.just_pressed('a'), "a press must survive a frame that ran zero steps");
        press(&mut buf, "b");
        buf.decay(WINDOW + 0.01);
        step(&mut buf);
        assert!(!buf.just_pressed('b') && buf.is_held('b'));
    }

    /// R241: down for one step, and up in the next.
    #[test]
    fn r241_a_tap_shorter_than_a_step_is_held_for_one() {
        let mut buf = PressBuffer::new();
        press(&mut buf, "a");
        buf.handle_released('a');
        step(&mut buf);
        assert!(buf.just_pressed('a') && buf.is_held('a') && !buf.just_released('a'));
        assert!(buf.any_held(), "there is something left to tell");
        step(&mut buf);
        assert!(!buf.just_pressed('a') && !buf.is_held('a') && buf.just_released('a'));
        step(&mut buf);
        assert!(!buf.just_released('a') && !buf.any_held());
    }

    #[test]
    fn r241_two_taps_are_two_presses_and_the_order_stays() {
        let mut buf = PressBuffer::new();
        // Ctrl+S, and S again without it.
        press(&mut buf, "cs");
        buf.handle_released('s');
        buf.handle_released('c');
        press(&mut buf, "s");
        buf.handle_released('s');
        let mut seen = Vec::new();
        for _ in 0..6 {
            step(&mut buf);
            if buf.just_pressed('s') {
                seen.push(buf.is_held('c'));
            }
        }
        assert_eq!(seen, [true, false]);
    }

    #[test]
    fn repeat_never_sets_just_pressed_and_lasts_one_step() {
        let mut buf = PressBuffer::new();
        buf.handle_repeat('a', Kind::Plain);
        step(&mut buf);
        assert!(!buf.is_repeating('a'), "a repeat for a key that is not held is no hold");
        press(&mut buf, "a");
        buf.handle_repeat('a', Kind::Plain);
        buf.handle_repeat('a', Kind::Plain);
        let mut seen = Vec::new();
        for _ in 0..4 {
            step(&mut buf);
            seen.push((buf.just_pressed('a'), buf.is_repeating('a')));
        }
        assert_eq!(seen, [(true, false), (false, true), (false, true), (false, false)]);
    }

    #[test]
    fn letters_that_are_typed_share_a_step_up_to_the_next_key_that_does_something() {
        let mut buf = PressBuffer::new();
        for (key, kind) in [
            ('h', Kind::Letter),
            ('e', Kind::Letter),
            ('e', Kind::Letter),
            ('\t', Kind::Plain),
            ('x', Kind::Letter),
        ] {
            buf.handle_pressed(key, kind, WINDOW);
            buf.handle_released(key);
        }
        buf.consume_step(true, None);
        assert_eq!(buf.taken(), 7, "h, e, e and Tab going down");
        assert!(buf.just_pressed('\t') && !buf.just_pressed('x'));
        buf.consume_step(true, None);
        assert!(buf.just_pressed('x'));
        assert_eq!(buf.taken(), buf.arrived());
    }

    #[test]
    fn what_came_after_a_key_can_wait_for_the_next_step() {
        let mut buf = PressBuffer::new();
        press(&mut buf, "x");
        step(&mut buf);
        press(&mut buf, "nr");
        buf.handle_released('x');
        step(&mut buf);
        assert_eq!((buf.place_of('n'), buf.place_of('r')), (Some(0), Some(1)));
        buf.give_back_after('n');
        assert!(buf.just_pressed('n') && !buf.just_pressed('r') && !buf.is_held('r'));
        assert!(buf.is_held('x') && !buf.just_released('x'));
        step(&mut buf);
        assert!(buf.just_pressed('r') && !buf.just_pressed('n') && buf.just_released('x'));
    }
}
