// editor/ui/panels/chrome.rs — the frame and the title of the dialogs that still
// have the old look: the tile editor, the importer and the clip editor. It goes
// with the last of them (step 1-17).

use bristlebit::renderer::{color::Color, Texture, UiPainter};
use bristlebit::theme::{PaletteRole, SliceRole, Theme};
use bristlebit_sim::math::Rect;

/// A themed box's frame — one `SliceRole::Panel` 9-slice for the whole
/// pixel `rect`, falling back to a flat `PanelBg` fill when the theme
/// doesn't define that role.
pub(super) fn draw_themed_frame(
    painter: &mut UiPainter,
    theme: &Theme,
    chrome_tex: &Texture,
    rect: Rect,
) {
    match theme.slice(SliceRole::Panel) {
        Some(slice) => painter.nine_slice(rect, chrome_tex, slice.src, slice.border, Color::White),
        None => painter.fill(rect, theme.role_color(PaletteRole::PanelBg)),
    }
}

/// The title-bar strip on top of a `draw_themed_frame` box — one `row_h`
/// tall, `SliceRole::TitleBar`, same fallback contract as the frame above.
pub(super) fn draw_themed_title_strip(
    painter: &mut UiPainter,
    theme: &Theme,
    chrome_tex: &Texture,
    x: f32,
    y: f32,
    w: f32,
) {
    let rect = Rect::new(x, y, w, theme.metrics.row_h);
    match theme.slice(SliceRole::TitleBar) {
        Some(slice) => painter.nine_slice(rect, chrome_tex, slice.src, slice.border, Color::White),
        None => painter.fill(rect, theme.role_color(PaletteRole::TitleBg)),
    }
}
