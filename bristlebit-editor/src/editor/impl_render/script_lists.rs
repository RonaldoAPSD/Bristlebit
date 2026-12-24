// editor/impl_render/script_lists.rs — the panels beside a script, as in
// docs/ui/07-script.png: its functions, the project's scripts by folder, and what
// the reference says about the function the cursor is on.

use bristlebit::kit::style::{BAR, GAP, INDENT, PAD, ROW};
use bristlebit::kit::{Look, Row, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::script_code::{functions, word_at};
use super::super::script_help::help_for;
use super::super::script_page::split_path;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::EditorState;
use super::lists::find_room;

impl EditorState {
    /// `Hierarchy: monster` and `Files: scripts`.
    pub(super) fn script_panel_title(&self, id: PanelId) -> Option<String> {
        let path = self.script.name.as_ref()?.replace('\\', "/");
        let (folder, name) = split_path(&path);
        match id {
            PanelId::Hierarchy => Some(format!("Hierarchy: {name}")),
            PanelId::FileBrowser if !folder.is_empty() => Some(format!("Files: {folder}")),
            _ => None,
        }
    }

    /// Its functions and their lines, also while there is a mistake in it.
    pub(super) fn draw_script_functions(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let found = functions(&self.script.buffer);
        let is_any = !self.script.is_empty();
        self.enter_zone(PanelId::Hierarchy);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "functions", area);
        ui.fill(area, style.panel);
        ui.space(6.0);
        let (mut chosen, mut places) = (None, Vec::new());
        if found.is_empty() && is_any {
            ui.padded(|ui| ui.note("No functions yet."));
        }
        let list = ui.rest();
        // Another script starts at the top of its own list.
        let name = format!("list {:?}", self.script.front());
        ui.scrolled_by(&name, list, area, |ui| {
            for (n, (name, line)) in found.iter().enumerate() {
                let detail = format!("line {}", line + 1);
                let row = Row { text: name, detail: &detail, indent: INDENT, ..Row::default() };
                let r = ui.named(n.to_le_bytes(), |ui| ui.pick_row("row", row, false, ROW));
                if r.clicked {
                    chosen = Some(*line);
                }
                places.push((WidgetId::ScriptFunction(n), r.rect));
            }
        });
        painter.clip(None);
        self.note_places(list, places);
        if let Some(line) = chosen {
            self.go_to_script_line(line);
            // What is typed next goes in the script.
            self.kit.blur();
        }
    }

    /// The scripts of the project, by folder.
    pub(super) fn draw_script_files(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let folders = self.script_rows();
        self.enter_zone(PanelId::FileBrowser);
        let style = Style::from_theme(&self.theme);
        let page = &mut self.script_page;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "script files", area);
        ui.fill(area, style.panel);
        let (mut asked, mut toggled) = (None, None);
        let (mut places, mut around) = (Vec::new(), Vec::new());
        ui.space(6.0);
        ui.padded(|ui| {
            let room = find_room(ui, area.w);
            ui.search("Find", &mut page.files_find, room);
            around.push((WidgetId::ScriptFilesFind, ui.last()));
        });
        let wanted = page.files_find.to_lowercase();
        let is_wanted = |name: &str| name.to_lowercase().contains(&wanted);
        // What is found is shown, also in a folder that is folded.
        let is_open = |f: &String| !wanted.is_empty() || !page.folded.contains(f);
        let shown: Vec<_> = folders
            .iter()
            .map(|(f, rows)| (f, rows.iter().filter(|r| is_wanted(&r.name)).collect::<Vec<_>>()))
            .filter(|(_, rows)| !rows.is_empty())
            .collect();
        if shown.is_empty() {
            let why = if folders.is_empty() {
                "This project has no scripts yet."
            } else {
                "None is called that."
            };
            ui.padded(|ui| ui.note(why));
        }
        let lines: usize =
            shown.iter().map(|(f, rows)| 1 + if is_open(f) { rows.len() } else { 0 }).sum();
        // The button is right under the list, and always to be seen.
        let rest = ui.rest();
        let room = (rest.h - BAR - 2.0 * GAP).max(ROW);
        let list = Rect::new(rest.x, rest.y, rest.w, (ROW * lines as f32).min(room));
        let mut n = 0;
        ui.scrolled("list", list, |ui| {
            for (at, (folder, rows)) in shown.iter().enumerate() {
                ui.named(folder.as_str(), |ui| {
                    let open = is_open(folder);
                    if ui.branch_line(folder, rows.len(), open) && wanted.is_empty() {
                        toggled = Some(folder.to_string());
                    }
                    places.push((WidgetId::ScriptFolder(at), ui.last()));
                    for row in rows.iter().filter(|_| open) {
                        let star = if row.is_unsaved { " *" } else { "" };
                        let text = format!("{}{star}", row.name);
                        let line = Row { text: &text, indent: INDENT, ..Row::default() };
                        let r = ui.named(row.path.as_str(), |ui| {
                            ui.pick_row("row", line, row.is_front, ROW)
                        });
                        if r.clicked {
                            asked = Some(ToolbarAction::ShowScriptFile(row.path.clone()));
                        }
                        places.push((WidgetId::ScriptFile(n), r.rect));
                        n += 1;
                    }
                });
            }
        });
        ui.space(list.h + GAP);
        ui.padded(|ui| {
            if ui.button_as("+ New script", Look::Quiet).clicked {
                asked = Some(ToolbarAction::NewScript);
            }
            around.push((WidgetId::ScriptNew, ui.last()));
        });
        painter.clip(None);
        self.note_places(list, places);
        self.note_places(area, around);
        if let Some(folder) = toggled {
            if !self.script_page.folded.remove(&folder) {
                self.script_page.folded.insert(folder);
            }
        }
        if asked.is_some() {
            self.kit.blur();
        }
        self.asked = asked.or(self.asked.take());
    }

    /// The script of line `n` in that list, as `ScriptFile(n)` counts them.
    pub(in crate::editor) fn script_file_at(&self, n: usize) -> Option<String> {
        let wanted = self.script_page.files_find.to_lowercase();
        let folded = &self.script_page.folded;
        let rows = self.script_rows().into_iter();
        let open = rows.filter(|(f, _)| !wanted.is_empty() || !folded.contains(f));
        let rows = open.flat_map(|(_, rows)| rows);
        rows.filter(|r| r.name.to_lowercase().contains(&wanted)).nth(n).map(|r| r.path)
    }

    /// What is known about the word the cursor is on. For a function of the engine
    /// that is what the reference says, and nothing else. Of any other word only
    /// the name is shown.
    pub(super) fn draw_script_help(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let word = word_at(&self.script.buffer, self.script.cursor);
        self.enter_zone(PanelId::Inspector);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "script help", area);
        ui.fill(area, style.panel);
        let (mut asked, mut places) = (None, Vec::new());
        let help = match &word {
            Some((name, is_engines)) => {
                ui.headline(name, "");
                help_for(name).filter(|_| *is_engines)
            }
            None => {
                ui.space(6.0);
                ui.padded(|ui| ui.note("Click a word in the script."));
                None
            }
        };
        if let (Some(help), Some((name, _))) = (help, &word) {
            let rest = ui.rest();
            ui.scrolled(name, rest, |ui| {
                ui.space(6.0);
                let within = Rect::new(rest.x, rest.y, rest.w - PAD, rest.h);
                let wide = within.w - PAD - INDENT;
                let lines = |ui: &mut Ui, text: &str, color| {
                    for line in ui.wrap(text, wide) {
                        ui.label_as(&line, color);
                    }
                };
                ui.indent(PAD + INDENT, |ui| {
                    for text in &help.text {
                        lines(ui, text, style.text);
                        ui.space(GAP);
                    }
                    let gives = help.ways.iter().any(|w| !w.inputs.is_empty());
                    if gives {
                        ui.heading("Give it");
                        for way in help.ways.iter().filter(|w| !w.inputs.is_empty()) {
                            lines(ui, &way.inputs.join(", "), style.dim);
                        }
                        ui.space(GAP);
                    }
                    let mut got: Vec<&str> = help.ways.iter().map(|w| w.gives.as_str()).collect();
                    got.retain(|g| !g.is_empty());
                    got.dedup();
                    if !got.is_empty() {
                        ui.heading("You get");
                        for text in got {
                            lines(ui, text, style.text);
                        }
                        ui.space(GAP);
                    }
                    if ui.button_as("More", Look::Quiet).clicked {
                        asked = Some(ToolbarAction::OpenDocs);
                    }
                    places.push((WidgetId::ScriptMore, ui.last()));
                    ui.space(GAP);
                });
            });
        }
        painter.clip(None);
        self.note_places(area, places);
        self.asked = asked.or(self.asked.take());
    }
}
