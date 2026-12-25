// kit/data.rs — parts that show things: text, lists, trees, tables, pictures
// and cards.
//
// A list has the keyboard as one part, not row by row: Tab goes past it, and
// the arrows move inside it. Only rows that are on the screen are asked for, so
// ten thousand cost the same as twenty.

use crate::renderer::{Color, Texture};
use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::style::{FONT, INDENT, LINE, PAD, ROW};
use super::ui::{Response, Ui};

/// A picture, or part of one.
#[derive(Clone, Copy)]
pub struct Picture<'t> {
    pub texture: &'t Texture,
    pub src: Rect,
}

/// What stands in front of a row's text.
#[derive(Clone, Copy, Default)]
pub enum Icon<'t> {
    #[default]
    None,
    Letter(char, Color),
    /// One character in a dark box, as big as a picture: a tile without one.
    Boxed(char, Color, Color),
    Picture(Picture<'t>),
    /// Two big letters: `fn` for a script, `Lv` for a level.
    Word(&'t str, Color),
    Folder(Color),
}

/// One row of a list.
#[derive(Clone, Copy, Default)]
pub struct Row<'t> {
    /// Before the icon, such as `[T]`.
    pub lead: Option<(&'t str, Color)>,
    pub icon: Icon<'t>,
    pub text: &'t str,
    /// In grey, against the right edge.
    pub detail: &'t str,
    /// How far in it stands.
    pub indent: f32,
}

/// One column of a table.
#[derive(Debug, Clone, Copy)]
pub struct Column<'t> {
    pub name: &'t str,
    /// How many letters wide.
    pub letters: usize,
    /// Numbers stand against the right.
    pub right: bool,
}

/// How a sheet of pictures is cut: into `across` by `down` cells, each this many
/// pixels big, with pixels before the first one and between two.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Grid {
    pub across: u32,
    pub down: u32,
    pub cell: (f32, f32),
    pub margin: f32,
    pub spacing: f32,
}

impl Grid {
    /// The part of the sheet that some cells are, with what lies between them.
    pub fn source(&self, col: u32, row: u32, w: u32, h: u32) -> Rect {
        let from = |n: u32, size: f32| self.margin + n as f32 * (size + self.spacing);
        let long = |n: u32, size: f32| n as f32 * size + n.saturating_sub(1) as f32 * self.spacing;
        let (cw, ch) = self.cell;
        Rect::new(from(col, cw), from(row, ch), long(w, cw), long(h, ch))
    }
}

impl Ui<'_, '_> {
    pub fn label(&mut self, text: &str) {
        let color = self.style.text;
        self.label_as(text, color);
    }
    /// Text that matters less.
    pub fn note(&mut self, text: &str) {
        let color = self.style.dim;
        self.label_as(text, color);
    }
    /// Amber text above other parts.
    pub fn heading(&mut self, text: &str) {
        let color = self.style.accent;
        self.label_as(text, color);
    }
    pub fn label_as(&mut self, text: &str, color: Color) {
        let w = self.width(text);
        let h = if self.is_across() { self.area().h } else { ROW };
        let rect = self.place(Some(w), h);
        let room = self.area().x + self.area().w - rect.x;
        self.text(Rect::new(rect.x, rect.y, w.min(room), h), text, color);
    }
    /// Text in several colours on one line: what stands out in a sentence, or
    /// a line of a script.
    pub fn mixed(&mut self, parts: &[(&str, Color)]) {
        self.row(ROW, |ui| {
            for (text, color) in parts {
                ui.label_as(text, *color);
            }
        });
    }
    /// Text over as many lines as it takes.
    pub fn paragraph(&mut self, text: &str, color: Color) {
        let w = self.rest().w;
        for line in self.wrap(text, w) {
            self.label_as(&line, color);
        }
    }
    /// A thin line between groups.
    pub fn rule(&mut self) {
        let rect = self.place(None, LINE);
        let color = self.style.back;
        self.fill(rect, color);
    }

    /// `[-] People`: a branch of a tree. Returns whether it is open. `count`
    /// shows while it is not.
    pub fn branch(&mut self, name: &str, count: usize, open_at_first: bool) -> bool {
        let id = self.id(name);
        let rect = self.place(None, ROW);
        let was = *self.state.folded.entry(id).or_insert(open_at_first);
        let folds = self.fold_by_arrow(id, was);
        let r = self.press(id, rect);
        let open = was != (r.clicked || folds);
        self.state.folded.insert(id, open);
        self.branch_text(rect, name, count, open, r.hover);
        if r.focused {
            self.ring_inside(rect);
        }
        open
    }

    /// One row that can be picked, as wide as the region. `h` is `ROW`, or 40
    /// for one with a picture.
    pub fn pick_row(&mut self, name: &str, row: Row, on: bool, h: f32) -> Response {
        let rect = self.place(None, h);
        let id = self.id(name);
        let r = self.press(id, rect);
        self.row_in(rect, &row, on, r.hover);
        if r.focused {
            self.ring_inside(rect);
        }
        r
    }

    pub(super) fn row_in(&mut self, rect: Rect, row: &Row, on: bool, hover: bool) {
        let s = self.style;
        if on {
            self.fill(rect, s.accent);
        } else if hover {
            self.fill(rect, s.title);
        }
        let (text, dim) = if on { (s.on_accent, s.on_accent) } else { (s.text, s.dim) };
        let mut x = rect.x + PAD + row.indent;
        if let Some((lead, color)) = row.lead {
            let w = self.width(lead);
            let at = Rect::new(x, rect.y, w, rect.h);
            self.text(at, lead, if on { s.on_accent } else { color });
            x += w + 13.0;
        }
        match row.icon {
            Icon::None => {}
            Icon::Letter(ch, color) => {
                let at = Rect::new(x, rect.y, PAD, rect.h);
                self.text(at, &ch.to_string(), if on { s.on_accent } else { color });
                x += INDENT;
            }
            Icon::Picture(picture) => {
                let size = rect.h - 8.0;
                self.picture_in(Rect::new(x, rect.y + 4.0, size, size), &picture);
                x += size + 12.0;
            }
            Icon::Word(..) | Icon::Folder(_) => {
                let size = rect.h - 8.0;
                self.icon_in(Rect::new(x, rect.y + 4.0, size, size), row.icon);
                x += size + 12.0;
            }
            Icon::Boxed(ch, color, back) => {
                let size = rect.h - 10.0;
                let at = Rect::new(x, rect.y + 5.0, size, size);
                self.fill(at, back);
                self.big_letter(at, ch, FONT, color);
                x += size + 12.0;
            }
        }
        let right = rect.x + rect.w - PAD;
        let detail = self.width(row.detail).min((right - x) / 2.0).max(0.0);
        self.text_right(Rect::new(right - detail, rect.y, detail, rect.h), row.detail, dim);
        let room = (right - x - detail - if detail > 0.0 { PAD } else { 0.0 }).max(0.0);
        self.text(Rect::new(x, rect.y, room, rect.h), row.text, text);
    }

    /// The rows of `area` that are on the screen, the one the player picked,
    /// and whether it was opened (Enter, or a double click). Moves `at` with
    /// the arrow keys. Shared by lists and tables.
    fn rows(
        &mut self,
        name: &str,
        area: Rect,
        count: usize,
        h: f32,
        at: &mut Option<usize>,
        mut draw: impl FnMut(&mut Self, usize, Rect, bool, bool),
    ) -> Option<usize> {
        let id = self.id(name);
        let high = count as f32 * h;
        let most = (high - area.h).max(0.0);
        let mut scroll = self.state.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, most);
        let r = self.touch(id, area, true);
        let mut opened = None;
        let row_at = |y: f32, scroll: f32| {
            let n = ((y - area.y + scroll) / h).floor();
            (n >= 0.0 && (n as usize) < count).then_some(n as usize)
        };
        let over = self.mouse().filter(|_| r.hover).and_then(|(_, y)| row_at(y, scroll));
        if r.held && over.is_some() {
            *at = over;
            opened = over.filter(|_| r.double);
        }
        if r.focused && count > 0 {
            let page = (area.h / h).max(1.0) as usize;
            let now = at.unwrap_or(0);
            let mut to = None;
            for (key, there) in [
                (KitKey::Up, now.saturating_sub(1)),
                (KitKey::Down, if at.is_some() { now + 1 } else { 0 }),
                (KitKey::PageUp, now.saturating_sub(page)),
                (KitKey::PageDown, now + page),
                (KitKey::Home, 0),
                (KitKey::End, count),
            ] {
                if self.state.input.take_key(key) {
                    to = Some(there.min(count - 1));
                }
            }
            if let Some(n) = to {
                *at = Some(n);
                let top = n as f32 * h;
                scroll = scroll.clamp((top + h - area.h).max(0.0), top.max(0.0));
            }
            if self.state.input.take_key(KitKey::Confirm) {
                opened = *at;
            }
            self.leave_by_arrows(area);
        }
        if r.hover && most > 0.0 {
            scroll -= std::mem::take(&mut self.state.input.wheel) * 2.0 * h;
        }
        let scroll = scroll.clamp(0.0, most).round();
        self.state.scroll.insert(id, scroll);
        self.inside(area, |ui| {
            let first = (scroll / h) as usize;
            let shown = (area.h / h).ceil() as usize + 1;
            for n in first..count.min(first + shown) {
                let rect = Rect::new(area.x, area.y + n as f32 * h - scroll, area.w, h);
                draw(ui, n, rect, *at == Some(n), over == Some(n));
            }
        });
        self.scroll_mark(area, scroll, high);
        if r.focused {
            self.ring_inside(area);
        }
        opened
    }

    /// A list of `count` rows, `height` high in all. Returns the row that was
    /// opened. `at` is the one that is marked.
    pub fn list<'t>(
        &mut self,
        name: &str,
        height: f32,
        row_h: f32,
        count: usize,
        at: &mut Option<usize>,
        row: impl Fn(usize) -> Row<'t>,
    ) -> Option<usize> {
        let area = self.place(None, height);
        self.rows(name, area, count, row_h, at, |ui, n, rect, on, hover| {
            ui.row_in(rect, &row(n), on, hover);
        })
    }

    /// A list in `area` whose rows the host draws: `draw` gets the number of a row, its
    /// place, whether it is marked and whether the mouse is on it. For rows with more
    /// in them than a `Row` has. The rest is as in `list`.
    pub fn list_of(
        &mut self,
        name: &str,
        area: Rect,
        row_h: f32,
        count: usize,
        at: &mut Option<usize>,
        draw: impl FnMut(&mut Self, usize, Rect, bool, bool),
    ) -> Option<usize> {
        self.rows(name, area, count, row_h, at, draw)
    }

    /// A table, `height` high with its heads.
    pub fn table(
        &mut self,
        name: &str,
        height: f32,
        columns: &[Column],
        count: usize,
        at: &mut Option<usize>,
        cell: impl Fn(usize, usize) -> String,
    ) -> Option<usize> {
        const HEAD: f32 = 32.0;
        let area = self.place(None, height.max(HEAD));
        let letter = self.letters(1);
        let places: Vec<(f32, f32)> = columns
            .iter()
            .scan(area.x + PAD, |x, c| {
                let at = *x;
                *x += letter * (c.letters + 3) as f32;
                Some((at, letter * c.letters as f32))
            })
            .collect();
        let write = |ui: &mut Self, n: usize, y: f32, h: f32, text: &str, color: Color| {
            let r = Rect::new(places[n].0, y, places[n].1, h);
            if columns[n].right {
                ui.text_right(r, text, color);
            } else {
                ui.text(r, text, color);
            }
        };
        let s = self.style;
        for (n, column) in columns.iter().enumerate() {
            write(self, n, area.y + 6.0, ROW, column.name, s.dim);
        }
        self.fill(Rect::new(area.x, area.y + HEAD - LINE, area.w, LINE), s.back);
        let body = Rect::new(area.x, area.y + HEAD, area.w, area.h - HEAD);
        self.rows(name, body, count, ROW, at, |ui, row, rect, on, hover| {
            if on || hover {
                ui.fill(rect, if on { s.accent } else { s.title });
            }
            let color = if on { s.on_accent } else { s.text };
            for n in 0..columns.len() {
                write(ui, n, rect.y, ROW, &cell(row, n), color);
            }
        })
    }

    /// Tick boxes in rows and columns: what bumps into what. Returns the box
    /// that was pressed, as row and column.
    pub fn check_grid(
        &mut self,
        names: &[&str],
        columns: &[&str],
        on: impl Fn(usize, usize) -> bool,
    ) -> Option<(usize, usize)> {
        let s = self.style;
        let wide = self.letters(8);
        let side = self.letters(10);
        self.row(ROW, |ui| {
            for (n, name) in columns.iter().enumerate() {
                ui.at_x(side + wide * n as f32);
                ui.note(name);
            }
        });
        let mut hit = None;
        for (y, name) in names.iter().enumerate() {
            self.named(name, |ui| {
                ui.row(ROW, |ui| {
                    ui.note(name);
                    for (x, column) in columns.iter().enumerate() {
                        ui.at_x(side + wide * x as f32);
                        let w = ui.letters(3);
                        let rect = ui.place(Some(w), ROW);
                        let id = ui.id(column);
                        let r = ui.press(id, rect);
                        let (text, color) =
                            if on(y, x) { ("[x]", s.accent) } else { ("[ ]", s.dim) };
                        ui.text(rect, text, if r.hover { s.text } else { color });
                        if r.focused {
                            ui.ring_inside(rect);
                        }
                        if r.clicked {
                            hit = Some((y, x));
                        }
                    }
                });
            });
        }
        hit
    }

    /// A picture in a box of its own, `w` by `h`.
    pub fn image(&mut self, w: f32, h: f32, icon: Icon, back: Color) -> Rect {
        let rect = self.place(Some(w), h);
        self.fill(rect, back);
        self.icon_in(rect, icon);
        rect
    }
    /// An icon as big as fits in `rect`, for a part of the host's own.
    pub fn icon_at(&mut self, rect: Rect, icon: Icon) {
        self.icon_in(rect, icon);
    }
    pub(super) fn icon_in(&mut self, rect: Rect, icon: Icon) {
        match icon {
            Icon::None => {}
            Icon::Letter(ch, color) => self.big_letter(rect, ch, (rect.h * 0.7).min(72.0), color),
            Icon::Boxed(ch, color, back) => {
                self.fill(rect, back);
                self.big_letter(rect, ch, (rect.h * 0.7).min(72.0), color);
            }
            Icon::Picture(picture) => self.picture_in(rect, &picture),
            Icon::Word(word, color) => {
                const SIZE: f32 = 34.0;
                let w = self.width_sized(word, SIZE);
                let x = rect.x + (rect.w - w) / 2.0;
                let y = rect.y + rect.h / 2.0 - ROW / 2.0 + 6.0;
                self.text_sized(Rect::new(x, y, w + 1.0, ROW), word, SIZE, color);
            }
            Icon::Folder(color) => {
                let (w, h) = ((rect.h * 0.8).min(rect.w), rect.h * 0.55);
                let (x, y) = (rect.x + (rect.w - w) / 2.0, rect.y + (rect.h - h) / 2.0);
                self.fill(Rect::new(x, y, w * 0.45, h * 0.3), color);
                self.fill(Rect::new(x, y + h * 0.18, w, h * 0.82), color);
            }
        }
    }

    /// A file, or anything else with a picture, a name and a kind.
    pub fn card(&mut self, icon: Icon, name: &str, kind: &str, on: bool) -> Response {
        const W: f32 = 118.0;
        const PICTURE: f32 = 74.0;
        let all = self.place(Some(W + PAD), 124.0);
        let rect = Rect::new(all.x, all.y + 3.0, W, 120.0);
        let id = self.id(name);
        let r = self.press(id, rect);
        let s = self.style;
        self.fill(rect, s.field);
        let picture = Rect::new(rect.x + 3.0, rect.y + 3.0, W - 6.0, PICTURE - 6.0);
        self.icon_in(picture, icon);
        let line = |n: f32| Rect::new(rect.x, rect.y + PICTURE + 24.0 * n, W, 24.0);
        let inner = |r: Rect| Rect::new(r.x + PAD, r.y, r.w - 2.0 * PAD, r.h);
        if on {
            self.fill(line(0.0), s.accent);
        }
        self.text(inner(line(0.0)), name, if on { s.on_accent } else { s.text });
        self.text(inner(line(1.0)), kind, s.dim);
        if on || r.hover {
            let edge = Rect::new(rect.x - 3.0, rect.y - 3.0, W + 6.0, 126.0);
            for grow in [0.0, 1.0] {
                let e = Rect::new(
                    edge.x + grow,
                    edge.y + grow,
                    edge.w - 2.0 * grow,
                    edge.h - 2.0 * grow,
                );
                self.outline(e, if on { s.accent } else { s.back });
            }
        }
        if r.focused {
            self.ring(rect);
        }
        r
    }

    /// A sheet of pictures with a grid over it, filling `area`. `marks` are frames
    /// around some of them: column, row, width and height in cells. Returns the
    /// cell under the mouse, and what was done there.
    #[allow(clippy::type_complexity)]
    pub fn sheet(
        &mut self,
        name: &str,
        area: Rect,
        texture: &Texture,
        grid: &Grid,
        marks: &[(u32, u32, u32, u32, Color)],
    ) -> (Option<(u32, u32)>, Response) {
        let (across, down) = (grid.across.max(1), grid.down.max(1));
        let (w, h) = (area.w / across as f32, area.h / down as f32);
        let id = self.id(name);
        let r = self.touch(id, area, false);
        let s = self.style;
        self.fill(area, s.field);
        if grid.margin == 0.0 && grid.spacing == 0.0 {
            let src = grid.source(0, 0, across, down);
            self.stretch(area, texture, src);
        } else {
            // What lies between the cells is left out.
            for (x, y) in (0..down).flat_map(|y| (0..across).map(move |x| (x, y))) {
                let at = Rect::new(area.x + w * x as f32, area.y + h * y as f32, w, h);
                if self.is_shown(at) {
                    let src = grid.source(x, y, 1, 1);
                    self.stretch(at, texture, src);
                }
            }
        }
        for x in 0..=across {
            let line = Rect::new(area.x + w * x as f32, area.y, 1.0, area.h);
            self.fill_faint(line, s.dim, 0.35);
        }
        for y in 0..=down {
            let line = Rect::new(area.x, area.y + h * y as f32, area.w, 1.0);
            self.fill_faint(line, s.dim, 0.35);
        }
        for mark in marks {
            self.sheet_mark(area, grid, *mark);
        }
        let over = self.mouse_anywhere().filter(|_| r.hover || r.held).map(|(x, y)| {
            let n = |v: f32, size: f32, most: u32| ((v / size).max(0.0) as u32).min(most - 1);
            (n(x - area.x, w, across), n(y - area.y, h, down))
        });
        (over, r)
    }
    /// A frame around some cells of the sheet that fills `area`.
    pub fn sheet_mark(
        &mut self,
        area: Rect,
        grid: &Grid,
        (x, y, w, h, color): (u32, u32, u32, u32, Color),
    ) {
        let size = (area.w / grid.across.max(1) as f32, area.h / grid.down.max(1) as f32);
        let at = (area.x + size.0 * x as f32, area.y + size.1 * y as f32);
        self.outline(Rect::new(at.0, at.1, size.0 * w as f32, size.1 * h as f32), color);
    }

    /// A strip along the bottom: what the keys do. `lead` comes first, in
    /// amber.
    pub fn hints(&mut self, area: Rect, lead: &str, keys: &[(&str, &str)]) {
        let s = self.style;
        self.fill(area, s.panel);
        self.inside(area, |ui| {
            ui.row(area.h, |ui| {
                ui.space(PAD);
                let two = ui.letters(2);
                if !lead.is_empty() {
                    ui.label_as(lead, s.accent);
                    ui.space(two);
                }
                for (key, what) in keys {
                    ui.label_as(key, s.accent);
                    ui.label_as(&format!(":{what}"), s.text);
                    ui.space(two);
                }
            });
        });
    }

    /// The strip at the very top: the program's name, and more at the right.
    pub fn top_bar(&mut self, area: Rect, name: &str, right: &str, right_color: Color) {
        let s = self.style;
        self.fill(area, s.title);
        let inner = Rect::new(area.x + PAD, area.y, area.w - 2.0 * PAD, area.h);
        self.text(inner, name, s.text);
        self.text_right(inner, right, right_color);
    }
}

/// How high a list row with a picture is.
pub const PICTURE_ROW: f32 = 40.0;
