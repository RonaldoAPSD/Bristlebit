// ui.rs — Generic UI component system for Bristlebit.
//
// These components are designed to be reusable across the editor and in-game
// scripts. They focus on layout and drawing rather than state management.
//
// Positions and sizes are signed and may be anything at all: they come from
// scripts, where `w - 10` can go below zero (R165). `fill` and `outline` work
// out which cells are on the screen before they start, so a box can hang off
// any edge, and a nonsense size costs no more than a screenful.

use crate::renderer::{color::Color, Renderer, CELL_H, CELL_W};
use std::ops::Range;

/// A grid of character cells to draw on: the screen, or a test's own grid.
pub trait CellSurface {
    /// Width and height, in cells.
    fn cells(&self) -> (usize, usize);
    fn cell(&mut self, x: usize, y: usize, ch: char, fg: Color, bg: Color);
    fn text(&mut self, x: usize, y: usize, s: &str, fg: Color, bg: Color);
}

impl CellSurface for Renderer {
    /// With the last row even if only half of it is in view, as with 360
    /// pixels, so that a panel can reach the bottom of the picture.
    fn cells(&self) -> (usize, usize) {
        (self.pixel_width.div_ceil(CELL_W), self.pixel_height.div_ceil(CELL_H))
    }
    fn cell(&mut self, x: usize, y: usize, ch: char, fg: Color, bg: Color) {
        self.draw_char(x, y, ch, fg, bg);
    }
    fn text(&mut self, x: usize, y: usize, s: &str, fg: Color, bg: Color) {
        self.draw_str(x, y, s, fg, bg);
    }
}

/// The part of `start..start + len` that lies on `0..limit`. Empty when `len`
/// is zero or less, or when it is all off the screen.
fn visible(start: i64, len: i64, limit: usize) -> Range<usize> {
    let limit = i64::try_from(limit).unwrap_or(i64::MAX);
    let from = start.clamp(0, limit);
    let to = start.saturating_add(len.max(0)).clamp(from, limit);
    from as usize..to as usize
}

/// Fills a box with one character.
#[allow(clippy::too_many_arguments)]
pub fn fill(
    to: &mut dyn CellSurface,
    x: i64,
    y: i64,
    w: i64,
    h: i64,
    ch: char,
    fg: Color,
    bg: Color,
) {
    let (vw, vh) = to.cells();
    for row in visible(y, h, vh) {
        for col in visible(x, w, vw) {
            to.cell(col, row, ch, fg, bg);
        }
    }
}

/// Draws a box's border. A box under 2 cells either way has no room for one.
#[allow(clippy::too_many_arguments)]
pub fn outline(to: &mut dyn CellSurface, x: i64, y: i64, w: i64, h: i64, fg: Color, bg: Color) {
    if w < 2 || h < 2 {
        return;
    }
    let (right, bottom) = (x.saturating_add(w - 1), y.saturating_add(h - 1));
    let (inner_x, inner_y) = (x.saturating_add(1), y.saturating_add(1));
    for row in [y, bottom] {
        fill(to, inner_x, row, w - 2, 1, '-', fg, bg);
        fill(to, x, row, 1, 1, '+', fg, bg);
        fill(to, right, row, 1, 1, '+', fg, bg);
    }
    for col in [x, right] {
        fill(to, col, inner_y, 1, h - 2, '|', fg, bg);
    }
}

/// One line of text, cut where it leaves the screen.
pub fn text(to: &mut dyn CellSurface, x: i64, y: i64, s: &str, fg: Color, bg: Color) {
    let (vw, vh) = to.cells();
    if visible(y, 1, vh).is_empty() {
        return;
    }
    // `unsigned_abs`, because the smallest i64 has no positive twin.
    let hidden = if x < 0 { x.unsigned_abs() as usize } else { 0 };
    let room = visible(x, i64::MAX, vw);
    let shown: String = s.chars().skip(hidden).take(room.len()).collect();
    if !shown.is_empty() {
        to.text(room.start, y as usize, &shown, fg, bg);
    }
}

// ── Panel ────────────────────────────────────────────────────────────────────

/// A bordered container with an optional title.
pub struct Panel {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub h: i64,
    pub title: String,
    pub fg: Color,
    pub bg: Color,
}

impl Panel {
    pub fn new(x: i64, y: i64, w: i64, h: i64) -> Self {
        Panel { x, y, w, h, title: String::new(), fg: Color::White, bg: Color::Reset }
    }

    pub fn with_title(mut self, title: impl Into<String>) -> Self {
        self.title = title.into();
        self
    }

    pub fn with_colors(mut self, fg: Color, bg: Color) -> Self {
        self.fg = fg;
        self.bg = bg;
        self
    }

    pub fn draw(&self, to: &mut dyn CellSurface) {
        // Draw background
        fill(to, self.x, self.y, self.w, self.h, ' ', self.fg, self.bg);
        // Draw border
        outline(to, self.x, self.y, self.w, self.h, self.fg, self.bg);

        // Draw title
        if !self.title.is_empty() {
            let title_str = format!(" {} ", self.title);
            let spare = self.w.saturating_sub(title_str.len() as i64).max(0);
            text(to, self.x.saturating_add(spare / 2), self.y, &title_str, self.bg, self.fg);
        }
    }
}

// ── Menu ─────────────────────────────────────────────────────────────────────

/// A selectable vertical list of options.
pub struct Menu {
    pub x: i64,
    pub y: i64,
    pub w: i64,
    pub options: Vec<String>,
    /// Which option is marked; none, when it is not the number of one.
    pub selected: i64,
    pub fg: Color,
    pub bg: Color,
    pub sel_fg: Color,
    pub sel_bg: Color,
}

impl Menu {
    pub fn new(x: i64, y: i64, w: i64, options: Vec<String>, selected: i64) -> Self {
        Menu {
            x,
            y,
            w,
            options,
            selected,
            fg: Color::White,
            bg: Color::Reset,
            sel_fg: Color::Black,
            sel_bg: Color::Cyan,
        }
    }

    pub fn with_colors(mut self, fg: Color, bg: Color, sel_fg: Color, sel_bg: Color) -> Self {
        self.fg = fg;
        self.bg = bg;
        self.sel_fg = sel_fg;
        self.sel_bg = sel_bg;
        self
    }

    pub fn draw(&self, to: &mut dyn CellSurface) {
        for (i, opt) in self.options.iter().enumerate() {
            let i = i as i64;
            let row = self.y.saturating_add(i);
            let is_sel = i == self.selected;

            let (fg, bg) = if is_sel { (self.sel_fg, self.sel_bg) } else { (self.fg, self.bg) };

            // The bar behind the row first, then the words over it.
            fill(to, self.x, row, self.w, 1, ' ', fg, bg);
            let prefix = if is_sel { "> " } else { "  " };
            text(to, self.x, row, &format!("{prefix}{opt}"), fg, bg);
        }
    }
}

// ── ProgressBar ──────────────────────────────────────────────────────────────

/// A horizontal bar representing a value from 0.0 to 1.0.
pub struct ProgressBar {
    pub x: usize,
    pub y: usize,
    pub w: usize,
    pub progress: f32,
    pub fg: Color,
    pub bg: Color,
}

impl ProgressBar {
    pub fn new(x: usize, y: usize, w: usize, progress: f32) -> Self {
        ProgressBar { x, y, w, progress, fg: Color::Cyan, bg: Color::DarkGrey }
    }

    pub fn draw(&self, renderer: &mut Renderer) {
        let fill_w = (self.w as f32 * self.progress.clamp(0.0, 1.0)).round() as usize;
        renderer.draw_rect_filled(self.x, self.y, self.w, 1, ' ', self.fg, self.bg);
        if fill_w > 0 {
            renderer.draw_rect_filled(self.x, self.y, fill_w, 1, '=', self.bg, self.fg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A screen that is only characters, and counts how many were drawn.
    struct Grid {
        rows: Vec<Vec<char>>,
        drawn: usize,
    }

    impl Grid {
        fn new(w: usize, h: usize) -> Self {
            Grid { rows: vec![vec!['.'; w]; h], drawn: 0 }
        }
        fn show(&self) -> Vec<String> {
            self.rows.iter().map(|r| r.iter().collect()).collect()
        }
    }

    impl CellSurface for Grid {
        fn cells(&self) -> (usize, usize) {
            (self.rows[0].len(), self.rows.len())
        }
        fn cell(&mut self, x: usize, y: usize, ch: char, _fg: Color, _bg: Color) {
            self.rows[y][x] = ch; // panics if it is off the screen
            self.drawn += 1;
        }
        fn text(&mut self, x: usize, y: usize, s: &str, fg: Color, bg: Color) {
            for (i, ch) in s.chars().enumerate() {
                self.cell(x + i, y, ch, fg, bg);
            }
        }
    }

    const FG: Color = Color::White;
    const BG: Color = Color::Reset;

    #[test]
    fn r165_no_hud_size_can_crash_or_stall_the_game() {
        let extremes = [i64::MIN, -5, -1, 0, 1, 2, 7, i64::MAX];
        for x in extremes {
            for y in extremes {
                for w in extremes {
                    for h in extremes {
                        let mut g = Grid::new(6, 4);
                        fill(&mut g, x, y, w, h, '#', FG, BG);
                        Panel::new(x, y, w, h).with_title("title").draw(&mut g);
                        Menu::new(x, y, w, vec!["a".into(), "b".into()], h).draw(&mut g);
                        // A few layers, none bigger than the screen.
                        assert!(g.drawn <= 6 * 4 * 6, "{x} {y} {w} {h}: {}", g.drawn);
                    }
                }
            }
        }
    }

    #[test]
    fn r165_a_negative_size_draws_nothing() {
        let mut g = Grid::new(6, 4);
        fill(&mut g, 1, 1, -1, 3, '#', FG, BG);
        outline(&mut g, 1, 1, 4, -3, FG, BG);
        assert_eq!(g.drawn, 0);
    }

    #[test]
    fn a_box_that_hangs_off_an_edge_is_cut_there() {
        let mut g = Grid::new(6, 4);
        outline(&mut g, -1, -1, 4, 4, FG, BG);
        text(&mut g, -2, 3, "abcdefghijk", FG, BG);
        assert_eq!(g.show(), ["..|...", "..|...", "--+...", "cdefgh"]);
    }

    #[test]
    fn a_box_on_the_screen_looks_as_it_always_did() {
        let mut g = Grid::new(8, 4);
        Panel::new(0, 0, 8, 4).with_title("Hi").draw(&mut g);
        Menu::new(1, 1, 6, vec!["one".into(), "two".into()], 1).draw(&mut g);
        assert_eq!(g.show(), ["+- Hi -+", "|  one |", "|> two |", "+------+"]);
    }
}
