// kit/log.rs — messages, the newest at the bottom. Long ones go on over as many
// lines as they take. It follows the newest message until the player scrolls up,
// and then stays where it is, however much arrives.

use crate::renderer::Color;
use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::style::{PAD, ROW};
use super::ui::{contains, Ui};

/// One message.
pub struct LogLine<'t> {
    /// In front: `ok`, or `!`.
    pub mark: &'t str,
    pub color: Color,
    pub text: &'t str,
    /// The colour of the text: `Style::text`, or `Style::dim` for a remark.
    pub words: Color,
}

/// `text` on lines of at most `room` letters, cut between words where that is
/// possible: a long path has no spaces.
pub(super) fn cut_to_lines(text: &str, room: usize) -> Vec<String> {
    let room = room.max(1);
    let mut lines = Vec::new();
    for part in text.split('\n') {
        let mut line = String::new();
        let mut used = 0;
        for word in part.split(' ') {
            let mut word: Vec<char> = word.chars().collect();
            if used > 0 && used + 1 + word.len() <= room {
                line.push(' ');
                used += 1;
            } else if used > 0 {
                lines.push(std::mem::take(&mut line));
                used = 0;
            }
            while used + word.len() > room {
                let rest = word.split_off(room - used);
                line.extend(word);
                lines.push(std::mem::take(&mut line));
                (word, used) = (rest, 0);
            }
            used += word.len();
            line.extend(word);
        }
        lines.push(line);
    }
    lines
}

impl Ui<'_, '_> {
    /// The mouse wheel works in all of `wheel_area`.
    pub fn log(&mut self, name: &str, area: Rect, wheel_area: Rect, lines: &[LogLine]) {
        const MARK: usize = 3;
        let id = self.id(name);
        let letter = self.letters(1).max(1.0);
        let room = ((area.w - 2.0 * PAD) / letter) as usize;
        let room = room.saturating_sub(MARK);
        let cut: Vec<Vec<String>> = lines.iter().map(|l| cut_to_lines(l.text, room)).collect();
        let high = cut.iter().map(Vec::len).sum::<usize>() as f32 * ROW;
        let most = (high - area.h).max(0.0);

        let before = self.state.heights.insert(id, high);
        let mut scroll = self.state.scroll.get(&id).copied().unwrap_or(0.0);
        let at_end = before.is_none_or(|b| scroll >= (b - area.h).max(0.0) - 1.0);
        if at_end {
            scroll = most;
        }
        let r = self.touch(id, area, true);
        if r.focused {
            for (key, by) in [
                (KitKey::Up, -ROW),
                (KitKey::Down, ROW),
                (KitKey::PageUp, -area.h),
                (KitKey::PageDown, area.h),
                (KitKey::Home, -high),
                (KitKey::End, high),
            ] {
                if self.state.input.take_key(key) {
                    scroll += by;
                }
            }
            self.leave_by_arrows(area);
        }
        if most > 0.0 && self.mouse().is_some_and(|m| contains(wheel_area, m)) {
            scroll -= std::mem::take(&mut self.state.input.wheel) * 2.0 * ROW;
        }
        let scroll = scroll.clamp(0.0, most).round();
        self.state.scroll.insert(id, scroll);

        self.inside(area, |ui| {
            let mut y = area.y - scroll;
            for (line, cut) in lines.iter().zip(&cut) {
                for (n, words) in cut.iter().enumerate() {
                    if y + ROW > area.y && y < area.y + area.h {
                        let row = Rect::new(area.x + PAD, y, area.w - 2.0 * PAD, ROW);
                        if n == 0 {
                            ui.text(row, line.mark, line.color);
                        }
                        let x = MARK as f32 * letter;
                        ui.text(Rect::new(row.x + x, y, row.w - x, ROW), words, line.words);
                    }
                    y += ROW;
                }
            }
            if r.focused {
                ui.ring_inside(area);
            }
        });
        self.scroll_mark(area, scroll, high);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn long_messages_are_cut_between_words_and_long_words_anywhere() {
        assert_eq!(cut_to_lines("one two three", 7), ["one two", "three"]);
        assert_eq!(cut_to_lines("a abcdefghij b", 4), ["a", "abcd", "efgh", "ij b"]);
        assert_eq!(cut_to_lines("", 4), [""]);
        assert_eq!(cut_to_lines("a\nb", 4), ["a", "b"]);
        // Letters, not bytes.
        assert_eq!(
            cut_to_lines("caf\u{e9}\u{2014}caf\u{e9}", 5),
            ["caf\u{e9}\u{2014}", "caf\u{e9}"]
        );
        assert_eq!(cut_to_lines("abc", 0), ["a", "b", "c"]);
    }
}
