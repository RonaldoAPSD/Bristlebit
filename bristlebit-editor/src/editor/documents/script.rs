// editor/documents/script.rs — an open script.

use bristlebit::files::read_text;

use super::{DiskCopy, History};

/// The text and the cursor, as they were before a change. The whole text, not
/// the difference: scripts are small, and there is nothing to get wrong.
type Before = (Vec<String>, (usize, usize));

/// What the last change to the text was. More of the same goes in the same step
/// to undo, so a word is undone at once. Enter, cut, paste, undo and redo set
/// `None`, so they never join what comes next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScriptEditGroup {
    None,
    Insert,
    Delete,
}

pub struct ScriptDoc {
    /// The script's name in the project, such as `scripts/ai.rhai`. `None` only
    /// for the blank one that stands in when no script is open.
    pub name: Option<String>,
    pub disk: DiskCopy,
    /// The lines. There is always at least one.
    pub buffer: Vec<String>,
    /// How the file ends its lines, and whether the last one has an ending
    /// (R109): `str::lines` drops both, and saving puts them back.
    eol: &'static str,
    trailing_newline: bool,
    /// `(character, line)`: characters, not bytes (R11).
    pub cursor: (usize, usize),
    /// The other end of a selection. Which end comes first is not said:
    /// `EditorState::script_selection` sorts them.
    pub selection_anchor: Option<(usize, usize)>,
    /// Lines scrolled off the top, and columns off the left.
    pub scroll: usize,
    pub hscroll: usize,
    /// The first mistake in it: `(line from 0, message)`. `None` also before it
    /// was checked.
    pub error: Option<(usize, String)>,
    /// Update steps since the text changed, to check it when typing stops.
    pub idle_timer: u32,
    pub history: History<Before>,
    pub undo_group: ScriptEditGroup,
    /// The lines the file holds. `None` when the file is gone.
    saved: Option<Vec<String>>,
}

impl ScriptDoc {
    fn from_text(name: Option<String>, disk: DiskCopy, text: &str) -> Self {
        let mut buffer: Vec<String> = text.lines().map(str::to_string).collect();
        if buffer.is_empty() {
            buffer.push(String::new());
        }
        ScriptDoc {
            name,
            disk,
            eol: if text.contains("\r\n") { "\r\n" } else { "\n" },
            trailing_newline: text.is_empty() || text.ends_with('\n'),
            cursor: (0, 0),
            selection_anchor: None,
            scroll: 0,
            hscroll: 0,
            error: None,
            idle_timer: 0,
            history: History::default(),
            undo_group: ScriptEditGroup::None,
            saved: Some(buffer.clone()),
            buffer,
        }
    }

    /// What stands in when no script is open.
    pub fn blank() -> Self {
        Self::from_text(None, DiskCopy::unread(""), "")
    }

    /// The script called `name`, in the file at `path`.
    pub fn load(name: &str, path: &str) -> Result<Self, String> {
        Ok(Self::from_text(Some(name.to_string()), DiskCopy::read(path), &read_text(path)?))
    }

    /// Reads the file again, dropping what is here. The cursor stays about
    /// where it was.
    pub fn reload(&mut self) -> Result<(), String> {
        let path = self.disk.path().to_string();
        let (cursor, scroll) = (self.cursor, self.scroll);
        let text = read_text(&path)?;
        *self = Self::from_text(self.name.take(), DiskCopy::read(&path), &text);
        let line = cursor.1.min(self.buffer.len() - 1);
        self.cursor = (cursor.0.min(self.buffer[line].chars().count()), line);
        self.scroll = scroll.min(line);
        Ok(())
    }

    /// The text as the file will have it.
    pub fn text(&self) -> String {
        let mut text = self.buffer.join(self.eol);
        if self.trailing_newline {
            text.push_str(self.eol);
        }
        text
    }

    /// Notes the text as it is, before a change to it.
    pub fn checkpoint(&mut self) {
        self.history.record((self.buffer.clone(), self.cursor));
        self.undo_group = ScriptEditGroup::None;
    }

    pub fn undo(&mut self) -> bool {
        let now = (self.buffer.clone(), self.cursor);
        let step = self.history.undo(|_| now);
        self.put_back(step)
    }

    pub fn redo(&mut self) -> bool {
        let now = (self.buffer.clone(), self.cursor);
        let step = self.history.redo(|_| now);
        self.put_back(step)
    }

    fn put_back(&mut self, step: Option<Before>) -> bool {
        let Some((buffer, cursor)) = step else { return false };
        (self.buffer, self.cursor) = (buffer, cursor);
        self.selection_anchor = None;
        self.undo_group = ScriptEditGroup::None;
        self.idle_timer = 0;
        true
    }

    /// By comparing, so that undoing an edit, or typing it back, leaves nothing
    /// to save.
    pub fn is_unsaved(&self) -> bool {
        self.name.is_some() && self.saved.as_ref() != Some(&self.buffer)
    }

    /// Writes the file over whatever is in it.
    pub fn write(&mut self) -> Result<(), String> {
        let text = self.text();
        self.disk.write(&text)?;
        self.saved = Some(self.buffer.clone());
        Ok(())
    }

    /// The file is gone.
    pub fn forget_saved(&mut self) {
        self.saved = None;
    }
}
