// editor/input/shortcuts.rs — the keys of the map screen. Which there are, and
// what each does, is in the shortcut table (`editor/shortcuts.rs`).

use super::super::impl_state::By;
use super::super::pages::PageId;
use super::super::{shortcuts, EditorFocus, EditorMode, EditorState};
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

impl EditorState {
    pub(super) fn handle_shortcuts(&mut self, input: &mut InputManager, mouse: &MouseState) {
        // R14: only when nothing else owns the keyboard.
        if self.focus() != EditorFocus::Canvas {
            return;
        }
        let pasting = matches!(self.mode, EditorMode::Paste);
        let cell = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
        for (key, shortcut) in shortcuts::pressed(input, pasting) {
            self.run_action(shortcut.action.clone(), By::Key { cell });
            if PageId::of(&self.mode) != Some(PageId::Map) || self.kit.takes_text() {
                // It opened something, and what was pressed behind it is for that.
                input.give_back_after(key);
                break;
            }
        }
    }

    /// A tap on Alt opens the menus. Not when something else is pressed with it,
    /// as in Alt+drag, and not when it was Alt+Tab: the system then lets go of
    /// Alt for the user, on the way to another window.
    pub(super) fn watch_alt(&mut self, input: &InputManager, mouse: &MouseState) {
        let is_alt = |k: Key| matches!(k, Key::LeftAlt | Key::RightAlt);
        let held = input.is_held(Key::LeftAlt) || input.is_held(Key::RightAlt);
        let tapped = input.all_just_pressed().any(is_alt);
        let something_else = input.all_just_pressed().any(|k| !is_alt(k))
            || input.is_held(Key::LeftCtrl)
            || input.is_held(Key::RightCtrl)
            || mouse.left_held()
            || mouse.right_held()
            || mouse.wheel_y != 0.0
            || input.left_window();
        self.alt_alone = (self.alt_alone || tapped) && !something_else;
        if self.alt_alone && !held {
            self.alt_alone = false;
            if PageId::of(&self.mode).is_none() {
                return; // the menus are behind a window
            }
            self.enter_typed_text();
            self.open_menus = true;
        }
    }
}
