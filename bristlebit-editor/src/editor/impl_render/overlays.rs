// editor/impl_render/overlays.rs — what is drawn over the panels while a file is
// dragged out of the Files panel (Step 8-4).

use bristlebit::kit::style::{PAD, ROW};
use bristlebit::kit::{Picture, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::assets;
use super::super::panel::PanelId;
use super::super::EditorState;

/// How far from the mouse the dragged file is shown.
const BESIDE: f32 = 16.0;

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
        let palette =
            (target == Some(None)).then(|| self.kit_rect(self.panels.get(PanelId::Palette).rect));
        let picture =
            assets::thumbnail(&drag.asset, &self.sprites, &self.file_thumbs, self.anim_time);
        let name = drag.asset.label();
        let (x, y) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);

        // Only drawn: the mouse is busy with the drag.
        self.kit.zone("Drag", false, false);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "drag", screen);
        if let Some(palette) = palette {
            ui.outline(palette, style.accent);
        }
        let side = 2.0 * ROW;
        let wide = ui.width(&name).max(ui.width(&hint));
        let (w, h) = (side + wide + 3.0 * PAD, side + 2.0 * PAD);
        // To the lower right of the mouse, or on its other side where there is no room.
        // So it is always whole, and never over the place to let go on.
        let at = |mouse: f32, size: f32, most: f32| {
            let after = mouse + BESIDE;
            if after + size <= most {
                after
            } else {
                (mouse - BESIDE - size).max(0.0)
            }
        };
        let body = Rect::new(at(x, w, screen.w), at(y, h, screen.h), w, h);
        ui.fill(body, style.field);
        ui.outline(body, style.accent);
        if let Some((texture, src)) = picture {
            let place = Rect::new(body.x + PAD, body.y + PAD, side, side);
            ui.picture_in(place, &Picture { texture, src });
        }
        let line =
            |n: f32| Rect::new(body.x + side + 2.0 * PAD, body.y + PAD + ROW * n, wide + 1.0, ROW);
        ui.text(line(0.0), &name, style.text);
        ui.text(line(1.0), &hint, style.dim);
        painter.clip(None);
    }
}
