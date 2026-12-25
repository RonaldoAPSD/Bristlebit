// editor/windows/mod.rs — the small windows over a page, as in
// docs/ui/19-dialogs.png: a question (editor/questions.rs), and a box that asks
// for a name or a size.
//
//   mod.rs    opening and closing them, and their keys
//   draw.rs   what they look like, made of the UI kit
//   typed.rs  what is done with a name or a size
//
// All of them keep to this: Enter presses the amber button, Tab goes to the next
// part, and Escape or the X closes the window and changes nothing. Then the editor
// is exactly where it was, because the window holds the mode it interrupted.
//
// The kit's parts answer while they are drawn. `answered` keeps the button for the
// next step, which carries it out: that may save files or open another window.

mod draw;
mod typed;

use super::documents::short_name;
use super::ui::ToolKind;
use super::{EditorMode, EditorState, TextInputPurpose};
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;

/// What the kit calls it (`KitState::zone`). There is one at a time.
pub(super) const ZONE: &str = "Window";

/// An open box that asks for a name or a size.
#[derive(Debug)]
pub struct Prompt {
    pub purpose: TextInputPurpose,
    /// As it is typed so far.
    pub text: String,
    /// Of a level, for the ones that ask for it.
    pub size: (usize, usize),
    /// Why it could not be done like that. The window stays, to try again.
    pub problem: Option<String>,
    /// Enter was pressed in a field. Carried out after the letters that came with
    /// it have been taken, which is while drawing.
    enter: bool,
    is_new: bool,
    back: Box<EditorMode>,
}

impl Prompt {
    fn has_text(&self) -> bool {
        self.purpose != TextInputPurpose::ResizeLevel
    }
    fn has_size(&self) -> bool {
        matches!(self.purpose, TextInputPurpose::ResizeLevel | TextInputPurpose::NewLevelName)
    }
    /// Whether the amber button can be pressed.
    fn is_ready(&self) -> bool {
        // A list of layers can be empty. A name cannot.
        !self.has_text()
            || self.purpose == TextInputPurpose::CollisionLayers
            || !self.text.trim().is_empty()
    }
}

impl EditorState {
    /// Takes the mode away, for a window that will give it back.
    pub(super) fn interrupt(&mut self) -> Box<EditorMode> {
        self.enter_typed_text();
        self.end_node_drag();
        self.kit.blur();
        // The press that led here is used up. The window may have a button right
        // under the mouse, and that one was not meant.
        self.kit.waiting.pressed = false;
        self.active_menu = None;
        self.answered = None;
        if let EditorMode::Select { start, .. } = &mut self.mode {
            // The button comes up while the window is there, and going back must
            // not cut what was only half selected.
            *start = None;
        }
        Box::new(std::mem::take(&mut self.mode))
    }

    /// Opens a box that asks for something, starting with what it is now.
    pub(super) fn start_text_input(&mut self, purpose: TextInputPurpose) {
        let grid = &self.level.grid;
        let text = match purpose {
            TextInputPurpose::LevelName => grid.name.clone(),
            TextInputPurpose::SaveAs => short_name(self.level.disk.path()),
            TextInputPurpose::CollisionLayers => grid.collision_layers.join(", "),
            _ => String::new(),
        };
        self.start_text_input_with(purpose, text);
    }

    pub(super) fn start_text_input_with(&mut self, purpose: TextInputPurpose, text: String) {
        let size = match purpose {
            TextInputPurpose::ResizeLevel => (self.level.grid.width, self.level.grid.height),
            _ => (super::DEFAULT_LEVEL_W, super::DEFAULT_LEVEL_H),
        };
        let back = self.interrupt();
        self.mode = EditorMode::Prompt(Prompt {
            purpose,
            text,
            size,
            problem: None,
            enter: false,
            is_new: true,
            back,
        });
    }

    /// The mode the user is in, or was in before a window opened over it.
    pub(super) fn mode_beneath(&self) -> &EditorMode {
        let mut mode = &self.mode;
        loop {
            mode = match mode {
                EditorMode::Question(q) => &q.back,
                EditorMode::Prompt(p) => &p.back,
                EditorMode::OpenLevel => match &self.open_level_box.back {
                    Some(back) => back,
                    None => return mode,
                },
                mode => return mode,
            };
        }
    }

    /// Closes the window. What it interrupted goes on.
    fn close_window(&mut self) {
        self.kit.blur();
        self.answered = None;
        // The button may still be down, and must not paint on the map.
        self.ignore_drag = true;
        self.mode = match std::mem::take(&mut self.mode) {
            EditorMode::Question(q) => *q.back,
            EditorMode::Prompt(p) => *p.back,
            EditorMode::OpenLevel => {
                self.open_level_box.back.take().map_or(EditorMode::Paint(ToolKind::Paint), |b| *b)
            }
            other => other,
        };
    }

    /// One step with a window open. The page under it gets nothing.
    pub(super) fn update_window(
        &mut self,
        input: &mut InputManager,
        mouse: &MouseState,
        step: f32,
    ) {
        if let Some(button) = self.answered.take() {
            return self.press_window_button(button);
        }
        if input.just_pressed(Key::Escape) {
            // Once is enough, also while typing: "Esc: cancel, always safe".
            return self.close_window();
        }
        let enter = input.just_pressed(Key::Enter) && self.kit.takes_text();
        match &mut self.mode {
            EditorMode::Prompt(p) => {
                p.enter |= enter;
                // From the first moment on, so that fast typing loses nothing.
                input.begin_text_capture();
            }
            EditorMode::OpenLevel => self.open_level_box.enter |= enter,
            _ => {}
        }
        self.kit_input(input, mouse, step);
    }

    /// `button`: its number in the window, from the left. `None` is the X.
    fn press_window_button(&mut self, button: Option<usize>) {
        let Some(button) = button else { return self.close_window() };
        self.ignore_drag = true;
        self.kit.blur();
        match std::mem::take(&mut self.mode) {
            EditorMode::Question(q) => self.answer(q, button),
            EditorMode::Prompt(p) if button == 0 => self.use_typed(p),
            other => {
                self.mode = other;
                self.close_window();
            }
        }
    }
}
