// editor/questions.rs — the questions the editor asks before anything that
// could lose work (step 1-2, docs/roadmap.md; drawn in docs/ui/19-dialogs.png):
// "Save before closing?", "That name is taken", "Delete cave.level?" and, since
// step 1-15, "Changed by another program".
//
// A `Question` is a list of tick boxes (maybe none) above a row of buttons. How
// it looks and which keys it has is the same for every window: `editor/windows/`.
// Cancelling puts the editor back exactly where it was: `back` holds the mode the
// question interrupted.
//
// When to ask, and what the answers do to the files, is decided in
// documents/saving.rs.

use super::clip_editor::ClipField;
use super::documents::{short_name, DocId, Pending};
use super::grid::ObjectId;
use super::tileset_doc::NewName;
use super::ui::{HierarchySelection, ToolbarAction};
use super::{EditorMode, EditorState, TextInputPurpose};
use bristlebit::engine::Transition;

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
    /// A tab of the tilesets' page.
    CloseTileset(u32),
    /// A tab of the page of the scripts.
    CloseScript(u32),
    /// One level, by its number in `Open`, or all but that one.
    CloseLevel(u32),
    CloseOtherLevels(u32),
}

/// What a name was typed for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NameAction {
    /// With the size it gets, in cells.
    NewLevel {
        w: usize,
        h: usize,
    },
    RenameLevel,
    SaveAs,
    Clip,
    Tileset,
}

impl NameAction {
    fn thing(self) -> &'static str {
        match self {
            NameAction::NewLevel { .. } | NameAction::RenameLevel | NameAction::SaveAs => "level",
            NameAction::Clip => "clip",
            NameAction::Tileset => "tileset",
        }
    }
}

/// What there is in a file that the editor has not seen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outside {
    /// Another program changed it, and there are changes here too.
    Changed,
    /// The document never had a file, and now there is one in its place.
    New,
    /// The editor could not make sense of it, and shows something else (R216).
    Unreadable,
}

#[derive(Debug)]
pub enum QuestionKind {
    /// A script was dropped on an object that runs another one.
    ReplaceScript {
        object: String,
        old: String,
        new: String,
        id: ObjectId,
    },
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
        why: Outside,
        pending: Pending,
    },
    Delete {
        path: String,
        is_open: bool,
        uses: Vec<String>,
    },
    /// The level in front gets another name, and something leads to it under the
    /// one it has.
    LevelInUse {
        from: String,
        typed: String,
        uses: Vec<String>,
    },
    /// A picture of a tileset gets another name, or none, and is used under the
    /// one it has.
    PictureInUse {
        picture: String,
        uses: Vec<String>,
        /// The tileset's number in `Open`.
        n: u32,
        /// `None`: its name is taken away.
        rename: Option<NewName>,
    },
}

/// How many places a question names. The rest is a number.
const MOST_USES: usize = 8;

const SOME_MISSING: [&str; 2] =
    ["A script can put a name together itself, so", "some uses may be missing here."];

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
    /// Not drawn yet, so its first button has to get the keyboard.
    pub(super) is_new: bool,
    pub(super) back: Box<EditorMode>,
}

impl Question {
    pub fn title(&self) -> String {
        match &self.kind {
            QuestionKind::Save { then: AfterSave::Export, .. } => "Save before exporting?".into(),
            QuestionKind::Save { .. } => "Save before closing?".into(),
            QuestionKind::NameTaken { .. } => "That name is taken".into(),
            QuestionKind::ChangedOutside { why: Outside::New, .. } => "That name is taken".into(),
            QuestionKind::ChangedOutside { why: Outside::Unreadable, .. } => {
                "Its file cannot be read".into()
            }
            QuestionKind::ChangedOutside { .. } => "Changed by another program".into(),
            QuestionKind::Delete { path, .. } => format!("Delete {}?", file_name(path)),
            QuestionKind::ReplaceScript { .. } => "Another script?".into(),
            QuestionKind::PictureInUse { picture, rename: Some(_), .. } => {
                format!("Rename {picture}?")
            }
            QuestionKind::PictureInUse { picture, .. } => format!("Delete {picture}?"),
            QuestionKind::LevelInUse { from, .. } => format!("Rename {from}?"),
        }
    }

    /// The places where something is used.
    fn listed(uses: &[String]) -> Vec<String> {
        let s = if uses.len() == 1 { "" } else { "s" };
        let mut lines = vec![format!("It is used in {} place{s}:", uses.len())];
        lines.extend(uses.iter().take(MOST_USES).map(|u| format!("  {u}")));
        if uses.len() > MOST_USES {
            lines.push(format!("  and {} more", uses.len() - MOST_USES));
        }
        lines
    }

    pub fn lines(&self) -> Vec<String> {
        const OPEN: &str = "It is open, with changes that are not saved.";
        let mut lines = match &self.kind {
            QuestionKind::Save { .. } => vec!["These have changes:".to_string()],
            QuestionKind::NameTaken { action, typed, .. } => vec![
                format!("There is already a {} called", action.thing()),
                format!("{}. Nothing has been changed.", short_name(typed)),
            ],
            QuestionKind::ChangedOutside { label, why: Outside::New, .. } => vec![
                format!("There is already a file for {label},"),
                "and it was not made here.".to_string(),
                "Nothing has been changed.".to_string(),
            ],
            QuestionKind::ChangedOutside { label, why: Outside::Unreadable, .. } => vec![
                format!("The file of the {label} has"),
                "something in it that cannot be read here.".to_string(),
                "Saving would replace all of it.".to_string(),
            ],
            QuestionKind::ChangedOutside { label, .. } => vec![
                format!("{label} was changed by another program"),
                "since it was opened here. You have changes too.".to_string(),
            ],
            QuestionKind::Delete { uses, .. } => {
                let mut lines = Vec::new();
                if !uses.is_empty() {
                    lines = Self::listed(uses);
                    lines.extend(SOME_MISSING.map(str::to_string));
                }
                lines.push("This cannot be undone.".to_string());
                lines
            }
            QuestionKind::LevelInUse { uses, .. } => {
                let mut lines = Self::listed(uses);
                lines.push("They keep the old name, and lead nowhere then.".to_string());
                lines.extend(SOME_MISSING.map(str::to_string));
                lines
            }
            QuestionKind::ReplaceScript { object, old, new, .. } => vec![
                format!("{object} runs {}. An object", file_name(old)),
                format!("has one script. Run {}", file_name(new)),
                "instead? The file stays.".to_string(),
            ],
            QuestionKind::PictureInUse { uses, .. } => {
                let mut lines = Self::listed(uses);
                lines.push("They keep the old name, and lose this picture.".to_string());
                lines.extend(SOME_MISSING.map(str::to_string));
                lines
            }
        };
        if let QuestionKind::NameTaken { is_open: true, .. }
        | QuestionKind::Delete { is_open: true, .. } = &self.kind
        {
            lines.push(OPEN.to_string());
        }
        lines
    }

    /// The name in `lines` that it is about.
    pub fn name(&self) -> Option<&str> {
        match &self.kind {
            QuestionKind::NameTaken { typed, .. } => {
                // As `short_name` writes it.
                let file = typed.rsplit(['/', '\\']).next().unwrap_or(typed);
                Some(file.strip_suffix(".level").unwrap_or(file))
            }
            QuestionKind::ChangedOutside { label, .. } => Some(label),
            QuestionKind::Save { .. }
            | QuestionKind::ReplaceScript { .. }
            | QuestionKind::Delete { .. }
            | QuestionKind::LevelInUse { .. }
            | QuestionKind::PictureInUse { .. } => None,
        }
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
            // There is nothing of theirs to take.
            QuestionKind::ChangedOutside { why: Outside::Unreadable, .. } => {
                vec![("Cancel".to_string(), Plain), ("Replace it".to_string(), Danger)]
            }
            QuestionKind::ChangedOutside { .. } => vec![
                ("Cancel".to_string(), Plain),
                ("Keep mine".to_string(), Danger),
                ("Take theirs".to_string(), Danger),
            ],
            QuestionKind::ReplaceScript { old, .. } => {
                vec![(format!("Keep {}", file_name(old)), Plain), ("Replace".to_string(), Danger)]
            }
            QuestionKind::Delete { .. } | QuestionKind::PictureInUse { rename: None, .. } => {
                vec![("Keep".to_string(), Plain), ("Delete".to_string(), Danger)]
            }
            QuestionKind::PictureInUse { picture: name, .. }
            | QuestionKind::LevelInUse { from: name, .. } => {
                vec![(format!("Keep {name}"), Plain), ("Rename".to_string(), Danger)]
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
        if matches!(self.asked, Some(ToolbarAction::NamePicture(_))) {
            // A name was being typed that has to be asked about first.
            return true;
        }
        let mut docs = self.unsaved_docs();
        // Only what goes away is asked about.
        docs.retain(|d| match then {
            AfterSave::CloseTileset(n) => *d == DocId::Tileset(n),
            AfterSave::CloseScript(n) => *d == DocId::Script(n),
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
        let back = self.interrupt();
        self.mode = EditorMode::Question(Question { kind, is_new: true, back });
    }

    /// The user pressed the button at `button` in `Question::buttons`' order.
    pub(super) fn answer(&mut self, q: Question, button: usize) {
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
                let purpose = match action {
                    NameAction::RenameLevel => TextInputPurpose::LevelName,
                    NameAction::SaveAs => TextInputPurpose::SaveAs,
                    _ => TextInputPurpose::NewLevelName,
                };
                self.start_text_input_with(purpose, typed);
                if let (NameAction::NewLevel { w, h }, EditorMode::Prompt(p)) =
                    (action, &mut self.mode)
                {
                    p.size = (w, h);
                }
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
            (QuestionKind::ReplaceScript { id, new, .. }, 1) => {
                self.edit_object(id, |object| object.script = Some(new));
                self.mode = EditorMode::Inspect;
                self.select(HierarchySelection::Object(id));
            }
            (QuestionKind::ReplaceScript { .. }, _) => {} // Keep
            (QuestionKind::Delete { path, .. }, 1) => self.delete_file(&path),
            (QuestionKind::Delete { .. }, _) => {} // Keep
            (QuestionKind::LevelInUse { typed, .. }, 1) => {
                self.use_level_name_now(NameAction::RenameLevel, typed);
            }
            (QuestionKind::LevelInUse { .. }, _) => {} // Keep
            (QuestionKind::PictureInUse { rename: Some(new), .. }, 1) => {
                self.set_picture_name(&new)
            }
            (QuestionKind::PictureInUse { picture, n, rename: None, .. }, 1) => {
                if let Some(doc) = self.tileset.get_mut(n) {
                    doc.remove(&picture);
                }
            }
            (QuestionKind::PictureInUse { .. }, _) => {} // Keep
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
            1 => {
                self.show_doc(id);
                if let DocId::Clip(_) = id {
                    self.clip.wanted = Some(ClipField::Name);
                }
            }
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
            AfterSave::CloseTileset(n) => self.tileset.close(n),
            AfterSave::CloseScript(n) => self.drop_script(n),
            AfterSave::CloseLevel(n) => self.close_levels(&[n]),
            AfterSave::CloseOtherLevels(n) => {
                let others: Vec<u32> =
                    self.level.iter().map(|(m, _)| m).filter(|m| *m != n).collect();
                self.close_levels(&others);
            }
        }
    }
}
