// editor/ui/panels/inspector/colours.rs — the box that opens under a colour.

use bristlebit::kit::Ui;
use bristlebit::renderer::color::Color;
use bristlebit_sim::math::Rect;
use bristlebit_sim::scripting::color_to_name;

use super::{Field, Form, Subject, OFFERED};

impl Form<'_> {
    pub(super) fn colour_box(&mut self, ui: &mut Ui, subject: &mut Subject) {
        let Some(mut pick) = self.memory.colour.take() else { return };
        let Some(before) = colour_of(subject, pick.field) else { return };
        const SIZE: (f32, f32) = (364.0, 326.0);
        let screen = ui.middle(f32::MAX, f32::MAX);
        let x = (pick.under.x + 18.0 - SIZE.0).max(0.0);
        let y = (pick.under.y + 24.0).min(screen.h - SIZE.1).max(0.0);
        let mut done = false;
        let open = ui.sheet_under(Rect::new(x, y, SIZE.0, SIZE.1), |ui| {
            ui.space(8.0);
            ui.padded(|ui| {
                for (n, line) in OFFERED.chunks(8).enumerate() {
                    if let Some(c) = ui.swatches(["first", "second"][n], line, pick.draft) {
                        pick.draft = c;
                        pick.hsv = c.to_hsv(0xffffff);
                    }
                }
                ui.space(8.0);
                if ui.colour_picker("own", &mut pick.hsv) {
                    pick.draft = Color::from_hsv(pick.hsv.0, pick.hsv.1, pick.hsv.2);
                }
                ui.space(10.0);
                ui.name_letters(Some(6));
                ui.line("code", |ui| {
                    let typed = ui.text_field("code", &color_to_name(pick.draft), 12);
                    self.here(ui, Field::ColourCode);
                    if let Some(text) = typed {
                        match crate::editor::input::parse_colour_input(&text) {
                            Some(c) => {
                                pick.draft = c;
                                pick.hsv = c.to_hsv(0xffffff);
                            }
                            None => self.out.problems.push(format!("'{text}' isn't a colour")),
                        }
                    }
                });
                ui.space(6.0);
                ui.row(28.0, |ui| {
                    ui.gap(8.0);
                    done = ui.primary("Done");
                    self.here(ui, Field::ColourDone);
                    if ui.button("No colour") {
                        pick.draft = Color::Reset;
                    }
                });
                ui.name_letters(None);
            });
        });
        // A drag across the field is one change, made when it ends.
        if pick.draft != before && !ui.is_dragging() {
            set_colour(subject, pick.field, pick.draft);
        }
        if open && !done {
            self.memory.colour = Some(pick);
        }
    }
}

fn colour_mut(subject: &mut Subject, field: Field) -> Option<&mut Color> {
    match (subject, field) {
        (Subject::Object(o), Field::Fg) => Some(&mut o.fg),
        (Subject::Object(o), Field::Bg) => Some(&mut o.bg),
        (Subject::Object(o), Field::TintAware) => o.actor.as_mut().map(|a| &mut a.tint_aware),
        (Subject::Object(o), Field::TintAsleep) => o.actor.as_mut().map(|a| &mut a.tint_asleep),
        (Subject::Ground(t), Field::Fg) => Some(&mut t.fg),
        (Subject::Ground(t), Field::Bg) => Some(&mut t.bg),
        _ => None,
    }
}
fn colour_of(subject: &mut Subject, field: Field) -> Option<Color> {
    colour_mut(subject, field).map(|c| *c)
}
fn set_colour(subject: &mut Subject, field: Field, color: Color) {
    if let Some(c) = colour_mut(subject, field) {
        *c = color;
    }
}
