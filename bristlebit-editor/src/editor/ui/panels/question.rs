// editor/ui/panels/question.rs — draws an `editor::questions::Question`: a box
// with a title, a few lines, tick boxes and a row of buttons, as in
// docs/ui/19-dialogs.png. Input is in editor/questions.rs, which reads the
// widgets pushed here.

use super::super::frame::{UiFrame, WidgetId};
use super::super::widgets::{draw_button_px, draw_text_row};
use super::chrome::{draw_themed_frame, draw_themed_title_strip};
use crate::editor::questions::{ButtonLook, Question};
use bristlebit::renderer::{color::Color, Font, Texture, UiPainter};
use bristlebit::theme::{PaletteRole, Theme};
use bristlebit_sim::math::Rect;

#[allow(clippy::too_many_arguments)]
pub fn draw_question(
    painter: &mut UiPainter,
    font: &mut dyn Font,
    theme: &Theme,
    chrome_tex: &Texture,
    question: &Question,
    screen_w: f32,
    screen_h: f32,
    frame: &mut UiFrame,
) {
    const HINT: &str = "Enter: the amber button   Tab: next   Esc: cancel";
    let row_h = theme.metrics.row_h;
    let px = theme.font_sizes.body;
    let (pad, gap) = (row_h, row_h * 0.5);
    let role = |r| theme.role_color(r);
    let (accent, text_fg, dim) =
        (role(PaletteRole::Accent), role(PaletteRole::TextPrimary), role(PaletteRole::TextDim));
    let panel_bg = role(PaletteRole::PanelBg);

    let lines = question.lines();
    let ticks: Vec<String> = question
        .ticks()
        .iter()
        .map(|t| format!("[{}] {}", if t.save { "x" } else { " " }, t.label))
        .collect();
    let buttons: Vec<(String, ButtonLook)> = question
        .buttons()
        .into_iter()
        .map(|(label, look)| (format!(" [ {label} ] "), look))
        .collect();

    // As wide as the widest thing in it.
    let title = format!(" {} ", question.title().to_uppercase());
    let mut inner_w = painter.measure(font, &title, px) + row_h * 2.0;
    for line in lines.iter().map(String::as_str).chain([HINT]) {
        inner_w = inner_w.max(painter.measure(font, line, px));
    }
    for tick in &ticks {
        inner_w = inner_w.max(pad + painter.measure(font, tick, px));
    }
    let button_ws: Vec<f32> =
        buttons.iter().map(|(label, _)| painter.measure(font, label, px)).collect();
    let buttons_w = button_ws.iter().sum::<f32>() + gap * (buttons.len() as f32 - 1.0).max(0.0);
    inner_w = inner_w.max(buttons_w);

    // Title, space, lines, ticks, space, buttons, space, hint, space.
    let rows = 1.0 + 0.5 + (lines.len() + ticks.len()) as f32 + 1.0 + 1.0 + 0.5 + 1.0 + 0.5;
    let (w, h) = (inner_w + pad * 2.0, rows * row_h);
    let x = ((screen_w - w) / 2.0).max(0.0).floor();
    let mut y = ((screen_h - h) / 2.0).max(0.0).floor();

    draw_themed_frame(painter, theme, chrome_tex, Rect::new(x, y, w, h));
    draw_themed_title_strip(painter, theme, chrome_tex, x, y, w);
    let title_w = painter.measure(font, &title, px);
    let title_fg = role(PaletteRole::TitleText);
    draw_text_row(painter, font, &title, Rect::new(x, y, title_w, row_h), px, title_fg, panel_bg);
    let close_w = painter.measure(font, " X ", px);
    let close = Rect::new(x + w - close_w - gap, y, close_w, row_h);
    draw_button_px(painter, frame, font, WidgetId::QuestionClose, close, px, " X ", dim, panel_bg);
    y += row_h * 1.5;

    for line in &lines {
        let line_w = painter.measure(font, line, px);
        let rect = Rect::new(x + pad, y, line_w, row_h);
        draw_text_row(painter, font, line, rect, px, text_fg, panel_bg);
        y += row_h;
    }
    for (i, tick) in ticks.iter().enumerate() {
        let rect = Rect::new(x + pad * 2.0, y, painter.measure(font, tick, px), row_h);
        let fg = if question.focus == i { accent } else { text_fg };
        let id = WidgetId::QuestionTick(i);
        draw_button_px(painter, frame, font, id, rect, px, tick, fg, panel_bg);
        y += row_h;
    }
    y += row_h;

    let mut bx = x + pad;
    for (i, ((label, look), bw)) in buttons.iter().zip(&button_ws).enumerate() {
        // Amber is whichever button Enter presses.
        let (fg, bg) = match look {
            _ if question.focus == ticks.len() + i => (Color::Black, accent),
            ButtonLook::Danger => (Color::Black, role(PaletteRole::Danger)),
            ButtonLook::Plain => (text_fg, role(PaletteRole::InputBg)),
        };
        let rect = Rect::new(bx, y, *bw, row_h);
        draw_button_px(painter, frame, font, WidgetId::QuestionButton(i), rect, px, label, fg, bg);
        bx += bw + gap;
    }
    y += row_h * 1.5;

    let hint_rect = Rect::new(x + pad, y, painter.measure(font, HINT, px), row_h);
    draw_text_row(painter, font, HINT, hint_rect, px, dim, panel_bg);
}
