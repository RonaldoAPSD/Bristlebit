// editor/impl_render/map_marks.rs — what is drawn over the tiles of the map: the
// grid, the spawns, the selected thing with its name, and the cells the tool
// would change. Lines and names are the UI kit's, so they are equally thin and
// readable at every zoom. As in docs/ui/01-map.png and 10-ascii-map.png.

use bristlebit::kit::style::{BAR, LINE, PAD, ROW};
use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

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
    is_spawn: bool,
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
        let marks = self.map_marks();
        let tool = self.tool_cells(cursor);

        let mut painter = UiPainter::new(painter.surface(), space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "marks", area);
        if self.show_grid && place(0, 0).w >= SMALLEST_CELL {
            let (first, last) = (place(0, 0), place(width - 1, height - 1));
            let (right, bottom) = (last.x + last.w, last.y + last.h);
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
            let color = if mark.is_spawn { style.start } else { style.accent };
            ui.outline(cell, color);
            if mark.name.is_empty() {
                continue; // an empty cell
            }
            let wide = ui.width(&mark.name) + 2.0 * PAD;
            if mark.is_spawn {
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

    /// The spawns, and then what is selected, which lies on top.
    fn map_marks(&self) -> Vec<Mark> {
        let grid = &self.level.grid;
        let cell = |x: f32, y: f32| (x.round() as i32, y.round() as i32);
        let spawns = grid.extra_spawns.iter().map(|(name, x, y)| Mark {
            cell: cell(*x, *y),
            name: format!("Spawn: {name}"),
            is_spawn: true,
        });
        let mut marks: Vec<Mark> = spawns.collect();
        let selected = match self.hierarchy_sel {
            Some(HierarchySelection::Player) => {
                let (x, y) = grid.spawn_point;
                Some((cell(x, y), "Player".to_string()))
            }
            Some(HierarchySelection::Spawn(n)) => {
                grid.extra_spawns.get(n).map(|(name, x, y)| (cell(*x, *y), name.clone()))
            }
            Some(HierarchySelection::Tile { .. }) | None => self
                .selected_pos
                .filter(|_| matches!(self.mode, EditorMode::Inspect))
                .map(|(x, y)| {
                    let tile = grid.get(x, y, self.active_layer);
                    ((x, y), tile.map(|t| self.tile_name(t)).unwrap_or_default())
                }),
        };
        if let Some((cell, name)) = selected {
            marks.push(Mark { cell, name, is_spawn: false });
        }
        marks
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
