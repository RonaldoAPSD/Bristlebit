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

/// A colour that can be picked. The same as a button, by its own name.
#[allow(clippy::too_many_arguments)]
pub fn draw_swatch_px(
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

/// A literal in-game tile glyph preview, centered inside `slot` (a points-
/// space rect, e.g. the gap between a `[` and `]` the caller already drew
/// as text). R95 (docs/bristlebit-master-plan.md §3.2): the palette panel row
/// and the palette editor's glyph field used to place this glyph on the
/// CELL grid by dividing a points-space position by `CELL_W`/`CELL_H`
/// (`draw_char(x_cell, y_cell, ..)`) — correct only at the one UI scale
/// where points and cells happened to line up, so at 1.5x every preview
/// landed in the wrong cell (several rows collapsing onto the same one,
/// stacked over the panel's `[ Edit ]` button). This draws through
/// `UiPainter::tile_glyph` instead — still the engine's own bitmap-font
/// pipeline (the preview must show the same pixels the canvas draws, never
/// the theme font — 7D-2's "never themed" reasoning), just positioned in
/// points like everything around it. Sized to 80% of the slot's height, at
/// the glyph cell's own `CELL_W`:`CELL_H` aspect, so it never overflows
/// the brackets around it.
pub fn draw_tile_glyph_in(painter: &mut UiPainter, slot: Rect, ch: char, fg: Color, bg: Color) {
    let h = slot.h * 0.8;
    let w = h * CELL_W as f32 / CELL_H as f32;
    let top_left = Vec2::new(slot.x + (slot.w - w) * 0.5, slot.y + (slot.h - h) * 0.5);
    painter.tile_glyph(top_left, h, ch, fg, bg);
}

/// Step 8-2 (docs/bristlebit-master-plan.md §5.7): a tile definition's preview
/// in `slot` — its tileset sprite as a thumbnail (aspect kept, 80% of the
/// slot like `draw_tile_glyph_in`'s glyph) when `sprites` can resolve it,
/// otherwise its glyph. Shared by the palette panel row and the palette
/// editor's glyph field so the two always show the same thing.
pub fn draw_tile_preview_in(
    painter: &mut UiPainter,
    slot: Rect,
    tile: &crate::editor::palette::TileDefinition,
    sprites: &crate::editor::sprites::SpriteAssets,
    anim_time: f32,
) {
    // Step 8-3: an animated entry plays its clip in the thumbnail.
    let image = tile
        .clip
        .as_ref()
        .and_then(|c| sprites.clip_frame(c, anim_time))
        .or_else(|| tile.sprite.as_ref().and_then(|s| sprites.resolve(s)));
    if let Some((tex, src)) = image {
        let inner =
            Rect::new(slot.x + slot.w * 0.1, slot.y + slot.h * 0.1, slot.w * 0.8, slot.h * 0.8);
        let dest = crate::editor::sprites::fit_inside(inner, src.w, src.h);
        painter.image(dest, tex, Some(src), Color::White);
    } else {
        draw_tile_glyph_in(painter, slot, tile.glyph, tile.fg, tile.bg);
    }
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

/// The 16-color palette shared by the palette editor's foreground and
/// background grids, and by the (unused but still compiled) standalone
/// `draw_color_picker` swatch strip — deduplicates four independent copies
/// of this exact array (two draw-side, two click-side; E5, master plan
/// §5.3 7C-1's own Change list calls this out by name).
pub const PALETTE_COLORS: [Color; 16] = [
    Color::Black,
    Color::White,
    Color::Red,
    Color::Green,
    Color::Yellow,
    Color::Blue,
    Color::Cyan,
    Color::Magenta,
    Color::DarkGrey,
    Color::Grey,
    Color::DarkRed,
    Color::DarkGreen,
    Color::DarkBlue,
    Color::DarkYellow,
    Color::DarkCyan,
    Color::DarkMagenta,
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn palette_colors_has_no_duplicate_entries() {
        // A silent copy/paste duplicate here would make two grid cells
        // select the same color and leave one palette color unreachable —
        // cheap to pin since the four sites this dedupes used to drift
        // independently.
        for (i, a) in PALETTE_COLORS.iter().enumerate() {
            for (j, b) in PALETTE_COLORS.iter().enumerate() {
                if i != j {
                    assert_ne!(a, b, "duplicate color at indices {i} and {j}");
                }
            }
        }
    }
}
