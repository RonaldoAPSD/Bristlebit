// editor/input/script_editor.rs — Typing logic for the in-engine script editor.

use super::super::documents::ScriptEditGroup;
use super::super::EditorState;
use bristlebit::input::Key;

/// R11 (7A-2, docs/bristlebit-master-plan.md): `script_cursor.0` is a CHARACTER
/// index — arrow-key movement increments/decrements it by one character, and
/// a mouse click derives it from a column count, not a byte count. Every
/// mutation below (`insert`/`insert_str`/`remove`/`split_at`) instead wants a
/// BYTE offset into the line's `String`. Using the character index directly
/// as that byte offset used to panic ("byte index N is not a char boundary")
/// the moment a line contained any multi-byte UTF-8 character before the
/// cursor. This converts once, at the point of mutation; `unwrap_or(s.len())`
/// matches a char index equal to the line's char count (cursor at the end).
fn char_byte_offset(s: &str, char_idx: usize) -> usize {
    s.char_indices().nth(char_idx).map(|(b, _)| b).unwrap_or(s.len())
}

/// ~500ms at the editor's fixed 60Hz step (7C-7, master plan §5.3, R18) —
/// see `EditorState::script_idle_timer`'s own doc comment.
pub(in crate::editor) const SCRIPT_IDLE_CHECK_FRAMES: u32 = 30;

impl EditorState {
    /// Every change to the text calls this: the check for mistakes waits until
    /// typing has stopped for about half a second (7C-7, master plan §5.3).
    fn note_script_edit(&mut self) {
        self.script.idle_timer = 0;
    }

    /// Checkpoints only when the last checkpoint wasn't already `group` —
    /// lets a run of plain typed characters (or a run of Backspace
    /// presses) undo as one step instead of one per character.
    fn checkpoint_script_edit(&mut self, group: ScriptEditGroup) {
        if self.script.undo_group != group {
            self.script.checkpoint();
            self.script.undo_group = group;
        }
    }

    /// Checkpoints for an edit about to insert new content, replacing any
    /// active selection first. Replacing a selection always forces a
    /// FRESH checkpoint (never a continuation of prior typing); with no
    /// selection, `group` decides whether this coalesces with the
    /// previous edit. Shared by plain typing and Tab.
    fn begin_replacing_edit(&mut self, group: ScriptEditGroup) {
        if self.script_selection().is_some() {
            self.script.checkpoint();
            self.delete_selection();
            self.script.undo_group = group;
        } else {
            self.script.selection_anchor = None;
            self.checkpoint_script_edit(group);
        }
    }

    /// Backspace and Delete: removes what is selected, or else the character
    /// before `end`, which is the cursor for Backspace and one further for
    /// Delete. The end of a line counts as a character. With nothing there,
    /// nothing has changed, and there is no step to undo (R212).
    fn delete_before(&mut self, end: Option<(usize, usize)>) {
        if self.script_selection().is_some() {
            self.script.checkpoint();
            self.delete_selection();
            self.note_script_edit();
            return;
        }
        self.script.selection_anchor = None;
        let Some((col, row)) = end else { return };
        let start = match (col, row) {
            (0, 0) => return,
            (0, row) => (self.script.buffer[row - 1].chars().count(), row - 1),
            (col, row) => (col - 1, row),
        };
        self.checkpoint_script_edit(ScriptEditGroup::Delete);
        self.script.selection_anchor = Some(start);
        self.script.cursor = (col, row);
        self.delete_selection();
        self.note_script_edit();
    }

    // ── Selection (7C-8, master plan §5.3) ──────────────────────────────────

    /// Called before every cursor-moving action (arrows/Home/End/click).
    /// Holding Shift starts a selection at the cursor's PRE-move position
    /// if one isn't already open; anything else collapses it. A plain
    /// (non-Shift) move while a selection is open therefore always drops
    /// the selection and moves the cursor as if nothing were selected —
    /// simpler than real editors' "collapse to the near edge" convention,
    /// and a deliberate scope cut for this step.
    fn update_selection_anchor(&mut self, shift: bool) {
        if shift {
            if self.script.selection_anchor.is_none() {
                self.script.selection_anchor = Some(self.script.cursor);
            }
        } else {
            self.script.selection_anchor = None;
        }
    }

    /// Removes the current selection's text, places the cursor at its
    /// start, and clears the selection. Returns `false` (no-op) when
    /// nothing is selected. Deliberately does NOT checkpoint undo itself
    /// — every call site decides that, since "replace selection with
    /// typed text" and "Backspace/Delete a selection" checkpoint
    /// differently (see `begin_replacing_edit`).
    fn delete_selection(&mut self) -> bool {
        let Some((start, end)) = self.script_selection() else {
            self.script.selection_anchor = None;
            return false;
        };
        let ((sc, sl), (ec, el)) = (start, end);
        if sl == el {
            let byte_s = char_byte_offset(&self.script.buffer[sl], sc);
            let byte_e = char_byte_offset(&self.script.buffer[sl], ec);
            self.script.buffer[sl].replace_range(byte_s..byte_e, "");
        } else {
            let byte_s = char_byte_offset(&self.script.buffer[sl], sc);
            let byte_e = char_byte_offset(&self.script.buffer[el], ec);
            let tail = self.script.buffer[el][byte_e..].to_string();
            self.script.buffer[sl].truncate(byte_s);
            self.script.buffer[sl].push_str(&tail);
            self.script.buffer.drain(sl + 1..=el);
        }
        self.script.cursor = (sc, sl);
        self.script.selection_anchor = None;
        true
    }

    /// The current selection's text, joined with `\n` across lines —
    /// `None` when nothing is selected.
    fn selected_text(&self) -> Option<String> {
        let (start, end) = self.script_selection()?;
        let ((sc, sl), (ec, el)) = (start, end);
        if sl == el {
            let line = &self.script.buffer[sl];
            let bs = char_byte_offset(line, sc);
            let be = char_byte_offset(line, ec);
            Some(line[bs..be].to_string())
        } else {
            let mut result = String::new();
            let first = &self.script.buffer[sl];
            result.push_str(&first[char_byte_offset(first, sc)..]);
            for line in &self.script.buffer[sl + 1..el] {
                result.push('\n');
                result.push_str(line);
            }
            result.push('\n');
            let last = &self.script.buffer[el];
            result.push_str(&last[..char_byte_offset(last, ec)]);
            Some(result)
        }
    }

    /// Inserts `text` at the cursor, replacing any active selection first,
    /// splitting on `\n` for a multi-line paste. Does not checkpoint undo
    /// itself (the caller already did, same convention as `delete_selection`).
    fn insert_text_at_cursor(&mut self, text: &str) {
        self.delete_selection();
        let lines: Vec<&str> = text.split('\n').collect();
        let (row, col) = (self.script.cursor.1, self.script.cursor.0);
        let byte_col = char_byte_offset(&self.script.buffer[row], col);
        let tail = self.script.buffer[row][byte_col..].to_string();
        self.script.buffer[row].truncate(byte_col);
        self.script.buffer[row].push_str(lines[0]);
        if lines.len() == 1 {
            self.script.cursor.0 = col + lines[0].chars().count();
            self.script.buffer[row].push_str(&tail);
        } else {
            for (i, l) in lines[1..].iter().enumerate() {
                self.script.buffer.insert(row + 1 + i, l.to_string());
            }
            let last_idx = row + lines.len() - 1;
            self.script.cursor = (lines[lines.len() - 1].chars().count(), last_idx);
            self.script.buffer[last_idx].push_str(&tail);
        }
        self.note_script_edit();
    }

    /// Counts the steps since the last change, and checks the script when typing has
    /// stopped. `==`, not `>=`: once, and not in every step after that.
    pub(super) fn check_script_when_idle(&mut self) {
        self.script.idle_timer = self.script.idle_timer.saturating_add(1);
        if self.script.idle_timer == SCRIPT_IDLE_CHECK_FRAMES {
            self.check_script_syntax();
            let line = self.script.cursor.1;
            if self.script.error.as_ref().is_some_and(|(wrong, _)| *wrong == line) {
                self.reveal_script_cursor(); // and the message under it
            }
        }
    }

    /// One step on the page of the scripts, for the text. Wherever the cursor goes,
    /// the text follows (R77).
    pub(crate) fn handle_script_mode_input(
        &mut self,
        input: &mut bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        if input.just_pressed(Key::Escape) {
            return self.leave_page();
        }
        if self.script.is_empty() {
            return;
        }
        let (front, cursor) = (self.script.front(), self.script.cursor);
        self.edit_script(input, mouse);
        if self.script.front() == front && self.script.cursor != cursor {
            self.reveal_script_cursor();
        }
    }

    /// The mouse goes on after a press in the text: everything from there to where it
    /// is now is selected (R78). `true` while it does. Above or below the text, that
    /// moves a line at a time.
    fn drag_in_script(&mut self, mouse: &bristlebit::mouse::MouseState) -> bool {
        /// Steps between two lines.
        const SLOWLY: u32 = 3;
        let Some((from, steps)) = self.script_page.drag else { return false };
        if !mouse.left_held() {
            self.script_page.drag = None;
            return false;
        }
        let (px, py) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let layout = self.script_layout();
        let last = self.script.buffer.len() - 1;
        self.script_page.drag = Some((from, steps + 1));
        let at = match layout.beside(py) {
            Some(_) if !steps.is_multiple_of(SLOWLY) => return true,
            Some(down) => {
                let line = self.script.cursor.1;
                let line = if down { (line + 1).min(last) } else { line.saturating_sub(1) };
                let col = layout.col_at(px).min(self.script.buffer[line].chars().count());
                Some((col, line))
            }
            None => layout.nearest(px, py, &self.script.buffer),
        };
        if let Some(at) = at.filter(|at| *at != self.script.cursor) {
            self.script.selection_anchor = Some(from);
            self.script.cursor = at;
        }
        true
    }

    fn edit_script(
        &mut self,
        input: &mut bristlebit::input::InputManager,
        mouse: &bristlebit::mouse::MouseState,
    ) {
        let layout = self.script_layout();
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        let shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);

        // ── Mouse Interaction (Click, Drag & Scroll) ──────────────────────────
        if self.drag_in_script(mouse) {
            return;
        }
        if self.is_on_work(mouse) {
            // 1. Mouse Wheel Scroll — two rows for each turn. What is less than a
            // row, as from a touchpad, is kept until it is one (R242).
            if mouse.wheel_y != 0.0 {
                self.script_page.wheel += mouse.wheel_y * -2.0;
                let rows = self.script_page.wheel.trunc();
                self.script_page.wheel -= rows;
                let max_scroll = layout.most_scroll(self.script.buffer.len());
                self.script.scroll =
                    (self.script.scroll as i32 + rows as i32).clamp(0, max_scroll as i32) as usize;
                return;
            }

            // 2. Click to place the cursor.
            if mouse.left_just_pressed() {
                let (px, py) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
                if let Some((col, row)) = layout.hit(px, py, &self.script.buffer) {
                    // 7C-8 (master plan §5.3): Shift+click extends a
                    // selection instead of just moving the cursor — same
                    // anchor mechanism as Shift+arrows.
                    self.update_selection_anchor(shift);
                    self.script.cursor = (col, row);
                    let from = self.script.selection_anchor.unwrap_or((col, row));
                    self.script_page.drag = Some((from, 0));
                    return;
                }
            }
        }

        // ── Shortcuts that don't touch the buffer's own text ────────────────────
        // Ctrl+S, Ctrl+Z and Ctrl+Y are those of the menus (input/pages.rs).
        if ctrl && input.just_pressed(Key::A) {
            // Select all (7C-8, master plan §5.3).
            self.script.selection_anchor = Some((0, 0));
            let last = self.script.buffer.len() - 1;
            self.script.cursor = (self.script.buffer[last].chars().count(), last);
            return;
        }
        if ctrl && input.just_pressed(Key::F) {
            self.script_page.find_wanted = true;
            return;
        }
        if ctrl && input.just_pressed(Key::C) {
            if let Some(text) = self.selected_text() {
                self.system_clipboard.copy(&text);
            }
            return;
        }
        if ctrl && input.just_pressed(Key::X) {
            if let Some(text) = self.selected_text() {
                self.system_clipboard.copy(&text);
                self.script.checkpoint();
                self.delete_selection();
                self.note_script_edit();
                self.check_script_syntax();
            }
            return;
        }
        if ctrl && input.just_pressed(Key::V) {
            // What was copied last, here or in another program (R238).
            let text = self.system_clipboard.text().filter(|text| !text.is_empty());
            if let Some(text) = text {
                let text = text.replace("\r\n", "\n").replace('\r', "\n");
                self.script.checkpoint();
                self.insert_text_at_cursor(&text);
                self.check_script_syntax();
            }
            return;
        }

        // R24 (7B-4, docs/bristlebit-master-plan.md §5.2/§3): every navigation
        // and editing key below used to check `just_pressed` alone, which
        // fires exactly once per physical press — holding, say, Down never
        // moved the cursor past one line no matter how long the key stayed
        // down, since winit's OS-level key-repeat was never read anywhere
        // in the engine. `is_repeating` (fed from `KeyEvent::repeat` via
        // `InputManager::handle_repeat`, engine.rs) now supplies that
        // per-frame "still repeating" signal alongside the original
        // per-press one.
        if (input.just_pressed(Key::Up) || input.is_repeating(Key::Up)) && self.script.cursor.1 > 0
        {
            self.update_selection_anchor(shift);
            self.script.cursor.1 -= 1;
            self.script.cursor.0 =
                self.script.cursor.0.min(self.script.buffer[self.script.cursor.1].chars().count());
        }
        if (input.just_pressed(Key::Down) || input.is_repeating(Key::Down))
            && self.script.cursor.1 + 1 < self.script.buffer.len()
        {
            self.update_selection_anchor(shift);
            self.script.cursor.1 += 1;
            self.script.cursor.0 =
                self.script.cursor.0.min(self.script.buffer[self.script.cursor.1].chars().count());
        }
        if input.just_pressed(Key::Left) || input.is_repeating(Key::Left) {
            self.update_selection_anchor(shift);
            if self.script.cursor.0 > 0 {
                self.script.cursor.0 -= 1;
            } else if self.script.cursor.1 > 0 {
                self.script.cursor.1 -= 1;
                self.script.cursor.0 = self.script.buffer[self.script.cursor.1].chars().count();
            }
        }
        if input.just_pressed(Key::Right) || input.is_repeating(Key::Right) {
            self.update_selection_anchor(shift);
            if self.script.cursor.0 < self.script.buffer[self.script.cursor.1].chars().count() {
                self.script.cursor.0 += 1;
            } else if self.script.cursor.1 + 1 < self.script.buffer.len() {
                self.script.cursor.1 += 1;
                self.script.cursor.0 = 0;
            }
        }
        // With Ctrl to the ends of the script, and not of the line (R257).
        let last = self.script.buffer.len() - 1;
        if input.just_pressed(Key::Home) {
            self.update_selection_anchor(shift);
            self.script.cursor = (0, if ctrl { 0 } else { self.script.cursor.1 });
        }
        if input.just_pressed(Key::End) {
            self.update_selection_anchor(shift);
            let line = if ctrl { last } else { self.script.cursor.1 };
            self.script.cursor = (self.script.buffer[line].chars().count(), line);
        }
        // By as many lines as are shown, less one, so that there is something to go
        // on reading from. The text moves along (R78).
        let page = layout.rows.saturating_sub(1).max(1);
        for (key, down) in [(Key::PageUp, false), (Key::PageDown, true)] {
            if input.just_pressed(key) || input.is_repeating(key) {
                self.update_selection_anchor(shift);
                let (col, line) = self.script.cursor;
                let moved = |n: usize| if down { n + page } else { n.saturating_sub(page) };
                let line = moved(line).min(last);
                self.script.cursor = (col.min(self.script.buffer[line].chars().count()), line);
                let most = layout.most_scroll(self.script.buffer.len());
                self.script.scroll = moved(self.script.scroll).min(most);
            }
        }

        // ── Typing ────────────────────────────────────────────────────────────
        // R12 (7A-2, docs/bristlebit-master-plan.md): reads the engine's
        // captured text characters (handles Shift, AltGr, dead keys, and
        // non-ASCII input correctly) instead of the old physical-key +
        // US-QWERTY `key_to_char` lookup, which silently mistyped every
        // other keyboard layout. `begin_text_capture` must be renewed every
        // frame this panel stays focused (see its own doc comment,
        // bristlebit/src/input.rs) — without it, `Engine::poll_events` clears
        // `text_buffer` before this line ever sees it.
        input.begin_text_capture();
        let typed = input.take_text();
        if !typed.is_empty() {
            // 7C-8 (master plan §5.3): typed text replaces an active
            // selection instead of being inserted alongside it.
            self.begin_replacing_edit(ScriptEditGroup::Insert);
            for ch in typed.chars() {
                let row = self.script.cursor.1;
                let col = self.script.cursor.0;
                let byte_col = char_byte_offset(&self.script.buffer[row], col);
                self.script.buffer[row].insert(byte_col, ch);
                self.script.cursor.0 += 1;
            }
            self.note_script_edit();
        }

        if input.just_pressed(Key::Tab) || input.is_repeating(Key::Tab) {
            self.begin_replacing_edit(ScriptEditGroup::Insert);
            let row = self.script.cursor.1;
            let col = self.script.cursor.0;
            let byte_col = char_byte_offset(&self.script.buffer[row], col);
            self.script.buffer[row].insert_str(byte_col, "  ");
            self.script.cursor.0 += 2;
            self.note_script_edit();
        }

        if input.just_pressed(Key::Enter) || input.is_repeating(Key::Enter) {
            // Enter never coalesces with anything before or after it.
            self.script.checkpoint();
            self.delete_selection();
            let row = self.script.cursor.1;
            let col = self.script.cursor.0;
            let byte_col = char_byte_offset(&self.script.buffer[row], col);
            let current_line = self.script.buffer[row].clone();
            let (left, right) = current_line.split_at(byte_col);
            self.script.buffer[row] = left.to_string();
            self.script.buffer.insert(row + 1, right.to_string());
            self.script.cursor.1 += 1;
            self.script.cursor.0 = 0;
            self.note_script_edit();
        }

        if input.just_pressed(Key::Backspace) || input.is_repeating(Key::Backspace) {
            self.delete_before(Some(self.script.cursor));
        }

        // R24: Delete never got the same key-repeat treatment as every
        // other editing key above when 7B-4 added `is_repeating` — found
        // in this step's own investigation, unrelated to anything it set
        // out to change; a one-line fix, fixed alongside rather than
        // logged and deferred.
        if input.just_pressed(Key::Delete) || input.is_repeating(Key::Delete) {
            let (col, row) = self.script.cursor;
            self.delete_before(if col < self.script.buffer[row].chars().count() {
                Some((col + 1, row))
            } else {
                (row + 1 < self.script.buffer.len()).then_some((0, row + 1))
            });
        }
    }
}
