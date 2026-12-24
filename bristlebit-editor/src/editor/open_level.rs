// editor/open_level.rs — File > Open Level...: a window with every level of the
// project, and a field to find one by its name.

use bristlebit::kit::style::{BAR, GAP, ROW};
use bristlebit::kit::{Row, Style, Ui};
use bristlebit::renderer::UiPainter;

use super::ui::{ToolKind, ToolbarAction, WidgetId};
use super::{EditorMode, EditorState};

/// What the kit calls it (`KitState::zone`).
const ZONE: &str = "Open Level";
const SIZE: (f32, f32) = (470.0, 420.0);

#[derive(Default)]
pub(crate) struct OpenLevelBox {
    find: String,
    at: Option<usize>,
    /// Enter was pressed while typing. Carried out after the letters that came
    /// with it have been taken, which is while drawing.
    enter: bool,
}

impl OpenLevelBox {
    /// The levels with what is looked for in their names.
    fn found<'a>(&self, levels: &'a [String]) -> Vec<&'a str> {
        let find = self.find.to_lowercase();
        levels.iter().filter(|l| l.to_lowercase().contains(&find)).map(String::as_str).collect()
    }
}

impl EditorState {
    pub(super) fn start_open_level(&mut self) {
        self.finish_edits();
        // There may be new ones, from another program.
        self.refresh_project_files();
        self.open_level_box = OpenLevelBox::default();
        self.mode = EditorMode::OpenLevel;
        self.kit.focus_first_in(ZONE);
    }

    /// Enter while typing opens the marked one, or else the first. One Escape
    /// closes the window, also while typing: there is nothing in it to lose.
    pub(super) fn update_open_level(&mut self, enter: bool, escape: bool) {
        if escape {
            self.kit.blur();
            self.mode = EditorMode::Paint(ToolKind::Paint);
            return;
        }
        self.mode = EditorMode::OpenLevel;
        self.open_level_box.enter |= enter && self.kit.takes_text();
    }

    /// The path of a file the project names `name`.
    fn in_project(&self, name: &str) -> String {
        match &self.project_folder {
            Some(folder) => format!("{folder}/{name}"),
            None => name.to_string(),
        }
    }

    pub(super) fn draw_open_level(&mut self, painter: &mut UiPainter) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let state = &mut self.open_level_box;
        let found: Vec<String> =
            state.found(&self.project_levels).into_iter().map(String::from).collect();
        self.kit.zone(ZONE, true, true);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "open level", screen);
        let area = ui.middle(SIZE.0, SIZE.1);
        let (mut opened, mut cancelled) = (None, false);
        let closed = ui.window("Open Level", area, |ui| {
            let wide = ui.area().w;
            if ui.search_box("Find", &mut state.find, wide) {
                state.at = None;
            }
            ui.space(GAP);
            let high = (ui.rest().h - BAR - 2.0 * GAP).max(ROW);
            if found.is_empty() {
                let none = if state.find.is_empty() {
                    "This project has no levels yet."
                } else {
                    "No level has that in its name."
                };
                ui.note(none);
                ui.space((high - ROW).max(0.0));
            } else {
                opened = ui.list("levels", high, ROW, found.len(), &mut state.at, |n| Row {
                    text: &found[n],
                    ..Row::default()
                });
            }
            ui.space(GAP);
            ui.row(BAR, |ui| {
                if ui.enabled(!found.is_empty(), |ui| ui.primary("Open")) {
                    opened = Some(state.at.unwrap_or(0));
                }
                ui.space(GAP);
                cancelled = ui.button("Cancel");
            });
        });
        painter.clip(None);
        let mut name = opened.and_then(|n| found.get(n)).cloned();
        if std::mem::take(&mut state.enter) {
            // The marked one, or else the first of what is found now.
            let found = state.found(&self.project_levels);
            let pick = state.at.and_then(|n| found.get(n)).or(found.first());
            name = pick.map(|name| name.to_string());
        }
        self.ui_frame.push(WidgetId::OpenLevelBox, self.to_ui_rect(area));
        if let Some(name) = name {
            self.asked = Some(ToolbarAction::ShowLevel(self.in_project(&name)));
        } else if closed || cancelled {
            self.asked = Some(ToolbarAction::ShowMap);
        }
    }
}
