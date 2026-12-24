// editor/impl_render/inspector.rs — the UI kit inside the editor, and the
// Inspector, which is made of it (step 1-11).
//
// The insides of the other panels still have the old look and the old units,
// until steps 1-16 and 1-17. The kit's units are the pixels of the agreed pictures, and at the
// usual scale two of them make one old unit. `kit_rect` goes from old to new.

use bristlebit::kit::{Style, Ui};
use bristlebit::mouse::MouseState;
use bristlebit::renderer::{DrawSurface, UiPainter, UiSpace};
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::ui::{self, Choices, HierarchySelection, InspectorField, UiRect, WidgetId};
use super::super::{EditorMode, EditorState, InspTarget};

impl EditorState {
    /// Sets the kit's scale.
    pub(super) fn fit_kit(&mut self, renderer: &dyn DrawSurface, ui_scale: f32) {
        // Never smaller than in the pictures: the letters could not be read.
        let scale = (ui_scale / 2.0).max(1.0);
        self.kit_space = UiSpace::from_surface(renderer, scale);
    }

    /// How many old units one of the kit's is.
    pub(super) fn kit_unit(&self) -> f32 {
        self.kit_space.pt_to_logical() / self.ui_space.pt_to_logical()
    }
    pub(super) fn kit_rect(&self, r: UiRect) -> Rect {
        let k = self.kit_unit();
        Rect::new(r.x / k, r.y / k, r.w / k, r.h / k)
    }
    pub(super) fn to_ui_rect(&self, r: Rect) -> UiRect {
        let k = self.kit_unit();
        UiRect::new(r.x * k, r.y * k, r.w * k, r.h * k)
    }

    /// Whether the kit's parts can be used: not while a menu or a dialog is
    /// open over them.
    pub(in crate::editor) fn kit_is_live(&self) -> bool {
        self.active_menu.is_none()
            && matches!(
                self.mode,
                EditorMode::Paint(_)
                    | EditorMode::Inspect
                    | EditorMode::Select { .. }
                    | EditorMode::Paste
            )
    }

    pub(super) fn begin_kit(&mut self, mouse: &MouseState) {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let free = self.kit_is_live() && self.asset_drag.is_none() && !self.panels.is_moving();
        let over = self.panels.panel_at(px, py) == Some(PanelId::Inspector);
        self.kit.begin(free && over);
    }
    pub(super) fn finish_kit(&mut self, painter: &mut UiPainter) {
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        self.kit.finish(&mut painter, self.font.as_mut());
        if let Some(text) = self.kit.copied.take() {
            Self::sync_os_clipboard_copy(&text);
        }
    }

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
