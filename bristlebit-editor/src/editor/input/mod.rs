// editor/input/mod.rs — Input orchestration for EditorState.

use super::commands::Command;
use super::documents::DocId;
use super::impl_state::By;
use super::panel::PanelId;
use super::ui::ToolKind;
use super::{EditorMode, EditorState};
use bristlebit::engine::UpdateContext;

mod canvas;
mod context_menu;
mod graph;
// Step 8-2: the tileset importer dialog — see that file's header comment.
mod importer;
mod inspector_edit;
pub(in crate::editor) use inspector_edit::{parse_colour_input, parse_stat_input};
mod kit_input;
// Step 8-3: the clip editor dialog — see that file's header comment.
mod clip_editor;
mod palette_editor;
mod panels;
pub(in crate::editor) mod script_editor;
mod shortcuts;
mod text;

impl EditorState {
    pub(super) fn handle_update(&mut self, ctx: UpdateContext) {
        let UpdateContext { input, mouse, delta_time, .. } = ctx;
        // Step 8-3: the animation clock — real frame time, presentation-only
        // (see `EditorState::anim_time`). Wrapped well before f32 loses
        // sub-frame precision; every clip loops long before an hour anyway.
        self.anim_time = (self.anim_time + delta_time.max(0.0)) % 3600.0;
        if matches!(self.mode, EditorMode::ClipEditor) {
            self.clip.tick(delta_time);
        }

        // What was chosen in a menu or on a tab, in the frame drawn last.
        if let Some(action) = self.asked.take() {
            self.run_action(action, By::Click);
            self.ignore_drag = true;
        }

        // ── Ignore drag state ─────────────────────────────────────────────────
        if self.ignore_drag && !mouse.left_held() && !mouse.right_held() {
            self.ignore_drag = false;
        }
        // A rectangle being drawn when another screen or a question opened is
        // dropped. The button comes up there, and coming back must not fill it.
        if !matches!(self.mode, EditorMode::Paint(_)) {
            self.rect_anchor = None;
        }

        // Tick save message.
        if self.save_message.is_some() {
            self.save_message_timer += 1;
            if self.save_message_timer > 90 {
                self.save_message = None;
                self.save_message_timer = 0;
            }
        }

        // 7C-4 (master plan §5.3): one match on `mode` replaces the old
        // if-chain (modal → context menu → color picker → palette editor →
        // graph → script → spawn placement → palette search → text input),
        // whose correctness used to depend on checking those in exactly
        // this order. Every "hard exclusive" arm handles its own input and
        // returns; `Paint`/`Inspect`/`Select`/`Paste` fall through to the
        // shared panels/canvas/shortcuts dispatch below, since none of them
        // stop the rest of the editor (other panels, global shortcuts)
        // from working normally alongside them. `mem::take` moves `mode`
        // out by value rather than matching a borrow of it, since several
        // arms below need to call other `&mut self` methods that
        // can't run while `self.mode` is still borrowed.
        match std::mem::take(&mut self.mode) {
            EditorMode::Question(question) => {
                self.handle_question_input(question, input, mouse);
                return;
            }
            EditorMode::ContextMenu(menu) => {
                self.handle_context_menu_input(menu, input, mouse);
                return;
            }
            EditorMode::ColorPicker { is_fg } => {
                self.handle_color_picker_input(is_fg, input, mouse);
                return;
            }
            EditorMode::PaletteEditor => {
                self.handle_palette_editor_input(input, mouse);
                return;
            }
            EditorMode::TilesetImport => {
                self.handle_tileset_import_input(input, mouse);
                return;
            }
            EditorMode::ClipEditor => {
                self.handle_clip_editor_input(input, mouse);
                return;
            }
            // Step 9-6: Escape or Close leaves; a click on a row edits it.
            EditorMode::ProjectSettings => {
                self.mode = EditorMode::ProjectSettings;
                if self.document_keys(input) {
                    return;
                }
                if input.just_pressed(bristlebit::input::Key::Escape) {
                    self.close_project_settings();
                } else if mouse.left_just_pressed() && mouse.in_bounds {
                    let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
                    match self.ui_frame.hit(px, py) {
                        Some(super::ui::WidgetId::ProjectSettingsRow(f)) => {
                            self.project_settings_click(f)
                        }
                        Some(super::ui::WidgetId::ProjectSettingsClose) => {
                            self.close_project_settings()
                        }
                        Some(super::ui::WidgetId::ProjectSettingsSave) => {
                            self.save_docs(vec![DocId::Settings], None);
                        }
                        _ => {}
                    }
                }
                return;
            }
            EditorMode::Graph { gx, gy } => {
                self.update_graph_mode(gx, gy, input, mouse);
                return;
            }
            EditorMode::Script => {
                // Found live by the user (2026-09-12): every other
                // hard-exclusive arm's own handler restores `self.mode`
                // as its first action (see `handle_color_picker_input`/
                // `handle_palette_editor_input`/`handle_place_spawn_input`/
                // `handle_palette_search_input`'s own first lines) since
                // `std::mem::take` above already emptied it to
                // `EditorMode::default()`. This arm never did — a unit
                // variant has no payload to reconstruct the handler side,
                // so it's restored here instead, before the call.
                // Without it, `handle_script_mode_input`'s own
                // `fullscreen = matches!(self.mode, EditorMode::Script)`
                // always read `false` (mode was already `Paint` by the
                // time it ran), and `self.mode` stayed `Paint` for
                // `draw()` to read — the fullscreen editor rendered for
                // the one frame `open_script` set it, then silently
                // reverted on every frame after, invisible at 60fps.
                self.mode = EditorMode::Script;
                if self.kit_input(input, mouse, delta_time) {
                    return;
                }
                self.handle_script_mode_input(input, mouse);
                return;
            }
            EditorMode::OpenLevel => {
                self.mode = EditorMode::OpenLevel;
                let enter = input.just_pressed(bristlebit::input::Key::Enter);
                let escape = input.just_pressed(bristlebit::input::Key::Escape);
                self.update_open_level(enter, escape);
                if escape {
                    return;
                }
                self.kit_input(input, mouse, delta_time);
                return;
            }
            EditorMode::PlaceSpawn(named) => {
                self.handle_place_spawn_input(named, input, mouse);
                return;
            }
            EditorMode::PaletteSearch => {
                self.handle_palette_search_input(input);
                return;
            }
            EditorMode::Prompt(purpose) => {
                self.handle_text_input(purpose, input);
                return;
            }
            mode @ (EditorMode::Paint(_)
            | EditorMode::Inspect
            | EditorMode::Select { .. }
            | EditorMode::Paste) => {
                self.mode = mode;
            }
        }

        // While a panel or a gap is dragged, nothing else reacts: a shortcut
        // could open a dialog under it.
        if self.update_moving_panel(input, mouse) {
            self.move_view();
            return;
        }

        // ── The UI kit: the Inspector, and what it opens ──────────────────────

        if self.kit_input(input, mouse, delta_time) {
            self.move_view();
            return;
        }

        self.note_what_was_clicked(mouse);
        if self.close_tab_by_middle_click(mouse) {
            return;
        }

        // ── Specialized interaction modes (panels, canvas, shortcuts) ──────────

        self.handle_panel_input(input, mouse);
        self.handle_canvas_input(input, mouse);
        self.handle_shortcuts(input, mouse);

        self.move_view();
    }

    /// Undo and Redo are for the map or for the palette, whichever was clicked
    /// in last. The Inspector and the Hierarchy belong to the map; the menus,
    /// Files and the Console belong to neither.
    fn note_what_was_clicked(&mut self, mouse: &bristlebit::mouse::MouseState) {
        let pressed = mouse.left_just_pressed() || mouse.right_just_pressed();
        if !pressed || !mouse.in_bounds {
            return;
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        match self.panels.panel_at(px, py) {
            Some(PanelId::Palette) => self.clicked_in_palette = true,
            Some(PanelId::Viewport | PanelId::Inspector | PanelId::Hierarchy) => {
                self.clicked_in_palette = false
            }
            Some(PanelId::FileBrowser | PanelId::Console) | None => {}
        }
    }

    /// The middle button on a level's tab closes it. `true` when it did.
    fn close_tab_by_middle_click(&mut self, mouse: &bristlebit::mouse::MouseState) -> bool {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let hit = self.ui_frame.hit(px, py).filter(|_| mouse.middle_just_pressed());
        let Some(super::ui::WidgetId::LevelTab(n)) = hit else { return false };
        if self.level.iter().count() > 1 {
            self.run_action(super::ui::ToolbarAction::CloseLevel(n), By::Click);
        }
        true
    }

    /// Ctrl+Z, Ctrl+Y and Ctrl+S on a screen of its own: they are for the
    /// document it shows. `true` when one was pressed.
    fn document_keys(&mut self, input: &bristlebit::input::InputManager) -> bool {
        use bristlebit::input::Key;
        if !input.is_held(Key::LeftCtrl) && !input.is_held(Key::RightCtrl) {
            return false;
        }
        if input.just_pressed(Key::Z) {
            self.undo();
        } else if input.just_pressed(Key::Y) {
            self.redo();
        } else if input.just_pressed(Key::S) {
            self.save_docs(vec![self.working_on()], None);
        } else {
            return false;
        }
        true
    }

    /// Moves the map a little further towards where it is going.
    fn move_view(&mut self) {
        let lerp_factor = 0.2; // Snappiness
        self.level.scroll.0 += (self.level.target_scroll.0 - self.level.scroll.0) * lerp_factor;
        self.level.scroll.1 += (self.level.target_scroll.1 - self.level.scroll.1) * lerp_factor;

        // Snap if close enough to prevent infinite micro-movement
        if (self.level.scroll.0 - self.level.target_scroll.0).abs() < 0.001 {
            self.level.scroll.0 = self.level.target_scroll.0;
        }
        if (self.level.scroll.1 - self.level.target_scroll.1).abs() < 0.001 {
            self.level.scroll.1 = self.level.target_scroll.1;
        }
    }

    fn handle_place_spawn_input(
        &mut self,
        named: Option<String>,
        input: &bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        self.mode = EditorMode::PlaceSpawn(named.clone());

        if input.just_pressed(bristlebit::input::Key::Escape) || mouse.right_just_pressed() {
            self.save_message = Some("Spawn placement cancelled.".to_string());
            self.save_message_timer = 0;
            self.mode = EditorMode::Paint(ToolKind::Paint);
            return;
        }
        if mouse.left_just_pressed() {
            if let Some((gx, gy)) = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y) {
                match named {
                    None => {
                        let before = self.level.grid.spawn_point;
                        let after = (gx as f32, gy as f32);
                        self.level.record(Command::MoveSpawn { before, after });
                        self.level.grid.spawn_point = after;
                        self.save_message = Some("Spawn placed.".to_string());
                    }
                    Some(name) => {
                        let before = self.level.grid.extra_spawns.clone();
                        let mut after = before.clone();
                        after.push((name, gx as f32, gy as f32));
                        self.level
                            .record(Command::UpdateExtraSpawns { before, after: after.clone() });
                        self.level.grid.extra_spawns = after;
                        self.save_message = Some("Named spawn placed.".to_string());
                    }
                }
                self.ignore_drag = true;
                self.save_message_timer = 0;
                self.mode = EditorMode::Paint(ToolKind::Paint);
            }
        }
    }

    fn handle_palette_search_input(&mut self, input: &mut bristlebit::input::InputManager) {
        self.mode = EditorMode::PaletteSearch;
        use bristlebit::input::Key;
        // R12 (7A-2, docs/bristlebit-master-plan.md): see script_editor.rs's
        // own R12 comment for why take_text() replaces key_to_char here.
        input.begin_text_capture();
        for ch in input.take_text().chars() {
            self.palette.search.push(ch);
        }
        if input.just_pressed(Key::Backspace) {
            self.palette.search.pop();
        }
        if input.just_pressed(Key::Enter) || input.just_pressed(Key::Escape) {
            self.mode = EditorMode::Paint(ToolKind::Paint);
        }
        if input.just_pressed(Key::Escape) {
            self.palette.search.clear();
        }
    }
}
