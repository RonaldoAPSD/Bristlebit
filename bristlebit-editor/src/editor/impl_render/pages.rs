// editor/impl_render/pages.rs — the work area of the page on the screen. The bars
// and the panels around it are the same for every page (`mod.rs`).

use bristlebit::mouse::MouseState;
use bristlebit::renderer::UiPainter;

use super::super::pages::PageId;
use super::super::ui::UiRect;
use super::super::EditorState;

impl EditorState {
    pub(super) fn draw_work_area(&mut self, painter: &mut UiPainter, mouse: &MouseState) {
        match self.page {
            PageId::Map => {
                let viewport = self.panels.viewport().content_rect();
                let vl = self.ui_space.rect_to_logical(viewport.into());
                let logical = UiRect::new(vl.x, vl.y, vl.w, vl.h);
                let cursor = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
                self.draw_map(painter, cursor, viewport, logical);
                self.draw_map_strips(painter);
            }
            PageId::Script => self.draw_script_page(painter),
            PageId::EditorSettings => self.draw_editor_settings(painter),
            PageId::ProjectSettings => self.draw_settings_boxes(painter),
            PageId::Clips => self.draw_clip_page(painter),
            PageId::Tilesets => self.draw_tileset_page(painter),
            PageId::Tiles => self.draw_tile_page(painter),
            PageId::Graph => {} // has the whole window to itself, until 7b
        }
    }
}
