// editor/impl_render/contents.rs — what is inside each panel, and the map between
// them. The frames around it (titles, tabs, gaps) are drawn by `frames.rs`.
//
// The Hierarchy, Palette, Files and Console panels still have their old insides,
// in points, until step 1-16. The Inspector is made of the UI kit
// (`inspector.rs`).

use bristlebit::mouse::MouseState;
use bristlebit::renderer::{color::Color, UiPainter};

use super::super::assets;
use super::super::panel::PanelId;
use super::super::ui::{self, UiRect};
use super::super::{EditorMode, EditorState};

impl EditorState {
    /// The map, in `viewport`: points, and the same in logical pixels.
    pub(super) fn draw_map(
        &mut self,
        painter: &mut UiPainter,
        mouse: &MouseState,
        grid_cursor: Option<(i32, i32)>,
        viewport: UiRect,
        viewport_logical: UiRect,
    ) {
        // The very rect `mouse_to_grid` measures from, so what is drawn and what
        // is clicked cannot disagree (R66-A, §3 in the old master plan).
        self.cut_to(painter, viewport);
        painter.fill(viewport.into(), Color::Black);
        let renderer = painter.surface();
        // Step 9-5: one view (scroll, zoom, viewport, world
        // cell) for every canvas draw below.
        let view = self.canvas_view(viewport_logical);

        // Render Viewport content within its panel area — the
        // canvas/viewport stays on the engine's own fixed-cell
        // grid forever (7C-9 decision gate, §7.1), so this uses
        // `viewport_logical`, not the points-space `viewport`
        // above, and the raw `renderer` escape hatch, not
        // `painter`.
        ui::draw_void(renderer, &self.level.grid, &view);
        ui::draw_level_boundary(renderer, &self.level.grid, &view);
        if self.show_grid {
            ui::draw_grid_overlay(renderer, &self.level.grid, &view);
        }
        ui::draw_grid(
            renderer,
            &self.level.grid,
            &self.sprites,
            self.anim_time,
            self.active_layer,
            &view,
        );
        ui::draw_spawn_marker(renderer, self.level.grid.spawn_point, &view);
        ui::draw_extra_spawns(renderer, &self.level.grid.extra_spawns, &view);

        // ── Mode overlays ─────────────────────────────────────────────
        let sel_anchor =
            if let EditorMode::Select { start, .. } = &self.mode { *start } else { None };
        if matches!(self.mode, EditorMode::Paste) {
            if let Some(cursor) = grid_cursor {
                ui::draw_paste_preview(
                    renderer,
                    &self.clipboard,
                    cursor,
                    self.paste_flip_x,
                    self.paste_flip_y,
                    self.paste_rotate,
                    &view,
                );
            }
        } else if matches!(self.mode, EditorMode::Select { .. }) {
            if let (Some(anchor), Some(current)) = (sel_anchor, grid_cursor) {
                ui::draw_selection_preview(renderer, anchor, current, &view);
            }
        } else if let Some(anchor) = self.rect_anchor {
            let current = grid_cursor.unwrap_or(anchor);
            ui::draw_rect_preview(renderer, anchor, current, self.palette.current().glyph, &view);
        } else if let Some(anchor) = self.line_anchor {
            let current = grid_cursor.unwrap_or(anchor);
            ui::draw_line_preview(renderer, anchor, current, self.palette.current().glyph, &view);
        } else {
            ui::draw_cursor_highlight(
                renderer,
                mouse,
                &self.palette,
                matches!(self.mode, EditorMode::Inspect),
                &view,
            );
        }

        // Physics overlay — tints solid/trigger tiles.
        if self.show_physics {
            ui::draw_physics_overlay(renderer, &self.level.grid, self.active_layer, &view);
        }

        // Erase brush preview — only when right button held and brush > 1 cell.
        if mouse.right_held() && self.erase_size > 1 {
            if let Some(cursor) = grid_cursor {
                ui::draw_erase_preview(renderer, cursor, self.erase_size, &view);
            }
        }

        // Reset Scissor
        painter.clip(None);
    }

    /// Nothing is drawn outside `area` from here on. Through the kit's units,
    /// which are whole pixels: the old painter rounds to whole points, and at an
    /// interface scale of 1.5 that is a pixel too wide.
    fn cut_to(&self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        UiPainter::new(painter.surface(), self.kit_space).clip(Some(area));
    }

    /// The inside of a panel, in `area`. Nothing it draws, and nothing that can
    /// be clicked in it, reaches outside (R162).
    pub(super) fn draw_contents(
        &mut self,
        painter: &mut UiPainter,
        id: PanelId,
        area: UiRect,
        mode_label: Option<&str>,
    ) {
        if id == PanelId::Inspector {
            self.draw_inspector_panel(painter, area);
            return;
        }
        self.cut_to(painter, area);
        self.ui_frame.clip(Some(area));
        match id {
            PanelId::Viewport | PanelId::Inspector => {}
            PanelId::Hierarchy => {
                ui::draw_hierarchy(
                    painter,
                    self.font.as_mut(),
                    &self.theme,
                    &self.level.grid,
                    self.hierarchy_sel,
                    area.into(),
                    &mut self.ui_frame,
                );
            }
            PanelId::Palette => {
                ui::draw_palette_panel(
                    painter,
                    self.font.as_mut(),
                    &self.theme,
                    &self.palette,
                    &self.sprites,
                    self.anim_time,
                    mode_label,
                    self.palette_scroll,
                    area.into(),
                    &mut self.ui_frame,
                );
            }
            PanelId::Console => {
                ui::draw_console(
                    painter,
                    self.font.as_mut(),
                    &self.theme,
                    &self.console_log,
                    area.into(),
                );
            }
            PanelId::FileBrowser => {
                // Step 8-4: each row's thumbnail and the selected
                // asset's preview, resolved here (see `editor/assets.rs`)
                // so the panel itself only draws.
                let t = self.anim_time;
                let rows: Vec<_> = self
                    .file_browser_files
                    .iter()
                    .map(|f| assets::classify(&self.current_folder, f))
                    .collect();
                let thumb = |a: &assets::AssetRef| {
                    assets::thumbnail(a, &self.sprites, &self.file_thumbs, t)
                };
                let thumbs: Vec<_> = rows.iter().map(|a| a.as_ref().and_then(thumb)).collect();
                let preview =
                    rows.get(self.file_browser_cursor).and_then(Option::as_ref).map(|a| {
                        ui::FilePreview {
                            title: a.label(),
                            info: assets::describe(a, &self.sprites, &self.file_thumbs),
                            image: thumb(a),
                        }
                    });
                let unsaved: Vec<bool> =
                    self.file_browser_keys.iter().map(|key| self.is_file_unsaved(key)).collect();
                ui::draw_file_browser_panel(
                    painter,
                    self.font.as_mut(),
                    &self.theme,
                    &self.file_browser_files,
                    &unsaved,
                    &thumbs,
                    preview.as_ref(),
                    self.file_browser_cursor,
                    self.file_browser_scroll,
                    &self.current_folder,
                    area.into(),
                    &mut self.ui_frame,
                );
            }
        }
        self.ui_frame.clip(None);
        painter.clip(None);
    }
}
