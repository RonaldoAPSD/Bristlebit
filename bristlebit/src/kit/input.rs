// kit/input.rs — what the player did since the last frame, as the kit sees it.
//
// The game logic may run several times for one drawn frame, or not at all, and
// parts are placed while drawing. So presses are collected here by `gather` and
// handed over with the next frame (`KitState::begin`). Nothing is lost, and
// nothing counts twice.

use crate::gamepad::{GamepadButton, GamepadState};
use crate::input::{InputManager, Key};
use crate::mouse::MouseState;
use crate::renderer::UiSpace;

/// A key that means something to a part. Letters come as text instead.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum KitKey {
    Up,
    Down,
    Left,
    Right,
    Home,
    End,
    PageUp,
    PageDown,
    /// Tab, or the right shoulder button.
    Next,
    /// Shift+Tab, or the left shoulder button.
    Previous,
    /// Enter, or the bottom face button.
    Confirm,
    Space,
    /// Escape, or the right face button.
    Cancel,
    Backspace,
    Delete,
    SelectAll,
    Copy,
    Cut,
    Paste,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyPress {
    pub key: KitKey,
    pub shift: bool,
    pub ctrl: bool,
}

/// See this file's header.
#[derive(Debug, Clone, Default)]
pub struct KitInput {
    /// Where the mouse is, in the kit's units. `None` when it is somewhere
    /// that is not the kit's to react to.
    pub mouse: Option<(f32, f32)>,
    pub down: bool,
    pub pressed: bool,
    pub released: bool,
    pub right_pressed: bool,
    pub double: bool,
    /// Lines, up is positive.
    pub wheel: f32,
    pub keys: Vec<KeyPress>,
    /// Letters typed.
    pub text: String,
    /// Whether Ctrl was down when the mouse was pressed, for picking several.
    pub ctrl: bool,
    pub shift: bool,
    /// What was on the clipboard when Paste was pressed. The host fills it in:
    /// the kit does not know the system.
    pub clipboard: Option<String>,
    /// Seconds since the program started.
    pub time: f32,
    last_press: Option<(f32, (f32, f32))>,
}

/// Two clicks this close together are a double click.
const DOUBLE_CLICK: f32 = 0.4;

const KEYS: [(Key, KitKey); 14] = [
    (Key::Up, KitKey::Up),
    (Key::Down, KitKey::Down),
    (Key::Left, KitKey::Left),
    (Key::Right, KitKey::Right),
    (Key::Home, KitKey::Home),
    (Key::End, KitKey::End),
    (Key::PageUp, KitKey::PageUp),
    (Key::PageDown, KitKey::PageDown),
    (Key::Tab, KitKey::Next),
    (Key::Enter, KitKey::Confirm),
    (Key::Space, KitKey::Space),
    (Key::Escape, KitKey::Cancel),
    (Key::Backspace, KitKey::Backspace),
    (Key::Delete, KitKey::Delete),
];
const WITH_CTRL: [(Key, KitKey); 4] = [
    (Key::A, KitKey::SelectAll),
    (Key::C, KitKey::Copy),
    (Key::X, KitKey::Cut),
    (Key::V, KitKey::Paste),
];
const BUTTONS: [(GamepadButton, KitKey); 8] = [
    (GamepadButton::DPadUp, KitKey::Up),
    (GamepadButton::DPadDown, KitKey::Down),
    (GamepadButton::DPadLeft, KitKey::Left),
    (GamepadButton::DPadRight, KitKey::Right),
    (GamepadButton::South, KitKey::Confirm),
    (GamepadButton::East, KitKey::Cancel),
    (GamepadButton::LeftTrigger, KitKey::Previous),
    (GamepadButton::RightTrigger, KitKey::Next),
];

impl KitInput {
    /// Adds what happened in one step. `takes_text` is whether a part is being
    /// typed in: only then are the letters taken, since they may be shortcuts.
    pub fn gather(
        &mut self,
        input: &mut InputManager,
        mouse: &MouseState,
        space: UiSpace,
        takes_text: bool,
        step: f32,
    ) {
        self.time += step;
        self.ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        self.shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);
        self.point(mouse, space);
        let (ctrl, shift) = (self.ctrl, self.shift);
        let hit = |k: Key| input.just_pressed(k) || input.is_repeating(k);
        for (key, means) in KEYS {
            if hit(key) {
                let back = means == KitKey::Next && shift;
                let key = if back { KitKey::Previous } else { means };
                self.keys.push(KeyPress { key, shift, ctrl });
            }
        }
        if ctrl {
            for (key, means) in WITH_CTRL {
                if hit(key) {
                    self.keys.push(KeyPress { key: means, shift, ctrl });
                }
            }
        }
        if takes_text {
            input.begin_text_capture();
            self.text.extend(input.take_text().chars().filter(|c| !c.is_control()));
        }
    }

    /// Adds the buttons of every gamepad, which move the focus and press.
    pub fn gather_gamepad(&mut self, gamepad: &GamepadState) {
        self.gather_buttons(|button| gamepad.just_pressed_any(button));
    }
    pub(super) fn gather_buttons(&mut self, pressed: impl Fn(GamepadButton) -> bool) {
        for (button, key) in BUTTONS {
            if pressed(button) {
                self.keys.push(KeyPress { key, shift: false, ctrl: false });
            }
        }
    }

    fn point(&mut self, mouse: &MouseState, space: UiSpace) {
        let at = space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        self.mouse = mouse.in_bounds.then_some(at);
        let was_down = std::mem::replace(&mut self.down, mouse.left_held());
        if mouse.left_just_pressed() {
            let near = |(x, y): (f32, f32)| (x - at.0).abs() < 4.0 && (y - at.1).abs() < 4.0;
            self.double = self
                .last_press
                .is_some_and(|(when, place)| self.time - when < DOUBLE_CLICK && near(place));
            self.last_press = (!self.double).then_some((self.time, at));
            self.pressed = true;
        }
        // Not `left_just_released`: that is gone after one frame, and a frame
        // may have no step in it to see it.
        self.released |= !self.down && (was_down || mouse.left_just_pressed());
        self.right_pressed |= mouse.right_just_pressed();
        self.wheel += mouse.wheel_y;
    }

    /// The presses so far, leaving only what lasts: where the mouse is, what
    /// is held down, and the time.
    pub(super) fn take(&mut self) -> KitInput {
        let rest = KitInput {
            mouse: self.mouse,
            down: self.down,
            time: self.time,
            ctrl: self.ctrl,
            shift: self.shift,
            last_press: self.last_press,
            ..KitInput::default()
        };
        std::mem::replace(self, rest)
    }

    /// Whether `key` was pressed. It is used up, so that nobody else reacts.
    pub fn take_key(&mut self, key: KitKey) -> bool {
        match self.keys.iter().position(|k| k.key == key) {
            Some(i) => {
                self.keys.remove(i);
                true
            }
            None => false,
        }
    }
}
