// play/notices.rs — the engine's own lines on the screen of a running game, for
// whoever is making it.
//
// "Function not found: draw_hudd", "Game saved to hero.sav", what a script says with
// `ctx.log`. Everything is in the Console of the editor in full. Here a line is short,
// begins with what went wrong, and goes away again.
//
// An exported game shows none of them (`Launch::shows_notices`, session.rs). They used
// to stand over its picture for good, on the title screen too (R184), and of a long
// one there was only the path to be seen (R250).

use bristlebit_sim::scripting::{LogEntry, LogLevel};

use crate::renderer::color::Color;
use crate::renderer::Renderer;

/// How long a line stays, in seconds.
const STAYS: f32 = 5.0;
const ERROR_STAYS: f32 = 12.0;
/// How many there are at once, and how many rows one may take.
const MOST: usize = 3;
const MOST_ROWS: usize = 2;

struct Notice {
    text: String,
    color: Color,
    left: f32,
}

pub(super) struct Notices {
    /// Off in an exported game.
    pub on: bool,
    /// The project's folder, which nobody has to read in front of each file.
    pub folder: String,
    /// How much of the log has been looked at.
    seen: usize,
    shown: Vec<Notice>,
}

impl Notices {
    pub fn new(folder: String) -> Self {
        Notices { on: true, folder, seen: 0, shown: Vec::new() }
    }

    /// Something to say that is not in the log.
    pub fn say(&mut self, text: &str) {
        self.shown.push(Notice { text: text.to_string(), color: Color::Cyan, left: STAYS });
    }

    /// Once a drawn frame, `dt` seconds after the last one: also while the game is
    /// paused or waits for a turn.
    pub fn advance(&mut self, log: &[LogEntry], dt: f32) {
        self.shown.retain_mut(|n| {
            n.left -= dt;
            n.left > 0.0
        });
        // Somebody may have taken the log away.
        for entry in log.iter().skip(self.seen.min(log.len())) {
            let Some(text) = short(&entry.text, &self.folder) else { continue };
            let (color, left) = match entry.level {
                LogLevel::Error => (Color::Red, ERROR_STAYS),
                LogLevel::Warning => (Color::Yellow, STAYS),
                LogLevel::Info => (Color::Cyan, STAYS),
            };
            self.shown.push(Notice { text, color, left });
        }
        self.seen = log.len();
        let too_many = self.shown.len().saturating_sub(MOST);
        self.shown.drain(..too_many);
    }

    /// The rows from the top one down, for a screen `wide` cells wide.
    fn rows(&self, wide: usize) -> Vec<(String, Color)> {
        if !self.on {
            return Vec::new();
        }
        let of = |n: &Notice| {
            let rows = wrapped(&n.text, wide.saturating_sub(2).max(8), MOST_ROWS);
            rows.into_iter().map(|row| (row, n.color)).collect::<Vec<_>>()
        };
        self.shown.iter().flat_map(of).collect()
    }

    /// What there is to read, for the tests.
    pub fn texts(&self) -> Vec<String> {
        self.shown.iter().filter(|_| self.on).map(|n| n.text.clone()).collect()
    }

    /// At the bottom, over everything: a game often has a line of its own there.
    pub fn draw(&self, renderer: &mut Renderer) {
        let rows = self.rows(renderer.width);
        let top = renderer.height.saturating_sub(rows.len());
        for (n, (text, color)) in rows.iter().enumerate() {
            let y = top + n;
            let wide = text.chars().count() + 2;
            renderer.draw_str(0, y, &" ".repeat(wide), *color, Color::Black);
            renderer.draw_str(1, y, text, *color, Color::Black);
        }
    }
}

/// A message of the engine for somebody who has a second to read it: what went wrong
/// first, then the file and the line. `None` for what is only good news about nothing.
/// `folder` is the project's, and is left out of every path.
pub fn short(text: &str, folder: &str) -> Option<String> {
    let line = text.lines().next().unwrap_or_default().trim();
    if line.ends_with("compiled, 0 failed") {
        return None;
    }
    let mut line = line.replace('\\', "/");
    let folder = folder.replace('\\', "/");
    let folder = folder.trim_end_matches('/');
    if !folder.is_empty() {
        line = line.replace(&format!("{folder}/"), "");
    }
    // `Runtime 'scripts/npc.rhai': Function not found: x (line 3, position 9)`.
    let Some((file, what)) = about_a_file(&line) else { return Some(line) };
    let (what, number) = without_place(what);
    let what = what.trim_start_matches("Runtime error: ").trim().to_string();
    let file = file.rsplit('/').next().unwrap_or(file);
    Some(match number {
        Some(n) => format!("{what} ({file}, line {n})"),
        None => format!("{what} ({file})"),
    })
}

/// The script and what is said about it, when that is how the line is made.
fn about_a_file(line: &str) -> Option<(&str, &str)> {
    let (label, rest) = line.split_once(" '")?;
    let (file, what) = rest.split_once("': ")?;
    let is_label = !label.contains([':', '\'', '"']) && label.split(' ').count() < 3;
    (is_label && file.ends_with(".rhai")).then_some((file, what))
}

/// Takes `(line 3, position 9)` out, and returns the first line there is.
fn without_place(what: &str) -> (String, Option<usize>) {
    let (mut what, mut first) = (what.to_string(), None);
    while let Some(from) = what.find("(line ") {
        let Some(long) = what[from..].find(')') else { break };
        let digits: String = what[from + 6..].chars().take_while(char::is_ascii_digit).collect();
        first = first.or(digits.parse().ok());
        what.replace_range(from..=from + long, "");
    }
    (what.split_whitespace().collect::<Vec<_>>().join(" "), first)
}

/// `text` in rows of at most `wide` letters, broken between words, and with `...` at
/// the end when there are more than `most`.
fn wrapped(text: &str, wide: usize, most: usize) -> Vec<String> {
    let mut rows = vec![String::new()];
    for word in text.split_whitespace() {
        // One that is longer than a row is broken anywhere.
        let letters: Vec<char> = word.chars().collect();
        for part in letters.chunks(wide) {
            let part: String = part.iter().collect();
            let row = rows.last_mut().expect("there is always one");
            let long = row.chars().count();
            if long == 0 {
                *row = part;
            } else if long + 1 + part.chars().count() <= wide {
                row.push(' ');
                row.push_str(&part);
            } else {
                rows.push(part);
            }
        }
    }
    if rows.len() > most {
        rows.truncate(most);
        if let Some(last) = rows.last_mut() {
            let kept: String = last.chars().take(wide.saturating_sub(3)).collect();
            *last = format!("{}...", kept.trim_end());
        }
    }
    rows
}

#[cfg(test)]
mod tests {
    use super::*;

    const FOLDER: &str = "C:/Users/somebody/One Drive/Documents/Bristlebit/my game";

    fn error(text: &str) -> Option<String> {
        short(&text.replace("{folder}", FOLDER), FOLDER)
    }

    #[test]
    fn r250_a_line_begins_with_what_went_wrong_and_not_with_a_path() {
        let long = "Runtime '{folder}/scripts/npc.rhai': Function not found: draw_hudd (Ctx, i64) \
                    (line 20, position 29)\nIt stops for object 5 only";
        let line = "Function not found: draw_hudd (Ctx, i64) (npc.rhai, line 20)";
        assert_eq!(error(long).as_deref(), Some(line));
        let wrong = "Runtime '{folder}/a.rhai': Runtime error: act: value 1 has to be a number \
                     (line 2, position 5)";
        let line = "act: value 1 has to be a number (a.rhai, line 2)";
        assert_eq!(error(wrong).as_deref(), Some(line));
        let compile = "Compile '{folder}/a.rhai': Expecting ')' (line 1, position 6)";
        assert_eq!(error(compile).as_deref(), Some("Expecting ')' (a.rhai, line 1)"));
        assert_eq!(
            error("Hot-reloaded: {folder}/scripts/a.rhai").as_deref(),
            Some("Hot-reloaded: scripts/a.rhai")
        );
        assert_eq!(
            error("Game saved to {folder}\\slot 1.sav").as_deref(),
            Some("Game saved to slot 1.sav")
        );
        assert_eq!(
            error("what a script says: 'x': y").as_deref(),
            Some("what a script says: 'x': y")
        );
        assert_eq!(error("4 script(s) compiled, 0 failed"), None, "that is no news");
        assert!(error("4 script(s) compiled, 1 failed").is_some());
    }

    #[test]
    fn a_long_line_goes_on_in_a_second_row_and_no_further() {
        assert_eq!(wrapped("one two three", 7, 2), ["one two", "three"]);
        assert_eq!(wrapped("one two three four five", 9, 2), ["one two", "three..."]);
        assert_eq!(wrapped("abcdefghij", 4, 3), ["abcd", "efgh", "ij"]);
        assert_eq!(wrapped("", 4, 2), [""]);
    }

    #[test]
    fn r184_lines_go_away_and_an_exported_game_has_none() {
        let mut notices = Notices::new(FOLDER.into());
        let mut log = vec![LogEntry::info("hello"), LogEntry::error("bad")];
        notices.advance(&log, 0.1);
        assert_eq!(notices.texts(), ["hello", "bad"]);
        notices.advance(&log, STAYS + 0.1);
        assert_eq!(notices.texts(), ["bad"], "an error stays longer");
        notices.advance(&log, ERROR_STAYS);
        assert!(notices.texts().is_empty() && notices.rows(80).is_empty());
        log.extend((0..5).map(|n| LogEntry::info(format!("{n}"))));
        notices.advance(&log, 0.1);
        assert_eq!(notices.texts(), ["2", "3", "4"], "the newest");
        notices.on = false;
        assert!(notices.texts().is_empty() && notices.rows(80).is_empty());
    }
}
