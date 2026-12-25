// kit/panels.rs — parts that hold other parts: panels, folding sections, forms,
// scrolled areas, and two areas with a movable gap between them.

use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::style::{BAR, GAP, INDENT, PAD, ROW};
use super::ui::{Response, Ui};

/// How many letters wide the names in a form are.
const NAME_LETTERS: usize = 11;

/// Which way two areas lie.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Side by side: the gap moves left and right.
    Beside,
    /// One above the other.
    Below,
}

/// What the player did to a panel's title.
#[derive(Debug, Clone, Copy, Default)]
pub struct Title {
    pub closed: bool,
    /// The title itself, for dragging the panel.
    pub bar: Response,
}

impl Ui<'_, '_> {
    /// A panel: its title, and its parts below. Fills `area`.
    pub fn panel<R>(
        &mut self,
        area: Rect,
        title: &str,
        closes: bool,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (Title, R) {
        let s = self.style;
        self.fill(area, s.panel);
        let bar = Rect::new(area.x, area.y, area.w, BAR.min(area.h));
        let head = self.title_in(bar, title, closes);
        let body = Rect::new(area.x, area.y + bar.h, area.w, area.h - bar.h);
        let result = self.named(title, |ui| ui.inside(body, add));
        (head, result)
    }

    /// Only the title of a panel.
    pub fn title_in(&mut self, bar: Rect, title: &str, closes: bool) -> Title {
        let s = self.style;
        self.fill(bar, s.title);
        let mut out = Title::default();
        let id = self.id(title);
        if closes {
            let x = Rect::new(bar.x + bar.w - BAR, bar.y, BAR, bar.h);
            let r = self.touch(id.with("close"), x, false);
            out.closed = r.clicked;
            let color = if r.hover { s.accent } else { s.text };
            self.text_right(Rect::new(x.x, bar.y, BAR - PAD, bar.h), "X", color);
        }
        out.bar = self.touch(id.with("title"), bar, false);
        let room = bar.w - PAD - if closes { BAR } else { PAD };
        self.text(Rect::new(bar.x + PAD, bar.y, room, bar.h), title, s.text);
        out
    }

    /// The amber line that says what is shown: a name, and where it is.
    pub fn headline(&mut self, name: &str, right: &str) {
        let s = self.style;
        let rect = self.place(None, ROW);
        self.fill(rect, s.accent);
        let inner = Rect::new(rect.x + PAD, rect.y, rect.w - 2.0 * PAD, ROW);
        let w = self.width(right);
        self.text(
            Rect::new(inner.x, inner.y, (inner.w - w - PAD).max(0.0), ROW),
            name,
            s.on_accent,
        );
        self.text_right(inner, right, s.on_accent);
    }

    /// The parts `add` makes, with room to the left and right.
    pub fn padded<R>(&mut self, add: impl FnOnce(&mut Self) -> R) -> R {
        let rest = self.rest();
        let area = Rect::new(rest.x + PAD, rest.y, (rest.w - 2.0 * PAD).max(0.0), rest.h);
        let (result, h) = self.measured(area, 0.0, add);
        self.space(h);
        result
    }

    /// `[-] Body`: a part of a panel that can be folded away. While it is,
    /// `summary` says what is in it. `add` places its rows.
    pub fn section(
        &mut self,
        name: &str,
        summary: &str,
        open_at_first: bool,
        add: impl FnOnce(&mut Self),
    ) {
        let id = self.id(name);
        let open = *self.state.folded.entry(id).or_insert(open_at_first);
        let s = self.style;
        // Every row in here is a step darker, all the way across.
        let before = self.backdrop(Some(s.field));
        let rect = self.place(None, ROW);
        let folds = self.fold_by_arrow(id, open);
        let r = self.press(id, rect);
        if r.clicked || folds {
            self.state.folded.insert(id, !open);
        }
        let sign = if open { "[-]" } else { "[+]" };
        let inner = Rect::new(rect.x + PAD, rect.y, rect.w - 2.0 * PAD, ROW);
        self.text(inner, &format!("{sign} {name}"), if r.hover { s.text } else { s.accent });
        if !open {
            // The pictures line these up, whatever the names are.
            let x = self.letters(14);
            let at = Rect::new(inner.x + x, rect.y, (inner.w - x).max(0.0), ROW);
            self.text(at, summary, s.dim);
        }
        if r.focused {
            self.ring_inside(rect);
        }
        if open {
            self.named(name, |ui| ui.indent(PAD + INDENT, add));
        }
        self.backdrop(before);
        self.space(6.0);
    }

    /// Opens the section `name`, wherever it is folded: for something in it that is
    /// about to get the keyboard. Call it before `section`.
    pub fn unfold(&mut self, name: &str) {
        let id = self.id(name);
        self.state.folded.insert(id, true);
    }

    /// Left closes what is open, and right opens what is closed.
    pub(super) fn fold_by_arrow(&mut self, id: super::state::Id, open: bool) -> bool {
        let key = if open { KitKey::Left } else { KitKey::Right };
        self.state.focus == Some(id) && self.state.input.take_key(key)
    }

    /// One line of a form: a name in grey, and `add`'s parts beside it.
    pub fn line<R>(&mut self, name: &str, add: impl FnOnce(&mut Self) -> R) -> R {
        let x = self.letters(self.state.name_letters.unwrap_or(NAME_LETTERS));
        self.row(ROW, |ui| {
            let at = ui.rest();
            let dim = ui.style.dim;
            ui.text(Rect::new(at.x, at.y, x, ROW), name, dim);
            ui.at_x(x);
            ui.named(name, add)
        })
    }
    /// How many letters wide the names in forms are from here on.
    pub fn name_letters(&mut self, n: Option<usize>) {
        self.state.name_letters = n;
    }

    /// An area that scrolls when its parts do not fit. A thin bar at the right
    /// shows that they do not.
    pub fn scrolled<R>(&mut self, name: &str, area: Rect, add: impl FnOnce(&mut Self) -> R) -> R {
        self.scrolled_by(name, area, area, add)
    }
    /// The same, with the mouse wheel working in all of `wheel_area`, which may
    /// hold more than what scrolls: a search above it.
    pub fn scrolled_by<R>(
        &mut self,
        name: &str,
        area: Rect,
        wheel_area: Rect,
        add: impl FnOnce(&mut Self) -> R,
    ) -> R {
        let id = self.id(name);
        let high = self.state.heights.get(&id).copied().unwrap_or(0.0);
        let most = (high - area.h).max(0.0);
        let bar = Rect::new(area.x + area.w - 6.0, area.y, 6.0, area.h);
        let mut at = self.state.scroll.get(&id).copied().unwrap_or(0.0);
        if most > 0.0 {
            // Before the parts, so that the bar gets the mouse and not they.
            let r = self.touch(id.with("bar"), bar, false);
            if let (true, Some((_, y))) = (r.held, self.mouse_anywhere()) {
                at = (y - area.y) / area.h * high - area.h / 2.0;
            }
        }
        at = at.clamp(0.0, most);
        let over = self.mouse().is_some_and(|m| super::ui::contains(wheel_area, m));
        let placed_at = at;
        let (result, high) = self.named(name, |ui| ui.measured(area, at, add));
        let most = (high - area.h).max(0.0);
        // After the parts: an area inside this one has had its turn by now.
        if over && most > 0.0 && self.state.input.wheel != 0.0 {
            at -= std::mem::take(&mut self.state.input.wheel) * 2.0 * ROW;
        }
        if let Some(focus) = self.state.focus.filter(|_| self.state.reveal) {
            // Only for a part of its own, and not for one in another area above or
            // below this one.
            let top = area.y - placed_at;
            let is_mine = |r: &Rect| {
                r.x < area.x + area.w && r.x >= area.x && r.y >= top - 1.0 && r.y < top + high
            };
            if let Some(r) = self.state.placed(focus).filter(is_mine) {
                at += (r.y - area.y).min(0.0) + (r.y + r.h - area.y - area.h).max(0.0);
                self.state.reveal = false;
            }
        }
        self.state.scroll.insert(id, at.clamp(0.0, most).round());
        self.state.heights.insert(id, high);
        if most > 0.0 {
            let part = (area.h / high * area.h).max(20.0);
            let y = area.y + (area.h - part) * (at / most).clamp(0.0, 1.0);
            let s = self.style;
            self.fill(Rect::new(bar.x + 1.0, y, 4.0, part), s.back);
        }
        result
    }

    /// Cuts `area` in two, with a gap between them that can be dragged. `size`
    /// is how much the first one gets. The keyboard moves it as well.
    pub fn split(&mut self, name: &str, area: Rect, side: Side, size: &mut f32) -> (Rect, Rect) {
        let beside = side == Side::Beside;
        let all = if beside { area.w } else { area.h };
        let least = 2.0 * BAR;
        let fit = |v: f32| v.clamp(least.min(all / 2.0), (all - GAP - least).max(all / 2.0));
        let cut = |v: f32| {
            let v = v.round();
            let rest = (all - v - GAP).max(0.0);
            if beside {
                (
                    Rect::new(area.x, area.y, v, area.h),
                    Rect::new(area.x + v, area.y, GAP, area.h),
                    Rect::new(area.x + v + GAP, area.y, rest, area.h),
                )
            } else {
                (
                    Rect::new(area.x, area.y, area.w, v),
                    Rect::new(area.x, area.y + v, area.w, GAP),
                    Rect::new(area.x, area.y + v + GAP, area.w, rest),
                )
            }
        };
        *size = fit(*size);
        let id = self.id(name);
        let gap = cut(*size).1;
        let r = self.touch(id, gap, true);
        if let (true, Some((x, y))) = (r.held, self.mouse_anywhere()) {
            *size = fit(if beside { x - area.x } else { y - area.y } - GAP / 2.0);
        }
        if r.focused {
            let (less, more) =
                if beside { (KitKey::Left, KitKey::Right) } else { (KitKey::Up, KitKey::Down) };
            if self.state.input.take_key(less) {
                *size = fit(*size - PAD);
            }
            if self.state.input.take_key(more) {
                *size = fit(*size + PAD);
            }
        }
        let (first, gap, second) = cut(*size);
        let s = self.style;
        let lit = r.hover || r.held || (r.focused && self.state.ring);
        self.fill(gap, if lit { s.accent } else { s.back });
        (first, second)
    }

    /// A panel that was shrunk to the edge: its name, turned. Fills `area`.
    pub fn edge_tab(&mut self, area: Rect, name: &str) -> bool {
        let id = self.id(name);
        let r = self.press(id, area);
        let s = self.style;
        self.fill(area, if r.hover { s.title } else { s.back });
        self.text_turned(Rect::new(area.x, area.y + PAD, area.w, area.h), name, s.text);
        if r.focused {
            self.ring_inside(area);
        }
        r.clicked
    }
}
