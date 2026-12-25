// editor/impl_render/project_settings.rs — File > Project Settings: a page with a
// box for each part of the settings, and a list of the boxes at the left, as in
// docs/ui/14-project-settings.png.
//
// The parts change a copy while they are drawn, and the document takes it over
// when it differs (`editor/project_settings.rs` says what each setting is). What
// the picture shows beyond these three boxes comes with the steps that add it:
// docs/ui/README.md lists them.

use bristlebit::kit::style::{BAR, GAP, INDENT, ROW};
use bristlebit::kit::{Id, Item, Row, Style, Ui};
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::project_settings::{
    fits_every_screen, set_project_field, turn_model_name, view_fits, ProjectField, SettingsBox,
    SCALINGS, TIMES, TURN_MODELS,
};
use super::super::ui::{UiRect, WidgetId};
use super::super::{EditorState, Typed};

/// Under a box's title, between its rows, and under the last one.
const ABOVE: f32 = 12.0;
const BELOW: f32 = 14.0;
/// With less room than this the boxes stand under each other.
const TWO_COLUMNS: f32 = 860.0;

/// One frame of the boxes.
struct Form<'a> {
    data: ProjectData,
    /// The levels a game can start on.
    levels: &'a [String],
    /// The box whose first field gets the keyboard.
    wanted: Option<SettingsBox>,
    /// The box with the keyboard.
    in_box: Option<SettingsBox>,
    typing: Option<(Id, ProjectField)>,
    problem: Option<String>,
    places: Vec<(ProjectField, Rect)>,
}

impl EditorState {
    /// The list at the left. A click goes to the first field of that box.
    pub(super) fn draw_settings_list(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Hierarchy);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let find = &mut self.settings_find;
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "settings list", area);
        ui.fill(area, style.panel);
        ui.space(6.0);
        let (mut picked, mut places) = (None, Vec::new());
        for part in SettingsBox::ALL.into_iter().filter(|b| b.has(find)) {
            let row = Row { text: part.name(), indent: INDENT, ..Row::default() };
            let r = ui.pick_row(part.name(), row, part == self.settings_box, ROW);
            if r.clicked {
                picked = Some(part);
            }
            places.push((WidgetId::SettingsBox(part), r.rect));
        }
        ui.space(PAD_ABOVE_FIND);
        ui.padded(|ui| {
            let room = super::lists::find_room(ui, area.w);
            ui.search("Find", find, room);
        });
        painter.clip(None);
        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        if let Some(part) = picked {
            self.settings_box = part;
            self.settings_wanted = Some(part);
        }
    }

    /// The boxes, in the work area.
    pub(super) fn draw_settings_boxes(&mut self, painter: &mut UiPainter) {
        let area = self.kit_rect(self.panels.viewport().content_rect());
        self.enter_zone(PanelId::Viewport);
        let Some(before) = self.settings.as_ref().map(|s| s.data.clone()) else { return };
        let style = Style::from_theme(&self.theme);
        let levels: Vec<String> =
            self.project_levels.iter().filter(|l| !l.contains('/')).cloned().collect();
        let mut form = Form {
            data: before.clone(),
            levels: &levels,
            wanted: self.settings_wanted.take(),
            in_box: None,
            typing: None,
            problem: None,
            places: Vec::new(),
        };
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "settings", area);
        let columns = if area.w >= TWO_COLUMNS { 2 } else { 1 };
        let wide = (area.w - GAP * (columns - 1) as f32) / columns as f32;
        ui.scrolled("boxes", area, |ui| {
            for line in SettingsBox::ALL.chunks(columns) {
                let rows = line.iter().map(|b| b.rows()).max().unwrap_or(0) as f32;
                let high = BAR + ABOVE + (ROW + GAP) * rows - GAP + BELOW;
                let at = ui.rest();
                for (n, part) in line.iter().enumerate() {
                    let x = at.x + (wide + GAP) * n as f32;
                    form.show(ui, *part, Rect::new(x.round(), at.y, wide.round(), high));
                }
                ui.space(high + GAP);
            }
        });
        painter.clip(None);

        let Form { data, in_box, typing, problem, places, .. } = form;
        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (field, rect) in places {
            self.ui_frame.push(WidgetId::ProjectSettingsRow(field), self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        self.settings_box = in_box.unwrap_or(self.settings_box);
        self.typing = typing.map(|(id, field)| (id, Typed::Setting(field)));
        if let Some(why) = problem {
            self.say(why);
        }
        if data != before {
            if let Some(settings) = self.settings.as_mut() {
                settings.data = data;
            }
            self.use_project_settings();
        }
    }
}

/// Between the list and its search.
const PAD_ABOVE_FIND: f32 = 10.0;

impl Form<'_> {
    fn show(&mut self, ui: &mut Ui, part: SettingsBox, area: Rect) {
        ui.panel(area, part.name(), false, |ui| {
            ui.space(ABOVE);
            ui.padded(|ui| {
                // As far in as in the picture.
                ui.name_letters(Some(if part == SettingsBox::Game { 20 } else { 11 }));
                match part {
                    SettingsBox::Game => self.game(ui),
                    SettingsBox::Screen => self.screen(ui),
                    SettingsBox::Turns => self.turns(ui),
                }
                ui.name_letters(None);
            });
        });
    }

    /// Before a field of `part` is placed. `name` is what the kit calls it.
    fn before(&mut self, ui: &mut Ui, part: SettingsBox, field: ProjectField, name: &str) {
        let id = ui.id(name);
        if field == part.first() && self.wanted.take_if(|w| *w == part).is_some() {
            ui.give_keyboard(id);
        }
        if ui.has_keyboard(id) {
            self.in_box = Some(part);
            self.typing = Some((id, field));
        }
    }
    fn after(&mut self, ui: &Ui, field: ProjectField) {
        self.places.push((field, ui.last()));
    }

    fn game(&mut self, ui: &mut Ui) {
        let part = SettingsBox::Game;
        ui.line("name", |ui| {
            self.before(ui, part, ProjectField::Name, "name");
            if let Some(text) = ui.text_field("name", &self.data.name, 21) {
                self.problem = set_project_field(&mut self.data, ProjectField::Name, &text).err();
            }
            self.after(ui, ProjectField::Name);
        });
        ui.space(GAP);
        ui.line("starts on", |ui| {
            self.before(ui, part, ProjectField::StartLevel, "level");
            let short = |file: &str| file.strip_suffix(".level").unwrap_or(file).to_string();
            let mut all = self.levels.to_vec();
            let now = self.data.start_level.clone();
            if let Some(gone) = now.as_ref().filter(|now| !all.contains(now)) {
                // It stays until something else is picked.
                all.push(gone.clone());
            }
            let items: Vec<Item> = all.iter().map(|l| Item::new(short(l))).collect();
            let at = now.as_ref().and_then(|now| all.iter().position(|l| l == now));
            let shown = now.as_deref().map(short).unwrap_or_default();
            if let Some(n) = ui.dropdown("level", &shown, 20, &items, at) {
                self.data.start_level = Some(all[n].clone());
            }
            self.after(ui, ProjectField::StartLevel);
        });
    }

    fn number(&mut self, ui: &mut Ui, part: SettingsBox, field: ProjectField) {
        let Some((value, least, most)) = field.number(&self.data) else { return };
        let name = format!("{field:?}");
        self.before(ui, part, field, &name);
        if let Some(new) = ui.number(&name, value, (least, most), 1.0, 0) {
            self.problem = set_project_field(&mut self.data, field, &new.to_string()).err();
        }
        self.after(ui, field);
    }

    fn screen(&mut self, ui: &mut Ui) {
        let part = SettingsBox::Screen;
        ui.line("view", |ui| {
            self.number(ui, part, ProjectField::ViewW);
            ui.label(" x ");
            self.number(ui, part, ProjectField::ViewH);
            let said = format!("   {}", view_fits(self.data.view, self.data.scaling));
            if fits_every_screen(self.data.view, self.data.scaling) {
                ui.label(&said);
            } else {
                ui.note(&said);
            }
        });
        ui.space(GAP);
        ui.line("scaling", |ui| {
            self.before(ui, part, ProjectField::Scaling, "scaling");
            let items = SCALINGS.map(|(_, name)| Item::new(name));
            let at = SCALINGS.iter().position(|(what, _)| *what == self.data.scaling);
            let shown = at.map_or("", |n| SCALINGS[n].1);
            if let Some(n) = ui.dropdown("scaling", shown, 20, &items, at) {
                self.data.scaling = SCALINGS[n].0;
            }
            self.after(ui, ProjectField::Scaling);
        });
        ui.space(GAP);
        ui.line("tile", |ui| {
            self.number(ui, part, ProjectField::CellW);
            ui.label(" x ");
            self.number(ui, part, ProjectField::CellH);
            ui.label(" pixels");
        });
        ui.space(GAP);
        ui.line("one unit", |ui| {
            self.number(ui, part, ProjectField::PixelsPerUnit);
            ui.label(" pixels of art");
        });
    }

    fn turns(&mut self, ui: &mut Ui) {
        let part = SettingsBox::Turns;
        ui.line("time", |ui| {
            let fields = [ProjectField::RealTime, ProjectField::TurnBased];
            for (n, (field, (what, name))) in fields.into_iter().zip(TIMES).enumerate() {
                if n > 0 {
                    let letter = ui.letters(1);
                    ui.space(letter);
                }
                self.before(ui, part, field, name);
                if ui.radio(name, self.data.gameplay_loop == what) {
                    self.data.gameplay_loop = what;
                }
                self.after(ui, field);
            }
        });
        ui.space(GAP);
        // The other two are about turns, and say nothing in real time.
        let by_turns = self.data.gameplay_loop == GameplayLoop::TurnBased;
        ui.enabled(by_turns, |ui| {
            ui.line("order", |ui| {
                self.before(ui, part, ProjectField::TurnModel, "order");
                let items = TURN_MODELS.map(|m| Item::new(turn_model_name(m)));
                let now = self.data.turn_model;
                let at = TURN_MODELS.iter().position(|m| *m == now);
                if let Some(n) = ui.dropdown("order", turn_model_name(now), 34, &items, at) {
                    self.data.turn_model = TURN_MODELS[n];
                }
                self.after(ui, ProjectField::TurnModel);
            });
            ui.space(GAP);
            ui.line("enemies", |ui| {
                self.number(ui, part, ProjectField::AiTurns);
                let words = " can act after each move";
                if by_turns {
                    ui.label(words);
                } else {
                    ui.note(words);
                }
            });
        });
    }
}
