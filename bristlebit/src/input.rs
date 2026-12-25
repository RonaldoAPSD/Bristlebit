// input.rs — Keyboard input system, backend-agnostic.

use serde::{Deserialize, Serialize};
use std::collections::{BTreeSet, VecDeque};
use winit::keyboard::{KeyCode, PhysicalKey};

use crate::press_buffer::{Kind, PressBuffer};
use bristlebit_sim::command::InputSnapshot;

/// How long a press waits for a step, when none comes: while a level is loaded, say.
/// After that it is too old to be acted on. While steps go on nothing gets old,
/// see `press_buffer.rs`.
pub const INPUT_BUFFER_WINDOW: f32 = 0.12;

/// A backend-agnostic representation of a keyboard key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Key {
    A,
    B,
    C,
    D,
    E,
    F,
    G,
    H,
    I,
    J,
    K,
    L,
    M,
    N,
    O,
    P,
    Q,
    R,
    S,
    T,
    U,
    V,
    W,
    X,
    Y,
    Z,
    Key0,
    Key1,
    Key2,
    Key3,
    Key4,
    Key5,
    Key6,
    Key7,
    Key8,
    Key9,
    F1,
    F2,
    F3,
    F4,
    F5,
    F6,
    F7,
    F8,
    F9,
    F10,
    F11,
    F12,
    Left,
    Right,
    Up,
    Down,
    Escape,
    Space,
    Enter,
    Backspace,
    Tab,
    Delete,
    Insert,
    Home,
    End,
    PageUp,
    PageDown,
    LeftShift,
    RightShift,
    LeftCtrl,
    RightCtrl,
    LeftAlt,
    RightAlt,
    Semicolon,
    Apostrophe,
    Comma,
    Period,
    Slash,
    Backslash,
    LeftBracket,
    RightBracket,
    Minus,
    Equals,
    Backquote,
}

impl Key {
    pub fn from_winit(wkey: PhysicalKey) -> Option<Self> {
        let code = match wkey {
            PhysicalKey::Code(c) => c,
            _ => return None,
        };

        Some(match code {
            KeyCode::KeyA => Key::A,
            KeyCode::KeyB => Key::B,
            KeyCode::KeyC => Key::C,
            KeyCode::KeyD => Key::D,
            KeyCode::KeyE => Key::E,
            KeyCode::KeyF => Key::F,
            KeyCode::KeyG => Key::G,
            KeyCode::KeyH => Key::H,
            KeyCode::KeyI => Key::I,
            KeyCode::KeyJ => Key::J,
            KeyCode::KeyK => Key::K,
            KeyCode::KeyL => Key::L,
            KeyCode::KeyM => Key::M,
            KeyCode::KeyN => Key::N,
            KeyCode::KeyO => Key::O,
            KeyCode::KeyP => Key::P,
            KeyCode::KeyQ => Key::Q,
            KeyCode::KeyR => Key::R,
            KeyCode::KeyS => Key::S,
            KeyCode::KeyT => Key::T,
            KeyCode::KeyU => Key::U,
            KeyCode::KeyV => Key::V,
            KeyCode::KeyW => Key::W,
            KeyCode::KeyX => Key::X,
            KeyCode::KeyY => Key::Y,
            KeyCode::KeyZ => Key::Z,

            KeyCode::Digit0 => Key::Key0,
            KeyCode::Digit1 => Key::Key1,
            KeyCode::Digit2 => Key::Key2,
            KeyCode::Digit3 => Key::Key3,
            KeyCode::Digit4 => Key::Key4,
            KeyCode::Digit5 => Key::Key5,
            KeyCode::Digit6 => Key::Key6,
            KeyCode::Digit7 => Key::Key7,
            KeyCode::Digit8 => Key::Key8,
            KeyCode::Digit9 => Key::Key9,

            KeyCode::F1 => Key::F1,
            KeyCode::F2 => Key::F2,
            KeyCode::F3 => Key::F3,
            KeyCode::F4 => Key::F4,
            KeyCode::F5 => Key::F5,
            KeyCode::F6 => Key::F6,
            KeyCode::F7 => Key::F7,
            KeyCode::F8 => Key::F8,
            KeyCode::F9 => Key::F9,
            KeyCode::F10 => Key::F10,
            KeyCode::F11 => Key::F11,
            KeyCode::F12 => Key::F12,

            KeyCode::ArrowLeft => Key::Left,
            KeyCode::ArrowRight => Key::Right,
            KeyCode::ArrowUp => Key::Up,
            KeyCode::ArrowDown => Key::Down,
            KeyCode::Escape => Key::Escape,
            KeyCode::Space => Key::Space,
            KeyCode::Enter => Key::Enter,
            KeyCode::Backspace => Key::Backspace,
            KeyCode::Tab => Key::Tab,
            KeyCode::Delete => Key::Delete,
            KeyCode::Insert => Key::Insert,
            KeyCode::Home => Key::Home,
            KeyCode::End => Key::End,
            KeyCode::PageUp => Key::PageUp,
            KeyCode::PageDown => Key::PageDown,

            KeyCode::ShiftLeft => Key::LeftShift,
            KeyCode::ShiftRight => Key::RightShift,
            KeyCode::ControlLeft => Key::LeftCtrl,
            KeyCode::ControlRight => Key::RightCtrl,
            KeyCode::AltLeft => Key::LeftAlt,
            KeyCode::AltRight => Key::RightAlt,

            KeyCode::Semicolon => Key::Semicolon,
            KeyCode::Quote => Key::Apostrophe,
            KeyCode::Comma => Key::Comma,
            KeyCode::Period => Key::Period,
            KeyCode::Slash => Key::Slash,
            KeyCode::Backslash => Key::Backslash,
            KeyCode::BracketLeft => Key::LeftBracket,
            KeyCode::BracketRight => Key::RightBracket,
            KeyCode::Minus => Key::Minus,
            KeyCode::Equal => Key::Equals,
            KeyCode::Backquote => Key::Backquote,

            _ => return None,
        })
    }

    /// Text a focused widget's `InputManager::text_buffer` should receive
    /// for this *logical* key press (`winit::keyboard::Key` — a different
    /// type from this enum's own physical-key `from_winit` above) — called
    /// from `Engine::poll_events`.
    ///
    /// R44 (docs/bristlebit-master-plan.md §5.1, 7A-11): winit classifies
    /// Space as `Key::Named(NamedKey::Space)`, not `Key::Character(" ")`
    /// the way every other printable key comes through — `poll_events`
    /// used to match only `Key::Character`, so a Space press was silently
    /// dropped before it ever reached `text_buffer`. Every `take_text()`
    /// consumer (the script editor, palette editor, palette search, graph
    /// param field) inherited the same gap: none of them could type a
    /// space, which makes writing actual Rhai source in the built-in
    /// script editor impossible (found live during the Phase 7A gate's
    /// manual regression pass, not caught by R11/R12's own 7A-2 tests
    /// since neither exercised Space specifically). Unit-testable by
    /// constructing a `winit::keyboard::Key` directly, no live event loop
    /// needed — same reasoning as `from_winit` above.
    ///
    /// R246: text that Windows sends as characters and not as keys, as dictation, the
    /// touch keyboard and text expanders do, has no logical key at all. `text` is
    /// what winit says the press types, and only counts then.
    pub fn typed_text(key: &winit::keyboard::Key, text: Option<&str>) -> String {
        match key {
            winit::keyboard::Key::Unidentified(_) => {
                text.unwrap_or_default().chars().filter(|ch| !ch.is_control()).collect()
            }
            winit::keyboard::Key::Character(text) => {
                text.chars().filter(|ch| !ch.is_control()).collect()
            }
            winit::keyboard::Key::Named(winit::keyboard::NamedKey::Space) => " ".to_string(),
            _ => String::new(),
        }
    }
}

/// What `key` is to someone who types, when it types `text`.
fn kind_of(key: Key, text: &str) -> Kind {
    use Key::*;
    match key {
        LeftShift | RightShift | LeftCtrl | RightCtrl | LeftAlt | RightAlt => Kind::Modifier,
        _ if text.chars().any(|c| !c.is_control()) => Kind::Letter,
        _ => Kind::Plain,
    }
}

/// Tracks keyboard state across frames: held, just-pressed, and just-released.
pub struct InputManager {
    /// Held/pending/consumed/just-released/repeat bookkeeping — extracted
    /// (7B-4, docs/bristlebit-master-plan.md §5.2) into `PressBuffer` since
    /// `MouseState` and `GamepadState` carried byte-for-byte copies of the
    /// same five fields and methods; see that type's module doc for why.
    buffer: PressBuffer<Key>,

    /// The letters of this step. Those that arrive wait in `texts`, so that they
    /// stay in order with the keys.
    pub text_buffer: String,
    /// What was typed and no step has seen, with how many key events came before it
    /// (`PressBuffer::arrived`), and the same for what this step has.
    texts: VecDeque<(u64, String)>,
    texts_now: Vec<(u64, String)>,
    /// Whether the last step wanted the letters.
    is_typing: bool,

    /// R12 (7A-2, docs/bristlebit-master-plan.md): set by `begin_text_capture`
    /// when some focused widget wants this step's `text_buffer` — checked
    /// (and reset) by `finish_text_capture`. Without this,
    /// `text_buffer` had exactly one consumer (`take_text`, called only
    /// from the level editor's modal text prompt) while several OTHER
    /// editor surfaces (script editor, palette editor, palette search,
    /// graph param fields) typed via the older `key_to_char`/`just_pressed`
    /// path and never touched `text_buffer` at all — so every keystroke
    /// typed anywhere else silently piled up here, unconsumed, until
    /// whenever a prompt next opened, which then received the entire
    /// backlog in one `take_text()` call. Now: no consumer since the last
    /// check means the buffer is wiped before it can carry over to a
    /// later, unrelated one.
    ///
    /// `finish_text_capture` is called after every tick (`sim::step`), and only
    /// then. Not after a frame without a tick, which is ordinary on any display
    /// faster than 60Hz: nothing could have renewed the request, and what was just
    /// typed would be gone (R55). And not once for a frame with several, as an
    /// editor that rests has: the N that opens Rename in the first tick was still
    /// there in the second, and became the name (R240).
    text_capture_requested: bool,

    /// The user went to another window. `left_window` says so in one step.
    leaving: bool,
    left: bool,
    /// And back again.
    coming_back: bool,
    came_back: bool,

    /// Set to true when the window is closed or a quit signal is received.
    pub quit_requested: bool,
}

impl InputManager {
    /// Create a fresh InputManager with no keys pressed.
    pub fn new() -> Self {
        InputManager {
            buffer: PressBuffer::new(),
            text_buffer: String::new(),
            texts: VecDeque::new(),
            texts_now: Vec::new(),
            is_typing: false,
            text_capture_requested: false,
            leaving: false,
            left: false,
            coming_back: false,
            came_back: false,
            quit_requested: false,
        }
    }

    /// Goes on to the next step: what it sees is what has happened since the last
    /// one, as far as it can be told apart (`press_buffer.rs`).
    ///
    /// Call once per simulation step, before running game/script update code.
    pub fn consume_step(&mut self) {
        self.left = std::mem::take(&mut self.leaving);
        self.came_back = std::mem::take(&mut self.coming_back);
        self.buffer.consume_step(self.is_typing, None);
        self.texts_now.clear();
        while self.texts.front().is_some_and(|(at, _)| *at <= self.buffer.taken()) {
            let Some(text) = self.texts.pop_front() else { break };
            self.text_buffer.push_str(&text.1);
            self.texts_now.push(text);
        }
    }

    /// `key` opened something. The keys and letters behind it in this step are for
    /// that, and come in the next one (R240).
    pub fn give_back_after(&mut self, key: Key) {
        self.buffer.give_back_after(key);
        while self.texts_now.last().is_some_and(|(at, _)| *at > self.buffer.taken()) {
            let Some(text) = self.texts_now.pop() else { break };
            let left = self.text_buffer.strip_suffix(text.1.as_str()).map(str::len);
            self.text_buffer.truncate(left.unwrap_or(self.text_buffer.len()));
            self.texts.push_front(text);
        }
    }
    /// Which of the presses of this step it was, from 0.
    pub fn place_of(&self, key: Key) -> Option<usize> {
        self.buffer.place_of(key)
    }

    /// The window has the keyboard again.
    pub fn handle_coming_back(&mut self) {
        self.coming_back = true;
    }
    /// Whether that happened since the last step. Other programs may have changed
    /// files meanwhile.
    pub fn came_back(&self) -> bool {
        self.came_back
    }

    /// The window lost the keyboard. The system lets go of every key then, so
    /// Alt+Tab looks like a tap on Alt.
    pub fn handle_leaving(&mut self) {
        self.leaving = true;
    }
    /// Whether that happened since the last step.
    pub fn left_window(&self) -> bool {
        self.left
    }
    /// The keys that were pressed in this step.
    pub fn all_just_pressed(&self) -> impl Iterator<Item = Key> + '_ {
        self.buffer.iter_consumed().copied()
    }

    /// Age out buffered presses that no simulation step claimed in time.
    /// Call once per frame (real delta time, not sim dt) after the frame's
    /// simulation steps have had their chance to consume them.
    pub fn decay(&mut self, dt: f32) {
        self.buffer.decay(dt);
    }

    /// Returns the contents of the text buffer and clears it.
    pub fn take_text(&mut self) -> String {
        std::mem::take(&mut self.text_buffer)
    }

    /// Called by whichever widget currently wants this step's captured
    /// text (a text prompt, the palette editor/search, a graph param field,
    /// the script editor) — see `text_capture_requested`'s own doc comment.
    /// Must be called every simulation step the widget stays focused (not
    /// every real frame — see R55 on `text_capture_requested`); it only
    /// protects the check that runs right after the step it's called in.
    pub fn begin_text_capture(&mut self) {
        self.text_capture_requested = true;
    }

    /// The other half of the mechanism described on `text_capture_requested`:
    /// if nothing asked to keep this step's text, wipe it now, so that it can
    /// never carry over to someone it was not typed for. Either way, the
    /// request is one-shot: it must be renewed every step via
    /// `begin_text_capture`. Called at the end of every step, and only there.
    pub fn finish_text_capture(&mut self) {
        if !self.text_capture_requested {
            self.text_buffer.clear();
        }
        self.is_typing = std::mem::take(&mut self.text_capture_requested);
    }

    /// Process a key press event.
    pub fn handle_pressed(&mut self, key: Key) {
        self.handle_typed(key, "");
    }

    /// A key press that also types `text`.
    pub fn handle_typed(&mut self, key: Key, text: &str) {
        self.buffer.handle_pressed(key, kind_of(key, text), INPUT_BUFFER_WINDOW);
        self.handle_text(text);
    }
    /// Text that comes without a key: from an input method, dictation, or a program
    /// that types for the user (R246).
    pub fn handle_text(&mut self, text: &str) {
        let text: String = text.chars().filter(|c| !c.is_control()).collect();
        if !text.is_empty() {
            self.texts.push_back((self.buffer.arrived(), text));
        }
    }

    /// Process a key release event.
    pub fn handle_released(&mut self, key: Key) {
        self.buffer.handle_released(key);
    }

    /// Record an OS-level key-repeat event (winit's `KeyEvent::repeat`) for
    /// an already-held key — 7B-4, R24 (docs/bristlebit-master-plan.md §5.2).
    /// See `PressBuffer::repeating`'s own doc comment for why this is a
    /// separate signal from `handle_pressed`.
    pub fn handle_repeat(&mut self, key: Key, text: &str) {
        self.buffer.handle_repeat(key, kind_of(key, text));
        self.handle_text(text);
    }

    /// True if `key` is held down in this step.
    pub fn is_held(&self, key: Key) -> bool {
        self.buffer.is_held(key)
    }

    /// Whether anything is held, or waits for a step.
    pub fn any_held(&self) -> bool {
        self.buffer.any_held() || !self.texts.is_empty()
    }
    /// True in exactly one simulation step per physical press.
    pub fn just_pressed(&self, key: Key) -> bool {
        self.buffer.just_pressed(key)
    }

    /// True in exactly one step after the key came up.
    pub fn just_released(&self, key: Key) -> bool {
        self.buffer.just_released(key)
    }

    /// True in a step for which winit reported an OS-level repeat for `key` — see
    /// `handle_repeat`. Held-key text widgets (the script editor's
    /// Backspace-to-delete, arrow navigation, Tab/Enter) check this
    /// alongside `just_pressed` so holding the key repeats at the OS's own
    /// cadence instead of only firing once per physical press.
    pub fn is_repeating(&self, key: Key) -> bool {
        self.buffer.is_repeating(key)
    }

    /// Build the sim-safe, winit-free snapshot of which key names are
    /// held/just-pressed this step — what scripts' `is_held`/`just_pressed`
    /// and the `on_input` lifecycle actually see. Moved here from
    /// `scripting/types.rs`'s `snapshot_keys` free function in Step 5e
    /// (docs/bristlebit-phase5-plan.md): the winit-to-string conversion
    /// (`KEY_MAP` below) is engine-side by nature, so it belongs next to
    /// `Key` itself — after this move, the scripting module no longer needs
    /// to know `InputManager` (or winit) exists at all, which is what lets
    /// `ScriptState`/`ScriptEngine` eventually live in the sim-only crate
    /// the Phase 5 plan's workspace split (§5.5) calls for.
    pub fn snapshot(&self) -> InputSnapshot {
        // Lowercase to match the documented script API contract
        // (docs/bristlebit-scripting-api.md §3: `"w"`, `"space"`, `"escape"`, `"left"`, …).
        //
        // R108 (§3 in the master plan): every letter — this map used to
        // carry only the twelve the demos happened to use (WASD, Q/E/R/F,
        // Z/X/C/V), so `just_pressed("t")`/`("m")`/`("i")` and the other
        // fourteen silently never fired. Found building Step 9-3's
        // dialogue test bed.
        const KEY_MAP: &[(Key, &str)] = &[
            (Key::A, "a"),
            (Key::B, "b"),
            (Key::C, "c"),
            (Key::D, "d"),
            (Key::E, "e"),
            (Key::F, "f"),
            (Key::G, "g"),
            (Key::H, "h"),
            (Key::I, "i"),
            (Key::J, "j"),
            (Key::K, "k"),
            (Key::L, "l"),
            (Key::M, "m"),
            (Key::N, "n"),
            (Key::O, "o"),
            (Key::P, "p"),
            (Key::Q, "q"),
            (Key::R, "r"),
            (Key::S, "s"),
            (Key::T, "t"),
            (Key::U, "u"),
            (Key::V, "v"),
            (Key::W, "w"),
            (Key::X, "x"),
            (Key::Y, "y"),
            (Key::Z, "z"),
            (Key::Up, "up"),
            (Key::Down, "down"),
            (Key::Left, "left"),
            (Key::Right, "right"),
            (Key::Space, "space"),
            (Key::Enter, "enter"),
            (Key::Escape, "escape"),
            (Key::LeftShift, "shift"),
            (Key::RightShift, "shift"),
            (Key::LeftCtrl, "ctrl"),
            (Key::RightCtrl, "ctrl"),
            (Key::Key1, "1"),
            (Key::Key2, "2"),
            (Key::Key3, "3"),
            (Key::Key4, "4"),
            (Key::Key5, "5"),
            (Key::Key6, "6"),
            (Key::Key7, "7"),
            (Key::Key8, "8"),
            (Key::Key9, "9"),
            (Key::Key0, "0"),
            (Key::Tab, "tab"),
            (Key::Backspace, "backspace"),
            (Key::F1, "f1"),
            (Key::F2, "f2"),
            (Key::F3, "f3"),
            (Key::F4, "f4"),
            (Key::F5, "f5"),
            (Key::F6, "f6"),
            (Key::F7, "f7"),
            (Key::F8, "f8"),
            (Key::F9, "f9"),
            (Key::F10, "f10"),
            (Key::F11, "f11"),
            (Key::F12, "f12"),
        ];

        let mut held = BTreeSet::new();
        let mut pressed = BTreeSet::new();
        for (key, name) in KEY_MAP {
            if self.is_held(*key) {
                held.insert(name.to_string());
            }
            if self.just_pressed(*key) {
                pressed.insert(name.to_string());
            }
        }
        InputSnapshot { held, pressed }
    }
}

// ── Tests: D1 input buffering (docs/bristlebit-refactor-plan.md §3/§4.1) ──────────

#[cfg(test)]
mod tests;
