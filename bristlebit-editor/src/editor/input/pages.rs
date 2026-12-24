// editor/input/pages.rs — the mouse and the keys on every page that is not the
// map. The bars, the panels and the UI kit come first, the same way everywhere;
// what is left goes to the page's own part.

use super::super::impl_state::By;
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui::{ToolKind, WidgetId};
use super::super::{shortcuts, EditorMode, EditorState};
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

impl EditorState {
    pub(super) fn update_page(&mut self, input: &mut InputManager, mouse: &MouseState, step: f32) {
        let escape = input.just_pressed(Key::Escape);
        if escape && std::mem::take(&mut self.show_help) {
            return;
        }
        if self.update_moving_panel(input, mouse) {
            return;
        }
        // Escape closes a list or gives up a field first, and then the page.
        let busy = self.kit.takes_text();
        let is_kits = self.kit_input(input, mouse, step);
        if escape && !busy && self.page.is_kit() {
            return self.leave_page();
        }
        if is_kits {
            return;
        }
        self.handle_panel_input(input, mouse);
        if self.asset_drag.is_some() || self.panels.is_moving() || self.page_keys(input) {
            return;
        }
        match self.mode {
            EditorMode::Script => self.handle_script_mode_input(input, mouse),
            EditorMode::PaletteEditor => self.handle_palette_editor_input(input, mouse),
            EditorMode::TilesetImport => self.handle_tileset_import_input(input, mouse),
            EditorMode::ClipEditor => self.handle_clip_editor_input(input, mouse),
            EditorMode::ProjectSettings => self.handle_project_settings_input(input, mouse),
            _ => {}
        }
    }

    /// Back to the map. What was changed here stays as it is, saved or not.
    pub(in crate::editor) fn leave_page(&mut self) {
        self.mode = EditorMode::Paint(ToolKind::Paint);
        self.ignore_drag = true;
    }

    /// The keys of the menus that work on every page: those with Ctrl, and F1 to
    /// F12. The others are letters, which a page may want for itself. `true` when
    /// one was pressed.
    fn page_keys(&mut self, input: &InputManager) -> bool {
        if self.page == PageId::Script && self.script_find_active {
            return false; // the search has the keyboard
        }
        let is_function = |key: Key| {
            use Key::*;
            matches!(key, F1 | F2 | F3 | F4 | F5 | F6 | F7 | F8 | F9 | F10 | F11 | F12)
        };
        let mut any = false;
        for shortcut in shortcuts::pressed(input, false) {
            let everywhere = shortcut.keys.iter().any(|c| c.ctrl || is_function(c.key));
            if everywhere && self.can_do(&shortcut.action) {
                self.run_action(shortcut.action.clone(), By::Key { cell: None });
                any = true;
            }
        }
        any
    }

    /// Whether the mouse is on the work area, and not on a panel or a bar.
    pub(in crate::editor) fn is_on_work(&self, mouse: &MouseState) -> bool {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        mouse.in_bounds && self.panels.panel_at(px, py) == Some(PanelId::Viewport)
    }

    /// A click on a row edits it.
    fn handle_project_settings_input(&mut self, input: &InputManager, mouse: &MouseState) {
        if input.just_pressed(Key::Escape) {
            self.leave_page();
        } else if mouse.left_just_pressed() && mouse.in_bounds {
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            match self.ui_frame.hit(px, py) {
                Some(WidgetId::ProjectSettingsRow(f)) => self.project_settings_click(f),
                Some(WidgetId::ProjectSettingsClose) => self.leave_page(),
                Some(WidgetId::ProjectSettingsSave) => {
                    self.save_docs(vec![self.working_on()], None);
                }
                _ => {}
            }
        }
    }
}
