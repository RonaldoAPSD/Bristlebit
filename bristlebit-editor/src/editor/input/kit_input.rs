// editor/input/kit_input.rs — which presses belong to the UI kit, and which to
// the rest of the editor.
//
// The kit's parts are placed and answer while drawing (bristlebit::kit). Here
// their presses are only collected, and kept away from the map and the
// shortcuts: an "x" typed into a tag must not cut the selection as well.

use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

use super::super::impl_render::zone_name;
use super::super::pages::PageId;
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
    pub(in crate::editor) fn kit_input(
        &mut self,
        input: &mut InputManager,
        mouse: &MouseState,
        step: f32,
    ) -> bool {
        if !self.kit_is_live() {
            return false;
        }
        self.watch_alt(input, mouse);
        if self.show_help && mouse.in_bounds && mouse.left_just_pressed() {
            // It covers the map and the panels, so nothing under it is pressed.
            self.show_help = false;
            self.ignore_drag = true;
            return true;
        }
        let typing = self.kit.takes_text();
        self.kit.waiting.gather(input, mouse, self.kit_space, typing, step);
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        if typing && ctrl && input.just_pressed(Key::V) {
            self.kit.waiting.clipboard = self.system_clipboard.text();
        }

        let at = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let pressed = mouse.left_just_pressed() && mouse.in_bounds;
        if mouse.in_bounds && self.kit.is_covering(at.0, at.1) {
            // On a list or box the kit has open, which may lie over the map.
            self.ignore_drag |= pressed;
            if self.layers_open && !typing {
                // The layer list takes no keys: 1 to 3 pick a layer there too.
                self.handle_shortcuts(input, mouse);
            }
            return true;
        }
        if mouse.right_just_pressed() && self.kit.popup_is_open() {
            // The same as for the left button: it only closes the list.
            self.kit.blur();
            self.ignore_drag = true;
            return true;
        }
        if pressed {
            self.layers_were_open = self.layers_open;
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            let on = self.kit_panel_at(px, py).filter(|id| {
                self.panels.get(*id).content_rect().contains(px, py)
                    && !matches!(self.ui_frame.hit(px, py), Some(WidgetId::ResizeHandle(_)))
            });
            let list = self.kit.popup_is_open() || self.layers_open;
            if list || self.inspector_memory.colour.is_some() {
                // The press only closes what is open. The button may stay down
                // after that, and must not paint then either.
                self.ignore_drag = true;
                return true;
            }
            self.note_what_was_clicked(mouse);
            if on != Some(PanelId::Inspector) {
                // Before anything else happens: this press may select another
                // tile.
                self.enter_typed_text();
            }
            if self.is_on_bars(mouse) || self.is_on_map_strips(px, py) {
                self.ignore_drag = true;
                return true;
            }
            return on.is_some() && typing;
        }
        let window = PageId::of(&self.mode).is_none();
        if !typing && !window && mouse.in_bounds && self.kit.has_focus() {
            // A list has the arrow keys while the mouse is on it or beside it.
            // Over the map they move the map again. The Inspector keeps them: F2
            // gives it the keyboard wherever the mouse is. So does a window.
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            // A script wants them back too. A page made of the kit is one of its lists.
            let on_map =
                !self.page.is_kit() && self.panels.panel_at(px, py) == Some(PanelId::Viewport);
            if on_map && !self.kit.has_focus_in(zone_name(PanelId::Inspector)) {
                self.kit.blur();
            }
        }
        // F2 leaves the Inspector, also from a field.
        typing && !input.just_pressed(Key::F2)
            || self.kit.has_focus() && MOVES.iter().any(|k| input.just_pressed(*k))
            || self.kit.has_focus() && MOVES[4..8].iter().any(|k| input.is_held(*k))
    }
}
