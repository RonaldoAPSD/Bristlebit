// editor/impl_render/script_page.rs — the page of the scripts, as in
// docs/ui/07-script.png: a tab for each open script, the search, and the text.
// Its functions, the files and the help are in `script_lists.rs`.
//
// The text is not made of the UI kit: a script can have a thousand lines, and a
// cursor of its own. But it stands on the same units, colours and rows, and
// `ScriptLayout` says where each letter is.

use bristlebit::kit::style::{baseline, BAR, FONT, PAD, ROW};
use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::{Font, UiPainter};
use bristlebit::theme::PaletteRole;
use bristlebit_sim::math::{Rect, Vec2};

use super::super::panel::PanelId;
use super::super::script_code::{pieces, starts, Kind};
use super::super::ui::{ToolbarAction, WidgetId};
use super::super::EditorState;
use super::map_strips::tab_strip;

/// The colours of the language, measured in the picture. Not from the theme: they
/// say what a word is, and are the same in every one.
const KEYWORD: Color = Color::Rgb(229, 140, 240);
const CALL: Color = Color::Rgb(95, 200, 232);
const TEXT: Color = Color::Rgb(255, 214, 102);
/// How much of the red is behind a line that is wrong.
const BEHIND_ERROR: f32 = 0.19;
/// How many letters the search has room for.
const FIND_ROOM: usize = 17;

impl EditorState {
    pub(super) fn draw_script_page(&mut self, painter: &mut UiPainter) {
        self.draw_script_strips(painter);
        let work = self.panels.viewport();
        let area = self.kit_rect(work.content_rect());
        let style = Style::from_theme(&self.theme);
        if self.script.is_empty() {
            let mut painter = UiPainter::new(painter.surface(), self.kit_space);
            let mut ui =
                Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "none", area);
            ui.fill(area, style.field);
            ui.space(6.0);
            // Not "at the left" when nothing is there.
            ui.padded(|ui| match self.project_scripts.is_empty() {
                true => ui.note("There are no scripts yet. File > New Script makes one."),
                false => ui.note("Click a script at the left to open it."),
            });
            painter.clip(None);
            return;
        }
        self.draw_script_text(painter, area, style);
    }

    /// The tabs, and the search under them.
    fn draw_script_strips(&mut self, painter: &mut UiPainter) {
        let work = self.panels.viewport();
        let (all, area) = (self.kit_rect(work.rect), self.kit_rect(work.content_rect()));
        let style = Style::from_theme(&self.theme);
        let tabs = self.script_tabs();
        self.enter_zone(PanelId::Viewport);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let strips = Rect::new(all.x, all.y, all.w, (area.y - all.y).max(0.0));
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "scripts", strips);
        ui.fill(strips, style.panel);
        let strip = Rect::new(all.x, all.y, all.w, BAR.min(strips.h));
        let (chosen, plus, tab_places) = tab_strip(&mut ui, strip, &tabs, Some("New script"));
        let mut asked = chosen.map(ToolbarAction::ShowOpenScript);
        if plus.clicked {
            asked = Some(ToolbarAction::NewScript);
        }
        let mut places: Vec<_> =
            tab_places.into_iter().map(|(n, r)| (WidgetId::ScriptTab(n), r)).collect();
        places.push((WidgetId::ScriptNewTab, plus.rect));

        // The tabs leave the keyboard to the text, and the search takes it.
        let (found, count) = self.script_found();
        let is_any = !self.script.is_empty();
        self.kit.zone("Find", self.kit_mouse_in == Some(PanelId::Viewport), true);
        let page = &mut self.script_page;
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "find", strips);
        let row = Rect::new(all.x + PAD, all.y + BAR + 3.0, (all.w - 2.0 * PAD).max(0.0), ROW);
        let id = ui.id("Find");
        if std::mem::take(&mut page.find_wanted) {
            ui.give_keyboard(id);
        }
        let (mut changed, mut is_typed) = (false, false);
        ui.inside(row, |ui| {
            changed = ui.enabled(is_any, |ui| ui.search("Find", &mut page.find, FIND_ROOM));
            is_typed = ui.has_keyboard(id) && ui.typed_in("Find").is_some();
            // Where the field ends: its name, the brackets and its letters.
            let letter = ui.letters(1);
            let wide = letter * (FIND_ROOM + 8) as f32;
            places.push((WidgetId::ScriptFind, Rect::new(row.x, row.y, wide, ROW)));
            let news = match (found, count) {
                _ if page.find.is_empty() => String::new(),
                (_, 0) => "not found".to_string(),
                (Some(n), _) => format!("{} of {count}", n + 1),
                (None, _) => format!("{count} found"),
            };
            let at = Rect::new(row.x + wide + 2.0 * letter, row.y, row.w, ROW);
            ui.text(at, &news, style.dim);
        });
        painter.clip(None);
        if is_typed && !self.script_page.finding {
            // From what is selected, so that the same word finds the same place.
            let from = self.script_selection().map_or(self.script.cursor, |(a, _)| a);
            self.script_page.find_from = from;
        }
        self.script_page.finding = is_typed;
        self.note_places(strips, places);
        self.asked = asked.or(self.asked.take());
        if changed {
            self.find_in_script(self.script_page.find_from);
        }
    }

    fn draw_script_text(&mut self, painter: &mut UiPainter, area: Rect, s: Style) {
        let layout = self.script_layout();
        let selection = self.script_selection();
        let marked = self.theme.role_color(PaletteRole::Selection);
        let doc = &*self.script;
        let begins = starts(&doc.buffer);
        let font: &mut dyn Font = self.code_font.as_mut();
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let p = &mut painter;
        p.clip(Some(area));
        p.fill(area, s.field);

        let wrong = doc.error.as_ref().map(|(line, why)| ((*line).min(doc.buffer.len() - 1), why));
        // The numbers are not covered by letters that were scrolled to the left.
        let lines_at =
            Rect::new(layout.line_x, area.y, (area.x + area.w - layout.line_x).max(0.0), area.h);
        for (n, line) in doc.buffer.iter().enumerate().skip(doc.scroll) {
            let Some(row) = layout.place_of(n) else { break };
            let is_wrong = wrong.is_some_and(|(line, _)| line == n);
            if is_wrong {
                p.fill_faint(row, s.danger, BEHIND_ERROR);
            } else if doc.cursor.1 == n {
                p.fill(row, s.title);
            }
            let y = row.y + baseline(ROW);
            let number = format!("{:>w$}", n + 1, w = layout.digits);
            let color = if is_wrong { s.danger } else { s.dim };
            let at = Vec2::new(layout.numbers_x(), y);
            p.text_mono(font, &number, at, FONT, layout.char_w, color);

            p.clip(Some(lines_at));
            if let Some((from, to)) = selected_in(selection, n, line.chars().count()) {
                let (from, to) = (from.max(doc.hscroll), to.max(doc.hscroll));
                let wide = (to - from) as f32 * layout.char_w;
                p.fill(Rect::new(layout.x_of(from), row.y, wide, ROW), marked);
            }
            let letters: Vec<char> = line.chars().collect();
            // A line that goes on past the edge ends in dots.
            let room = doc.hscroll + layout.cols();
            let goes_on = letters.len() > room;
            let end = if goes_on { room.saturating_sub(1) } else { room };
            if goes_on {
                let at = Vec2::new(layout.x_of(end), y);
                p.text_mono(font, "\u{2026}", at, FONT, layout.char_w, s.dim);
            }
            for piece in pieces(&letters, begins[n]).0 {
                let (from, to) = (piece.from.max(doc.hscroll), piece.to.min(end));
                if from >= to {
                    continue;
                }
                let color = match piece.kind {
                    Kind::Plain => s.text,
                    Kind::Keyword => KEYWORD,
                    Kind::Call => CALL,
                    Kind::Text => TEXT,
                    Kind::Number => s.start,
                    Kind::Comment => s.dim,
                };
                let text: String = letters[from..to].iter().collect();
                let at = Vec2::new(layout.x_of(from), y);
                p.text_mono(font, &text, at, FONT, layout.char_w, color);
            }
            if doc.cursor.1 == n && doc.cursor.0 >= doc.hscroll {
                let x = layout.x_of(doc.cursor.0);
                p.fill(Rect::new(x, row.y + 3.0, layout.char_w, 20.0), s.accent);
                if let Some(under) = letters.get(doc.cursor.0) {
                    let at = Vec2::new(x, y);
                    p.text_mono(font, &under.to_string(), at, FONT, layout.char_w, s.on_accent);
                }
            }
            p.clip(Some(area));
        }
        if let (Some((line, why)), Some(row)) = (wrong, layout.error_row()) {
            p.fill_faint(row, s.danger, BEHIND_ERROR);
            // Under where the line begins, as far in as its first letter.
            let before = doc.buffer[line].chars().take_while(|c| c.is_whitespace()).count();
            let x = layout.x_of(before.max(doc.hscroll));
            let at = Vec2::new(x, row.y + baseline(ROW));
            p.text_mono(font, &format!("^ {why}"), at, FONT, layout.char_w, s.danger);
        }
        // How far down this is.
        let high = (doc.buffer.len() + usize::from(wrong.is_some())) as f32 * ROW;
        if high > layout.text.h && layout.text.h > 0.0 {
            let t = layout.text;
            let part = (t.h / high * t.h).max(20.0).min(t.h);
            let most = layout.most_scroll(doc.buffer.len()).max(1) as f32;
            let y = t.y + (t.h - part) * (doc.scroll as f32 / most).min(1.0);
            p.fill(Rect::new(t.x + t.w - 5.0, y, 4.0, part), s.back);
        }
        p.clip(None);
    }
}

/// Which letters of line `n` are selected, from one to another. A line in the
/// middle of a selection is selected with the end it has, so it shows one more.
fn selected_in(
    selection: Option<((usize, usize), (usize, usize))>,
    n: usize,
    long: usize,
) -> Option<(usize, usize)> {
    let ((from, first), (to, last)) = selection?;
    if n < first || n > last {
        return None;
    }
    let from = if n == first { from } else { 0 };
    let to = if n == last { to } else { long + 1 };
    (to > from).then_some((from, to))
}
