// editor/input/panels/mod.rs — UI panels and menu interaction for level editor.
//
// Split into `mod.rs` + five sibling files in Phase 7 Part 1f
// (docs/bristlebit-phase7-plan.md) purely to keep every file under CLAUDE.md's
// 600-line hard limit — this file was 606 lines as a single flat file (was
// 575 lines before Phase 7's own Part 1c/1d/1e work touched it), all one
// `handle_panel_input` function. No behavioral change from the split: each
// extracted section becomes its own `pub(super)` method, returning `bool`
// wherever the original code used a bare `return;` to short-circuit the
// rest of `handle_panel_input` for that frame — `true` means "this section
// consumed the input, stop"; `false` means "fall through to the next
// section," exactly matching what reaching the end of that `if` block
// without hitting `return` already meant before the split.
//
//   (this file)         — titles, tabs, gaps and edges of the panels, and
//                          what is being dragged
//   context_menu_trigger — right-click opens a context menu (distinct from
//                          `input/context_menu.rs`, which drives an
//                          ALREADY-OPEN one)
//   menu_bar             — top menu bar label click + open dropdown click
//   files                 — File Browser panel clicks
//   hierarchy_and_palette — Hierarchy and Palette panel clicks
//   inspector             — Inspector panel field clicks (the last section;
//                          nothing follows it, so it needs no bool return)

use super::super::impl_render::zone_name;
use super::super::panel::PanelId;
use super::super::ui::WidgetId;
use super::super::EditorState;
use bristlebit::input::Key;

mod context_menu_trigger;
mod files;
mod hierarchy_and_palette;
mod menu_bar;

/// Two presses on a title this close together shrink the panel to the edge.
const DOUBLE_CLICK: f32 = 0.4;

impl EditorState {
    pub(super) fn handle_panel_input(
        &mut self,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        // F-key panel toggles (work in any mode).
        if input.just_pressed(Key::F1) {
            self.panels.toggle(PanelId::Console);
        }
        if input.just_pressed(Key::F2) {
            // Shows it, then gives it the keyboard, then hides it.
            if self.panels.is_drawn(PanelId::Inspector) && self.kit.has_focus() {
                self.enter_typed_text();
                self.kit.blur();
                self.panels.hide(PanelId::Inspector);
            } else {
                self.panels.show(PanelId::Inspector);
                self.kit.focus_first_in(zone_name(PanelId::Inspector));
            }
        }
        if input.just_pressed(Key::F3) {
            self.console_log.clear();
        }

        if input.just_pressed(Key::F4) {
            self.panels.toggle(PanelId::Palette);
        }

        // Step 8-4: a press held on a File Browser asset row owns the mouse
        // until it's released (and dropped) — see `update_asset_drag`.
        if self.update_asset_drag(input, mouse) {
            return;
        }
        if self.handle_panel_frame_press(mouse) {
            return;
        }
        if self.handle_panel_context_menu_trigger(mouse) {
            return;
        }
        if self.handle_menu_bar_click(mouse) {
            return;
        }
        if self.handle_menu_dropdown_click(input, mouse) {
            return;
        }
        if self.handle_file_browser_click(mouse) {
            return;
        }
        if self.handle_hierarchy_click(mouse) {
            return;
        }
        if self.handle_palette_click(mouse) {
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
        if !mouse.left_just_pressed() || !mouse.in_bounds || self.active_menu.is_some() {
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
    pub(in crate::editor::input) fn update_moving_panel(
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
