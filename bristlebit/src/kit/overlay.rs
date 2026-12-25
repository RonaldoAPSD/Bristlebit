// kit/overlay.rs — parts that lie on top: dropdowns, menus, windows, hover help,
// messages, and places to drop something.
//
// Only one list or menu is open at a time (`KitState::popup`). It takes every
// key while it is. A press outside it closes it, and does nothing else: the
// press was meant for the list, not for whatever happened to be there.

use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::state::Id;
use super::style::{BAR, FONT, FONT_SMALL, LINE, PAD, ROW};
use super::ui::{contains, Response, Ui};

/// Popups lie above every window.
const POPUP_LAYER: u8 = 200;
/// How long the mouse rests on a part before its help shows, in seconds.
pub(super) const TOOLTIP_DELAY: f32 = 0.5;

/// One row of an open list or menu.
#[derive(Debug, Clone, Default)]
pub struct Item {
    pub text: String,
    /// The key that does the same, in grey at the right.
    pub key: String,
    /// `[x]` or `(o)` in front. `None` for no mark.
    pub mark: Option<Mark>,
    pub off: bool,
    /// A line under it.
    pub line: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    Tick(bool),
    Choice(bool),
}

impl Item {
    pub fn new(text: impl Into<String>) -> Self {
        Item { text: text.into(), ..Item::default() }
    }
    pub fn key(mut self, key: &str) -> Self {
        self.key = key.into();
        self
    }
    pub fn mark(mut self, mark: Mark) -> Self {
        self.mark = Some(mark);
        self
    }
    /// It shows, but cannot be chosen.
    pub fn off_if(mut self, off: bool) -> Self {
        self.off = off;
        self
    }
    /// A line under it: the end of a group.
    pub fn then_line(mut self) -> Self {
        self.line = true;
        self
    }
    fn shown(&self) -> String {
        let sign = |on: bool, c: char| if on { c } else { ' ' };
        match self.mark {
            None => self.text.clone(),
            Some(Mark::Tick(on)) => format!("[{}] {}", sign(on, 'x'), self.text),
            Some(Mark::Choice(on)) => format!("({}) {}", sign(on, 'o'), self.text),
        }
    }
}

/// How an open list looks. A dropdown's rows are as high as a form's; a menu is
/// a little tighter, with smaller letters.
#[derive(Clone, Copy)]
struct Form {
    row: f32,
    font: f32,
    /// Above the first and under the last of a group.
    pad: f32,
}
const DROPDOWN: Form = Form { row: ROW, font: FONT, pad: 0.0 };
const MENU: Form = Form { row: 25.0, font: FONT_SMALL, pad: 5.0 };

/// What a message is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum News {
    Good,
    Bad,
    /// Something to look at, in amber.
    Look,
}

impl Ui<'_, '_> {
    fn popup_open(&self, id: Id) -> bool {
        self.state.popup.is_some_and(|(of, _)| of == id)
    }
    fn open_popup(&mut self, id: Id, at: usize) {
        self.state.popup = Some((id, at));
        self.state.popup_scroll = 0.0;
        self.state.mouse_was = self.state.input.mouse;
        self.state.edit = None;
    }

    /// The open list of part `id`, under `anchor`. Returns the row that was
    /// chosen. `stays` keeps it open after that, for ticking several.
    fn popup(
        &mut self,
        id: Id,
        anchor: Rect,
        items: &[Item],
        form: Form,
        stays: bool,
    ) -> Option<usize> {
        let (_, mut at) = self.state.popup.filter(|(of, _)| *of == id)?;
        self.state.keep_popup();
        let s = self.style;
        let small = |ui: &mut Self, t: &str| ui.width_sized(t, form.font);
        let mut wide: f32 = 0.0;
        for item in items {
            let key = if item.key.is_empty() { 0.0 } else { small(self, &item.key) + 2.0 * PAD };
            wide = wide.max(small(self, &item.shown()) + key);
        }
        let lines = items.iter().filter(|i| i.line).count() as f32;
        let high = form.row * items.len() as f32 + 2.0 * form.pad + lines * (LINE + 2.0 * form.pad);
        // Under the part if there is room, else above it, and never off the
        // screen. One that is too long scrolls.
        let screen = self.screen();
        // Rounded up: half a pixel less would cut the last letter.
        let w = (wide + 2.0 * PAD + 2.0 * LINE).max(anchor.w).min(screen.w).ceil();
        let below = screen.y + screen.h - (anchor.y + anchor.h);
        let above = anchor.y - screen.y;
        let whole = high + 2.0 * LINE;
        let up = whole > below && above > below;
        let h = whole.min(if up { above } else { below }).max(form.row + 2.0 * LINE);
        let y = if up { anchor.y - h } else { anchor.y + anchor.h };
        let x = anchor.x.min(screen.x + screen.w - w).max(screen.x);
        let all = Rect::new(x, y, w, h);
        let body = Rect::new(x + LINE, y + LINE, w - 2.0 * LINE, h - 2.0 * LINE);
        self.state.add_cover(all, POPUP_LAYER);

        let mut tops = Vec::with_capacity(items.len());
        let mut top = form.pad;
        for item in items {
            tops.push(top);
            top += form.row + if item.line { LINE + 2.0 * form.pad } else { 0.0 };
        }

        // Keys first: they may move what is marked out of view.
        let count = items.len();
        let mut chosen = None;
        let step = |from: usize, back: bool| {
            let next = |n: usize| if back { (n + count - 1) % count } else { (n + 1) % count };
            let mut n = next(from);
            while items[n].off && n != from {
                n = next(n);
            }
            n
        };
        let mut moved = false;
        if count > 0 {
            at = at.min(count - 1);
            let (keys, text) = (std::mem::take(&mut self.state.input.keys), {
                std::mem::take(&mut self.state.input.text)
            });
            for press in keys {
                moved = true;
                match press.key {
                    KitKey::Up => at = step(at, true),
                    KitKey::Down => at = step(at, false),
                    KitKey::Home => at = step(count - 1, false),
                    KitKey::End => at = step(0, true),
                    KitKey::Confirm => chosen = Some(at),
                    KitKey::Space if stays => chosen = Some(at),
                    KitKey::Cancel | KitKey::Next | KitKey::Previous => self.state.popup = None,
                    // Left for a menu bar, which opens the next menu.
                    KitKey::Left | KitKey::Right => self.state.input.keys.push(press),
                    _ => {}
                }
            }
            // "Letters: jump to an item."
            if let Some(ch) = text.chars().rfind(|c| c.is_alphanumeric()) {
                let starts = |n: &usize| {
                    // Of a file it is the name, and not the folder in front of it.
                    let name = items[*n].text.rsplit('/').next().unwrap_or_default();
                    let first = name.chars().next();
                    first.is_some_and(|f| f.to_lowercase().eq(ch.to_lowercase()))
                };
                if let Some(n) = (1..=count).map(|n| (at + n) % count).find(starts) {
                    at = n;
                    moved = true;
                }
            }
        }
        let most = (high - body.h).max(0.0);
        let mut scroll = self.state.popup_scroll;
        if let (true, Some(top)) = (moved, tops.get(at)) {
            scroll = scroll.clamp((top + form.row - body.h).max(0.0), top.max(0.0));
        }

        let mouse = self.state.input.mouse;
        let over_all = mouse.is_some_and(|m| contains(all, m));
        if over_all {
            scroll -= std::mem::take(&mut self.state.input.wheel) * 2.0 * form.row;
        }
        scroll = scroll.clamp(0.0, most).round();
        let row = |n: usize| Rect::new(body.x, body.y + tops[n] - scroll, body.w, form.row);
        self.state.popup_rows = (0..count).map(row).collect();
        let over = mouse.filter(|m| contains(body, *m));
        let over = over.and_then(|m| (0..count).find(|n| contains(row(*n), m)));
        let mouse_moved = self.mouse_moved();
        if let Some(n) = over.filter(|n| !items[*n].off && mouse_moved) {
            at = n;
        }
        if self.state.input.pressed && !self.state.popup_new {
            self.state.input.pressed = false;
            if !over_all {
                self.state.popup = None;
            }
        } else if self.state.input.released && over.is_some() {
            // Let go on a row: a click, or a press on the part dragged to it.
            chosen = over;
            self.state.active = None;
        }
        self.state.popup_new = false;
        let chosen = chosen.filter(|n| !items[*n].off);
        if let Some(open) = &mut self.state.popup {
            open.1 = at;
        }
        self.state.popup_scroll = scroll;
        if chosen.is_some() && !stays {
            self.state.popup = None;
        }

        self.later_clip(None);
        self.later_fill(all, s.back);
        self.later_fill(body, s.field);
        self.later_clip(Some(body));
        for (n, item) in items.iter().enumerate() {
            let r = row(n);
            if r.y > body.y + body.h || r.y + form.row < body.y {
                continue;
            }
            let on = n == at && !item.off;
            if on {
                self.later_fill(r, s.accent);
            }
            let color = match (item.off, on) {
                (true, _) => s.dim,
                (_, true) => s.on_accent,
                _ => s.text,
            };
            let inner = Rect::new(r.x + PAD, r.y, r.w - 2.0 * PAD, r.h);
            self.later_text(inner, &item.shown(), form.font, color);
            let key = small(self, &item.key);
            let at_right = Rect::new(inner.x + inner.w - key, r.y, key + 1.0, r.h);
            self.later_text(at_right, &item.key, form.font, if on { s.on_accent } else { s.dim });
            if item.line {
                let y = r.y + form.row + form.pad;
                self.later_fill(Rect::new(body.x, y, body.w, LINE), s.back);
            }
        }
        self.later_clip(None);
        chosen
    }

    fn mouse_moved(&mut self) -> bool {
        // Resting under the mouse, a list moved by the keys must not jump back.
        let at = self.state.input.mouse;
        std::mem::replace(&mut self.state.mouse_was, at) != at
    }

    /// Opens or closes the list of a part that was pressed. Also by Alt-free
    /// keys: Enter, Space and Down.
    fn opens(&mut self, id: Id, rect: Rect, at: usize) -> Response {
        let was_pressed = self.state.input.pressed;
        let mut r = self.touch(id, rect, true);
        let open = self.popup_open(id);
        if open && r.held && was_pressed && !self.state.input.pressed {
            // A second press on the part closes its list again.
            self.state.popup = None;
            self.state.pointing = self.state.input.down;
        }
        let mut press = r.held && self.state.active == Some(id) && !open && !self.state.pointing;
        if r.focused && !open {
            let input = &mut self.state.input;
            press |= input.take_key(KitKey::Confirm)
                || input.take_key(KitKey::Space)
                || input.take_key(KitKey::Down);
            self.leave_by_arrows(rect);
        }
        if press {
            self.open_popup(id, at);
            self.state.popup_new = true;
            // Until the mouse is let go this is still the same press.
            self.state.pointing = self.state.input.down;
        }
        r.clicked = false;
        r
    }

    /// Opens the list of the dropdown `label`, as a click on it would. Call it just
    /// before that dropdown.
    pub fn open_list(&mut self, label: &str) {
        let id = self.id(label);
        self.give_keyboard(id);
        self.open_popup(id, 0);
        self.state.popup = Some((id, 0));
    }

    /// `[Stand still  v]`, `room` letters wide between the brackets. Returns
    /// the row that was chosen, if it is another one. With nothing to show it
    /// is a quiet `(none)`, until the mouse or the keyboard comes near.
    pub fn dropdown(
        &mut self,
        label: &str,
        shown: &str,
        room: usize,
        items: &[Item],
        at: Option<usize>,
    ) -> Option<usize> {
        let w = self.letters(room + 2);
        let rect = self.place(Some(w), ROW);
        let id = self.id(label);
        let r = self.opens(id, rect, at.unwrap_or(0));
        let s = self.style;
        let letter = self.letters(1);
        let near = r.hover || r.focused || self.popup_open(id);
        if shown.is_empty() && !near {
            self.text(rect, "(none)", s.dim);
        } else {
            let edge = match (near, self.is_enabled()) {
                (true, _) => s.accent,
                (_, true) => s.text,
                _ => s.dim,
            };
            let color = if self.is_enabled() && !shown.is_empty() { s.text } else { s.dim };
            self.text(rect, "[", edge);
            let inner = Rect::new(rect.x + letter, rect.y, letter * (room - 2) as f32, ROW);
            self.text(inner, if shown.is_empty() { "none" } else { shown }, color);
            let end = Rect::new(rect.x + w - 2.0 * letter, rect.y, 2.0 * letter, ROW);
            self.text(end, "v]", edge);
        }
        if r.focused && !self.popup_open(id) {
            self.ring_beside(rect);
        }
        self.popup(id, rect, items, DROPDOWN, false).filter(|n| Some(*n) != at)
    }

    /// A place of the host's own that opens a list, such as a `[ + ]` in a box. It
    /// draws only `words`, in the middle, and the line around it. Returns the row
    /// that was chosen.
    pub fn list_in(&mut self, rect: Rect, words: &str, items: &[Item]) -> Option<usize> {
        let id = self.id(words);
        let r = self.opens(id, rect, 0);
        let s = self.style;
        let is_open = self.popup_open(id);
        let color = match (self.is_enabled(), r.hover || is_open) {
            (false, _) => s.dim,
            (_, true) => s.text,
            _ => s.accent,
        };
        self.text_middle(rect, words, color);
        if r.focused && !is_open {
            self.ring_inside(rect);
        }
        self.popup(id, rect, items, MENU, false)
    }

    /// The same with several ticks: `[player, wall  v]`. Returns the row whose
    /// tick was pressed. Stays open.
    pub fn several(
        &mut self,
        label: &str,
        shown: &str,
        room: usize,
        items: &[Item],
    ) -> Option<usize> {
        let id = self.id(label);
        let w = self.letters(room + 2);
        let rect = self.place(Some(w), ROW);
        let r = self.opens(id, rect, 0);
        let s = self.style;
        let letter = self.letters(1);
        let edge = if r.hover || r.focused || self.popup_open(id) { s.accent } else { s.text };
        self.text(rect, "[", edge);
        let inner = Rect::new(rect.x + letter, rect.y, letter * (room - 2) as f32, ROW);
        self.text(inner, shown, s.text);
        self.text(Rect::new(rect.x + w - 2.0 * letter, rect.y, 2.0 * letter, ROW), "v]", edge);
        if r.focused && !self.popup_open(id) {
            self.ring_beside(rect);
        }
        self.popup(id, rect, items, DROPDOWN, true)
    }

    /// A dropdown in a box, for a panel or window of its own.
    pub fn dropdown_box(
        &mut self,
        label: &str,
        width: f32,
        items: &[Item],
        at: usize,
    ) -> Option<usize> {
        let outer = self.place(Some(width), BAR + 2.0 * LINE);
        let rect = Rect::new(outer.x + LINE, outer.y + LINE, outer.w - 2.0 * LINE, BAR);
        let id = self.id(label);
        let r = self.opens(id, rect, at);
        let s = self.style;
        self.fill(rect, s.field);
        if r.hover || r.focused || self.popup_open(id) {
            self.outline(outer, s.accent);
        }
        let inner = Rect::new(rect.x + PAD, rect.y, rect.w - 2.0 * PAD, BAR);
        let shown = items.get(at).map(|i| i.shown()).unwrap_or_default();
        self.text(inner, &shown, s.text);
        self.text_right(inner, "v", s.text);
        // The list is a little wider than the box, and just under it.
        let anchor = Rect::new(rect.x, rect.y, rect.w + PAD, BAR + LINE + 1.0);
        self.popup(id, anchor, items, DROPDOWN, false).filter(|n| *n != at)
    }

    /// The menus along the top. Returns the menu and the item that was chosen.
    pub fn menu_bar(&mut self, h: f32, menus: &[(&str, Vec<Item>)]) -> Option<(usize, usize)> {
        let s = self.style;
        let mut chosen = None;
        let ids: Vec<Id> = menus.iter().map(|(name, _)| self.id(name)).collect();
        let open = ids.iter().position(|id| self.popup_open(*id));
        let mut go = None;
        self.row(h, |ui| {
            for (n, (name, items)) in menus.iter().enumerate() {
                let w = (ui.width(name) + 2.0 * PAD).round();
                let rect = ui.place(Some(w), h);
                let r = ui.opens(ids[n], rect, 0);
                // With one open, resting on another opens that instead.
                let over = ui.state.input.mouse.is_some_and(|m| contains(rect, m));
                if open.is_some_and(|o| o != n) && over {
                    go = Some(n);
                }
                let lit = open == Some(n);
                if lit {
                    ui.fill(rect, s.accent);
                }
                let color = match (lit, r.hover) {
                    (true, _) => s.on_accent,
                    (_, true) => s.accent,
                    _ => s.text,
                };
                ui.text(Rect::new(rect.x + PAD, rect.y, w, h), name, color);
                if r.focused && open.is_none() {
                    ui.ring_inside(rect);
                }
                if let Some(item) = ui.popup(ids[n], rect, items, MENU, false) {
                    chosen = Some((n, item));
                }
            }
        });
        if let Some(o) = open {
            if self.state.input.take_key(KitKey::Right) {
                go = Some((o + 1) % menus.len());
            } else if self.state.input.take_key(KitKey::Left) {
                go = Some((o + menus.len() - 1) % menus.len());
            }
        }
        if let (Some(n), None) = (go, chosen) {
            self.open_popup(ids[n], 0);
            self.state.set_focus(Some(ids[n]));
            self.state.popup = Some((ids[n], 0));
        }
        chosen
    }

    /// Opens the menu `name` where the mouse is: for a right click.
    pub fn open_menu(&mut self, name: &str) {
        let id = self.id(name);
        let at = self.state.input.mouse.unwrap_or_default();
        self.open_popup(id, 0);
        self.state.popup_new = true;
        self.state.menu_at = at;
    }
    /// The same at a place of the host's choosing: over something the kit does not
    /// draw, it does not know where the mouse is.
    pub fn open_menu_at(&mut self, name: &str, at: (f32, f32)) {
        self.open_menu(name);
        self.state.menu_at = at;
    }
    /// The menu `name`, while it is open. Returns the item that was chosen.
    /// `title` stands above it in amber.
    pub fn context_menu(&mut self, name: &str, title: &str, items: &[Item]) -> Option<usize> {
        let id = self.id(name);
        if !self.popup_open(id) {
            return None;
        }
        let (x, y) = self.state.menu_at;
        let s = self.style;
        let w = (self.width_sized(title, FONT_SMALL) + 2.0 * PAD).max(120.0);
        let anchor = Rect::new(x, y, w, if title.is_empty() { 0.0 } else { BAR });
        let chosen = self.popup(id, anchor, items, MENU, false);
        if !title.is_empty() {
            let wide = self.state.last_cover().map_or(w, |r| r.w);
            let bar = Rect::new(anchor.x, y, wide, BAR);
            self.state.add_cover(bar, POPUP_LAYER);
            self.later_fill(bar, s.accent);
            let inner = Rect::new(bar.x + PAD, bar.y, bar.w - PAD, BAR);
            self.later_text(inner, title, FONT_SMALL, s.on_accent);
        }
        chosen
    }

    /// A window over everything else, `size` big and in the middle, or at
    /// `area` if one is given. Returns whether it was closed, by its X or by
    /// Escape.
    pub fn window(&mut self, title: &str, area: Rect, add: impl FnOnce(&mut Self)) -> bool {
        const TITLE: f32 = 30.0;
        let mut closed = false;
        self.on_top(area, |ui| {
            let s = ui.style;
            ui.fill(area, s.panel);
            let inside =
                Rect::new(area.x + LINE, area.y + LINE, area.w - 2.0 * LINE, area.h - 2.0 * LINE);
            let bar = Rect::new(inside.x, inside.y, inside.w, TITLE);
            closed = ui.title_in(bar, title, true).closed;
            let top = TITLE + PAD;
            let body = Rect::new(
                inside.x + PAD,
                inside.y + top,
                inside.w - 2.0 * PAD,
                (inside.h - top).max(0.0),
            );
            ui.named(title, |ui| ui.inside(body, add));
            ui.outline(area, s.accent);
        });
        closed |= self.state.popup.is_none() && self.state.input.take_key(KitKey::Cancel);
        closed
    }
    /// A place in the middle of the screen, `w` by `h`.
    pub fn middle(&self, w: f32, h: f32) -> Rect {
        let s = self.screen();
        let (w, h) = (w.min(s.w), h.min(s.h));
        Rect::new(((s.w - w) / 2.0).round(), ((s.h - h) / 2.0).round(), w, h)
    }
    /// A small panel that opens under something and holds any parts: the list
    /// of layers. Returns `false` once the player presses beside it.
    pub fn sheet_under(&mut self, area: Rect, add: impl FnOnce(&mut Self)) -> bool {
        let outside = self.state.input.pressed
            && self.state.popup.is_none()
            && !self.state.input.mouse.is_some_and(|m| contains(area, m));
        self.on_top(area, |ui| {
            let s = ui.style;
            ui.fill(area, s.back);
            let body =
                Rect::new(area.x + LINE, area.y + LINE, area.w - 2.0 * LINE, area.h - 2.0 * LINE);
            ui.fill(body, s.field);
            ui.inside(body, add);
        });
        let cancel = self.state.popup.is_none() && self.state.input.take_key(KitKey::Cancel);
        !outside && !cancel
    }

    /// Help for a part, once the mouse has rested on it for a moment.
    pub fn help(&mut self, of: Response, text: &str) {
        let id = self.id(text);
        let mine = self.state.tooltip.is_some_and(|(i, _)| i == id);
        if !of.hover || of.held || self.state.is_beneath(self.layer) {
            if mine {
                self.state.tooltip = None;
            }
            return;
        }
        if !mine {
            self.state.tooltip = Some((id, self.state.input.time));
            return;
        }
        let since = self.state.tooltip.map_or(0.0, |(_, t)| t);
        if self.state.input.time - since < TOOLTIP_DELAY {
            return;
        }
        let at = Rect::new(of.rect.x + of.rect.w + PAD, of.rect.y, 0.0, 0.0);
        self.show_help(at.x, at.y, text);
    }
    /// The same, at once, at a fixed place.
    pub fn show_help(&mut self, x: f32, y: f32, text: &str) {
        let s = self.style;
        let lines = self.wrap(text, 300.0);
        let mut w: f32 = 0.0;
        for line in &lines {
            w = w.max(self.width(line));
        }
        let (w, h) = (w + 2.0 * PAD + 2.0 * LINE, lines.len() as f32 * ROW + 12.0);
        let screen = self.screen();
        let x = x.min(screen.w - w).max(0.0);
        let y = y.min(screen.h - h).max(0.0);
        self.later_clip(None);
        self.later_fill(Rect::new(x, y, w, h), s.field);
        self.later_outline(Rect::new(x, y, w, h), s.back);
        for (n, line) in lines.iter().enumerate() {
            let at = Rect::new(x + LINE + PAD, y + 6.0 + ROW * n as f32, w, ROW);
            self.later_text(at, line, FONT, s.text);
        }
    }

    /// A line of news: `ok Saved Town`. Returns whether `action` was pressed.
    pub fn message(&mut self, news: News, text: &str, action: Option<&str>) -> bool {
        let s = self.style;
        let rect = self.place(None, 30.0);
        self.fill(rect, s.field);
        let (sign, color) = match news {
            News::Good => ("ok", s.good),
            News::Bad => ("!", s.danger),
            News::Look => ("!", s.accent),
        };
        let mut pressed = false;
        self.inside(rect, |ui| {
            ui.space(2.0);
            ui.row(ROW, |ui| {
                ui.space(PAD);
                ui.label_as(sign, color);
                ui.at_x(40.0);
                ui.label(text);
                if let Some(action) = action {
                    let two = ui.letters(2);
                    ui.space(two);
                    pressed = ui.link(action);
                }
            });
        });
        self.space(6.0);
        pressed
    }

    /// Where something that is being dragged can be let go. `here` is whether
    /// the mouse is on it.
    pub fn drop_place(&mut self, area: Rect, lines: &[&str], here: bool) {
        let s = self.style;
        let color = if here { s.accent } else { s.dim };
        let (back, faint) = if here { (s.accent, 0.28) } else { (s.panel, 0.55) };
        self.fill_faint(area, back, faint);
        // Dashes of 6 with 3 between them.
        let step = 9.0;
        let mut at = 0.0;
        while at < area.w {
            let w = 6.0_f32.min(area.w - at);
            for y in [area.y, area.y + area.h - 3.0] {
                self.fill(Rect::new(area.x + at, y, w, 3.0), color);
            }
            at += step;
        }
        at = 0.0;
        while at < area.h {
            let h = 6.0_f32.min(area.h - at);
            for x in [area.x, area.x + area.w - 3.0] {
                self.fill(Rect::new(x, area.y + at, 3.0, h), color);
            }
            at += step;
        }
        let text = if here { s.accent } else { s.text };
        let top = area.y + (area.h - 20.0 * lines.len() as f32) / 2.0;
        for (n, line) in lines.iter().enumerate() {
            let at = Rect::new(area.x, top + 20.0 * n as f32, area.w, 20.0);
            self.text_middle(at, line, text);
        }
    }

    /// `text` in lines no wider than `w`. Keeps the breaks that are in it.
    pub fn wrap(&mut self, text: &str, w: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for part in text.split('\n') {
            let mut line = String::new();
            for word in part.split(' ') {
                let longer = if line.is_empty() { word.into() } else { format!("{line} {word}") };
                if !line.is_empty() && self.width(&longer) > w {
                    lines.push(std::mem::replace(&mut line, word.into()));
                } else {
                    line = longer;
                }
            }
            lines.push(line);
        }
        lines
    }
}
