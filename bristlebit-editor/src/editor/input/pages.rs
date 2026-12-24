// editor/input/pages.rs — the mouse and the keys on every page that is not the
// map. The bars, the panels and the UI kit come first, the same way everywhere;
// what is left goes to the page's own part.

use super::super::impl_state::By;
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui::{ToolKind, WidgetId};
use super::super::{shortcuts, EditorMode, EditorState};
use bristlebit::input::{InputManager, Key};
use bristlebit::kit::KitKey;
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
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        let saves = ctrl && input.just_pressed(Key::S) || input.just_pressed(Key::F5);
        if saves && self.typing.is_some() && self.kit.takes_text() {
            // What is being typed belongs to it, also without Enter.
            self.enter_typed_text();
            self.page_keys(input);
            return;
        }
        if self.page == PageId::Tiles && !self.kit.takes_text() {
            self.type_a_character(input);
        }
        let is_searching = self.page == PageId::Script && self.script_page.finding;
        if self.page == PageId::Script {
            self.check_script_when_idle();
            if saves && is_searching {
                self.page_keys(input);
                return;
            }
        }
        let is_for_preview = self.page == PageId::Clips && self.clip_keys(input);
        if mouse.right_just_pressed() && !self.kit.popup_is_open() {
            // The menu of a clip opens also while something is typed. That is entered
            // first, as by a click elsewhere.
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            if matches!(self.ui_frame.hit(px, py), Some(WidgetId::ClipListRow(_))) {
                self.enter_typed_text();
                self.kit.blur();
            }
        }
        if escape && self.page == PageId::Graph && self.typing.is_some() && self.kit.takes_text() {
            // Here nothing that was begun is lost, not by Escape either: the value is
            // entered, and undo takes it back.
            self.enter_typed_text();
            self.kit.blur();
            return;
        }
        // Escape closes a list or gives up a field first, and then the page.
        let busy = self.kit.takes_text();
        let is_kits = self.kit_input(input, mouse, step);
        if is_for_preview {
            self.kit.waiting.take_key(KitKey::Space);
        }
        if is_searching {
            self.search_keys(input, escape);
        }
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
            EditorMode::Script => {
                let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
                let hit = self.ui_frame.hit(px, py).filter(|_| mouse.middle_just_pressed());
                match hit {
                    Some(WidgetId::ScriptTab(n)) => self.close_script(n),
                    _ => self.handle_script_mode_input(input, mouse),
                }
            }
            EditorMode::Tilesets => self.handle_tileset_input(input, mouse),
            EditorMode::Graph => self.handle_graph_input(input, mouse),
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

    /// While the search of a script is typed in, Enter goes on to the next place and
    /// Esc back to the text, where the last place stays selected.
    fn search_keys(&mut self, input: &InputManager, escape: bool) {
        let enter = input.just_pressed(Key::Enter) || input.is_repeating(Key::Enter);
        if enter && self.kit.waiting.take_key(KitKey::Confirm) {
            self.find_in_script(self.script.cursor);
        }
        if escape && self.kit.waiting.take_key(KitKey::Cancel) {
            self.kit.blur();
            self.script_page.finding = false;
        }
    }

    /// What the kit leaves over on the page of the tilesets.
    fn handle_tileset_input(&mut self, input: &InputManager, mouse: &MouseState) {
        if input.just_pressed(Key::Delete) {
            self.remove_picture();
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let hit = self.ui_frame.hit(px, py).filter(|_| mouse.middle_just_pressed());
        if let Some(WidgetId::TilesetTab(n)) = hit {
            self.close_tileset(n);
        }
    }

    /// The keys of the page of the clips. While something is typed they are the
    /// field's, and do nothing to the clip. `true` when Space was for the preview.
    ///
    /// Space presses the part of the kit that has the keyboard, if a key brought it
    /// there. After a click it does not: whoever clicked `[ Save ]` and then presses
    /// Space wants to see the clip, and not to save it again.
    fn clip_keys(&mut self, input: &InputManager) -> bool {
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        if self.kit.takes_text() || self.show_help || ctrl {
            return false;
        }
        let plays = input.just_pressed(Key::Space) && !self.kit.shows_focus();
        let clip = &mut *self.clip;
        for (key, by) in [(Key::Comma, -1), (Key::Period, 1)] {
            if input.just_pressed(key) || input.is_repeating(key) {
                clip.step(by);
            }
        }
        if input.just_pressed(Key::Delete) {
            clip.remove_selected();
        }
        if plays {
            clip.toggle_play();
        }
        plays
    }

    /// "Type: pick a character", on the page of the tile editor while no field is
    /// typed in. Space presses the part that has the keyboard, if there is one.
    fn type_a_character(&mut self, input: &mut InputManager) {
        input.begin_text_capture();
        let has_focus = self.kit.has_focus();
        let good = |c: &char| !c.is_control() && !(has_focus && *c == ' ');
        let typed = input.take_text().chars().rfind(good);
        let n = self.palette.selected;
        if let (Some(ch), Some(tile)) = (typed, self.palette.tiles.get_mut(n)) {
            tile.glyph = ch;
        }
    }

    /// Whether the mouse is on the work area, and not on a panel or a bar.
    pub(in crate::editor) fn is_on_work(&self, mouse: &MouseState) -> bool {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        mouse.in_bounds && self.panels.panel_at(px, py) == Some(PanelId::Viewport)
    }
}
