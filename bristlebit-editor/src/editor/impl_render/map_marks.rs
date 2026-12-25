// editor/impl_render/map_marks.rs — what is drawn over the tiles of the map: the
// grid, the spawns, the selected thing with its name, and the cells the tool
// would change. Lines and names are the UI kit's, so they are equally thin and
// readable at every zoom. As in docs/ui/01-map.png and 10-ascii-map.png.

use bristlebit::kit::style::{BAR, LINE, PAD, ROW};
use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::impl_state::DropPlan;
use super::super::ui::{CanvasView, HierarchySelection, ToolKind, UiRect};
use super::super::{EditorMode, EditorState};

/// How strong the lines of the grid are, from 0 to 1.
const GRID: f32 = 0.11;
/// A grid with smaller cells than this would only be a grey haze.
const SMALLEST_CELL: f32 = 6.0;

/// A cell with a frame around it and a name.
struct Mark {
    cell: (i32, i32),
    name: String,
    kind: MarkKind,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum MarkKind {
    /// An object the game draws nothing for. Only the editor shows where it is.
    Unseen,
    Spawn,
    Selected,
    /// Where what is dragged would land, and whether it can.
    Landing {
        ok: bool,
    },
}

/// Shows where the level ends: what is outside has the colour of the gaps between the
/// panels, and a line runs around the level. An empty level was a black panel, and
/// nobody saw its edge.
fn show_edge(ui: &mut Ui, area: Rect, level: Rect, style: Style) {
    let (right, bottom) = (level.x + level.w, level.y + level.h);
    let (area_right, area_bottom) = (area.x + area.w, area.y + area.h);
    let (top, low) = (level.y.max(area.y), bottom.min(area_bottom));
    for outside in [
        Rect::new(area.x, area.y, area.w, level.y - area.y),
        Rect::new(area.x, bottom, area.w, area_bottom - bottom),
        Rect::new(area.x, top, level.x - area.x, low - top),
        Rect::new(right, top, area_right - right, low - top),
    ] {
        if outside.w > 0.0 && outside.h > 0.0 {
            ui.fill(outside, style.back);
        }
    }
    let line =
        Rect::new(level.x - LINE, level.y - LINE, level.w + 2.0 * LINE, level.h + 2.0 * LINE);
    ui.outline(line, style.dim);
}

impl EditorState {
    /// `area` is the map in points, `cursor` the cell the mouse is on.
    pub(super) fn draw_map_marks(
        &mut self,
        painter: &mut UiPainter,
        area: UiRect,
        view: &CanvasView,
        cursor: Option<(i32, i32)>,
    ) {
        let style = Style::from_theme(&self.theme);
        let area = self.kit_rect(area);
        let space = self.kit_space;
        // A cell of the level, in the kit's units.
        let place = |x: i32, y: i32| {
            let (px, py) = view.grid_to_pixel(x, y);
            let (nx, ny) = view.grid_to_pixel(x + 1, y + 1);
            let (a, b) = space.logical_to_pt(px as f32, py as f32);
            let (c, d) = space.logical_to_pt(nx as f32, ny as f32);
            Rect::new(a, b, c - a, d - b)
        };
        let (width, height) = (self.level.grid.width as i32, self.level.grid.height as i32);
        let mut marks = self.map_marks();
        marks.extend(self.landing_mark(cursor));
        let tool = self.tool_cells(cursor);

        let mut painter = UiPainter::new(painter.surface(), space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "marks", area);
        let (first, last) = (place(0, 0), place(width - 1, height - 1));
        let level =
            Rect::new(first.x, first.y, last.x + last.w - first.x, last.y + last.h - first.y);
        show_edge(&mut ui, area, level, style);
        if self.show_grid && place(0, 0).w >= SMALLEST_CELL {
            let (right, bottom) = (level.x + level.w, level.y + level.h);
            let (top, left) = (first.y.max(area.y), first.x.max(area.x));
            let (high, wide) =
                (bottom.min(area.y + area.h) - top, right.min(area.x + area.w) - left);
            for x in 0..=width {
                let at = place(x, 0).x;
                if at >= area.x && at < area.x + area.w && high > 0.0 {
                    ui.fill_faint(Rect::new(at, top, 1.0, high), style.text, GRID);
                }
            }
            for y in 0..=height {
                let at = place(0, y).y;
                if at >= area.y && at < area.y + area.h && wide > 0.0 {
                    ui.fill_faint(Rect::new(left, at, wide, 1.0), style.text, GRID);
                }
            }
        }

        if let Some((cells, erases)) = tool {
            let (a, b) = (place(cells.0, cells.1), place(cells.2, cells.3));
            let frame = Rect::new(a.x, a.y, b.x + b.w - a.x, b.y + b.h - a.y);
            ui.outline(frame, if erases { style.danger } else { style.accent });
        }

        for mark in marks {
            let cell = place(mark.cell.0, mark.cell.1);
            let color = match mark.kind {
                MarkKind::Unseen => style.dim,
                MarkKind::Spawn => style.start,
                MarkKind::Selected | MarkKind::Landing { ok: true } => style.accent,
                MarkKind::Landing { ok: false } => style.danger,
            };
            ui.outline(cell, color);
            if mark.name.is_empty() {
                continue; // an empty cell
            }
            let wide = ui.width(&mark.name) + 2.0 * PAD;
            if mark.kind == MarkKind::Unseen {
                // Its first letter, in the middle of its cell.
                let letter: String = mark.name.chars().take(1).collect();
                let at = Rect::new(cell.x, cell.y + (cell.h - ROW) / 2.0, cell.w, ROW);
                ui.fill_faint(cell, style.field, 0.5);
                ui.text_middle(at, &letter, color);
            } else if mark.kind == MarkKind::Spawn {
                // Under it, on a dark ground: green letters would be lost on grass.
                let at =
                    Rect::new((cell.x + (cell.w - wide) / 2.0).round(), cell.y + cell.h, wide, ROW);
                ui.fill_faint(at, style.field, 0.8);
                ui.text_middle(at, &mark.name, color);
            } else {
                // Above it, or below when there is no room.
                let above = cell.y - BAR;
                let y = if above >= area.y { above } else { cell.y + cell.h + LINE };
                let x = cell.x.min(area.x + area.w - wide).max(area.x);
                let at = Rect::new(x, y, wide, ROW);
                ui.fill(at, color);
                ui.text_middle(at, &mark.name, style.on_accent);
            }
        }
        painter.clip(None);
    }

    /// The objects that cannot be seen, the spawns, and then what is selected, which
    /// lies on top.
    fn map_marks(&self) -> Vec<Mark> {
        let grid = &self.level.grid;
        let unseen =
            grid.objects.values().filter(|o| !o.can_be_seen() && !self.is_layer_hidden(o.layer));
        let mut marks: Vec<Mark> = unseen
            .map(|o| Mark { cell: o.cell(), name: o.name.clone(), kind: MarkKind::Unseen })
            .collect();
        marks.extend(grid.spawns.iter().map(|(name, x, y)| Mark {
            cell: (x.round() as i32, y.round() as i32),
            name: format!("Spawn: {name}"),
            kind: MarkKind::Spawn,
        }));
        let selected = match self.selected_thing() {
            Some(what) => {
                let name = match what {
                    HierarchySelection::Object(id) => self.object_name(id),
                    HierarchySelection::Spawn(n) => grid.spawns[n].0.clone(),
                    HierarchySelection::Ground { x, y, layer } => {
                        grid.get(x, y, layer).map(|t| self.tile_name(t)).unwrap_or_default()
                    }
                };
                self.place_of(what).map(|cell| (cell, name))
            }
            // An empty cell can be selected too.
            None => self
                .selected_pos
                .filter(|_| matches!(self.mode, EditorMode::Inspect))
                .map(|cell| (cell, String::new())),
        };
        if let Some((cell, name)) = selected {
            marks.push(Mark { cell, name, kind: MarkKind::Selected });
        }
        marks
    }

    /// The cell that something is being dragged over.
    fn landing_mark(&self, cursor: Option<(i32, i32)>) -> Option<Mark> {
        let cell = cursor?;
        if let Some(what) = self.dragged_on_map() {
            let ok = self.why_not_there(what, cell).is_none();
            return Some(Mark { cell, name: String::new(), kind: MarkKind::Landing { ok } });
        }
        let drag = self.asset_drag.as_ref().filter(|drag| drag.active)?;
        let ok = match self.level.grid.in_bounds(cell.0, cell.1) {
            true => !matches!(self.plan_drop(&drag.asset, cell), DropPlan::No(_)),
            false => return None,
        };
        Some(Mark { cell, name: String::new(), kind: MarkKind::Landing { ok } })
    }

    /// The cells the tool in use would change here, from corner to corner, and
    /// whether it would erase them.
    fn tool_cells(&self, cursor: Option<(i32, i32)>) -> Option<((i32, i32, i32, i32), bool)> {
        let (x, y) = cursor?;
        let one = (x, y, x, y);
        let brush = || {
            let (back, on) = super::super::impl_state::brush_reach(self.brush_size);
            (x - back, y - back, x + on, y + on)
        };
        match &self.mode {
            EditorMode::Paint(ToolKind::Erase) => Some((brush(), true)),
            EditorMode::Paint(ToolKind::Paint) if self.rect_anchor.is_none() => {
                Some((brush(), false))
            }
            EditorMode::Paint(_) if self.rect_anchor.is_none() && self.line_anchor.is_none() => {
                Some((one, false))
            }
            EditorMode::Inspect | EditorMode::PlaceSpawn(_) => Some((one, false)),
            _ => None,
        }
    }
}
