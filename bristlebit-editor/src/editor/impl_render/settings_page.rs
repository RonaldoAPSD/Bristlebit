// editor/impl_render/settings_page.rs — Edit > Editor Settings: a page of its own,
// as in docs/ui/18-editor-settings.png. So far it has the "Look" box, with the
// theme and the size of the interface. Keeping work safe comes in 5-9, shortcuts
// and the rest of Look in 5-11, updates in 7-6: each is a box in a place that is
// left free here.
//
// These are the user's own settings, for every project (`prefs.rs`). A change
// shows at once and is saved at once.

use bristlebit::kit::style::{GAP, PAD};
use bristlebit::kit::{Item, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::prefs::UiScaleChoice;
use super::super::ui::{ToolbarAction, WidgetId};
use super::super::EditorState;

/// The Look box in the picture: 708 wide. It grows as its rows come.
const LOOK: (f32, f32) = (708.0, 152.0);
/// How many letters wide the names of the settings are.
const NAMES: usize = 12;
const SWATCH: f32 = 28.0;

impl EditorState {
    pub(super) fn draw_editor_settings(&mut self, painter: &mut UiPainter) {
        let page = self.kit_rect(self.panels.viewport().content_rect());
        let style = Style::from_theme(&self.theme);
        let look = Rect::new(page.x, page.y, LOOK.0.min(page.w), LOOK.1);
        let themes = self.available_themes.clone();
        let at = themes.iter().position(|t| *t == self.theme.name);
        let (now, name) = (self.prefs.ui_scale, self.theme.name.clone());

        self.enter_zone(PanelId::Viewport);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "settings", page);
        let mut asked = None;
        let mut places = Vec::new();
        ui.panel(look, "Look", false, |ui| {
            ui.space(PAD);
            ui.padded(|ui| {
                ui.name_letters(Some(NAMES));
                ui.line("theme", |ui| {
                    let items: Vec<Item> = themes.iter().map(Item::new).collect();
                    if let Some(n) = ui.dropdown("theme", &name, 22, &items, at) {
                        asked = Some(ToolbarAction::SetTheme(themes[n].clone()));
                    }
                    places.push((WidgetId::SettingsTheme, ui.last()));
                });
                ui.space(GAP);
                ui.row(SWATCH, |ui| {
                    let names = ui.letters(NAMES);
                    ui.space(names);
                    ui.gap(6.0);
                    for color in [style.back, style.accent, style.text, style.start, style.danger] {
                        let place = ui.place(Some(SWATCH), SWATCH);
                        ui.fill(place, color);
                    }
                });
                ui.space(GAP);
                ui.line("size", |ui| {
                    let letter = ui.letters(1);
                    for (n, choice) in UiScaleChoice::ALL.into_iter().enumerate() {
                        if ui.radio(&choice.label(), choice == now) {
                            asked = Some(ToolbarAction::SetUiScale(choice));
                        }
                        places.push((WidgetId::SettingsSize(n), ui.last()));
                        ui.space(letter);
                    }
                });
                ui.name_letters(None);
            });
        });
        painter.clip(None);
        for (id, place) in places {
            self.ui_frame.push(id, self.to_ui_rect(place));
        }
        self.asked = asked.or(self.asked.take());
    }
}
