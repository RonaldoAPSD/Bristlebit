// editor/input/panels.rs — the mouse on what is around the panels: titles, tabs,
// the gaps between them and the names at the edge. The insides of the panels are
// made of the UI kit and answer while they are drawn (`input/kit_input.rs`); the
// right-click menus are in `editor/context.rs`.

use super::super::panel::PanelId;
use super::super::ui::WidgetId;
use super::super::EditorState;
use bristlebit::input::Key;

/// Two presses on a title this close together shrink the panel to the edge.
const DOUBLE_CLICK: f32 = 0.4;

impl EditorState {
    pub(super) fn handle_panel_input(
        &mut self,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        // Step 8-4: a press held on a File Browser asset row owns the mouse
        // until it's released (and dropped) — see `update_asset_drag`.
        if self.update_asset_drag(input, mouse) {
            return;
        }
        if self.handle_panel_frame_press(mouse) {
            return;
        }
        if self.open_context_menu(mouse) {
            return;
        }
        if mouse.left_just_pressed() && mouse.in_bounds {
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            // A press that starts anywhere but on the map must not go on as
            // painting when the mouse is moved over it.
            self.ignore_drag |= self.panels.panel_at(px, py) != Some(PanelId::Viewport);
        }
    }

    /// Presses on what is around the panels: titles, tabs, gaps, and the names
    /// at the edge. `true` if there was one, and nothing else may react to it.
    ///
    /// Everything that can be clicked was registered while it was drawn
    /// (`impl_render/frames.rs`), so what is found here is what the user sees.
    fn handle_panel_frame_press(&mut self, mouse: &bristlebit::mouse::MouseState) -> bool {
        if !mouse.left_just_pressed() || !mouse.in_bounds {
            return false;
        }
        let at = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        if let Some(id) = self.panels.panel_at(at.0, at.1) {
            self.panels.bring_to_front(id);
        }
        let last_title = self.title_pressed.take();
        match self.ui_frame.hit(at.0, at.1) {
            Some(WidgetId::Tab(id) | WidgetId::TitleBar(id)) => {
                let twice = last_title.is_some_and(|(before, when)| {
                    before == id && (0.0..DOUBLE_CLICK).contains(&(self.anim_time - when))
                });
                if twice {
                    self.panels.shrink(id);
                } else {
                    self.title_pressed = Some((id, self.anim_time));
                    if !self.panels.is_drawn(id) {
                        self.panels.show(id);
                    }
                    // It only becomes a drag when the mouse goes somewhere.
                    self.panels.press_title(id, at);
                }
            }
            Some(WidgetId::EdgeTab(id)) => self.panels.show(id),
            Some(WidgetId::EdgeStrip) => {}
            Some(WidgetId::CloseBtn(id)) => self.panels.hide(id),
            Some(WidgetId::ResizeHandle(id)) => self.panels.press_corner(id, at),
            Some(WidgetId::Gap(gap)) => self.panels.press_gap(gap, at),
            _ => return false,
        }
        self.ignore_drag = true;
        true
    }

    /// What was pressed above follows the mouse until it is let go. `true` while
    /// it does.
    pub(super) fn update_moving_panel(
        &mut self,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) -> bool {
        if !self.panels.is_moving() {
            return false;
        }
        if input.just_pressed(Key::Escape) && self.panels.dragged().is_some() {
            // `ignore_drag` stays on, so the button that is still down does not
            // go on to paint.
            self.panels.cancel_drag();
            return true;
        }
        // Asked by "is it still down", and not by `left_just_released`: that one
        // is only true for one drawn frame, and a frame without a step in it,
        // as on a 74 Hz screen, would lose it (R195).
        self.panels.move_to(self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y));
        if !mouse.left_held() {
            self.panels.let_go();
        }
        true
    }
}
