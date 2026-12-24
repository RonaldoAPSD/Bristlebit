// editor/ui/panels/file_browser.rs — the ghost under the mouse while a file is
// dragged out of the Files panel. The panel itself is drawn in
// impl_render/bottom.rs.

use crate::editor::sprites::fit_inside;
use bristlebit::renderer::{color::Color, Font, Texture, UiPainter};
use bristlebit::theme::{PaletteRole, Theme};
use bristlebit_sim::math::{Rect, Vec2};

/// Step 8-4: what follows the mouse while an asset is dragged — its
/// picture and name — plus a hint naming what releasing here would do.
/// `at` is the mouse in points.
pub fn draw_asset_drag_ghost(
    painter: &mut UiPainter,
    font: &mut dyn Font,
    theme: &Theme,
    label: &str,
    image: Option<(&Texture, Rect)>,
    hint: &str,
    at: Vec2,
) {
    let row_h = theme.metrics.row_h;
    let text_px = theme.font_sizes.body;
    let size = row_h * 2.0;
    let text_w =
        painter.measure(font, label, text_px).max(painter.measure(font, hint, text_px * 0.85));
    let body = Rect::new(at.x + 14.0, at.y + 14.0, size + text_w + 18.0, size + 6.0);
    painter.fill(body, theme.role_color(PaletteRole::Accent));
    let inner = Rect::new(body.x + 1.0, body.y + 1.0, body.w - 2.0, body.h - 2.0);
    painter.fill(inner, theme.role_color(PaletteRole::PanelBg));
    let slot = Rect::new(inner.x + 2.0, inner.y + 2.0, size, size);
    if let Some((tex, src)) = image {
        painter.image(fit_inside(slot, src.w, src.h), tex, Some(src), Color::White);
    }
    let x = slot.x + size + 8.0;
    let ascent = painter.ascent(font, text_px);
    let fg = theme.role_color(PaletteRole::TextPrimary);
    painter.text(font, label, Vec2::new(x, inner.y + 2.0 + ascent), text_px, fg);
    let dim = theme.role_color(PaletteRole::TextDim);
    painter.text(
        font,
        hint,
        Vec2::new(x, inner.y + 2.0 + row_h + ascent * 0.85),
        text_px * 0.85,
        dim,
    );
}

/// Step 8-4: an accent outline around `r` — the palette panel, while a
/// drag over it would drop there.
pub fn draw_drop_outline(painter: &mut UiPainter, theme: &Theme, r: Rect) {
    let c = theme.role_color(PaletteRole::Accent);
    let t = 2.0;
    painter.fill(Rect::new(r.x, r.y, r.w, t), c);
    painter.fill(Rect::new(r.x, r.y + r.h - t, r.w, t), c);
    painter.fill(Rect::new(r.x, r.y, t, r.h), c);
    painter.fill(Rect::new(r.x + r.w - t, r.y, t, r.h), c);
}
