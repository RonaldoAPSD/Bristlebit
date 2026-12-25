// editor/impl_render/contents.rs — what is inside each panel, and the map between
// them. The frames around it (titles, tabs, gaps) are drawn by `frames.rs`.

use bristlebit::renderer::{color::Color, UiPainter};

use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui::{self, HierarchySelection, UiRect};
use super::super::{EditorMode, EditorState};

/// Behind the map: a little lighter than what is outside the level.
const MAP_BACK: Color = Color::Rgb(11, 13, 16);

impl EditorState {
    /// The map, in `viewport`: points, and the same in logical pixels.
    pub(super) fn draw_map(
        &mut self,
        painter: &mut UiPainter,
        grid_cursor: Option<(i32, i32)>,
        viewport: UiRect,
        viewport_logical: UiRect,
    ) {
        // The very rect `mouse_to_grid` measures from, so what is drawn and what
        // is clicked cannot disagree (R66-A, §3 in the old master plan).
        self.cut_to(painter, viewport);
        painter.fill(viewport.into(), MAP_BACK);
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
        let hidden = self.level.layers.hidden;
        let (grid, sprites) = (&self.level.grid, &self.sprites);
        let mut behind =
            ui::draw_grid(renderer, grid, sprites, self.anim_time, hidden, &view, MAP_BACK);
        let behind = &mut behind;

        // What is dragged is shown where it would land.
        if let (Some(HierarchySelection::Object(id)), Some(cell)) =
            (self.dragged_on_map(), grid_cursor)
        {
            if let Some(object) = self.level.grid.objects.get(&id) {
                let assets = (&self.sprites, self.anim_time);
                ui::draw_looks(renderer, cell, object.into(), assets, &view, behind);
            }
        }

        // ── Mode overlays ─────────────────────────────────────────────
        let assets = (&self.sprites, self.anim_time);
        let sel_anchor =
            if let EditorMode::Select { start, .. } = &self.mode { *start } else { None };
        if matches!(self.mode, EditorMode::Paste) {
            if let Some(cursor) = grid_cursor {
                let (far_x, far_y) = self.clipboard.reach();
                let (x, y, turn) = (self.paste_flip_x, self.paste_flip_y, self.paste_rotate);
                let turned = |dx, dy| ui::transform_offset(dx, dy, far_x, far_y, x, y, turn);
                ui::draw_paste_preview(
                    renderer,
                    &self.clipboard,
                    cursor,
                    turned,
                    assets,
                    &view,
                    behind,
                );
            }
        } else if matches!(self.mode, EditorMode::Select { .. }) {
            if let (Some(anchor), Some(current)) = (sel_anchor, grid_cursor) {
                ui::draw_selection_preview(renderer, anchor, current, &view);
            }
        } else if let Some(anchor) = self.rect_anchor {
            let current = grid_cursor.unwrap_or(anchor);
            let (cells, tile) = (ui::cells_between(anchor, current), self.palette.current());
            ui::draw_not_yet(renderer, cells, tile.into(), assets, &view, behind);
        } else if let Some(anchor) = self.line_anchor {
            let current = grid_cursor.unwrap_or(anchor);
            let (cells, tile) = (ui::bresenham(anchor, current), self.palette.current());
            ui::draw_not_yet(renderer, cells, tile.into(), assets, &view, behind);
        }

        // Physics overlay — tints solid/trigger tiles.
        if self.show_physics {
            ui::draw_physics_overlay(renderer, &self.level.grid, self.active_layer, hidden, &view);
        }

        self.draw_map_marks(painter, viewport, &view, grid_cursor);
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
    pub(super) fn draw_contents(&mut self, painter: &mut UiPainter, id: PanelId, area: UiRect) {
        match (self.page, id) {
            (_, PanelId::Viewport) => {} // `draw_work_area`
            (PageId::ProjectSettings, PanelId::Hierarchy) => self.draw_settings_list(painter, area),
            (PageId::Tilesets, PanelId::Hierarchy) => self.draw_tileset_list(painter, area),
            (PageId::Tilesets, PanelId::Palette) => self.draw_picture_list(painter, area),
            (PageId::Tilesets, PanelId::Inspector) => self.draw_tileset_inspector(painter, area),
            (PageId::Clips, PanelId::Hierarchy) => self.draw_clip_list(painter, area),
            (PageId::Clips, PanelId::Palette) => self.draw_clip_frames(painter, area),
            (PageId::Clips, PanelId::Inspector) => self.draw_clip_inspector(painter, area),
            (PageId::Tiles, PanelId::Inspector) => self.draw_tile_inspector(painter, area),
            (PageId::Graph, PanelId::Palette) => self.draw_node_list(painter, area),
            (PageId::Graph, PanelId::Inspector) => self.draw_graph_inspector(painter, area),
            (PageId::Script, PanelId::Hierarchy) => self.draw_script_functions(painter, area),
            (PageId::Script, PanelId::FileBrowser) => self.draw_script_files(painter, area),
            (PageId::Script, PanelId::Inspector) => self.draw_script_help(painter, area),
            (_, PanelId::Inspector) => self.draw_inspector_panel(painter, area),
            (_, PanelId::Hierarchy) => self.draw_hierarchy(painter, area),
            (_, PanelId::Palette) => self.draw_palette(painter, area),
            (_, PanelId::FileBrowser) => self.draw_files(painter, area),
            (_, PanelId::Console) => self.draw_console(painter, area),
        }
    }
}
