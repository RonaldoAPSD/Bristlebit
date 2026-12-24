// kit/fields.rs — parts that are typed in: text, numbers, one character, a
// search, and longer text.
//
// Two looks for one thing. A BOX is for a field that has a panel or window to
// itself. BRACKETS are for forms, where a box on each line would be too much.
//
// A field starts out with everything selected, so typing replaces it. Enter,
// Tab and clicking elsewhere all mean "that is it", and Escape means "never
// mind". The new text is returned once, then: a field that changed its value
// with each letter would make each letter a step to undo. `search` is the
// exception, since a search is meant to follow.

use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::state::Id;
use super::style::{BAR, LINE, PAD, ROW};
use super::text_edit::{Edited, TextEdit};
use super::ui::{Response, Ui};

/// What came of a field in this frame.
struct Typing {
    r: Response,
    /// What to show: the text being typed, or the value.
    text: String,
    /// Where the cursor is, and what is selected, while it is typed in.
    cursor: Option<usize>,
    selected: Option<(usize, usize)>,
    entered: Option<String>,
}

impl Ui<'_, '_> {
    /// `start` is where the letters begin, to put the cursor where the mouse is.
    fn typing(&mut self, id: Id, rect: Rect, start: f32, value: &str, lines: bool) -> Typing {
        let r = self.touch(id, rect, true);
        let mut entered = None;
        if self.state.finished.as_ref().is_some_and(|(of, _)| *of == id) {
            entered = self.state.finished.take().map(|(_, text)| text);
        }
        if r.focused {
            let editing = self.state.edit.as_ref().is_some_and(|(of, _)| *of == id);
            let wake = self.state.resting != Some(id) || r.held || {
                self.state.input.take_key(KitKey::Confirm)
            };
            if !editing && wake {
                self.state.edit = Some((id, TextEdit::new(value, lines)));
                self.state.resting = None;
                self.state.opened_at = self.state.input.mouse.filter(|_| r.held);
            } else if editing && r.held && !lines && !self.still_opening() {
                self.point_cursor(start);
            }
            self.type_keys(id, &mut entered);
            if self.state.edit.is_none() {
                self.leave_by_arrows(rect);
            } else if !lines {
                // Up and down are free in one line: go on to the next field.
                for key in [KitKey::Up, KitKey::Down] {
                    if self.state.input.take_key(key) {
                        self.state.step_focus(rect, self.layer, key);
                    }
                }
            }
        }
        let edit = self.state.edit.as_ref().filter(|(of, _)| *of == id).map(|(_, e)| e);
        Typing {
            r,
            text: edit.map_or_else(|| value.to_string(), |e| e.text()),
            cursor: edit.map(|e| e.cursor()),
            selected: edit.and_then(|e| e.selection()),
            entered,
        }
    }

    fn type_keys(&mut self, id: Id, entered: &mut Option<String>) {
        let state = &mut *self.state;
        let Some((_, edit)) = &mut state.edit else { return };
        edit.insert(&std::mem::take(&mut state.input.text));
        let mut left = Vec::new();
        let mut done = false;
        for press in std::mem::take(&mut state.input.keys) {
            if done {
                left.push(press);
                continue;
            }
            let paste = state.input.clipboard.as_deref().unwrap_or(&state.clipboard);
            match edit.key(press, paste) {
                Edited::Yes => {}
                Edited::No => left.push(press),
                Edited::Copy(text) if text.is_empty() => {}
                Edited::Copy(text) => {
                    state.clipboard = text.clone();
                    state.copied = Some(text);
                }
                Edited::Enter => {
                    *entered = edit.changed().then(|| edit.text());
                    done = true;
                }
                Edited::Cancel => done = true,
            }
        }
        state.input.keys = left;
        if done {
            // It keeps the keyboard, but letters are shortcuts again until
            // Enter opens it once more.
            state.edit = None;
            state.resting = Some(id);
        }
    }

    /// Whether this is still the press that opened the field. It leaves all of
    /// the text selected, unless it turns into a drag.
    fn still_opening(&mut self) -> bool {
        let moved = match (self.state.opened_at, self.state.input.mouse) {
            (Some(a), Some(b)) => (a.0 - b.0).abs() + (a.1 - b.1).abs() > 4.0,
            _ => true,
        };
        if moved {
            self.state.opened_at = None;
        }
        !moved
    }

    fn point_cursor(&mut self, start: f32) {
        let Some((x, _)) = self.mouse_anywhere() else { return };
        let letter = self.letters(1).max(1.0);
        let at = ((x - start) / letter).round().max(0.0) as usize;
        let (keep, first) = (self.state.input.shift, self.state.shown_from);
        if let Some((_, edit)) = &mut self.state.edit {
            let dragging = !self.state.input.double && self.state.pointing;
            edit.move_to(at + first, keep || dragging);
            self.state.pointing = true;
        }
    }

    /// Draws the letters of a field, with its cursor, from `at` on. `room` is
    /// how many letters fit.
    fn typed_text(&mut self, at: Rect, t: &Typing, room: usize, plain: crate::renderer::Color) {
        let s = self.style;
        let letters: Vec<char> = t.text.chars().collect();
        // Long text moves along, so that the cursor stays in the field.
        let first = t.cursor.map_or(0, |c| (c + 1).saturating_sub(room.max(1)));
        if t.cursor.is_some() {
            self.state.shown_from = first;
        }
        let letter = self.letters(1);
        let place = |n: usize| Rect::new(at.x + letter * n as f32, at.y, at.w, at.h);
        let shown = |from: usize, to: usize| -> String {
            letters.iter().skip(from).take(to.saturating_sub(from)).collect()
        };
        let last = letters.len().min(first + room);
        let mark = |r: Rect, w: f32| Rect::new(r.x, r.y + (r.h - 20.0) / 2.0, w, 20.0);
        self.text(place(0), &shown(first, last), plain);
        if let Some((a, b)) = t.selected {
            let (a, b) = (a.clamp(first, last), b.clamp(first, last));
            self.fill(mark(place(a - first), letter * (b - a) as f32), s.accent);
            self.text(place(a - first), &shown(a, b), s.on_accent);
        } else if let Some(c) = t.cursor {
            self.fill(mark(place(c - first), letter), s.accent);
            self.text(place(c - first), &shown(c, (c + 1).min(last)), s.on_accent);
        }
    }

    /// A text field in a box. Returns the new text once it is entered.
    pub fn text_box(&mut self, label: &str, value: &str, width: f32) -> Option<String> {
        self.box_with(label, "", value, width)
    }
    /// A search in a box, with its name inside. Follows each letter, and
    /// returns whether it changed.
    pub fn search_box(&mut self, label: &str, find: &mut String, width: f32) -> bool {
        let id = self.id(label);
        let entered = self.box_with(label, &format!("{label}: "), find, width);
        let live = self.state.edit.as_ref().filter(|(of, _)| *of == id).map(|(_, e)| e.text());
        match entered.or(live).filter(|new| new != find) {
            Some(new) => *find = new,
            None => return false,
        }
        true
    }
    fn box_with(&mut self, label: &str, lead: &str, value: &str, width: f32) -> Option<String> {
        let outer = self.place(Some(width), BAR + 2.0 * LINE);
        let rect = Rect::new(outer.x + LINE, outer.y + LINE, outer.w - 2.0 * LINE, BAR);
        let id = self.id(label);
        let side = PAD + self.width(lead);
        let t = self.typing(id, rect, rect.x + side, value, false);
        let s = self.style;
        self.fill(rect, s.field);
        if t.r.focused {
            self.outline(outer, s.accent);
        }
        self.text(Rect::new(rect.x + PAD, rect.y, side, rect.h), lead, s.dim);
        let inner = Rect::new(rect.x + side, rect.y, rect.w - side - PAD, rect.h);
        let room = (inner.w / self.letters(1).max(1.0)) as usize;
        self.typed_text(inner, &t, room, s.text);
        t.entered
    }

    /// `[wall          ]`, `room` letters wide between the brackets.
    pub fn text_field(&mut self, label: &str, value: &str, room: usize) -> Option<String> {
        let text = self.style.text;
        self.bracket_field(label, value, room, text).1
    }

    fn bracket_field(
        &mut self,
        label: &str,
        value: &str,
        room: usize,
        color: crate::renderer::Color,
    ) -> (Response, Option<String>) {
        let w = self.letters(room + 2);
        let rect = self.place(Some(w), ROW);
        let letter = self.letters(1);
        let id = self.id(label);
        let t = self.typing(id, rect, rect.x + letter, value, false);
        let s = self.style;
        let color = if self.is_enabled() { color } else { s.dim };
        let edge = if t.r.focused || t.r.hover { s.accent } else { color };
        self.text(rect, "[", edge);
        self.text(Rect::new(rect.x + w - letter, rect.y, letter, ROW), "]", edge);
        let inner = Rect::new(rect.x + letter, rect.y, w - 2.0 * letter, ROW);
        self.typed_text(inner, &t, room, color);
        (t.r, t.entered)
    }

    /// `Find: [          ]`, which follows each letter. Returns whether it
    /// changed.
    pub fn search(&mut self, label: &str, find: &mut String, room: usize) -> bool {
        let before = find.clone();
        self.row(ROW, |ui| {
            let id = ui.id(label);
            let used = !find.is_empty() || ui.state.focus == Some(id);
            let color = if used { ui.style.text } else { ui.style.dim };
            let word = format!("{label}: ");
            let w = ui.width(&word);
            let at = ui.place(Some(w), ROW);
            ui.text(at, &word, color);
            let (_, entered) = ui.bracket_field(label, find, room, color);
            if let Some(text) = entered {
                *find = text;
            } else if let Some((of, edit)) = &ui.state.edit {
                if *of == id {
                    *find = edit.text();
                }
            }
        });
        *find != before
    }

    /// What a field holds so far, while it is typed in. For a form whose button
    /// has to know at once whether there is something in it.
    pub fn typed_in(&self, label: &str) -> Option<String> {
        let id = self.id(label);
        self.state.edit.as_ref().filter(|(of, _)| *of == id).map(|(_, e)| e.text())
    }

    /// One character: `[s]`. Typing one is enough.
    pub fn letter_field(&mut self, label: &str, value: char) -> Option<char> {
        let id = self.id(label);
        let entered = self.text_field(label, &value.to_string(), 1);
        let typed = match &self.state.edit {
            Some((of, edit)) if *of == id && edit.changed() => Some(edit.text()),
            _ => entered,
        };
        // The last one, in case two were typed at once.
        let new = typed?.chars().last()?;
        self.state.edit = None;
        self.state.resting = Some(id);
        (new != value).then_some(new)
    }

    /// `[0.75]`: a number from `least` to `most`. Up and down change it by
    /// `step`. Something that is not a number changes nothing. A `room` of 0 is as
    /// narrow as the number, with a little more while it is typed in: `[48] x [30]`.
    pub fn number(
        &mut self,
        label: &str,
        value: f64,
        (least, most): (f64, f64),
        step: f64,
        room: usize,
    ) -> Option<f64> {
        let text = self.style.text;
        let shown = tidy(value);
        let id = self.id(label);
        let mut by = 0.0;
        if self.state.focus == Some(id) {
            by += step * f64::from(u8::from(self.state.input.take_key(KitKey::Up)));
            by -= step * f64::from(u8::from(self.state.input.take_key(KitKey::Down)));
        }
        let room = match room {
            0 => shown.len() + if self.state.focus == Some(id) { 2 } else { 0 },
            _ => room.max(shown.len()),
        };
        let (_, entered) = self.bracket_field(label, &shown, room, text);
        let mut new = entered.and_then(|t| t.trim().replace(',', ".").parse::<f64>().ok());
        if by != 0.0 {
            let typed = self.state.edit.take().map(|(_, e)| e.text());
            self.state.resting = Some(id);
            let from = typed.and_then(|t| t.trim().parse::<f64>().ok()).unwrap_or(value);
            new = Some(from + by);
        }
        let new = new.filter(|v| v.is_finite())?.clamp(least, most);
        // 0.1 + 0.2 is to show as 0.3.
        let new = (new * 1e6).round() / 1e6;
        (new != value).then_some(new)
    }

    /// `-  2  +`: a number that is mostly changed by its buttons.
    pub fn stepper(&mut self, label: &str, value: &mut i64, least: i64, most: i64) -> bool {
        let before = *value;
        self.row(BAR, |ui| {
            ui.gap(PAD);
            ui.named(label, |ui| {
                if ui.square("-") {
                    *value -= 1;
                }
                let rect = ui.place(Some(80.0), BAR);
                let id = ui.id("value");
                let t = ui.typing(id, rect, rect.x + PAD, &value.to_string(), false);
                let s = ui.style;
                ui.fill(rect, s.field);
                if t.r.focused {
                    ui.outline(rect, s.accent);
                }
                let inner = Rect::new(rect.x + PAD, rect.y, rect.w - 2.0 * PAD, rect.h);
                ui.typed_text(inner, &t, 6, s.text);
                if let Some(new) = t.entered.and_then(|t| t.trim().parse::<i64>().ok()) {
                    *value = new;
                }
                if ui.square("+") {
                    *value += 1;
                }
            });
            ui.note(label);
        });
        *value = (*value).clamp(least, most);
        *value != before
    }
    fn square(&mut self, sign: &str) -> bool {
        let rect = self.place(Some(30.0), BAR);
        let id = self.id(sign);
        let r = self.press(id, rect);
        let s = self.style;
        self.fill(rect, s.back);
        if r.hover && !r.held {
            self.fill_faint(rect, s.text, 0.10);
        }
        self.text_middle(rect, sign, s.text);
        if r.focused {
            self.ring(rect);
        }
        r.clicked
    }

    /// Longer text, in a box `h` high. Ctrl+Enter ends it, or Escape.
    pub fn text_area(&mut self, label: &str, value: &str, h: f32) -> Option<String> {
        let rect = self.place(None, h);
        let id = self.id(label);
        let t = self.typing(id, rect, rect.x + PAD, value, true);
        let s = self.style;
        self.fill(rect, s.field);
        let letter = self.letters(1).max(1.0);
        let room = ((rect.w - 2.0 * PAD) / letter).max(1.0) as usize;
        let fits = (((h - 8.0) / ROW).max(1.0)) as usize;
        // Break into lines, noting where each begins.
        let mut lines = vec![(0, String::new())];
        for (i, c) in t.text.chars().enumerate() {
            let full = lines.last().is_some_and(|(_, l)| l.chars().count() >= room);
            if c == '\n' || full {
                lines.push((if c == '\n' { i + 1 } else { i }, String::new()));
            }
            if let (true, Some((_, line))) = (c != '\n', lines.last_mut()) {
                line.push(c);
            }
        }
        let on = |at: usize| lines.iter().rposition(|(from, _)| *from <= at).unwrap_or(0);
        let first = t.cursor.map_or(0, |c| (on(c) + 1).saturating_sub(fits));
        if let (true, Some((x, y))) = (t.r.held, self.mouse_anywhere()) {
            let line = first + ((y - rect.y - 4.0) / ROW).max(0.0) as usize;
            if let Some((from, text)) = lines.get(line.min(lines.len() - 1)) {
                let column = ((x - rect.x - PAD) / letter).round().max(0.0) as usize;
                let at = from + column.min(text.chars().count());
                let keep = self.state.pointing;
                if let Some((_, edit)) = &mut self.state.edit {
                    edit.move_to(at, keep);
                }
                self.state.pointing = true;
            }
        }
        self.inside(rect, |ui| {
            for (n, (from, line)) in lines.iter().enumerate().skip(first).take(fits) {
                let y = rect.y + 4.0 + ROW * (n - first) as f32;
                let at = |c: usize| Rect::new(rect.x + PAD + letter * c as f32, y, rect.w, ROW);
                let len = line.chars().count();
                if let Some((a, b)) = t.selected {
                    let (a, b) =
                        (a.clamp(*from, from + len) - from, b.clamp(*from, from + len) - from);
                    let r = at(a);
                    ui.fill_faint(
                        Rect::new(r.x, y + 3.0, letter * (b - a) as f32, 20.0),
                        s.accent,
                        0.4,
                    );
                }
                ui.text(at(0), line, s.text);
                if let Some(c) = t.cursor.filter(|c| on(*c) == n) {
                    let r = at(c - from);
                    ui.fill(Rect::new(r.x, y + 3.0, letter, 20.0), s.accent);
                    let under: String = line.chars().skip(c - from).take(1).collect();
                    ui.text(r, &under, s.on_accent);
                }
            }
        });
        if t.r.focused {
            self.outline(rect, s.accent);
        }
        t.entered
    }
}

/// `2`, not `2.0`, and no tail of digits.
pub fn tidy(v: f64) -> String {
    let v = (v * 1e6).round() / 1e6;
    if v.fract() == 0.0 && v.abs() < 1e15 {
        format!("{}", v as i64)
    } else {
        format!("{v}")
    }
}
