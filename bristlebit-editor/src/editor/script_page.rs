// editor/script_page.rs — what the page of the scripts knows besides the scripts:
// the search, and the list of files. The text, its cursor, its place on the
// screen and its undo belong to each script (documents/script.rs), so every tab
// keeps its own.
//
//   impl_render/script_page.rs   draws the tabs, the search and the text
//   impl_render/script_lists.rs  its functions, the files, and the help
//   input/script_editor.rs       the keys and the mouse in the text
//   script_code.rs, script_help.rs   what a word is, and what is known about it

use std::collections::BTreeSet;

use bristlebit::files::file_key;
use bristlebit::kit::style::FONT;

use super::documents::DocId;
use super::questions::AfterSave;
use super::script_code::places_of;
use super::ui::ScriptLayout;
use super::{EditorMode, EditorState};

#[derive(Default)]
pub struct ScriptPage {
    /// What is looked for in the text.
    pub find: String,
    /// The search has the keyboard, and it shall get it in the next frame.
    pub finding: bool,
    pub find_wanted: bool,
    /// Where the cursor was when the search began. While it is typed, it looks
    /// from there each time, and not from the last place it found.
    pub find_from: (usize, usize),
    /// What is looked for in the list of files, and the folders that are folded.
    pub files_find: String,
    pub folded: BTreeSet<String>,
    /// `file_key` of each of `EditorState::project_scripts`, to know which are
    /// open. Made with that list: it asks the disk.
    pub keys: Vec<String>,
    /// Where the mouse was pressed in the text, while it is held, and for how many
    /// steps it has been.
    pub drag: Option<((usize, usize), u32)>,
    /// Less than a row of the text, from a wheel that turns in small steps.
    pub wheel: f32,
}

/// A script in the list of files.
pub struct ScriptRow {
    /// As the project names it: `scripts/enemy.rhai`.
    pub path: String,
    pub name: String,
    pub is_front: bool,
    pub is_unsaved: bool,
}

/// `scripts/enemy.rhai` is `enemy` in `scripts`.
pub(super) fn split_path(path: &str) -> (&str, &str) {
    let (folder, file) = path.rsplit_once('/').unwrap_or(("", path));
    (folder, file.strip_suffix(".rhai").unwrap_or(file))
}

/// What the scripts that are in no folder stand under.
const NO_FOLDER: &str = "project";

impl EditorState {
    /// The project's scripts by their folders, both sorted by name.
    pub(super) fn script_rows(&self) -> Vec<(String, Vec<ScriptRow>)> {
        let mut out: Vec<(String, Vec<ScriptRow>)> = Vec::new();
        let front = self.script.front();
        for (path, key) in self.project_scripts.iter().zip(&self.script_page.keys) {
            let (folder, name) = split_path(path);
            let folder = if folder.is_empty() { NO_FOLDER } else { folder };
            let open = self.script.iter().find(|(_, d)| d.disk.is_at(key));
            let row = ScriptRow {
                path: path.clone(),
                name: name.to_string(),
                is_front: open.is_some_and(|(n, _)| front == Some(n)),
                is_unsaved: open.is_some_and(|(_, d)| d.is_unsaved()),
            };
            match out.iter_mut().find(|(f, _)| f == folder) {
                Some((_, rows)) => rows.push(row),
                None => out.push((folder.to_string(), vec![row])),
            }
        }
        out.sort_by(|a, b| a.0.cmp(&b.0));
        out
    }

    /// A tab for each open script. Two with the same name have their folder too.
    pub(super) fn script_tabs(&self) -> Vec<(u32, String, bool)> {
        let path = |doc: &super::documents::ScriptDoc| {
            doc.name.clone().unwrap_or_default().replace('\\', "/")
        };
        let paths: Vec<String> = self.script.iter().map(|(_, doc)| path(doc)).collect();
        let front = self.script.front();
        self.script
            .iter()
            .zip(&paths)
            .map(|((n, doc), path)| {
                let name = split_path(path).1;
                let twice = paths.iter().filter(|p| split_path(p).1 == name).count() > 1;
                let name = if twice { path.strip_suffix(".rhai").unwrap_or(path) } else { name };
                let star = if doc.is_unsaved() { " *" } else { "" };
                (n, format!("{name}{star}"), front == Some(n))
            })
            .collect()
    }

    /// Which files the project's scripts are, for `script_rows`.
    pub(super) fn note_script_files(&mut self) {
        let root = self.project_folder.clone().unwrap_or_default();
        let key = |path: &String| file_key(format!("{root}/{path}"));
        self.script_page.keys = self.project_scripts.iter().map(key).collect();
    }

    /// The Script tab: the script that was in front, or the page with only its list
    /// of files.
    pub(super) fn show_scripts(&mut self) {
        if self.script.is_empty() && self.project_folder.is_none() {
            return self.say("No script is open. Open a project first.");
        }
        self.mode = EditorMode::Script;
        if let Some(n) = self.script.front() {
            self.show_open_script(n);
        }
    }

    /// Another tab. It stays where it was scrolled to, with its cursor.
    pub(super) fn show_open_script(&mut self, n: u32) {
        self.script.show(n);
        self.refresh_doc(DocId::Script(n));
        self.script_page.finding = false;
        self.mode = EditorMode::Script;
        self.check_script_syntax();
    }

    /// Closes a tab, asking first when there is something to save.
    pub(super) fn close_script(&mut self, n: u32) {
        if !self.ask_to_save(AfterSave::CloseScript(n)) {
            self.drop_script(n);
        }
    }

    pub(super) fn drop_script(&mut self, n: u32) {
        self.script.close(n);
        self.script_page.finding = false;
        self.check_script_syntax();
    }

    /// The mistake in each open script that has one, as the Console says it.
    pub(super) fn script_problems(&self) -> Vec<String> {
        let wrong = self.script.iter().filter_map(|(_, doc)| {
            let (line, why) = doc.error.as_ref()?;
            let path = doc.name.as_deref().unwrap_or_default().replace('\\', "/");
            Some(format!("{}, line {}: {why}", split_path(&path).1, line + 1))
        });
        wrong.collect()
    }

    // ── Places in the text ────────────────────────────────────────────────────

    /// Where the letters of the script in front are, in the kit's units. Drawing
    /// and clicking both ask this.
    pub fn script_layout(&mut self) -> ScriptLayout {
        let area = self.kit_rect(self.panels.viewport().content_rect());
        let char_w = self.kit_space.measure(self.code_font.as_mut(), "M", FONT).0;
        let doc = &*self.script;
        let error = doc.error.as_ref().map(|(line, _)| (*line).min(doc.buffer.len() - 1));
        ScriptLayout::new(area, char_w, doc.buffer.len(), (doc.scroll, doc.hscroll), error)
    }

    /// How many logical pixels one of the kit's units is, for a test that clicks
    /// on a place in `script_layout`.
    pub fn kit_pixels(&self) -> f32 {
        self.kit_space.pt_to_logical()
    }

    /// Scrolls just so far that the cursor is on the screen (R77), and with it what is
    /// wrong in its line.
    pub(super) fn reveal_script_cursor(&mut self) {
        let last = self.script.buffer.len() - 1;
        self.script.cursor.1 = self.script.cursor.1.min(last);
        let (col, line) = self.script.cursor;
        if line < self.script.scroll {
            self.script.scroll = line;
        }
        let layout = self.script_layout();
        let rows = layout.rows.max(1);
        let is_wrong = self.script.error.as_ref().is_some_and(|(wrong, _)| *wrong == line);
        let below = usize::from(is_wrong && rows > 1);
        // A step at a time: the message of a mistake further up is one row more, until
        // it is scrolled out of sight.
        while self.script.scroll < line
            && self.script_layout().row_of(line).is_some_and(|row| row + below >= rows)
        {
            let far = self.script_layout().row_of(line).unwrap_or(0) + below;
            self.script.scroll += (far + 1 - rows).saturating_sub(1).max(1);
        }
        let cols = layout.cols().max(1);
        if col < self.script.hscroll {
            self.script.hscroll = col;
        } else if col >= self.script.hscroll + cols {
            self.script.hscroll = col + 1 - cols;
        }
    }

    /// Puts the cursor at the beginning of a line, for a function that was clicked
    /// in the list. One that is not on the screen comes near the top.
    pub(super) fn go_to_script_line(&mut self, line: usize) {
        let layout = self.script_layout();
        let is_seen = layout.row_of(line).is_some_and(|row| row < layout.rows);
        if !is_seen {
            self.script.scroll = line.saturating_sub(2);
        }
        self.script.cursor = (0, line);
        self.script.selection_anchor = None;
        self.reveal_script_cursor();
    }

    // ── The search ────────────────────────────────────────────────────────────

    /// Which of the places that were found is selected, from 0, and how many
    /// there are.
    pub(super) fn script_found(&self) -> (Option<usize>, usize) {
        let places = places_of(&self.script.buffer, &self.script_page.find);
        let at = self.script_selection().and_then(|((c0, l0), (c1, l1))| {
            places.iter().position(|p| *p == (l0, c0, c1) && l0 == l1)
        });
        (at, places.len())
    }

    /// Selects the first place at or after `from`, or else the first there is.
    pub(super) fn find_in_script(&mut self, from: (usize, usize)) {
        let places = places_of(&self.script.buffer, &self.script_page.find);
        let next = places.iter().find(|(line, col, _)| (*line, *col) >= (from.1, from.0));
        let Some(&(line, start, end)) = next.or(places.first()) else {
            self.script.selection_anchor = None;
            return;
        };
        self.script.selection_anchor = Some((start, line));
        self.script.cursor = (end, line);
        self.reveal_script_cursor();
    }
}
