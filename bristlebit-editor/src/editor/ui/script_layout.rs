// editor/ui/script_layout.rs — where each letter of a script is on the screen.
//
// The one place that knows. Drawing asks it where a line goes, and a click asks
// it which letter it hit, so the two cannot disagree (R67, R68). In the UI kit's
// units, like everything on the page (kit/style.rs).
//
// The message of a mistake has a row of its own, right under the line it is
// about. So a line's row is not simply its number.

use bristlebit::kit::style::ROW;
use bristlebit_sim::math::Rect;

/// The line numbers have two letters of room on each side.
const BESIDE_NUMBERS: usize = 2;
/// Above the first line, as in docs/ui/07-script.png.
const ABOVE: f32 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScriptLayout {
    /// Where the lines are, their numbers included.
    pub text: Rect,
    /// How many digits the line numbers have.
    pub digits: usize,
    /// Where the first letter of a line is, and how far it is to the next.
    pub line_x: f32,
    pub char_w: f32,
    /// How many rows fit.
    pub rows: usize,
    /// Lines scrolled off the top, and letters off the left.
    scroll: usize,
    hscroll: usize,
    /// The line with a row under it that says what is wrong.
    error: Option<usize>,
}

impl ScriptLayout {
    pub fn new(
        area: Rect,
        char_w: f32,
        lines: usize,
        (scroll, hscroll): (usize, usize),
        error: Option<usize>,
    ) -> Self {
        let char_w = char_w.max(1.0);
        // As wide as the highest number is long: a fixed width ran out at line
        // 1000 (R68).
        let digits = lines.max(1).to_string().len().max(2);
        let text = Rect::new(area.x, area.y + ABOVE, area.w, (area.h - ABOVE).max(0.0));
        ScriptLayout {
            text,
            digits,
            line_x: area.x + (digits + 2 * BESIDE_NUMBERS) as f32 * char_w,
            char_w,
            rows: (text.h / ROW) as usize,
            scroll,
            hscroll,
            error,
        }
    }

    /// Where the numbers begin.
    pub fn numbers_x(&self) -> f32 {
        self.text.x + BESIDE_NUMBERS as f32 * self.char_w
    }

    /// How many letters of a line fit.
    pub fn cols(&self) -> usize {
        ((self.text.x + self.text.w - self.line_x) / self.char_w).max(0.0) as usize
    }

    /// The row a line is in, from the top of the text. `None` above it. It may be
    /// further down than what fits.
    pub fn row_of(&self, line: usize) -> Option<usize> {
        let row = line.checked_sub(self.scroll)?;
        let is_pushed = self.error.is_some_and(|e| self.scroll <= e && e < line);
        Some(row + usize::from(is_pushed))
    }

    fn row(&self, n: usize) -> Rect {
        Rect::new(self.text.x, self.text.y + ROW * n as f32, self.text.w, ROW)
    }

    /// Where a line is, if it is on the screen. The last one may be cut off.
    pub fn place_of(&self, line: usize) -> Option<Rect> {
        self.row_of(line).filter(|n| *n <= self.rows).map(|n| self.row(n))
    }

    /// The row that says what is wrong.
    pub fn error_row(&self) -> Option<Rect> {
        let under = self.row_of(self.error?)? + 1;
        (under <= self.rows).then(|| self.row(under))
    }

    /// Where a letter begins, in a line that is on the screen.
    pub fn x_of(&self, col: usize) -> f32 {
        self.line_x + (col as f32 - self.hscroll as f32) * self.char_w
    }

    /// The place in the script at a point on the screen, `(character, line)`. A
    /// line ends at its last character, wherever the mouse is (R11). `None` beside
    /// the text, under the last line, and on the message of a mistake.
    pub fn hit(&self, x: f32, y: f32, buffer: &[String]) -> Option<(usize, usize)> {
        let t = self.text;
        if x < t.x || x >= t.x + t.w || y < t.y || y >= t.y + t.h {
            return None;
        }
        let row = ((y - t.y) / ROW) as usize;
        let mut line = self.scroll + row;
        if let Some(under) = self.error.and_then(|e| self.row_of(e)) {
            match row.cmp(&(under + 1)) {
                std::cmp::Ordering::Equal => return None,
                std::cmp::Ordering::Greater => line -= 1,
                std::cmp::Ordering::Less => {}
            }
        }
        let long = buffer.get(line)?.chars().count();
        Some((self.col_at(x).min(long), line))
    }

    /// Between which letters of a line `x` is, however long the line is.
    pub fn col_at(&self, x: f32) -> usize {
        ((x - self.line_x) / self.char_w + self.hscroll as f32).max(0.0).round() as usize
    }

    /// Whether a point is above the text (`false`) or below it (`true`).
    pub fn beside(&self, y: f32) -> Option<bool> {
        let bottom = self.text.y + self.rows as f32 * ROW;
        (y < self.text.y || y >= bottom).then_some(y >= bottom)
    }

    /// Like `hit`, for a mouse that is held: beside the text it is the nearest letter
    /// of the line, and under the last line its end.
    pub fn nearest(&self, x: f32, y: f32, buffer: &[String]) -> Option<(usize, usize)> {
        let right = self.text.x + self.text.w - 1.0;
        let last = buffer.len().checked_sub(1)?;
        let end = self.place_of(last).filter(|r| y >= r.y + r.h);
        match end {
            Some(_) => Some((buffer[last].chars().count(), last)),
            None => self.hit(x.clamp(self.text.x, right), y, buffer),
        }
    }

    /// How far down it can be scrolled: so far that the last line is at the bottom.
    pub fn most_scroll(&self, lines: usize) -> usize {
        (lines + usize::from(self.error.is_some())).saturating_sub(self.rows.max(1))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn layout(lines: usize, scroll: usize, error: Option<usize>) -> ScriptLayout {
        let area = Rect::new(100.0, 50.0, 400.0, 266.0);
        ScriptLayout::new(area, 10.0, lines, (scroll, 0), error)
    }
    fn lines(n: usize) -> Vec<String> {
        vec!["ab".to_string(); n]
    }

    /// R68: the numbers had room for three digits, whatever the script was long.
    #[test]
    fn r68_the_numbers_get_wider_with_the_script() {
        assert_eq!(layout(42, 0, None).digits, 2);
        assert_eq!(layout(1000, 0, None).digits, 4);
        assert_eq!(layout(1000, 0, None).line_x - layout(42, 0, None).line_x, 20.0);
    }

    #[test]
    fn a_click_finds_the_line_and_the_letter() {
        let l = layout(3, 0, None);
        let at = |x: f32, y: f32| l.hit(x, y, &lines(3));
        let middle = |n: f32| l.text.y + ROW * n + 13.0;
        assert_eq!(at(l.x_of(1) + 1.0, middle(0.0)), Some((1, 0)));
        assert_eq!(at(l.x_of(9), middle(2.0)), Some((2, 2)), "no further than its end");
        assert_eq!(at(101.0, middle(1.0)), Some((0, 1)), "on its number");
        assert_eq!(at(l.x_of(1), middle(3.0)), None, "under the last line");
        assert_eq!(at(l.x_of(1), 51.0), None, "above the text");
        assert_eq!(at(99.0, middle(0.0)), None, "beside it");
    }

    #[test]
    fn a_mistake_has_a_row_under_its_line() {
        let l = layout(20, 2, Some(4));
        let y = |row: f32| l.text.y + ROW * row + 13.0;
        assert_eq!((l.row_of(1), l.row_of(4), l.row_of(5)), (None, Some(2), Some(4)));
        assert_eq!(l.error_row().unwrap().y, l.text.y + 3.0 * ROW);
        let hit = |row: f32| l.hit(l.line_x, y(row), &lines(20)).map(|(_, line)| line);
        assert_eq!((hit(2.0), hit(3.0), hit(4.0)), (Some(4), None, Some(5)));
        // Scrolled past, it moves nothing.
        let past = layout(20, 5, Some(4));
        assert_eq!((past.row_of(5), past.error_row()), (Some(0), None));
        assert_eq!(past.hit(past.line_x, y(0.0), &lines(20)), Some((0, 5)));
    }

    #[test]
    fn the_last_line_can_be_scrolled_to() {
        for error in [None, Some(3), Some(19)] {
            let most = layout(20, 0, error).most_scroll(20);
            let l = layout(20, most, error);
            assert!(l.row_of(19).unwrap() < l.rows, "{error:?}");
        }
        assert_eq!(layout(3, 0, None).most_scroll(3), 0);
    }
}
