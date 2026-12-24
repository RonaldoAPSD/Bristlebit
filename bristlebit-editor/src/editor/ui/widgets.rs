// editor/ui/widgets.rs — small parts of the screens that still have the old look,
// until steps 1-17 and 1-18: the node graph and the start screen.
// Each draws one thing and registers where it can be clicked in the same call, so
// the two cannot come apart (defect E5). New screens are made of the UI kit.

use super::frame::{UiFrame, WidgetId};
use super::rect::UiRect;
use bristlebit::renderer::{color::Color, DrawSurface, CELL_H, CELL_W};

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
