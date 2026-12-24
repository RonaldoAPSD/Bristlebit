// editor/impl_render/pages.rs — the work area of the page on the screen. The bars
// and the panels around it are the same for every page (`mod.rs`).

use bristlebit::mouse::MouseState;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::pages::PageId;
use super::super::ui::{self, UiRect, STATUS_BAR, TOP_BARS};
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
            PageId::Script => self.draw_script_text(painter),
            PageId::EditorSettings => self.draw_editor_settings(painter),
            PageId::ProjectSettings => self.draw_settings_boxes(painter),
            // These still have the old look, until their parts of step 1-17.
            PageId::Clips => self.draw_old_page(painter),
            PageId::Tilesets => self.draw_tileset_page(painter),
            PageId::Tiles => self.draw_tile_page(painter),
            PageId::Graph => {} // has the whole window to itself, until 7b
        }
    }

    /// A script. Its inside keeps the old look until part 7a of step 1-17.
    fn draw_script_text(&mut self, painter: &mut UiPainter) {
        // Copied, because drawing needs `code_font` to itself.
        let script_error = self.script_error().map(|(line, msg)| (line, msg.to_string()));
        let script_selection = self.script_selection();
        let area = self.script_rect();
        ui::draw_script_editor(
            painter,
            self.code_font.as_mut(),
            &self.theme,
            self.script.name.as_deref(),
            &self.script.buffer,
            self.script.cursor,
            self.script.scroll,
            self.script.hscroll,
            self.script.is_unsaved(),
            area,
            script_error.as_ref().map(|(line, msg)| (*line, msg.as_str())),
            script_selection,
            self.script_find_active.then_some(self.script_find_query.as_str()),
        );
        painter.clip(None);
    }

    /// Where a script is drawn: the work area. In points.
    pub fn script_rect(&self) -> Rect {
        self.panels.viewport().content_rect().into()
    }

    /// The clip editor, in the middle of the window, between the bars.
    fn draw_old_page(&mut self, painter: &mut UiPainter) {
        let unit = self.kit_unit();
        let (w, h) = self.ui_space.screen_pt();
        let top = TOP_BARS * unit;
        self.draw_asset_modals(painter, w, top, (h - top - STATUS_BAR * unit).max(0.0));
    }
}
