// editor/input/kit_input.rs — which presses belong to the UI kit, and which to
// the rest of the editor.
//
// The kit's parts are placed and answer while drawing (bristlebit::kit). Here
// their presses are only collected, and kept away from the map and the
// shortcuts: an "x" typed into a tag must not cut the selection as well.

use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

use super::super::panel::PanelId;
use super::super::ui::WidgetId;
use super::super::EditorState;

/// The keys that move about in the kit and press its parts.
const MOVES: [Key; 9] = [
    Key::Tab,
    Key::Enter,
    Key::Space,
    Key::Escape,
    Key::Up,
    Key::Down,
    Key::Left,
    Key::Right,
    Key::PageDown,
];

impl EditorState {
    /// Collects one step's presses for the kit. Returns whether they are its
    /// alone.
    pub(super) fn kit_input(
        &mut self,
        input: &mut InputManager,
        mouse: &MouseState,
        step: f32,
    ) -> bool {
        if !self.kit_is_live() {
            return false;
        }
        let typing = self.kit.takes_text();
        self.kit.waiting.gather(input, mouse, self.kit_space, typing, step);
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        if typing && ctrl && input.just_pressed(Key::V) {
            self.kit.waiting.clipboard = Self::os_clipboard_text();
        }

        let at = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        if mouse.in_bounds && self.kit.is_covering(at.0, at.1) {
            // On a list or box the kit has open, which may lie over the map.
            return true;
        }
        if mouse.left_just_pressed() && mouse.in_bounds {
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            let inspector = self.panels.get(PanelId::Inspector);
            let inside = self.panels.panel_at(px, py) == Some(PanelId::Inspector)
                && inspector.content_rect().contains(px, py)
                && !matches!(self.ui_frame.hit(px, py), Some(WidgetId::ResizeHandle(_)));
            if self.kit.popup_is_open() || self.inspector_memory.colour.is_some() {
                // The press only closes what is open.
                return true;
            }
            if !inside {
                // Before anything else happens: this press may select another
                // tile.
                self.enter_typed_text();
            }
            return inside && typing;
        }
        // F2 leaves the Inspector, also from a field.
        typing && !input.just_pressed(Key::F2)
            || self.kit.has_focus() && MOVES.iter().any(|k| input.just_pressed(*k))
            || self.kit.has_focus() && MOVES[4..8].iter().any(|k| input.is_held(*k))
    }
}
