// editor/impl_state/area.rs — copying, cutting and pasting an area of the map: the
// ground of the layer in use, and the objects on it.
//
// What was cut comes back as it was. What was copied is a second one, so a second
// name, player or camera is not taken along (`settle_in` in objects.rs).

use bristlebit_sim::level::{layer_order, ObjectRecord, TileRecord};

use super::super::commands::Command;
use super::super::layers::layer_name;
use super::super::ui::transform_offset;
use super::super::EditorState;

/// An area that was copied. The numbers are the column and row in it.
#[derive(Default)]
pub struct Clipboard {
    pub tiles: Vec<(i32, i32, TileRecord)>,
    pub objects: Vec<(i32, i32, ObjectRecord)>,
}

impl Clipboard {
    pub fn is_empty(&self) -> bool {
        self.tiles.is_empty() && self.objects.is_empty()
    }
    /// The last column and the last row that have something in them.
    pub fn reach(&self) -> (i32, i32) {
        let tiles = self.tiles.iter().map(|(x, y, _)| (*x, *y));
        tiles
            .chain(self.objects.iter().map(|(x, y, _)| (*x, *y)))
            .fold((0, 0), |(a, b), (x, y)| (a.max(x), b.max(y)))
    }
}

/// The corners of an area, the upper left one first.
fn corners(a: (i32, i32), b: (i32, i32)) -> ((i32, i32), (i32, i32)) {
    ((a.0.min(b.0), a.1.min(b.1)), (a.0.max(b.0), a.1.max(b.1)))
}

impl EditorState {
    pub(in crate::editor) fn copy_selection(&mut self, a: (i32, i32), b: (i32, i32)) {
        let ((x0, y0), (x1, y1)) = corners(a, b);
        self.paste_flip_x = false;
        self.paste_flip_y = false;
        self.paste_rotate = 0;
        let (grid, layer) = (&self.level.grid, self.active_layer);
        let cells = (y0..=y1).flat_map(|y| (x0..=x1).map(move |x| (x, y)));
        let tiles = cells
            .filter_map(|(x, y)| grid.get(x, y, layer).map(|tile| (x - x0, y - y0, tile.clone())));
        let inside = |(x, y): (i32, i32)| x >= x0 && x <= x1 && y >= y0 && y <= y1;
        let objects = grid.objects.values().filter(|o| o.layer == layer && inside(o.cell()));
        self.clipboard = Clipboard {
            tiles: tiles.collect(),
            objects: objects.map(|o| (o.cell().0 - x0, o.cell().1 - y0, o.clone())).collect(),
        };
        self.say(match self.clipboard.is_empty() {
            // Often the wrong layer is in use, and nothing else shows it.
            true => format!("There is nothing to copy here on {}.", layer_name(layer)),
            false => format!("Copied: {} x {} cells. V pastes.", x1 - x0 + 1, y1 - y0 + 1),
        });
    }

    pub(in crate::editor) fn cut_selection(&mut self, a: (i32, i32), b: (i32, i32)) {
        self.copy_selection(a, b);
        if !self.may_change_layer() {
            return;
        }
        let ((x0, y0), _) = corners(a, b);
        let (grid, layer) = (&self.level.grid, self.active_layer);
        let gone = |(x, y, tile): &(i32, i32, TileRecord)| {
            (x + x0, y + y0, layer, Some(tile.clone()), None)
        };
        let cells: Vec<_> = self.clipboard.tiles.iter().map(gone).collect();
        let is_cut = |o: &ObjectRecord| {
            o.layer == layer && self.clipboard.objects.iter().any(|(.., cut)| cut == o)
        };
        let cut: Vec<_> = grid
            .objects
            .iter()
            .filter(|(_, o)| is_cut(o))
            .map(|(id, o)| (*id, Some(o.clone()), None))
            .collect();
        self.change_both(cells, cut);
    }

    /// Changes ground and objects as one step to undo.
    fn change_both(
        &mut self,
        cells: Vec<super::super::commands::Cell>,
        objects: Vec<super::super::commands::ObjectChange>,
    ) {
        let mut steps = Vec::new();
        if !cells.is_empty() {
            steps.push(Command::Batch { cells });
        }
        if !objects.is_empty() {
            steps.push(Command::Objects(objects));
        }
        if let Some(change) = Command::all(steps) {
            self.level.change(change);
        }
    }

    /// Puts what was copied down, its upper left corner in `corner`. An object
    /// that is there already stays, and the one that wanted its cell is left out.
    pub(in crate::editor) fn stamp_paste(&mut self, corner: (i32, i32)) {
        if !self.may_change_layer() {
            return;
        }
        let clipboard = std::mem::take(&mut self.clipboard);
        let (max_dx, max_dy) = clipboard.reach();
        let place = |dx, dy| {
            let (flip_x, flip_y) = (self.paste_flip_x, self.paste_flip_y);
            let turned =
                transform_offset(dx, dy, max_dx, max_dy, flip_x, flip_y, self.paste_rotate);
            let (x, y) = (corner.0 + turned.0, corner.1 + turned.1);
            self.level.grid.in_bounds(x, y).then_some((x, y))
        };
        let layer = self.active_layer;
        let grid = &self.level.grid;
        let mut cells = Vec::new();
        for (dx, dy, tile) in &clipboard.tiles {
            if let Some((x, y)) = place(*dx, *dy) {
                let tile = TileRecord { x, y, layer, ..tile.clone() };
                cells.push((x, y, layer, grid.get(x, y, layer).cloned(), Some(tile)));
            }
        }
        let mut pasted: Vec<ObjectRecord> = Vec::new();
        let (mut left_out, mut news) = (0, None);
        for (dx, dy, object) in &clipboard.objects {
            let Some(cell) = place(*dx, *dy) else { continue };
            if grid.object_at(cell, layer).is_some() || pasted.iter().any(|o| o.cell() == cell) {
                left_out += 1;
                continue;
            }
            let mut object = object.clone();
            (object.x, object.y) = (cell.0 as f32, cell.1 as f32);
            // On another layer it is as far in front of the ground as before.
            let by = layer_order(layer) - layer_order(object.layer);
            object.draw_order = object.draw_order.map(|order| order + by);
            object.layer = layer;
            news = self.settle_in(&mut object, &pasted).or(news);
            pasted.push(object);
        }
        let first = grid.next_id().0;
        let objects = pasted.into_iter().zip(first..);
        let objects =
            objects.map(|(o, n)| (super::super::grid::ObjectId(n), None, Some(o))).collect();
        self.clipboard = clipboard;
        self.change_both(cells, objects);
        if left_out > 0 {
            news = Some(match left_out {
                1 => "One object was left out: its cell has one already.".to_string(),
                n => format!("{n} objects were left out: their cells have one already."),
            });
        }
        news.into_iter().for_each(|news| self.say(news));
    }
}
