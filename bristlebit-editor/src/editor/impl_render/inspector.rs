// editor/impl_render/inspector.rs — what the Inspector is about, and its inside,
// made of the UI kit (step 1-11).

use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;

use super::super::panel::PanelId;
use super::super::ui::{self, Choices, HierarchySelection, InspectorField, UiRect, WidgetId};
use super::super::{EditorMode, EditorState, InspTarget};

impl EditorState {
    /// What the Inspector is about: what was picked in the Hierarchy, else the
    /// selected tile, else the one under the mouse.
    fn inspector_target(&self) -> Option<(InspTarget, (i32, i32))> {
        match self.hierarchy_sel {
            Some(HierarchySelection::Player) => {
                let (x, y) = self.level.grid.spawn_point;
                Some((InspTarget::Player, (x as i32, y as i32)))
            }
            Some(HierarchySelection::Spawn(n)) => {
                let (_, x, y) = self.level.grid.extra_spawns.get(n)?;
                Some((InspTarget::Spawn(n), (*x as i32, *y as i32)))
            }
            None => {
                let selecting = matches!(self.mode, EditorMode::Inspect);
                let (gx, gy) = if selecting { self.selected_pos } else { self.inspected_pos }?;
                Some((InspTarget::Tile { gx, gy }, (gx, gy)))
            }
        }
    }

    /// What stands in the amber line: the name it has in the palette, else its
    /// sprite's, else its tag.
    fn inspector_name(&self, subject: &ui::Subject) -> String {
        match subject {
            ui::Subject::Player(_) => "Player".to_string(),
            ui::Subject::Spawn(name) => format!("Spawn: {name}"),
            ui::Subject::Tile(t) => {
                let same = |d: &&super::super::palette::TileDefinition| {
                    super::super::palette::same_paint(&d.to_tile_record(t.x, t.y), t)
                };
                let named = self.palette.tiles.iter().find(same).map(|d| d.name.clone());
                let sprite = t.sprite.as_ref().map(|s| s.region.clone());
                let tag = Some(t.tag.clone()).filter(|tag| !tag.is_empty());
                named.or(sprite).or(tag).unwrap_or_else(|| "Tile".to_string())
            }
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
        let choices = Choices {
            sprites: &self.sprites,
            anim_time: self.anim_time,
            ground: found.and_then(|(_, (x, y))| self.level.grid.get(x, y, 0)?.sprite.clone()),
            scripts: &self.project_scripts,
            levels: &self.project_levels,
            layers: &self.level.grid.collision_layers,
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
                        "Nothing here. Point at a tile on the map, or press Q and click one.",
                        style.dim,
                    );
                });
                return None;
            };
            // Each tile's fields have names of their own, so that text typed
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
