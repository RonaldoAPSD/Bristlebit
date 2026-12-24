// editor/ui/widgets.rs — small parts of the screens that still have the old look,
// until steps 1-17 and 1-18: the dialogs, the node graph and the start screen.
// Each draws one thing and registers where it can be clicked in the same call, so
// the two cannot come apart (defect E5). New screens are made of the UI kit.

use super::frame::{UiFrame, WidgetId};
use super::rect::UiRect;
use bristlebit::renderer::{color::Color, DrawSurface, Font, UiPainter, CELL_H, CELL_W};
use bristlebit_sim::math::{Rect, Vec2};

/// One row of pixel-positioned text: a background fill sized to `rect`,
/// then `text` baseline-positioned inside it at `px` through `font` — the
/// pixel-space replacement for `renderer.draw_str(cell_x, cell_y, text,
/// fg, bg)` (docs/bristlebit-master-plan.md §5.4, the `UiRect::from_cells`
/// removal). `rect.y` is the row's TOP, matching `UiRect`/
/// `Panel::content_rect`'s own convention — the baseline is computed from
/// `font.ascent(px)`, the same math `Renderer::draw_str`'s own `Ttf`
/// branch already uses for its "cell-snapped baseline," just without the
/// cell-snap rounding, since `rect.y` is already a real pixel position,
/// not a cell index waiting to be multiplied out. Returns the text's own
/// measured advance, so a caller can position whatever comes next on the
/// same row (mirrors `DrawSurface::draw_text_px`'s own return value).
/// Routed through `UiPainter` (7D-3 checkpoint 7, master plan §5.4) — the
/// one choke point that actually applies `ui_scale` once it can differ
/// from `render_scale`; every earlier checkpoint of this step called
/// `DrawSurface` methods directly here, which was only safe while the two
/// were pinned equal.
pub fn draw_text_row(
    painter: &mut UiPainter,
    font: &mut dyn Font,
    text: &str,
    rect: Rect,
    px: f32,
    fg: Color,
    bg: Color,
) -> f32 {
    painter.fill(rect, bg);
    let baseline_y = rect.y + painter.ascent(font, px);
    painter.text(font, text, Vec2::new(rect.x, baseline_y), px, fg)
}

/// A button of a dialog.
#[allow(clippy::too_many_arguments)]
pub fn draw_button_px(
    painter: &mut UiPainter,
    frame: &mut UiFrame,
    font: &mut dyn Font,
    id: WidgetId,
    rect: Rect,
    px: f32,
    label: &str,
    fg: Color,
    bg: Color,
) {
    draw_text_row(painter, font, label, rect, px, fg, bg);
    frame.push(id, UiRect::new(rect.x, rect.y, rect.w, rect.h));
}

/// A row of the node graph's list of nodes, in cells.
#[allow(clippy::too_many_arguments)]
pub fn draw_row(
    renderer: &mut dyn DrawSurface,
    frame: &mut UiFrame,
    id: WidgetId,
    x: usize,
    y: usize,
    w: usize,
    label: &str,
    fg: Color,
    bg: Color,
) {
    renderer.draw_str(x, y, label, fg, bg);
    frame.push(
        id,
        UiRect::new(
            x as f32 * CELL_W as f32,
            y as f32 * CELL_H as f32,
            w as f32 * CELL_W as f32,
            CELL_H as f32,
        ),
    );
}

/// One entry of `StartScreen`'s main menu — a two-row item (a label row,
/// then an indented description row) whose highlight state changes which
/// row gets a filled background. The click target always spans both rows
/// (`h = 2`), so clicking the description line selects the item too,
/// matching the removed `menu_item_hit`'s own `hit_test(.., 2)` height.
/// Drawing logic copied verbatim from the removed `draw_main_menu` loop
/// body — this function IS that loop body, extracted so its rect can be
/// pushed at the exact point it's drawn.
#[allow(clippy::too_many_arguments)]
pub fn draw_menu_item(
    renderer: &mut dyn DrawSurface,
    frame: &mut UiFrame,
    id: WidgetId,
    x: usize,
    row: usize,
    w: usize,
    index: usize,
    label: &str,
    desc: &str,
    selected: bool,
) {
    if selected {
        // 44 is copied verbatim from the removed `draw_main_menu` loop body
        // — not derived from `w` (56 there today); preserved exactly so
        // this extraction changes no pixel.
        let line = format!("  >  {}. {:<44}", index + 1, label);
        renderer.draw_str(x, row, &line, Color::Black, Color::Cyan);
        renderer.draw_str(
            x,
            row + 1,
            &format!("{:width$}", "", width = w),
            Color::Black,
            Color::DarkBlue,
        );
        renderer.draw_str(x + 9, row + 1, desc, Color::Cyan, Color::DarkBlue);
    } else {
        renderer.draw_str(
            x,
            row,
            &format!("     {}. {}", index + 1, label),
            Color::White,
            Color::Black,
        );
        renderer.draw_str(x + 9, row + 1, desc, Color::DarkGrey, Color::Black);
    }
    frame.push(
        id,
        UiRect::new(
            x as f32 * CELL_W as f32,
            row as f32 * CELL_H as f32,
            w as f32 * CELL_W as f32,
            2.0 * CELL_H as f32,
        ),
    );
}
