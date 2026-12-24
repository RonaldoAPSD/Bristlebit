// editor/questions.rs — the questions the editor asks before anything that
// could lose work (step 1-2, docs/roadmap.md; drawn in docs/ui/19-dialogs.png):
// "Save before closing?" and "That name is taken".
//
// A `Question` is a list of tick boxes (maybe none) above a row of buttons.
// Enter presses the amber button, Tab moves to the next thing, Space presses
// or ticks it, and Escape always cancels. Cancelling puts the editor back
// exactly where it was: `back` holds the mode the question interrupted.
//
// The older yes/no box (`Modal`, input/modal.rs) still asks the plain
// questions. Step 1-17 rebuilds both from the UI kit's windows and buttons.

use super::ui::{ToolKind, WidgetId};
use super::{EditorMode, EditorState, TextInputPurpose};
use bristlebit::engine::Transition;
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

/// Something with its own file that can have unsaved changes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doc {
    Level,
    Script,
    Palette,
}

/// One tick box of the save question.
#[derive(Debug)]
pub struct DocTick {
    pub doc: Doc,
    pub label: String,
    pub save: bool,
}

/// What to go on with once the save question is answered.
#[derive(Debug, PartialEq, Eq)]
pub enum AfterSave {
    CloseWindow,
    CloseProject,
    SwitchLevel { path: String },
    OpenScript { name: String },
}

/// What a level name was typed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameAction {
    NewLevel,
    RenameLevel,
    SaveAs,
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

/// The file name of a level path, without its folder or `.level`.
fn short_name(path: &str) -> String {
    let name = std::path::Path::new(path).file_name().map(|n| n.to_string_lossy().into_owned());
    let name = name.unwrap_or_else(|| path.to_string());
    name.strip_suffix(".level").unwrap_or(&name).to_string()
}

impl Question {
    pub fn title(&self) -> &'static str {
        match &self.kind {
            QuestionKind::Save { then: AfterSave::SwitchLevel { .. }, .. } => {
                "Save before switching level?"
            }
            QuestionKind::Save { then: AfterSave::OpenScript { .. }, .. } => {
                "Save before opening another script?"
            }
            QuestionKind::Save { .. } => "Save before closing?",
            QuestionKind::NameTaken { .. } => "That name is taken",
        }
    }

    pub fn lines(&self) -> Vec<String> {
        match &self.kind {
            QuestionKind::Save { .. } => vec!["These have changes:".to_string()],
            QuestionKind::NameTaken { typed, .. } => vec![
                "There is already a level called".to_string(),
                format!("{}. Nothing has been changed.", short_name(typed)),
            ],
        }
    }

    pub fn ticks(&self) -> &[DocTick] {
        match &self.kind {
            QuestionKind::Save { docs, .. } => docs,
            QuestionKind::NameTaken { .. } => &[],
        }
    }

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
        }
    }
}

impl EditorState {
    /// Everything with unsaved changes, in the order the question lists it.
    fn unsaved_docs(&self) -> Vec<DocTick> {
        let mut docs = Vec::new();
        let mut add = |doc, label: String| docs.push(DocTick { doc, label, save: true });
        if self.unsaved {
            let name = &self.grid.name;
            let label = if name.is_empty() { short_name(&self.save_path) } else { name.clone() };
            add(Doc::Level, label);
        }
        if self.script_unsaved {
            add(Doc::Script, self.script_path.clone().unwrap_or_else(|| "script".to_string()));
        }
        if self.palette_unsaved() {
            add(Doc::Palette, "tile palette".to_string());
        }
        docs
    }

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
        let mut docs = self.unsaved_docs();
        match then {
            AfterSave::CloseWindow | AfterSave::CloseProject => {}
            // The palette belongs to the project, so it stays open.
            AfterSave::SwitchLevel { .. } => docs.retain(|d| d.doc != Doc::Palette),
            AfterSave::OpenScript { .. } => docs.retain(|d| d.doc == Doc::Script),
        }
        if docs.is_empty() {
            return false;
        }
        self.ask(QuestionKind::Save { docs, then });
        true
    }

    /// Opens a question over whatever the editor was doing. The keyboard
    /// starts on the first button, which is always the one that is safe.
    pub(super) fn ask(&mut self, kind: QuestionKind) {
        self.active_menu = None;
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
                let all_saved = docs.iter().filter(|d| d.save).all(|d| match d.doc {
                    Doc::Level => self.save(),
                    Doc::Script => self.save_script(),
                    Doc::Palette => self.save_palette(),
                });
                if all_saved {
                    self.go_on(then);
                }
            }
            (QuestionKind::Save { then, .. }, 1) => self.go_on(then),
            (QuestionKind::Save { .. }, _) => {} // Cancel
            (QuestionKind::NameTaken { action, free, .. }, 0) => self.use_level_name(action, free),
            (QuestionKind::NameTaken { action, typed, .. }, 1) => {
                self.prompt_buffer = typed;
                self.mode = EditorMode::Prompt(match action {
                    NameAction::NewLevel => TextInputPurpose::NewLevelName,
                    NameAction::RenameLevel => TextInputPurpose::LevelName,
                    NameAction::SaveAs => TextInputPurpose::SaveAs,
                });
            }
            (QuestionKind::NameTaken { action, typed, .. }, _) => {
                self.use_level_name(action, typed)
            }
        }
    }

    fn go_on(&mut self, then: AfterSave) {
        match then {
            AfterSave::CloseWindow => self.pending_transition = Some(Transition::Quit),
            AfterSave::CloseProject => self.pending_transition = Some(Transition::ToStart),
            AfterSave::SwitchLevel { path } => {
                self.mode = EditorMode::Paint(ToolKind::Paint);
                self.switch_to_level(&path);
            }
            AfterSave::OpenScript { name } => self.load_script(&name),
        }
    }
}
