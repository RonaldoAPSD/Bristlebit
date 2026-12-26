// editor/start_screen/parts.rs — what both pages of the start screen have: the bar at
// the top, what the keys do at the bottom, a message above that, and the question
// about a folder that is no project yet.

use std::path::Path;

use bristlebit::kit::style::{BAR, GAP, PAD, ROW};
use bristlebit::kit::{Look, Style, Ui};
use bristlebit::project::ProjectData;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::{Ask, Page, Question, Spot, StartScreen};

/// How high the strip at the bottom is.
const STATUS: f32 = 30.0;
/// The width of the question, as of every window in the editor.
const WINDOW: f32 = 470.0;

const HOME_KEYS: [(&str, &str); 5] = [
    ("Enter", "open"),
    ("N", "new project"),
    ("O", "open a folder"),
    ("P", "play"),
    ("Del", "remove from list"),
];
const NEW_KEYS: [(&str, &str); 4] =
    [("Tab", "next part"), ("Arrows", "choose"), ("Ctrl+Enter", "create"), ("Esc", "back")];

/// `text` as it fits in `room`, without its beginning if need be: the end of a path
/// says more.
pub(super) fn end_of(ui: &mut Ui, text: &str, room: f32) -> String {
    if ui.width(text) <= room {
        return text.to_string();
    }
    let letters: Vec<char> = text.chars().collect();
    let fits = (room / ui.letters(1).max(1.0)) as usize;
    let from = letters.len() - fits.saturating_sub(3).min(letters.len());
    format!("...{}", letters[from..].iter().collect::<String>())
}

impl StartScreen {
    /// Draws the bars and the message. Returns the place for the page.
    pub(super) fn draw_bars(&mut self, painter: &mut UiPainter) -> Rect {
        let style = Style::from_theme(&self.theme);
        let screen = painter.screen();
        let mut ui =
            Ui::new(painter, self.font.as_mut(), style, &mut self.kit, "start bars", screen);
        ui.fill(screen, style.back);
        let right = match self.page {
            Page::Home => env!("CARGO_PKG_VERSION"),
            Page::New => "New project",
        };
        ui.top_bar(Rect::new(0.0, 0.0, screen.w, BAR), "BRISTLEBIT", right, style.dim);
        let status = Rect::new(0.0, screen.h - STATUS, screen.w, STATUS);
        let window = [("Enter", "the amber button"), ("Tab", "next"), ("Esc", "cancel")];
        let keys = match self.page {
            _ if self.question.is_some() => &window[..],
            Page::Home => &HOME_KEYS[..],
            Page::New => &NEW_KEYS[..],
        };
        ui.hints(status, "", keys);

        let mut area = Rect::new(GAP, BAR + GAP, screen.w - 2.0 * GAP, status.y - BAR - 2.0 * GAP);
        if let Some(message) = self.message.clone() {
            let button = 90.0;
            let lines = ui.wrap(&message.text, area.w - 40.0 - PAD - button);
            // Never over all of a small window.
            let lines = &lines[..lines.len().min(4)];
            let high = lines.len() as f32 * ROW + 6.0;
            let place = Rect::new(area.x, area.y + area.h - high, area.w, high);
            ui.fill(place, style.field);
            let (sign, color) =
                if message.is_bad { ("!", style.danger) } else { ("ok", style.good) };
            let row = |n: usize| Rect::new(place.x, place.y + 3.0 + ROW * n as f32, place.w, ROW);
            ui.text(Rect::new(place.x + PAD, row(0).y, 30.0, ROW), sign, color);
            for (n, line) in lines.iter().enumerate() {
                let at = Rect::new(place.x + 40.0, row(n).y, place.w - 40.0 - PAD - button, ROW);
                ui.text(at, line, style.text);
            }
            let corner = Rect::new(place.x + place.w - button, row(0).y, button, ROW);
            ui.inside(corner, |ui| {
                if ui.link("Close") {
                    self.asked = Some(Ask::CloseMessage);
                }
                self.spots.push((Spot::CloseMessage, ui.last()));
            });
            area.h -= high + GAP;
        }
        painter.clip(None);
        area
    }

    /// About a folder that was picked to open and is no project itself. Before
    /// anything is written in it.
    pub(super) fn draw_question(&mut self, painter: &mut UiPainter) {
        let Some(question) = self.question.clone() else { return };
        let style = Style::from_theme(&self.theme);
        let screen = painter.screen();
        let mut ui =
            Ui::new(painter, self.font.as_mut(), style, &mut self.kit, "start question", screen);
        let room = WINDOW - 2.0 * (PAD + 2.0);
        // Which folder it is stands at the end of its path (R267). The full stop after
        // it needs a little room too.
        let mut short =
            |folder: &str| end_of(&mut ui, &self.places.short(Path::new(folder)), room - 2.0 * GAP);
        let (title, yes, lines) = match &question {
            Question::MakeHere(folder) => (
                "Not a project yet",
                "Make a project here",
                [
                    format!("{} is not a Bristlebit project.", short(folder)),
                    "Make one of it? It gets a project.ron and an empty main.level. Nothing \
                     else in it is changed."
                        .to_string(),
                ],
            ),
            Question::OpenAround { folder, project } => (
                "In a project",
                "Open that project",
                [
                    format!(
                        "{} is part of the project {}.",
                        short(folder),
                        ProjectData::name_for(project)
                    ),
                    format!("Open that one? It is in {}.", short(project)),
                ],
            ),
        };
        let lines: Vec<String> = lines.iter().flat_map(|line| ui.wrap(line, room)).collect();
        let high = 42.0 + ROW * lines.len() as f32 + 28.0 + BAR;
        let area = ui.middle(WINDOW, high);
        let mut answer = None;
        let mut spots = Vec::new();
        let closed = ui.window(title, area, |ui| {
            for line in &lines {
                ui.label(line);
            }
            ui.space(14.0);
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                for (label, look, yes) in
                    [(yes, Look::Primary, true), ("Cancel", Look::Quiet, false)]
                {
                    if ui.button_as(label, look).clicked {
                        answer = Some(yes);
                    }
                    spots.push((Spot::Answer(yes), ui.last()));
                }
            });
        });
        painter.clip(None);
        if closed {
            answer = Some(false);
        }
        if let Some(yes) = answer {
            self.asked = Some(Ask::Answer(yes));
        }
        // The question lies over everything else.
        self.spots = spots;
    }
}
