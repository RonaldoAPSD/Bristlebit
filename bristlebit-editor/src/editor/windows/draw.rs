// editor/windows/draw.rs — what the windows look like: a title with an X, some
// lines or fields, and a row of buttons, the first one amber. The measures are
// those of docs/ui/19-dialogs.png.

use bristlebit::kit::style::{BAR, GAP, LINE, PAD, ROW};
use bristlebit::kit::{Look, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::questions::{ButtonLook, Question, QuestionKind};
use super::super::ui::WidgetId;
use super::super::{EditorMode, EditorState, TextInputPurpose};
use super::{Prompt, ZONE};

const WIDE: f32 = 470.0;
/// The title and the space under it.
const ABOVE: f32 = 42.0;
/// Around the row of buttons.
const BUTTON_GAP: f32 = 14.0;
/// How many letters wide the names of the fields are.
const NAMES: usize = 9;
/// The largest level that can be asked for.
const MOST_CELLS: f64 = 4096.0;

/// How the window for a name or a size is written.
struct Words {
    title: &'static str,
    button: &'static str,
    label: &'static str,
    /// How many letters wide the field is.
    room: usize,
    note: String,
}

fn words(p: &Prompt, folder: &str) -> Words {
    let w = |title, button, label, room, note: &str| Words {
        title,
        button,
        label,
        room,
        note: note.to_string(),
    };
    match p.purpose {
        TextInputPurpose::NewLevelName => w("New level", "Create", "name", 19, ""),
        TextInputPurpose::LevelName => w("Rename level", "Rename", "name", 19, ""),
        TextInputPurpose::SaveAs => {
            w("Save as", "Save", "name", 24, "The one it is now stays as it was last saved.")
        }
        TextInputPurpose::ResizeLevel => w(
            "Resize level",
            "Resize",
            "",
            0,
            "Tiles and objects outside the new size are taken away.",
        ),
        TextInputPurpose::CollisionLayers => w(
            "Collision layers",
            "Apply",
            "layers",
            32,
            "Names with commas between them, 31 at most.",
        ),
        TextInputPurpose::NewScriptName => {
            w("New script", "Create", "name", 24, "With a folder if you like: scripts/ai")
        }
        TextInputPurpose::NewSceneName => {
            w("New scene", "Create", "name", 24, "A script opens it by this name.")
        }
        TextInputPurpose::NewFolderName => {
            w("New folder", "Create", "name", 24, &format!("In {folder}"))
        }
        TextInputPurpose::NewGroupName => {
            w("New group", "Create", "name", 19, "The tile that is picked goes in it.")
        }
        TextInputPurpose::NamedSpawn => {
            w("Add spawn", "Place it", "name", 19, "Then click the map where it goes.")
        }
        TextInputPurpose::SpawnNameAt { gx, gy } => {
            w("Add spawn", "Add", "name", 19, &format!("At ({gx},{gy})"))
        }
    }
}

impl EditorState {
    /// The window that is open, over everything else.
    pub(in crate::editor) fn draw_window(&mut self, painter: &mut UiPainter) {
        match std::mem::take(&mut self.mode) {
            EditorMode::Question(mut q) => {
                self.draw_question(painter, &mut q);
                self.mode = EditorMode::Question(q);
            }
            EditorMode::Prompt(mut p) => {
                self.draw_prompt(painter, &mut p);
                self.mode = EditorMode::Prompt(p);
            }
            EditorMode::OpenLevel => {
                self.mode = EditorMode::OpenLevel;
                self.draw_open_level(painter);
            }
            other => self.mode = other,
        }
    }

    /// `rows` places what stands between the title and the buttons, `high` in all.
    /// It returns the places it wants known.
    fn draw_box(
        &mut self,
        painter: &mut UiPainter,
        title: &str,
        high: f32,
        buttons: &[(String, Look, bool)],
        is_new: bool,
        rows: impl FnOnce(&mut Ui, Style) -> Vec<(WidgetId, Rect)>,
    ) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        self.kit.zone(ZONE, true, true);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "window", screen);
        let area = ui.middle(WIDE, ABOVE + high + 2.0 * BUTTON_GAP + BAR);
        let (mut pressed, mut places) = (None, Vec::new());
        let closed = ui.window(title, area, |ui| {
            places = rows(ui, style);
            ui.space(BUTTON_GAP);
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                for (n, (label, look, works)) in buttons.iter().enumerate() {
                    ui.named([n as u8], |ui| {
                        if is_new && n == 0 {
                            // It has the keyboard, so Tab goes on from here.
                            let id = ui.id(label);
                            ui.give_keyboard(id);
                        }
                        if ui.enabled(*works, |ui| ui.button_as(label, *look)).clicked {
                            pressed = Some(n);
                        }
                    });
                    places.push((WidgetId::WindowButton(n), ui.last()));
                }
            });
        });
        painter.clip(None);
        self.ui_frame.push(WidgetId::Window, self.to_ui_rect(area));
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        if pressed.is_some() || closed {
            self.answered = Some(pressed);
        }
    }

    /// Lines as they fit in a window: a long one goes on in the next, and stays as
    /// far in as it began. Empty ones are left out.
    fn wrapped(&mut self, painter: &mut UiPainter, lines: &[String]) -> Vec<String> {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "words", screen);
        let mut out = Vec::new();
        for line in lines.iter().filter(|line| !line.is_empty()) {
            let text = line.trim_start();
            let before = " ".repeat(line.len() - text.len());
            let room = WIDE - 2.0 * (PAD + LINE) - ui.width(&before);
            out.extend(ui.wrap(text, room).into_iter().map(|part| format!("{before}{part}")));
        }
        out
    }

    fn draw_question(&mut self, painter: &mut UiPainter, q: &mut Question) {
        let title = q.title();
        let lines = self.wrapped(painter, &q.lines());
        let name = q.name().map(str::to_string);
        let look = |look: ButtonLook, n: usize| match look {
            ButtonLook::Danger => Look::Danger,
            ButtonLook::Plain if n == 0 => Look::Primary,
            ButtonLook::Plain => Look::Quiet,
        };
        let buttons: Vec<_> = q
            .buttons()
            .into_iter()
            .enumerate()
            .map(|(n, (label, is))| (label, look(is, n), true))
            .collect();
        let high = ROW * (lines.len() + q.ticks().len()) as f32;
        let is_new = std::mem::take(&mut q.is_new);
        self.draw_box(painter, &title, high, &buttons, is_new, |ui, s| {
            for line in &lines {
                // The name it is about is amber.
                match name.as_deref().and_then(|name| line.split_once(name).map(|l| (l, name))) {
                    Some(((before, after), name)) => {
                        ui.mixed(&[(before, s.text), (name, s.accent), (after, s.text)]);
                    }
                    None => ui.label(line),
                }
            }
            let mut places = Vec::new();
            if let QuestionKind::Save { docs, .. } = &mut q.kind {
                ui.indent(2.0 * PAD, |ui| {
                    for (n, tick) in docs.iter_mut().enumerate() {
                        ui.named(n.to_le_bytes(), |ui| ui.checkbox(&tick.label, &mut tick.save));
                        places.push((WidgetId::QuestionTick(n), ui.last()));
                    }
                });
            }
            places
        });
    }

    fn draw_prompt(&mut self, painter: &mut UiPainter, p: &mut Prompt) {
        let folder = self.panel_detail(PanelId::FileBrowser).unwrap_or_default();
        let words = words(p, &folder);
        let note = self.wrapped(painter, std::slice::from_ref(&words.note));
        let problem = self.wrapped(painter, &[p.problem.clone().unwrap_or_default()]);
        let fields = u8::from(p.has_text()) + u8::from(p.has_size());
        let high = (ROW + GAP) * f32::from(fields) + ROW * (note.len() + problem.len()) as f32;
        let buttons = [
            (words.button.to_string(), Look::Primary, p.is_ready()),
            ("Cancel".to_string(), Look::Quiet, true),
        ];
        let is_new = std::mem::take(&mut p.is_new);
        let has_text = p.has_text();
        self.draw_box(painter, words.title, high, &buttons, false, |ui, s| {
            let mut places = Vec::new();
            ui.name_letters(Some(NAMES));
            if p.has_text() {
                ui.line(words.label, |ui| {
                    if is_new {
                        let id = ui.id("text");
                        ui.give_keyboard(id);
                    }
                    let entered = ui.text_field("text", &p.text, words.room);
                    // Followed letter by letter: the amber button works as soon as
                    // there is a name.
                    if let Some(text) = entered.or_else(|| ui.typed_in("text")) {
                        if text != p.text {
                            p.text = text;
                            p.problem = None;
                        }
                    }
                    places.push((WidgetId::WindowText, ui.last()));
                });
                ui.space(GAP);
            }
            if p.has_size() {
                ui.line("size", |ui| {
                    let side = |ui: &mut Ui, name: &str, least: f64, value: &mut usize| {
                        if is_new && !has_text && name == "w" {
                            let id = ui.id(name);
                            ui.give_keyboard(id);
                        }
                        let range = (least, MOST_CELLS);
                        if let Some(new) = ui.number(name, *value as f64, range, 1.0, 0) {
                            *value = new.round() as usize;
                        }
                        ui.last()
                    };
                    let w = side(ui, "w", 4.0, &mut p.size.0);
                    ui.label(" x ");
                    let h = side(ui, "h", 3.0, &mut p.size.1);
                    places.push((WidgetId::WindowWidth, w));
                    places.push((WidgetId::WindowHeight, h));
                });
                ui.space(GAP);
            }
            ui.name_letters(None);
            for line in &note {
                ui.note(line);
            }
            for line in &problem {
                ui.label_as(line, s.danger);
            }
            places
        });
        if std::mem::take(&mut p.enter) && p.is_ready() {
            self.answered = Some(Some(0));
        }
    }
}
