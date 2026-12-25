// editor/impl_render/inspector.rs — what the Inspector is about, and its inside,
// made of the UI kit (step 1-11).

use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::level::split_spawn_target;

use super::super::panel::PanelId;
use super::super::ui::{self, Choices, HierarchySelection, InspectorField, UiRect, WidgetId};
use super::super::{EditorMode, EditorState, InspTarget};

impl EditorState {
    /// What the Inspector is about: what is selected, or else, with a tool that
    /// draws, what is under the mouse.
    fn inspector_target(&self) -> Option<(InspTarget, (i32, i32))> {
        let selecting = matches!(self.mode, EditorMode::Inspect);
        let under = || self.thing_under(self.inspected_pos.filter(|_| !selecting)?);
        let what = self.selected_thing().or_else(under)?;
        let target = match what {
            HierarchySelection::Object(id) => InspTarget::Object(id),
            HierarchySelection::Spawn(n) => InspTarget::Spawn(n),
            HierarchySelection::Ground { x, y, layer } => InspTarget::Ground { x, y, layer },
        };
        Some((target, self.place_of(what)?))
    }

    /// What stands in the amber line.
    fn inspector_name(&self, subject: &ui::Subject) -> String {
        match subject {
            ui::Subject::Object(object) => object.name.clone(),
            ui::Subject::Spawn(name) => format!("Spawn: {name}"),
            ui::Subject::Ground(tile) => self.tile_name(tile),
        }
    }

    /// The inside of the Inspector, in `area` (points).
    pub(super) fn draw_inspector_panel(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        if area.w < 40.0 || area.h < 20.0 {
            return;
        }

        let found = self.inspector_target();
        let subject = found.and_then(|(target, _)| self.inspector_subject(target));
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let name = subject.as_ref().map(|s| self.inspector_name(s)).unwrap_or_default();
        self.enter_zone(PanelId::Inspector);
        let gone = match &subject {
            Some(ui::Subject::Object(o)) => {
                let exit = o.next_level.as_deref().unwrap_or_default();
                let exit = split_spawn_target(exit).0;
                let script = o.script.as_deref().unwrap_or_default();
                (self.is_gone(exit, &self.project_levels), {
                    self.is_gone(script, &self.project_scripts)
                })
            }
            _ => (false, false),
        };
        let choices = Choices {
            sprites: &self.sprites,
            anim_time: self.anim_time,
            ground: found.and_then(|(_, (x, y))| self.level.grid.get(x, y, 0)?.sprite.clone()),
            scripts: &self.project_scripts,
            levels: &self.project_levels,
            layers: &self.level.grid.collision_layers,
            gone,
            stands_in: found
                .filter(|(target, _)| matches!(target, InspTarget::Object(_)))
                .and_then(|(_, (x, y))| {
                    let tiles = (0..3).filter_map(|layer| self.level.grid.get(x, y, layer));
                    tiles.into_iter().find(|t| t.solid).map(|t| self.tile_name(t))
                }),
        };
        let memory = &mut self.inspector_memory;
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "inspector", area);
        ui.fill(area, style.panel);
        let answers = ui.named("Inspector", |ui| {
            let (Some(mut subject), Some((target, (x, y)))) = (subject, found) else {
                memory.colour = None;
                ui.space(10.0);
                ui.padded(|ui| {
                    ui.paragraph(
                        "Nothing here. Point at something on the map, or press Q and click it.",
                        style.dim,
                    );
                });
                return None;
            };
            // The fields of each have names of their own, so that text typed
            // for one can never end up in the next.
            let answers = ui.named(format!("{target:?}"), |ui| {
                ui::show_inspector(ui, &name, &format!("({x},{y})"), &mut subject, &choices, memory)
            });
            Some((subject, answers))
        });
        painter.clip(None);
        let Some((subject, answers)) = answers else { return };
        for (field, rect) in &answers.places {
            let rect = self.to_ui_rect(*rect);
            self.ui_frame.push(WidgetId::InspectorRow(*field), rect);
        }
        self.take_inspector_answers(found.map(|(target, _)| target), subject, answers);
    }

    /// Where a field of the Inspector is, for tests.
    pub fn inspector_place(&self, field: InspectorField) -> Option<UiRect> {
        self.ui_frame.rect_of(WidgetId::InspectorRow(field))
    }
}
