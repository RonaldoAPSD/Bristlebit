// editor/ui/panels/chrome.rs — Drawing functions for small, always-present
// chrome widgets (title bar, status bar, dock tabs, text-input prompt,
// right-click context menu).
//
// Split out of the single `ui/panels.rs` in Phase 7 Part 1f
// (docs/bristlebit-phase7-plan.md) purely to stay under CLAUDE.md's 600-line
// hard limit — no behavioral change from being grouped this way. See
// `../panels/mod.rs` for the split's overall shape (`chrome`/`dock`/`modals`).
//
// Routed through `UiPainter` (7D-3 checkpoint 7, master plan §5.4): every
// text measurement/draw here now goes through `painter.measure`/
// `painter.ascent`/`painter.text`, not `font.measure`/`font.ascent`/
// `renderer.draw_text_px` directly — the font is rasterized at its real
// PHYSICAL size (`raster_px = pt * ui_scale`) once `ui_scale` can differ
// from `render_scale`; calling the plain `Font` methods with a raw point
// size would measure/position against the wrong rasterization entirely.

use super::super::frame::{UiFrame, WidgetId};
use super::super::types::*;
use super::super::widgets::{draw_row_px, draw_text_row};
use bristlebit::renderer::{color::Color, Font, Texture, UiPainter, CELL_H, CELL_W};
use bristlebit::theme::{PaletteRole, SliceRole, Theme};
use bristlebit_sim::math::Rect;

/// A themed box's frame — one `SliceRole::Panel` 9-slice for the whole
/// pixel `rect`, falling back to a flat `PanelBg` fill when the theme
/// doesn't define that role (7D-1's own "no fabricated geometry"
/// contract) — shared by every BOX-shaped modal below
/// (`draw_text_input`/`draw_context_menu`) so none
/// of them has a fallback of its own. `pub(super)` (rather than private) so
/// `modals.rs` — a sibling under `panels/`, theming its own box-shaped
/// overlays — can reuse it instead of a third copy. Takes a pixel `Rect`
/// directly now (docs/bristlebit-master-plan.md §5.4, the `UiRect::from_cells`
/// removal) — no longer converts from cell coordinates itself.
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

pub fn draw_text_input(
    painter: &mut UiPainter,
    font: &mut dyn Font,
    theme: &Theme,
    chrome_tex: &Texture,
    prompt: &str,
    buffer: &str,
    screen_w: f32,
    screen_h: f32,
) {
    let row_h = theme.metrics.row_h;
    let text_px = theme.font_sizes.body;
    // Same overall footprint as the old 40x7-cell modal (`CELL_W`-based
    // width; height in real rows now, not `CELL_H`-based) — not
    // re-measured from content, just carried forward as a fixed budget
    // generous enough for the prompts this draws.
    let mw = 40.0 * CELL_W as f32;
    let mh = 7.0 * row_h;
    let mx = ((screen_w - mw) / 2.0).max(0.0);
    let my = ((screen_h - mh) / 2.0).max(0.0);
    let panel_fg = theme.role_color(PaletteRole::TextPrimary);
    let panel_bg = theme.role_color(PaletteRole::PanelBg);
    let dim = theme.role_color(PaletteRole::TextDim);

    draw_themed_frame(painter, theme, chrome_tex, Rect::new(mx, my, mw, mh));
    draw_themed_title_strip(painter, theme, chrome_tex, mx, my, mw);
    let title = format!(" {} ", prompt.to_uppercase());
    // `panel_bg`, not `TitleBg`, behind the title text itself — matches
    // the strip's own center-fill color closely enough to read as
    // intentional, not a bug, and recurs identically in
    // `draw_confirm_modal` below; sized to the text's own measured width
    // (not the whole strip) so it doesn't paint over the rest of the
    // themed title strip just drawn.
    let title_w = painter.measure(font, &title, text_px);
    let title_rect = Rect::new(mx, my, title_w, row_h);
    draw_text_row(
        painter,
        font,
        &title,
        title_rect,
        text_px,
        theme.role_color(PaletteRole::TitleText),
        panel_bg,
    );

    // Input field
    let input_row = Rect::new(mx, my + 2.0 * row_h, mw, row_h);
    let label = format!("> {}█", buffer);
    let max_buf_w = mw - 2.0 * painter.measure(font, " ", text_px);
    let clipped_buf: String = if painter.measure(font, &label, text_px) > max_buf_w {
        // Keep the TAIL of the buffer visible (so the cursor at the end
        // stays on-screen while typing), prefixed with "..". Walks
        // characters from the end accumulating the font's own per-glyph
        // advance, safe on non-ASCII input a byte-length budget wouldn't
        // be. `painter.space()` measures each glyph at the font's real
        // raster size, same "don't measure at the wrong size" reasoning
        // this whole file now follows.
        let space = painter.space();
        let dots_w = painter.measure(font, "..", text_px);
        let budget = (max_buf_w - dots_w).max(0.0);
        let chars: Vec<char> = label.chars().collect();
        let mut suffix_w = 0.0;
        let mut start = chars.len();
        for (i, &ch) in chars.iter().enumerate().rev() {
            let cw = space.advance(font, ch, text_px);
            if suffix_w + cw > budget {
                break;
            }
            suffix_w += cw;
            start = i;
        }
        format!("..{}", chars[start..].iter().collect::<String>())
    } else {
        label
    };
    let buf_w = painter.measure(font, &clipped_buf, text_px);
    let input_x = mx + ((mw - buf_w) / 2.0).max(0.0);
    // Exactly the string's own width, matching the old `draw_str`'s own
    // per-character background fill — not the whole modal width, so the
    // highlighted `InputBg` box hugs the text instead of stretching to
    // the modal's right edge.
    let input_rect = Rect::new(input_x, input_row.y, buf_w, row_h);
    draw_text_row(
        painter,
        font,
        &clipped_buf,
        input_rect,
        text_px,
        panel_fg,
        theme.role_color(PaletteRole::InputBg),
    );

    // Helper text
    let hint = "[Enter] Confirm   [Esc] Cancel";
    let hint_w = painter.measure(font, hint, text_px);
    let hint_x = mx + ((mw - hint_w) / 2.0).max(0.0);
    let hint_rect = Rect::new(hint_x, my + mh - 3.0 * row_h, hint_w, row_h);
    draw_text_row(painter, font, hint, hint_rect, text_px, dim, panel_bg);
}

pub fn draw_context_menu(
    painter: &mut UiPainter,
    font: &mut dyn Font,
    theme: &Theme,
    chrome_tex: &Texture,
    menu: &ContextMenu,
    frame: &mut UiFrame,
) {
    let row_h = theme.metrics.row_h;
    let text_px = theme.font_sizes.body;
    let mw = 20.0 * CELL_W as f32;
    let mh = (menu.items.len() as f32 + 1.0) * row_h;
    // `menu.x`/`menu.y` are still cell coordinates (the mouse's own click
    // position, `mouse.cell_x`/`cell_y` — a genuinely cell-based reading,
    // not chrome layout) — converted to pixels once here rather than
    // changing what `ContextMenu` itself stores (R83, §3 in the master
    // plan: logged, not fixed — the conversion below is exact either way).
    let mx = menu.x as f32 * CELL_W as f32;
    let my = menu.y as f32 * CELL_H as f32;

    // Boundary check
    let (pixel_w, pixel_h) = painter.space().screen_pt();
    let mx = if mx + mw > pixel_w { (pixel_w - mw).max(0.0) } else { mx };
    let my = if my + mh > pixel_h { (pixel_h - mh).max(0.0) } else { my };

    draw_themed_frame(painter, theme, chrome_tex, Rect::new(mx, my, mw, mh));
    let panel_bg = theme.role_color(PaletteRole::PanelBg);
    let text_fg = theme.role_color(PaletteRole::TextPrimary);
    let accent = theme.role_color(PaletteRole::Accent);

    for (i, (label, _)) in menu.items.iter().enumerate() {
        let row_rect = Rect::new(mx, my + (i as f32 + 1.0) * row_h, mw, row_h);
        let is_selected = i == menu.selected;
        // No themed "text-on-accent" role — see docs/bristlebit-theming.md,
        // "Known gap".
        let (fg, bg) = if is_selected { (Color::Black, accent) } else { (text_fg, panel_bg) };

        let text = format!(" {} ", label);
        // 7C-1 (master plan §5.3): `draw_row_px` registers this rect at
        // the exact point it's drawn, replacing `input/context_menu.rs`'s
        // own independently-recomputed `mw`/`mh`/boundary-clamp math (E5).
        draw_row_px(
            painter,
            frame,
            font,
            WidgetId::ContextMenuRow(i),
            row_rect,
            text_px,
            &text,
            fg,
            bg,
        );
    }
}
