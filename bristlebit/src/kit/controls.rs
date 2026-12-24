// kit/controls.rs — parts that are pressed: buttons, tick boxes, choices, tabs,
// and the slider.
//
// They look as in docs/ui/04-ui-kit.png: everything that can be pressed has
// brackets, so it can be told from plain text without colour.

use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::style::{BAR, GAP, PAD, ROW};
use super::ui::{Response, Ui};

/// What a button is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Look {
    /// One of several things to do.
    Quiet,
    /// The thing most people want. In a window, Enter does it.
    Primary,
    /// Something that destroys work.
    Danger,
}

impl Ui<'_, '_> {
    pub fn button(&mut self, label: &str) -> bool {
        self.button_as(label, Look::Quiet).clicked
    }
    pub fn primary(&mut self, label: &str) -> bool {
        self.button_as(label, Look::Primary).clicked
    }
    pub fn danger(&mut self, label: &str) -> bool {
        self.button_as(label, Look::Danger).clicked
    }

    pub fn button_as(&mut self, label: &str, look: Look) -> Response {
        let text = format!("[ {label} ]");
        let w = self.width(&text) + 2.0 * PAD;
        let rect = self.place(Some(w), BAR);
        self.button_in(rect, label, look)
    }
    /// `[Save]`: the same without the spaces, for three in a narrow panel.
    pub fn tight_button(&mut self, label: &str, look: Look) -> Response {
        let text = format!("[{label}]");
        let w = self.width(&text) + 2.0 * PAD;
        let rect = self.place(Some(w), BAR);
        self.button_with(rect, label, &text, look)
    }
    /// A tall button as wide as the region.
    pub fn wide_button(&mut self, label: &str, look: Look) -> bool {
        let rect = self.place(None, 44.0);
        self.space(GAP);
        self.button_in(rect, label, look).clicked
    }

    fn button_in(&mut self, rect: Rect, label: &str, look: Look) -> Response {
        self.button_with(rect, label, &format!("[ {label} ]"), look)
    }
    fn button_with(&mut self, rect: Rect, label: &str, words: &str, look: Look) -> Response {
        let id = self.id(label);
        let mut r = self.press(id, rect);
        if look == Look::Primary && self.layer > 0 && self.is_enabled() {
            // "Enter: the amber button", unless another button has the keyboard.
            r.clicked |= !self.state.on_button && self.state.input.take_key(KitKey::Confirm);
        }
        self.state.button_focused |= r.focused;
        let s = self.style;
        let (back, text) = match look {
            _ if !self.is_enabled() => (None, s.dim),
            Look::Quiet => (Some(s.back), s.text),
            Look::Primary => (Some(s.accent), s.on_accent),
            Look::Danger => (Some(s.danger), s.on_accent),
        };
        if let Some(back) = back {
            self.fill(rect, back);
            if r.hover && !r.held {
                self.fill_faint(rect, s.text, 0.10);
            }
        }
        let inner = Rect::new(rect.x + PAD, rect.y, rect.w - PAD, rect.h);
        self.text(inner, words, text);
        if r.focused {
            self.ring(rect);
        }
        r
    }

    /// A button that is only text: `[ + Add stat ]`.
    pub fn link(&mut self, label: &str) -> bool {
        let accent = self.style.accent;
        self.bracketed(&format!("[ {label} ]"), accent).clicked
    }
    /// A short one in plain text: `[-]`.
    pub fn small(&mut self, label: &str) -> bool {
        let text = self.style.text;
        self.bracketed(&format!("[{label}]"), text).clicked
    }
    /// The same, in amber while it is the one in use: `[All]`.
    pub fn small_on(&mut self, label: &str, on: bool) -> bool {
        let color = if on { self.style.accent } else { self.style.text };
        self.bracketed(&format!("[{label}]"), color).clicked
    }
    fn bracketed(&mut self, text: &str, color: crate::renderer::Color) -> Response {
        let w = self.width(text);
        let rect = self.place(Some(w), ROW);
        let id = self.id(text);
        let r = self.press(id, rect);
        let color = match (self.is_enabled(), r.hover) {
            (false, _) => self.style.dim,
            (true, true) => self.style.text,
            _ => color,
        };
        self.text(rect, text, color);
        if r.focused {
            self.ring_beside(rect);
        }
        r
    }

    /// `[x] Solid`. Returns whether it was changed.
    pub fn checkbox(&mut self, label: &str, on: &mut bool) -> bool {
        let clicked = self.mark(label, ['[', if *on { 'x' } else { ' ' }, ']']).clicked;
        *on ^= clicked;
        clicked
    }
    /// `(o) Sprites`. Returns whether it was picked just now.
    pub fn radio(&mut self, label: &str, on: bool) -> bool {
        self.mark(label, ['(', if on { 'o' } else { ' ' }, ')']).clicked && !on
    }
    fn mark(&mut self, label: &str, mark: [char; 3]) -> Response {
        let text = format!("{}{}{} {label}", mark[0], mark[1], mark[2]);
        let w = self.width(&text);
        let rect = self.place(Some(w), ROW);
        let id = self.id(label);
        let r = self.press(id, rect);
        let s = self.style;
        let color = if self.is_enabled() { s.text } else { s.dim };
        self.text(rect, &text, color);
        if r.hover {
            // Only the mark: a whole bright line would look chosen.
            let mark = self.letters(3);
            self.fill_faint(Rect::new(rect.x, rect.y + 3.0, mark, ROW - 6.0), s.text, 0.12);
        }
        if r.focused {
            self.ring_beside(rect);
        }
        r
    }

    /// Tabs on top of a panel. Returns whether another one was picked.
    pub fn tabs(&mut self, at: &mut usize, names: &[&str]) -> bool {
        let before = *at;
        self.row(BAR, |ui| {
            for (i, name) in names.iter().enumerate() {
                if ui.named([i as u8], |ui| ui.tab(name, i == *at)).clicked {
                    *at = i;
                }
            }
        });
        *at != before
    }
    /// One tab, for strips that hold other things as well.
    pub fn tab(&mut self, name: &str, on: bool) -> Response {
        const SIDE: f32 = 12.0;
        let w = self.width(name) + 2.0 * SIDE;
        let rect = self.place(Some(w), BAR);
        let s = self.style;
        let id = self.id(name);
        let r = self.press(id, rect);
        let color = match (on, r.hover) {
            (true, _) => s.on_accent,
            (_, true) => s.text,
            _ => s.dim,
        };
        if on {
            self.fill(rect, s.accent);
        }
        self.text(Rect::new(rect.x + SIDE, rect.y, w - SIDE, rect.h), name, color);
        if r.focused {
            self.ring_inside(rect);
        }
        r
    }
    /// `[ Map ]`: a page of the whole program, `h` high.
    pub fn page_tab(&mut self, name: &str, on: bool, h: f32) -> bool {
        let text = format!("[ {name} ]");
        let w = self.width(&text) + 2.0 * PAD;
        let rect = self.place(Some(w), h);
        let s = self.style;
        let id = self.id(name);
        let r = self.press(id, rect);
        if on {
            self.fill(rect, s.accent);
        } else if r.hover {
            self.fill(rect, s.back);
        }
        let color = match (on, self.is_enabled()) {
            (true, _) => s.on_accent,
            (_, true) => s.text,
            _ => s.dim,
        };
        self.text(Rect::new(rect.x + PAD, rect.y, w - PAD, h), &text, color);
        if r.focused {
            self.ring_inside(rect);
        }
        r.clicked
    }
    /// A word that is amber while it is the one in use: a tool, a filter.
    pub fn pill(&mut self, name: &str, on: bool) -> bool {
        let side = if on { PAD } else { 0.0 };
        let w = self.width(name) + 2.0 * side;
        let rect = self.place(Some(w), ROW);
        let s = self.style;
        let id = self.id(name);
        let r = self.press(id, rect);
        if on {
            self.fill(Rect::new(rect.x, rect.y + 3.0, rect.w, 20.0), s.accent);
        }
        let color = match (on, r.hover) {
            (true, _) => s.on_accent,
            (_, true) => s.accent,
            _ => s.text,
        };
        self.text(Rect::new(rect.x + side, rect.y, w - side, ROW), name, color);
        if r.focused {
            self.ring_inside(rect);
        }
        r.clicked
    }

    /// `[##########------] 60`: drag it, or use the left and right arrows.
    /// Goes from 0 to `most`. Returns whether it was moved.
    pub fn slider(&mut self, label: &str, value: &mut f32, most: f32) -> bool {
        let id = self.id(label);
        let w = self.letters(BAR_LETTERS + 2);
        let rect = self.place(Some(w), ROW);
        let r = self.touch(id, rect, true);
        let before = *value;
        let letter = self.letters(1);
        if let (true, Some((x, _))) = (r.held, self.mouse_anywhere()) {
            let part = (x - rect.x - letter) / (letter * BAR_LETTERS as f32);
            *value = (part.clamp(0.0, 1.0) * most).round();
        }
        if r.focused {
            let step = most / 20.0;
            if self.state.input.take_key(KitKey::Left) {
                *value -= step;
            }
            if self.state.input.take_key(KitKey::Right) {
                *value += step;
            }
            self.leave_by_arrows(rect);
        }
        // Not a number would stay one for ever.
        *value = if value.is_finite() { value.clamp(0.0, most) } else { 0.0 };
        let accent = self.style.accent;
        self.bar_in(rect, *value / most.max(f32::MIN_POSITIVE), accent);
        if r.focused {
            self.ring_beside(rect);
        }
        *value != before
    }

    /// How far something has come, from 0 to 1.
    pub fn progress(&mut self, part: f32) {
        let w = self.letters(BAR_LETTERS + 2);
        let rect = self.place(Some(w), ROW);
        let good = self.style.good;
        self.bar_in(rect, part, good);
    }

    fn bar_in(&mut self, rect: Rect, part: f32, color: crate::renderer::Color) {
        let full = (part.clamp(0.0, 1.0) * BAR_LETTERS as f32).round() as usize;
        let letter = self.letters(1);
        let at = |n: usize| Rect::new(rect.x + letter * n as f32, rect.y, rect.w, rect.h);
        let s = self.style;
        self.text(at(0), "[", s.text);
        self.text(at(1), &"#".repeat(full), color);
        self.text(at(1 + full), &"-".repeat(BAR_LETTERS - full), s.dim);
        self.text(at(1 + BAR_LETTERS), "]", s.text);
    }
}

const BAR_LETTERS: usize = 16;
