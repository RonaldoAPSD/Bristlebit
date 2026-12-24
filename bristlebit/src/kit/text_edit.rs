// kit/text_edit.rs — `TextEdit`: a piece of text with a cursor and a selection,
// and what each key does to it. It draws nothing (fields.rs does), so it can be
// tested by itself.
//
// Places are counted in characters, never in bytes. A cursor inside an "é"
// would crash the program.

use super::input::{KeyPress, KitKey};

#[derive(Debug, Clone, Default, PartialEq)]
pub struct TextEdit {
    text: Vec<char>,
    before: Vec<char>,
    /// In front of which character the cursor stands.
    cursor: usize,
    /// The other end of the selection.
    anchor: Option<usize>,
    /// Enter makes a new line instead of ending.
    lines: bool,
}

/// What a key came to.
#[derive(Debug, Clone, PartialEq)]
pub enum Edited {
    /// The key was used.
    Yes,
    /// Not a key for this text.
    No,
    /// Done: Enter.
    Enter,
    /// Never mind: Escape.
    Cancel,
    Copy(String),
}

impl TextEdit {
    /// Begins editing `text` with all of it selected, so that typing replaces
    /// it.
    pub fn new(text: &str, lines: bool) -> Self {
        let text: Vec<char> = text.chars().collect();
        let end = text.len();
        let anchor = (end > 0 && !lines).then_some(0);
        TextEdit { before: text.clone(), text, cursor: end, anchor, lines }
    }

    pub fn text(&self) -> String {
        self.text.iter().collect()
    }
    pub fn into_text(self) -> String {
        self.text()
    }
    pub fn changed(&self) -> bool {
        self.text != self.before
    }
    pub fn cursor(&self) -> usize {
        self.cursor
    }
    /// The selected characters, first and one past the last.
    pub fn selection(&self) -> Option<(usize, usize)> {
        let a = self.anchor?;
        (a != self.cursor).then(|| (a.min(self.cursor), a.max(self.cursor)))
    }
    fn selected(&self) -> String {
        self.selection().map(|(a, b)| self.text[a..b].iter().collect()).unwrap_or_default()
    }

    /// Puts the cursor in front of character `at`. `keep` moves only that end
    /// of the selection.
    pub fn move_to(&mut self, at: usize, keep: bool) {
        self.anchor = keep.then(|| self.anchor.unwrap_or(self.cursor));
        self.cursor = at.min(self.text.len());
    }

    fn remove_selected(&mut self) -> bool {
        let Some((a, b)) = self.selection() else {
            self.anchor = None;
            return false;
        };
        self.text.drain(a..b);
        self.cursor = a;
        self.anchor = None;
        true
    }

    /// Types `new` in place of the selection.
    pub fn insert(&mut self, new: &str) {
        if new.is_empty() {
            return;
        }
        self.remove_selected();
        let fits = |c: &char| !c.is_control() || (self.lines && *c == '\n');
        let new: Vec<char> = new.chars().filter(fits).collect();
        let n = new.len();
        self.text.splice(self.cursor..self.cursor, new);
        self.cursor += n;
    }

    /// Where the line that `at` is in starts and ends.
    fn line(&self, at: usize) -> (usize, usize) {
        let start = self.text[..at].iter().rposition(|c| *c == '\n').map_or(0, |i| i + 1);
        let end =
            self.text[at..].iter().position(|c| *c == '\n').map_or(self.text.len(), |i| at + i);
        (start, end)
    }

    fn word(&self, left: bool) -> usize {
        let part = |c: char| c.is_alphanumeric() || c == '_';
        let mut at = self.cursor;
        if left {
            while at > 0 && !part(self.text[at - 1]) {
                at -= 1;
            }
            while at > 0 && part(self.text[at - 1]) {
                at -= 1;
            }
        } else {
            while at < self.text.len() && !part(self.text[at]) {
                at += 1;
            }
            while at < self.text.len() && part(self.text[at]) {
                at += 1;
            }
        }
        at
    }

    fn up_or_down(&self, up: bool) -> Option<usize> {
        let (start, end) = self.line(self.cursor);
        let column = self.cursor - start;
        let (s, e) = if up {
            self.line(start.checked_sub(1)?)
        } else {
            (end < self.text.len()).then(|| self.line(end + 1))?
        };
        Some((s + column).min(e))
    }

    pub fn key(&mut self, press: KeyPress, clipboard: &str) -> Edited {
        let KeyPress { key, shift, ctrl } = press;
        let end = self.text.len();
        match key {
            KitKey::Left | KitKey::Right => {
                let left = key == KitKey::Left;
                let to = match self.selection() {
                    // An arrow without Shift first lets go of the selection.
                    Some((a, b)) if !shift => [b, a][usize::from(left)],
                    _ if ctrl => self.word(left),
                    _ if left => self.cursor.saturating_sub(1),
                    _ => (self.cursor + 1).min(end),
                };
                self.move_to(to, shift);
            }
            KitKey::Home => self.move_to(if ctrl { 0 } else { self.line(self.cursor).0 }, shift),
            KitKey::End => self.move_to(if ctrl { end } else { self.line(self.cursor).1 }, shift),
            KitKey::Up | KitKey::Down if self.lines => {
                let up = key == KitKey::Up;
                let to = self.up_or_down(up).unwrap_or(if up { 0 } else { end });
                self.move_to(to, shift);
            }
            KitKey::Backspace | KitKey::Delete => {
                if !self.remove_selected() {
                    let back = key == KitKey::Backspace;
                    let to = match (ctrl, back) {
                        (true, _) => self.word(back),
                        (false, true) => self.cursor.saturating_sub(1),
                        (false, false) => (self.cursor + 1).min(end),
                    };
                    self.anchor = Some(to);
                    self.remove_selected();
                }
            }
            KitKey::SelectAll => {
                self.anchor = Some(0);
                self.cursor = end;
            }
            KitKey::Copy => return Edited::Copy(self.selected()),
            KitKey::Cut => {
                let text = self.selected();
                self.remove_selected();
                return Edited::Copy(text);
            }
            KitKey::Paste => {
                let line =
                    if self.lines { clipboard } else { clipboard.lines().next().unwrap_or("") };
                self.insert(&line.replace("\r\n", "\n"));
            }
            KitKey::Confirm if self.lines && !ctrl => self.insert("\n"),
            KitKey::Confirm => return Edited::Enter,
            KitKey::Cancel => return Edited::Cancel,
            // Space comes as a letter.
            KitKey::Space => {}
            _ => return Edited::No,
        }
        Edited::Yes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn press(e: &mut TextEdit, key: KitKey) -> Edited {
        e.key(KeyPress { key, shift: false, ctrl: false }, "")
    }
    fn with(e: &mut TextEdit, key: KitKey, shift: bool, ctrl: bool) -> Edited {
        e.key(KeyPress { key, shift, ctrl }, "pasted\nsecond")
    }

    #[test]
    fn typing_replaces_what_was_there() {
        let mut e = TextEdit::new("old", false);
        assert!(!e.changed());
        e.insert("new");
        assert_eq!((e.text().as_str(), e.cursor(), e.changed()), ("new", 3, true));
    }

    #[test]
    fn arrows_backspace_and_delete_work_on_characters_not_bytes() {
        let mut e = TextEdit::new("héé→x", false);
        press(&mut e, KitKey::Right); // lets go of the selection, at the end
        press(&mut e, KitKey::Left);
        press(&mut e, KitKey::Backspace);
        assert_eq!(e.text(), "héé".to_string() + "x");
        press(&mut e, KitKey::Home);
        press(&mut e, KitKey::Delete);
        assert_eq!(e.text(), "ééx");
        for _ in 0..9 {
            press(&mut e, KitKey::Left);
            press(&mut e, KitKey::Backspace);
        }
        assert_eq!(e.text(), "ééx");
        for _ in 0..9 {
            press(&mut e, KitKey::Delete);
        }
        assert_eq!((e.text().as_str(), e.cursor()), ("", 0));
    }

    #[test]
    fn words_selections_and_the_clipboard() {
        let mut e = TextEdit::new("one two_2  three", false);
        press(&mut e, KitKey::End);
        with(&mut e, KitKey::Left, false, true);
        with(&mut e, KitKey::Left, true, true);
        assert_eq!(with(&mut e, KitKey::Copy, false, true), Edited::Copy("two_2  ".into()));
        assert_eq!(with(&mut e, KitKey::Cut, false, true), Edited::Copy("two_2  ".into()));
        assert_eq!(e.text(), "one three");
        with(&mut e, KitKey::Paste, false, true);
        assert_eq!(e.text(), "one pastedthree", "a field holds one line");
        with(&mut e, KitKey::SelectAll, false, true);
        with(&mut e, KitKey::Delete, false, false);
        assert_eq!(e.text(), "");
    }

    #[test]
    fn enter_and_escape_end_a_field_but_enter_is_a_new_line_in_an_area() {
        let mut e = TextEdit::new("a", false);
        assert_eq!(press(&mut e, KitKey::Confirm), Edited::Enter);
        assert_eq!(press(&mut e, KitKey::Cancel), Edited::Cancel);
        assert_eq!(press(&mut e, KitKey::Up), Edited::No, "left for moving to the next part");
        let mut e = TextEdit::new("ab", true);
        press(&mut e, KitKey::Confirm);
        e.insert("cdef");
        press(&mut e, KitKey::Up);
        assert_eq!(e.cursor(), 2, "the first line is shorter");
        press(&mut e, KitKey::Down);
        assert_eq!(e.cursor(), 5);
        assert_eq!(e.text(), "ab\ncdef");
        assert_eq!(with(&mut e, KitKey::Confirm, false, true), Edited::Enter);
    }
}
