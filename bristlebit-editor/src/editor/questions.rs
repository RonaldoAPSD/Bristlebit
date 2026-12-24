// editor/questions.rs — the questions the editor asks before anything that
// could lose work (step 1-2, docs/roadmap.md; drawn in docs/ui/19-dialogs.png):
// "Save before closing?", "That name is taken", "Delete cave.level?" and, since
// step 1-15, "Changed by another program".
//
// A `Question` is a list of tick boxes (maybe none) above a row of buttons.
// Enter presses the amber button, Tab moves to the next thing, Space presses
// or ticks it, and Escape always cancels. Cancelling puts the editor back
// exactly where it was: `back` holds the mode the question interrupted.
//
// When to ask, and what the answers do to the files, is decided in
// documents/saving.rs. Step 1-17 gives the box its new look.

use super::documents::{short_name, DocId, Pending};
use super::ui::WidgetId;
use super::{EditorMode, EditorState, TextInputPurpose};
use bristlebit::engine::Transition;
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

/// One tick box of the save question.
#[derive(Debug)]
pub struct DocTick {
    pub doc: DocId,
    pub label: String,
    pub save: bool,
}

/// What to go on with once the save question is answered.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AfterSave {
    CloseWindow,
    CloseProject,
    /// The game is copied from the files, so they are saved first.
    Export,
    /// The tileset importer is left. Unlike the other screens it cannot be
    /// gone back to: File > Import Tileset begins with picking a picture.
    CloseTileset,
    /// One level, by its number in `Open`, or all but that one.
    CloseLevel(u32),
    CloseOtherLevels(u32),
}

/// What a name was typed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameAction {
    NewLevel,
    RenameLevel,
    SaveAs,
    Clip,
    Tileset,
}

impl NameAction {
    fn thing(self) -> &'static str {
        match self {
            NameAction::NewLevel | NameAction::RenameLevel | NameAction::SaveAs => "level",
            NameAction::Clip => "clip",
            NameAction::Tileset => "tileset",
        }
    }
}

#[derive(Debug)]
pub enum QuestionKind {
    Save {
        docs: Vec<DocTick>,
        then: AfterSave,
    },
    /// `typed` is already a file; `free` is the nearest name that is not.
    NameTaken {
        action: NameAction,
        typed: String,
        free: String,
        /// The one that has the name is open, with changes.
        is_open: bool,
        /// For a clip or a tileset: the saving that stopped here.
        pending: Pending,
    },
    /// The first file of `pending` holds something the editor has not seen.
    ChangedOutside {
        label: String,
        /// The document never had a file, and now there is one in its place.
        is_new: bool,
        pending: Pending,
    },
    Delete {
        path: String,
        is_open: bool,
    },
}

/// How a button looks when it is not the amber one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ButtonLook {
    Plain,
    /// It destroys something.
    Danger,
}

#[derive(Debug)]
pub struct Question {
    pub kind: QuestionKind,
    /// What the keyboard is on: the tick boxes first, then the buttons.
    pub focus: usize,
    back: Box<EditorMode>,
}

impl Question {
    pub fn title(&self) -> String {
        match &self.kind {
            QuestionKind::Save { then: AfterSave::Export, .. } => "Save before exporting?".into(),
            QuestionKind::Save { .. } => "Save before closing?".into(),
            QuestionKind::NameTaken { .. } => "That name is taken".into(),
            QuestionKind::ChangedOutside { is_new: true, .. } => "That name is taken".into(),
            QuestionKind::ChangedOutside { .. } => "Changed by another program".into(),
            QuestionKind::Delete { path, .. } => format!("Delete {}?", file_name(path)),
        }
    }

    pub fn lines(&self) -> Vec<String> {
        const OPEN: &str = "It is open, with changes that are not saved.";
        let mut lines = match &self.kind {
            QuestionKind::Save { .. } => vec!["These have changes:".to_string()],
            QuestionKind::NameTaken { action, typed, .. } => vec![
                format!("There is already a {} called", action.thing()),
                format!("{}. Nothing has been changed.", short_name(typed)),
            ],
            QuestionKind::ChangedOutside { label, is_new: true, .. } => vec![
                format!("There is already a file for {label},"),
                "and it was not made here. Nothing has been changed.".to_string(),
            ],
            QuestionKind::ChangedOutside { label, .. } => vec![
                format!("{label} was changed by another program"),
                "since it was opened here. You have changes too.".to_string(),
            ],
            QuestionKind::Delete { .. } => vec!["This cannot be undone.".to_string()],
        };
        if let QuestionKind::NameTaken { is_open: true, .. }
        | QuestionKind::Delete { is_open: true, .. } = &self.kind
        {
            lines.push(OPEN.to_string());
        }
        lines
    }

    pub fn ticks(&self) -> &[DocTick] {
        match &self.kind {
            QuestionKind::Save { docs, .. } => docs,
            _ => &[],
        }
    }

    /// The first one is always safe to press by accident.
    pub fn buttons(&self) -> Vec<(String, ButtonLook)> {
        use ButtonLook::*;
        match &self.kind {
            QuestionKind::Save { docs, .. } => {
                let ticked = docs.iter().filter(|d| d.save).count();
                vec![
                    (format!("Save {ticked}"), Plain),
                    ("Do not save".to_string(), Plain),
                    ("Cancel".to_string(), Plain),
                ]
            }
            QuestionKind::NameTaken { free, .. } => vec![
                (format!("Use {}", short_name(free)), Plain),
                ("Rename".to_string(), Plain),
                ("Replace".to_string(), Danger),
            ],
            QuestionKind::ChangedOutside { .. } => vec![
                ("Cancel".to_string(), Plain),
                ("Keep mine".to_string(), Danger),
                ("Take theirs".to_string(), Danger),
            ],
            QuestionKind::Delete { .. } => {
                vec![("Keep".to_string(), Plain), ("Delete".to_string(), Danger)]
            }
        }
    }
}

fn file_name(path: &str) -> String {
    let name = std::path::Path::new(path).file_name();
    name.map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| path.to_string())
}

impl EditorState {
    /// Asks about the unsaved work that `then` would throw away. `false`
    /// means there is none, so the caller can go straight ahead. `true` means
    /// the question is open, and `then` happens once it is answered.
    pub(super) fn ask_to_save(&mut self, then: AfterSave) -> bool {
        if let EditorMode::Question(q) = &self.mode {
            // The close button pressed twice: the question is already there.
            if matches!(&q.kind, QuestionKind::Save { then: open, .. } if *open == then) {
                return true;
            }
        }
        self.finish_edits();
        let mut docs = self.unsaved_docs();
        // Only what goes away is asked about.
        docs.retain(|d| match then {
            AfterSave::CloseTileset => *d == DocId::Tileset,
            AfterSave::CloseLevel(n) => *d == DocId::Level(n),
            AfterSave::CloseOtherLevels(n) => matches!(d, DocId::Level(m) if *m != n),
            _ => true,
        });
        if docs.is_empty() {
            return false;
        }
        let tick = |doc| DocTick { doc, label: self.doc_label(doc), save: true };
        let docs = docs.into_iter().map(tick).collect();
        self.ask(QuestionKind::Save { docs, then });
        true
    }

    /// Changes that are only half made become whole: a field that is being
    /// typed in, a brush stroke, a node that is being dragged. Before anything
    /// that looks at what is unsaved.
    pub(super) fn finish_edits(&mut self) {
        self.enter_typed_text();
        self.level.end_stroke();
        self.end_node_drag();
        self.look_at_documents();
    }

    /// Opens a question over whatever the editor was doing. The keyboard
    /// starts on the first button, which is always the one that is safe.
    pub(super) fn ask(&mut self, kind: QuestionKind) {
        self.active_menu = None;
        if let EditorMode::Select { start, .. } = &mut self.mode {
            // The button comes up while the question is there, and going back
            // must not cut what was only half selected.
            *start = None;
        }
        let back = Box::new(std::mem::take(&mut self.mode));
        let mut question = Question { kind, focus: 0, back };
        question.focus = question.ticks().len();
        self.mode = EditorMode::Question(question);
    }

    pub(super) fn handle_question_input(
        &mut self,
        mut q: Question,
        input: &InputManager,
        mouse: &MouseState,
    ) {
        let ticks = q.ticks().len();
        let count = ticks + q.buttons().len();
        let shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);

        // What was pressed this frame: a tick box or button, by its number.
        let mut pressed = None;
        if input.just_pressed(Key::Escape) {
            self.mode = *q.back;
            return;
        } else if input.just_pressed(Key::Tab) {
            q.focus = (q.focus + if shift { count - 1 } else { 1 }) % count;
        } else if input.just_pressed(Key::Enter) {
            // On a tick box there is no amber button, so it means the first.
            pressed = Some(q.focus.max(ticks));
        } else if input.just_pressed(Key::Space) {
            pressed = Some(q.focus);
        } else if mouse.left_just_pressed() && mouse.in_bounds {
            // The click must not go on to paint on the level underneath.
            self.ignore_drag = true;
            let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
            match self.ui_frame.hit(px, py) {
                Some(WidgetId::QuestionTick(i)) => pressed = Some(i),
                Some(WidgetId::QuestionButton(i)) => pressed = Some(ticks + i),
                Some(WidgetId::QuestionClose) => {
                    self.mode = *q.back;
                    return;
                }
                _ => {}
            }
        }

        match pressed {
            Some(i) if i < ticks => {
                if let QuestionKind::Save { docs, .. } = &mut q.kind {
                    docs[i].save = !docs[i].save;
                }
                q.focus = i;
                self.mode = EditorMode::Question(q);
            }
            Some(i) if i < count => self.answer(q, i - ticks),
            _ => self.mode = EditorMode::Question(q), // still open
        }
    }

    /// The user pressed the button at `button` in `Question::buttons`' order.
    fn answer(&mut self, q: Question, button: usize) {
        self.mode = *q.back;
        match (q.kind, button) {
            (QuestionKind::Save { docs, then }, 0) => {
                // Anything that could not be saved stops here, with the work
                // still open and the reason in the message bar.
                let ticked = docs.iter().filter(|d| d.save).map(|d| d.doc).collect();
                self.save_docs(ticked, Some(then));
            }
            (QuestionKind::Save { then, .. }, 1) => self.go_on(then),
            (QuestionKind::Save { .. }, _) => {} // Cancel
            (
                QuestionKind::NameTaken {
                    action: action @ (NameAction::Clip | NameAction::Tileset),
                    typed,
                    free,
                    pending,
                    ..
                },
                button,
            ) => self.asset_name_answered(action, typed, free, pending, button),
            (QuestionKind::NameTaken { action, free, .. }, 0) => self.use_level_name(action, free),
            (QuestionKind::NameTaken { action, typed, .. }, 1) => {
                self.prompt_buffer = typed;
                self.mode = EditorMode::Prompt(match action {
                    NameAction::RenameLevel => TextInputPurpose::LevelName,
                    NameAction::SaveAs => TextInputPurpose::SaveAs,
                    _ => TextInputPurpose::NewLevelName,
                });
            }
            (QuestionKind::NameTaken { action, typed, .. }, _) => {
                self.use_level_name(action, typed)
            }
            (QuestionKind::ChangedOutside { pending, .. }, 1) => {
                self.go_on_saving(pending, true);
            }
            (QuestionKind::ChangedOutside { mut pending, .. }, 2) => {
                if !pending.docs.is_empty() && self.reload_doc(pending.docs.remove(0)) {
                    self.go_on_saving(pending, false);
                }
            }
            (QuestionKind::ChangedOutside { .. }, _) => {} // Cancel
            (QuestionKind::Delete { path, .. }, 1) => self.delete_file(&path),
            (QuestionKind::Delete { .. }, _) => {} // Keep
        }
    }

    /// "That name is taken", answered for a clip or a tileset.
    fn asset_name_answered(
        &mut self,
        action: NameAction,
        typed: String,
        free: String,
        pending: Pending,
        button: usize,
    ) {
        let Some(&id) = pending.docs.first() else { return };
        match button {
            0 => {
                self.rename_asset(id, free);
                self.go_on_saving(pending, false);
            }
            1 => self.show_doc(id),
            _ => {
                if let Some(path) = self.asset_path(action, &typed) {
                    self.close_others_at(&path, id);
                }
                self.go_on_saving(pending, true);
            }
        }
    }

    pub(super) fn go_on(&mut self, then: AfterSave) {
        match then {
            AfterSave::CloseWindow => self.pending_transition = Some(Transition::Quit),
            AfterSave::CloseProject => self.pending_transition = Some(Transition::ToStart),
            AfterSave::Export => self.export_game(),
            AfterSave::CloseTileset => self.close_tileset_import(),
            AfterSave::CloseLevel(n) => self.close_levels(&[n]),
            AfterSave::CloseOtherLevels(n) => {
                let others: Vec<u32> =
                    self.level.iter().map(|(m, _)| m).filter(|m| *m != n).collect();
                self.close_levels(&others);
            }
        }
    }
}
