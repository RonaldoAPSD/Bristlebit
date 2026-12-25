// kit/ui.rs — `Ui`: where the next part goes, drawing it, and whether the mouse
// or keyboard is on it.
//
// One call does all three. `ui.checkbox("Solid", &mut tile.solid)` places the
// box below the last part, draws it, and changes `tile.solid` when it is
// clicked. There is no second list of clickable places that could disagree with
// what is on the screen.
//
// A `Ui` works inside a REGION: a rectangle filled from the top down, or from
// left to right inside `row`. Nothing is drawn outside the region (`clip`), so
// a long name never runs into the panel beside it.
//
// Popups are the exception to "drawn at once". They have to lie on top of parts
// that come later, so they are drawn at the end of the frame (`Later`). The
// mouse finds them first all the same: `KitState` remembers what covered what.

use crate::renderer::{Color, Font, UiPainter};
use bristlebit_sim::math::{Rect, Vec2};

use super::input::KitKey;
use super::state::{Id, KitState, Later, Stop};
use super::style::{self, Style};

/// What the player is doing to a part.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Response {
    /// The mouse went down on it in this frame.
    pub pressed: bool,
    pub rect: Rect,
    /// The mouse is over it.
    pub hover: bool,
    /// The mouse was pressed on it and is still down.
    pub held: bool,
    /// Pressed and let go on it, or Enter or Space while it has the keyboard.
    pub clicked: bool,
    /// It was Enter or Space.
    pub by_key: bool,
    pub double: bool,
    pub right_clicked: bool,
    /// It has the keyboard.
    pub focused: bool,
}

impl Default for Response {
    fn default() -> Self {
        Response {
            rect: Rect::new(0.0, 0.0, 0.0, 0.0),
            pressed: false,
            hover: false,
            held: false,
            clicked: false,
            by_key: false,
            double: false,
            right_clicked: false,
            focused: false,
        }
    }
}

/// See this file's header.
#[derive(Clone, Copy)]
struct Region {
    area: Rect,
    x: f32,
    y: f32,
    /// The lowest point used so far.
    bottom: f32,
    across: bool,
    /// Between two parts.
    gap: f32,
    /// Filled behind each row, across this area.
    backdrop: Option<(Color, f32, f32)>,
    clip: Rect,
}

pub struct Ui<'a, 'p> {
    painter: &'a mut UiPainter<'p>,
    font: &'a mut dyn Font,
    pub style: Style,
    pub(super) state: &'a mut KitState,
    region: Region,
    id: Id,
    pub(super) layer: u8,
    enabled: bool,
    last: Rect,
}

fn overlap(a: Rect, b: Rect) -> Rect {
    let (x, y) = (a.x.max(b.x), a.y.max(b.y));
    let (r, l) = ((a.x + a.w).min(b.x + b.w), (a.y + a.h).min(b.y + b.h));
    Rect::new(x, y, (r - x).max(0.0), (l - y).max(0.0))
}

pub(super) fn contains(r: Rect, at: (f32, f32)) -> bool {
    at.0 >= r.x && at.0 < r.x + r.w && at.1 >= r.y && at.1 < r.y + r.h
}

impl<'a, 'p> Ui<'a, 'p> {
    /// A `Ui` that fills `area`. `name` keeps its parts apart from those of
    /// other areas.
    pub fn new(
        painter: &'a mut UiPainter<'p>,
        font: &'a mut dyn Font,
        style: Style,
        state: &'a mut KitState,
        name: &str,
        area: Rect,
    ) -> Self {
        let region = Region {
            area,
            x: area.x,
            y: area.y,
            bottom: area.y,
            across: false,
            gap: 0.0,
            backdrop: None,
            clip: area,
        };
        painter.clip(Some(area));
        Ui {
            painter,
            font,
            style,
            state,
            region,
            id: Id::ROOT.with(name),
            layer: 0,
            enabled: true,
            last: area,
        }
    }

    // ── Names ──────────────────────────────────────────────────────────────

    /// The name of the part called `label` in this place.
    pub fn id(&self, label: impl AsRef<[u8]>) -> Id {
        self.id.with(label)
    }

    /// Keeps the parts `add` makes apart from others with the same labels: the
    /// rows of a list, or the fields of the object that is selected.
    pub fn named<R>(&mut self, name: impl AsRef<[u8]>, add: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.id;
        self.id = before.with(name);
        let result = add(self);
        self.id = before;
        result
    }

    // ── Places ─────────────────────────────────────────────────────────────

    /// All of the region, used or not.
    pub fn area(&self) -> Rect {
        self.region.area
    }
    /// What is left of the region.
    pub fn rest(&self) -> Rect {
        let r = &self.region;
        let right = r.area.x + r.area.w;
        let bottom = r.area.y + r.area.h;
        Rect::new(r.x, r.y, (right - r.x).max(0.0), (bottom - r.y).max(0.0))
    }
    /// The place for a part this big. Without a width it takes all there is.
    pub fn place(&mut self, w: Option<f32>, h: f32) -> Rect {
        let rest = self.rest();
        let r = &mut self.region;
        let rect = Rect::new(r.x, r.y, w.unwrap_or(rest.w), h);
        if r.across {
            r.x += rect.w + r.gap;
        } else {
            r.y += h + r.gap;
        }
        r.bottom = r.bottom.max(rect.y + h);
        self.last = rect;
        if let (Some((color, x, w)), false) = (r.backdrop, r.across) {
            self.painter.fill(Rect::new(x, rect.y, w, h), color);
        }
        rect
    }

    /// Fills behind the rows from here on. Returns what was used before.
    pub(super) fn backdrop(&mut self, color: Option<Color>) -> Option<Color> {
        let r = &mut self.region;
        let new = color.map(|c| (c, r.area.x, r.area.w));
        std::mem::replace(&mut r.backdrop, new).map(|(c, _, _)| c)
    }
    pub(super) fn is_across(&self) -> bool {
        self.region.across
    }

    /// Where the last part went.
    pub fn last(&self) -> Rect {
        self.last
    }
    /// Whether any of `rect` is on the screen, and not scrolled out of view.
    pub fn is_shown(&self, rect: Rect) -> bool {
        let seen = overlap(self.region.clip, rect);
        seen.w > 1.0 && seen.h > 1.0
    }
    /// The part of `rect` that is not cut off here. For what the host draws itself,
    /// after the `Ui` is done.
    pub fn seen(&self, rect: Rect) -> Rect {
        overlap(self.region.clip, rect)
    }
    /// Whether the mouse was pressed on a part and is still down.
    pub fn is_dragging(&self) -> bool {
        self.state.active.is_some()
    }

    /// Leaves room before the next part.
    pub fn space(&mut self, size: f32) {
        if self.region.across {
            self.region.x += size;
        } else {
            if let Some((color, x, w)) = self.region.backdrop {
                self.painter.fill(Rect::new(x, self.region.y, w, size), color);
            }
            self.region.y += size;
            self.region.bottom = self.region.bottom.max(self.region.y);
        }
    }

    /// In a row: the next part starts `x` from the left edge of the region.
    pub fn at_x(&mut self, x: f32) {
        self.region.x = self.region.area.x + x;
    }

    /// Room between the parts from here on.
    pub fn gap(&mut self, gap: f32) {
        self.region.gap = gap;
    }

    fn within<R>(&mut self, region: Region, add: impl FnOnce(&mut Self) -> R) -> (R, Region) {
        let outer = std::mem::replace(&mut self.region, region);
        self.painter.clip(Some(region.clip));
        let result = add(self);
        let inner = std::mem::replace(&mut self.region, outer);
        self.painter.clip(Some(outer.clip));
        (result, inner)
    }

    /// Parts side by side in a strip `h` high.
    pub fn row<R>(&mut self, h: f32, add: impl FnOnce(&mut Self) -> R) -> R {
        let area = self.place(None, h);
        let region = Region {
            area,
            x: area.x,
            y: area.y,
            across: true,
            gap: 0.0,
            backdrop: None,
            ..self.region
        };
        self.within(region, add).0
    }

    /// Parts inside `area`, from the top down. Whatever is not on the screen
    /// is cut off.
    pub fn inside<R>(&mut self, area: Rect, add: impl FnOnce(&mut Self) -> R) -> R {
        self.measured(area, 0.0, add).0
    }

    /// `inside`, moved up by `scroll`. Also returns how high it came out.
    pub(super) fn measured<R>(
        &mut self,
        area: Rect,
        scroll: f32,
        add: impl FnOnce(&mut Self) -> R,
    ) -> (R, f32) {
        let clip = overlap(self.region.clip, area);
        let top = area.y - scroll;
        let region = Region {
            area,
            x: area.x,
            y: top,
            bottom: top,
            across: false,
            gap: 0.0,
            backdrop: None,
            clip,
        };
        let (result, end) = self.within(region, add);
        (result, end.bottom - top)
    }

    /// The parts `add` makes, moved in by `by`.
    pub fn indent<R>(&mut self, by: f32, add: impl FnOnce(&mut Self) -> R) -> R {
        let before = (self.region.x, self.region.area);
        self.region.x += by;
        self.region.area.x += by;
        self.region.area.w = (self.region.area.w - by).max(0.0);
        let result = add(self);
        (self.region.x, self.region.area) = before;
        result
    }

    /// Parts that show but do nothing.
    pub fn enabled<R>(&mut self, on: bool, add: impl FnOnce(&mut Self) -> R) -> R {
        let before = self.enabled;
        self.enabled &= on;
        let result = add(self);
        self.enabled = before;
        result
    }
    pub fn is_enabled(&self) -> bool {
        self.enabled
    }

    /// Parts that lie on top of everything below: a window. Until it is gone,
    /// the mouse finds nothing under it.
    pub(super) fn on_top<R>(&mut self, area: Rect, add: impl FnOnce(&mut Self) -> R) -> R {
        self.layer += 1;
        self.state.add_cover(area, self.layer);
        let screen = self.painter.screen();
        let region = Region {
            area,
            x: area.x,
            y: area.y,
            bottom: area.y,
            across: false,
            gap: 0.0,
            backdrop: None,
            clip: screen,
        };
        let result = self.within(region, add).0;
        self.layer -= 1;
        result
    }

    // ── Mouse and keyboard ─────────────────────────────────────────────────

    /// Where the mouse is, if nothing lies between it and this part of the
    /// screen.
    pub fn mouse(&self) -> Option<(f32, f32)> {
        let at = self.state.input.mouse?;
        // A window lies over every zone, wherever the mouse is under it.
        if !self.state.zone.mouse && self.layer == 0 {
            return None;
        }
        (contains(self.region.clip, at) && !self.state.is_hidden(at, self.layer)).then_some(at)
    }
    /// Where the mouse is during a drag, wherever it went.
    pub fn mouse_anywhere(&self) -> Option<(f32, f32)> {
        self.state.input.mouse
    }

    /// Whether the part `id` has the keyboard.
    pub fn has_keyboard(&self, id: Id) -> bool {
        self.state.focus == Some(id)
    }
    /// Whether the field `id` is open for typing, or has text to hand over.
    pub fn is_open_for(&self, id: Id) -> bool {
        (self.has_keyboard(id) && self.state.resting != Some(id))
            || self.state.finished.as_ref().is_some_and(|(of, _)| *of == id)
    }
    /// Gives the keyboard to a part, which may only appear in the next frame.
    pub fn give_keyboard(&mut self, id: Id) {
        self.state.set_focus(Some(id));
        self.state.given = Some(id);
        self.state.reveal = true;
    }

    /// What the player does to the part `id` at `rect`. A part that takes the
    /// keyboard becomes one of the stops of the Tab key.
    pub fn touch(&mut self, id: Id, rect: Rect, takes_keys: bool) -> Response {
        let mut r = Response { rect, ..Response::default() };
        if !self.enabled {
            return r;
        }
        if takes_keys {
            let zone = self.state.zone;
            self.state.add_stop(Stop { id, rect, layer: self.layer, zone });
        }
        // Still a stop, so that a press on it is known to be the kit's.
        let takes_keys = takes_keys && self.state.zone.keys;
        r.hover = self.mouse().is_some_and(|at| contains(rect, at))
            && self.state.active.is_none_or(|a| a == id);
        if r.hover && self.state.input.pressed {
            // Used up: a part under this one must not react as well.
            self.state.input.pressed = false;
            self.state.active = Some(id);
            r.pressed = true;
            r.double = self.state.input.double;
            if takes_keys {
                self.state.set_focus(Some(id));
            } else {
                self.state.set_focus(None);
            }
        }
        if r.hover && self.state.input.right_pressed {
            self.state.input.right_pressed = false;
            r.right_clicked = true;
        }
        r.held = self.state.active == Some(id);
        if r.held && self.state.input.released {
            r.clicked = r.hover;
            self.state.active = None;
        }
        // With a window open, the keys are the window's.
        r.focused =
            takes_keys && self.state.focus == Some(id) && !self.state.is_beneath(self.layer);
        r
    }

    /// `touch` for a part that is pressed: Enter and Space work too.
    pub fn press(&mut self, id: Id, rect: Rect) -> Response {
        let mut r = self.touch(id, rect, true);
        if r.focused {
            let input = &mut self.state.input;
            r.by_key = input.take_key(KitKey::Confirm) || input.take_key(KitKey::Space);
            r.clicked |= r.by_key;
            self.leave_by_arrows(rect);
        }
        r
    }

    /// Lets the arrow keys go on to the next part. Parts that use arrows
    /// themselves take those first.
    pub(super) fn leave_by_arrows(&mut self, rect: Rect) {
        for key in [KitKey::Up, KitKey::Down, KitKey::Left, KitKey::Right] {
            if self.state.input.take_key(key) {
                self.state.step_focus(rect, self.layer, key);
            }
        }
        if self.state.input.take_key(KitKey::Cancel) {
            self.state.blur();
        }
    }

    // ── Drawing ────────────────────────────────────────────────────────────

    /// How wide `text` is.
    pub fn width(&mut self, text: &str) -> f32 {
        self.painter.measure(self.font, text, style::FONT)
    }
    /// How wide `n` letters are. The pictures place columns by letters.
    pub fn letters(&mut self, n: usize) -> f32 {
        self.painter.measure(self.font, "0", style::FONT) * n as f32
    }

    pub fn fill(&mut self, r: Rect, color: Color) {
        self.painter.fill(r, color);
    }
    pub fn fill_faint(&mut self, r: Rect, color: Color, alpha: f32) {
        self.painter.fill_faint(r, color, alpha);
    }
    /// A frame just inside `r`.
    pub fn outline(&mut self, r: Rect, color: Color) {
        for side in sides(r, style::LINE) {
            self.painter.fill(side, color);
        }
    }

    /// `text` in a box, from its left edge, cut off at its right.
    pub fn text(&mut self, r: Rect, text: &str, color: Color) -> f32 {
        self.text_sized(r, text, style::FONT, color)
    }
    pub fn text_sized(&mut self, r: Rect, text: &str, size: f32, color: Color) -> f32 {
        // Smaller letters stand on the same line.
        let at = Vec2::new(r.x, r.y + style::baseline(r.h));
        let w = self.painter.measure(self.font, text, size);
        if w <= r.w + 0.5 {
            return self.painter.text(self.font, text, at, size, color);
        }
        let cut = self.painter.space().truncate_to_width(self.font, text, size, r.w);
        self.painter.text(self.font, &cut, at, size, color)
    }
    /// `text` against the right edge of a box.
    pub fn text_right(&mut self, r: Rect, text: &str, color: Color) {
        let w = self.width(text).min(r.w);
        self.text(Rect::new(r.x + r.w - w, r.y, w, r.h), text, color);
    }
    pub fn text_middle(&mut self, r: Rect, text: &str, color: Color) {
        let w = self.width(text).min(r.w);
        self.text(Rect::new(r.x + ((r.w - w) / 2.0).round(), r.y, w, r.h), text, color);
    }
    /// One big character in the middle of a box, `size` high.
    pub fn big_letter(&mut self, r: Rect, ch: char, size: f32, color: Color) {
        let text = ch.to_string();
        let w = self.painter.measure(self.font, &text, size);
        let y = r.y + r.h / 2.0 + size * 0.35;
        self.painter.text(self.font, &text, Vec2::new(r.x + (r.w - w) / 2.0, y), size, color);
    }
    /// `text` from the top down, turned to the right: a panel shrunk to the
    /// edge.
    pub fn text_turned(&mut self, r: Rect, text: &str, color: Color) {
        let x = r.x + r.w - style::baseline(r.w);
        self.painter.text_turned(self.font, text, Vec2::new(x, r.y), style::FONT, color);
    }

    /// A picture, or part of one, as big as fits in `r` without stretching.
    pub fn picture_in(&mut self, r: Rect, picture: &super::data::Picture) {
        let (w, h) = (picture.src.w.max(1.0), picture.src.h.max(1.0));
        let k = (r.w / w).min(r.h / h);
        let to = Rect::new(r.x + (r.w - w * k) / 2.0, r.y + (r.h - h * k) / 2.0, w * k, h * k);
        self.painter.image(to, picture.texture, Some(picture.src), Color::White);
    }

    /// A part of a picture, exactly as big as `r`.
    pub(super) fn stretch(&mut self, r: Rect, texture: &crate::renderer::Texture, src: Rect) {
        self.painter.image(r, texture, Some(src), Color::White);
    }

    /// The line around the part that has the keyboard.
    pub(super) fn ring(&mut self, rect: Rect) {
        if self.state.ring {
            let r = Rect::new(rect.x - 4.0, rect.y - 4.0, rect.w + 8.0, rect.h + 8.0);
            let color = self.style.text;
            self.outline(r, color);
        }
    }
    /// The same for a part in a tight row, where it stays inside.
    pub(super) fn ring_inside(&mut self, rect: Rect) {
        if self.state.ring {
            let color = self.style.text;
            self.outline(rect, color);
        }
    }

    /// The same for a part that is only letters, such as `[x] Solid`. It stands
    /// a little beside them, or it would run through the last one.
    pub(super) fn ring_beside(&mut self, rect: Rect) {
        self.ring_inside(Rect::new(rect.x - 4.0, rect.y, rect.w + 8.0, rect.h));
    }

    // ── Drawing on top of everything ───────────────────────────────────────

    pub(super) fn screen(&self) -> Rect {
        self.painter.screen()
    }
    pub(super) fn later_fill(&mut self, r: Rect, color: Color) {
        self.state.later.push(Later::Fill(r, color));
    }
    pub(super) fn later_outline(&mut self, r: Rect, color: Color) {
        for side in sides(r, style::LINE) {
            self.later_fill(side, color);
        }
    }
    pub(super) fn later_clip(&mut self, r: Option<Rect>) {
        self.state.later.push(Later::Clip(r));
    }
    pub(super) fn later_text(&mut self, r: Rect, text: &str, size: f32, color: Color) {
        let at = Vec2::new(r.x, r.y + style::baseline(r.h));
        let text = self.painter.space().truncate_to_width(self.font, text, size, r.w.max(0.0));
        self.state.later.push(Later::Text(text, at, size, color));
    }
    pub(super) fn width_sized(&mut self, text: &str, size: f32) -> f32 {
        self.painter.measure(self.font, text, size)
    }
}

fn sides(r: Rect, line: f32) -> [Rect; 4] {
    [
        Rect::new(r.x, r.y, r.w, line),
        Rect::new(r.x, r.y + r.h - line, r.w, line),
        Rect::new(r.x, r.y + line, line, (r.h - 2.0 * line).max(0.0)),
        Rect::new(r.x + r.w - line, r.y + line, line, (r.h - 2.0 * line).max(0.0)),
    ]
}
