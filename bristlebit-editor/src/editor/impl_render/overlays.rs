// editor/impl_render/overlays.rs — what is drawn over the panels while a file is
// dragged out of the Files panel (Step 8-4).

use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Vec2;

use super::super::assets;
use super::super::panel::PanelId;
use super::super::ui;
use super::super::EditorState;

impl EditorState {
    /// Step 8-4: while an asset is being dragged out of the File Browser,
    /// outline the palette if releasing would drop there, and draw the
    /// ghost (picture, name, what a release here would do) at the mouse.
    pub(super) fn draw_asset_drag(
        &mut self,
        painter: &mut UiPainter,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        let Some(drag) = self.asset_drag.as_ref().filter(|d| d.active) else { return };
        let target = self.asset_drop_target(mouse);
        let multi_region = match &drag.asset {
            assets::AssetRef::Tileset(n) => {
                self.sprites.tilesets.get(n).is_some_and(|t| t.data.regions.len() != 1)
            }
            _ => false,
        };
        let hint = match target {
            Some(None) => "release: add to the palette".to_string(),
            Some(Some(_)) if multi_region => "release: add its regions to the palette".to_string(),
            Some(Some((x, y))) => format!("release: paint tile ({x},{y})"),
            None => "drop on the palette or a canvas tile".to_string(),
        };
        if target == Some(None) {
            let r = self.panels.get(PanelId::Palette).rect;
            ui::draw_drop_outline(painter, &self.theme, r.into());
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let image =
            assets::thumbnail(&drag.asset, &self.sprites, &self.file_thumbs, self.anim_time);
        ui::draw_asset_drag_ghost(
            painter,
            self.font.as_mut(),
            &self.theme,
            &drag.asset.label(),
            image,
            &hint,
            Vec2::new(px, py),
        );
    }
}
