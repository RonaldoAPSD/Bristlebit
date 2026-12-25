// editor/impl_render/overlays.rs — what is drawn over the panels while a file is
// dragged out of the Files panel (Step 8-4).

use bristlebit::kit::style::{PAD, ROW};
use bristlebit::kit::{Icon, Picture, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::assets::{self, AssetRef};
use super::super::impl_state::DropPlan;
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
        let hint = match target {
            Some(None) => "release: add to the palette".to_string(),
            Some(Some((x, y))) => match self.plan_drop(&drag.asset, (x, y)) {
                DropPlan::New => format!("release: a new object at ({x},{y})"),
                DropPlan::Look(id) => format!("release: the look of {}", self.object_name(id)),
                DropPlan::Attach { id, asks: false } => {
                    format!("release: the script of {}", self.object_name(id))
                }
                DropPlan::Attach { id, .. } => {
                    format!("release: another script for {}?", self.object_name(id))
                }
                DropPlan::ToPalette => "release: add its pictures to the palette".to_string(),
                DropPlan::No(why) => why,
            },
            None => match drag.asset {
                AssetRef::Script(_) | AssetRef::Entry(..) => "drop on the map".to_string(),
                _ => "drop on the palette or the map".to_string(),
            },
        };
        let palette =
            (target == Some(None)).then(|| self.kit_rect(self.panels.get(PanelId::Palette).rect));
        let entry = match drag.asset {
            AssetRef::Entry(n, _) => self.palette.tiles.get(n),
            _ => None,
        };
        let time = self.anim_time;
        let picture = match entry {
            Some(e) => (e.clip.as_ref().and_then(|c| self.sprites.clip_frame(c, time)))
                .or_else(|| e.sprite.as_ref().and_then(|s| self.sprites.resolve(s))),
            None => assets::thumbnail(&drag.asset, &self.sprites, &self.file_thumbs, time),
        };
        let letter = entry.map(|e| (e.glyph, e.fg));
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
        } else if let Some((glyph, color)) = letter {
            let place = Rect::new(body.x + PAD, body.y + PAD, side, side);
            ui.icon_at(place, Icon::Letter(glyph, color));
        }
        let line =
            |n: f32| Rect::new(body.x + side + 2.0 * PAD, body.y + PAD + ROW * n, wide + 1.0, ROW);
        ui.text(line(0.0), &name, style.text);
        ui.text(line(1.0), &hint, style.dim);
        painter.clip(None);
    }
}
