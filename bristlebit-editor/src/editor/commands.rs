// editor/commands.rs — the changes that can be made to a level.
//
// Every edit the user makes to a level is a `Command`: something that can be
// done to the grid (`apply`) and taken back (`reverse`). The lists of what can
// be undone and redone are the level's `History` (documents/history.rs).
//
// The ground and the objects have a command each. No change to one can touch the
// other by accident, and what changes both, such as cutting an area, is `Steps`.
//
// Adding a kind of change? Then a level can hold something new that is edited.
// Give the variant both the old and the new value, and `Box` it if it is big:
// a list has room for the biggest variant in every one of its places (R90).

use super::grid::{LevelGrid, ObjectId};
use bristlebit_sim::level::{ObjectRecord, TileRecord};

/// One cell of the ground: x, y, layer, what was there and what is there now.
/// `None` is an empty cell.
pub type Cell = (i32, i32, u8, Option<TileRecord>, Option<TileRecord>);

/// One object: as it was, and as it is now. `None` is one that is not there.
pub type ObjectChange = (ObjectId, Option<ObjectRecord>, Option<ObjectRecord>);

/// Named spawn points: name, x, y.
pub type Spawns = Vec<(String, f32, f32)>;

/// One change that can be undone.
#[derive(Debug, Clone)]
pub enum Command {
    /// Tiles placed, replaced and erased: one cell or many, but one step.
    Batch { cells: Vec<Cell> },

    /// Objects made, changed, moved and taken away.
    Objects(Vec<ObjectChange>),

    /// Several changes that are one step, in this order.
    Steps(Vec<Command>),

    /// Another size. What the new size cut off is kept here (R132).
    ResizeLevel(Box<Resize>),

    /// The named spawn points.
    UpdateSpawns { before: Spawns, after: Spawns },

    /// The names of the collision layers.
    UpdateCollisionLayers { before: Vec<String>, after: Vec<String> },
}

/// A level of another size: the sizes, and what is outside of the new one.
#[derive(Debug, Clone)]
pub struct Resize {
    before: (usize, usize),
    after: (usize, usize),
    tiles: Vec<TileRecord>,
    objects: Vec<(ObjectId, ObjectRecord)>,
    /// All of them, as they were.
    spawns: Spawns,
}

impl Command {
    /// One cell that changed.
    pub fn cell(
        x: i32,
        y: i32,
        layer: u8,
        before: Option<TileRecord>,
        after: Option<TileRecord>,
    ) -> Self {
        Command::Batch { cells: vec![(x, y, layer, before, after)] }
    }

    /// One object that changed.
    pub fn object(id: ObjectId, before: Option<ObjectRecord>, after: Option<ObjectRecord>) -> Self {
        Command::Objects(vec![(id, before, after)])
    }

    /// Several changes as one step. `None` when there are none, and a single one
    /// stays what it is.
    pub fn all(mut steps: Vec<Command>) -> Option<Self> {
        match steps.len() {
            0 | 1 => steps.pop(),
            _ => Some(Command::Steps(steps)),
        }
    }

    /// The smaller or bigger size, and what of `grid` would be outside of it.
    pub fn resize(grid: &LevelGrid, after: (usize, usize)) -> Self {
        let outside = grid.outside_of(after.0, after.1);
        Command::ResizeLevel(Box::new(Resize {
            before: (grid.width, grid.height),
            after,
            tiles: outside.tiles.iter().filter_map(|at| grid.tiles.get(at).cloned()).collect(),
            objects: outside
                .objects
                .iter()
                .filter_map(|id| Some((*id, grid.objects.get(id)?.clone())))
                .collect(),
            spawns: grid.spawns.clone(),
        }))
    }

    /// Makes the change, the first time or again.
    pub fn apply(&self, grid: &mut LevelGrid) {
        match self {
            Command::Batch { cells } => {
                for (x, y, layer, _, after) in cells {
                    set_cell(grid, (*x, *y, *layer), after);
                }
            }
            Command::Objects(changes) => {
                for (id, _, after) in changes {
                    set_object(grid, *id, after);
                }
            }
            Command::Steps(steps) => steps.iter().for_each(|step| step.apply(grid)),
            Command::ResizeLevel(r) => grid.resize(r.after.0, r.after.1),
            Command::UpdateSpawns { after, .. } => grid.spawns = after.clone(),
            Command::UpdateCollisionLayers { after, .. } => grid.collision_layers = after.clone(),
        }
    }

    /// Takes the change back.
    pub fn reverse(&self, grid: &mut LevelGrid) {
        match self {
            Command::Batch { cells } => {
                for (x, y, layer, before, _) in cells {
                    set_cell(grid, (*x, *y, *layer), before);
                }
            }
            Command::Objects(changes) => {
                for (id, before, _) in changes.iter().rev() {
                    set_object(grid, *id, before);
                }
            }
            Command::Steps(steps) => steps.iter().rev().for_each(|step| step.reverse(grid)),
            Command::ResizeLevel(r) => {
                // Only the size, and what `apply` took away. `LevelGrid::resize` would
                // cut off what was outside before, as in some old levels (R228).
                (grid.width, grid.height) = r.before;
                for t in &r.tiles {
                    grid.place(t.x, t.y, t.layer, t.clone());
                }
                grid.objects.extend(r.objects.iter().cloned());
                grid.spawns = r.spawns.clone();
            }
            Command::UpdateSpawns { before, .. } => grid.spawns = before.clone(),
            Command::UpdateCollisionLayers { before, .. } => grid.collision_layers = before.clone(),
        }
    }
}

fn set_cell(grid: &mut LevelGrid, (x, y, layer): (i32, i32, u8), tile: &Option<TileRecord>) {
    match tile {
        Some(tile) => grid.place(x, y, layer, tile.clone()),
        None => grid.erase(x, y, layer),
    };
}

fn set_object(grid: &mut LevelGrid, id: ObjectId, object: &Option<ObjectRecord>) {
    match object {
        Some(object) => grid.objects.insert(id, object.clone()),
        None => grid.objects.remove(&id),
    };
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::renderer::color::Color;
    use std::mem::size_of;

    /// R90: the palette's undo step held two whole palettes inside the enum, and
    /// the player's two whole records, so every painted cell took their room.
    #[test]
    fn r90_no_undo_step_is_much_bigger_than_the_others() {
        // The sizes of the variants that cannot be made smaller by a `Box`
        // without making them slower for nothing: a few lists and numbers.
        let lists_and_numbers = size_of::<Vec<u8>>() * 2 + size_of::<usize>() * 6;
        assert!(size_of::<Command>() <= lists_and_numbers, "{} bytes", size_of::<Command>());
        assert!(size_of::<Command>() < size_of::<TileRecord>(), "smaller than one tile");
    }

    /// An object that comes back has its old number, and so its old turn.
    #[test]
    fn undo_puts_an_object_back_in_its_place_in_the_order() {
        let mut grid = LevelGrid::new(9, 9);
        let ids: Vec<_> =
            (0..3).map(|x| grid.add_object(ObjectRecord::new(x as f32, 0.0, 1))).collect();
        let gone = Command::object(ids[1], grid.objects.get(&ids[1]).cloned(), None);
        gone.apply(&mut grid);
        let xs = |g: &LevelGrid| g.objects.values().map(|o| o.x).collect::<Vec<_>>();
        assert_eq!(xs(&grid), [0.0, 2.0]);
        gone.reverse(&mut grid);
        assert_eq!(xs(&grid), [0.0, 1.0, 2.0]);
    }

    /// R228: tiles, objects and spawns that are outside before, after or both.
    #[test]
    fn r228_a_resize_and_its_undo_lose_nothing() {
        let everything = |g: &LevelGrid| {
            (g.width, g.height, g.tiles.clone(), g.objects.clone(), g.spawns.clone())
        };
        for after in [(20, 20), (5, 5), (20, 5), (5, 20), (11, 10)] {
            let mut grid = LevelGrid::new(10, 10);
            for (x, y) in [(1, 1), (8, 8), (1, 8), (8, 1), (14, 1), (1, 14), (14, 14), (-3, 2)] {
                let tile =
                    TileRecord::new(x, y, 1, '.', Color::White, Color::Reset, false, false, "");
                grid.place(x, y, 1, tile);
                grid.add_object(ObjectRecord::new(x as f32, y as f32, 1));
                grid.spawns.push((format!("{x} {y}"), x as f32, y as f32));
            }
            let before = everything(&grid);
            let resize = Command::resize(&grid, after);
            resize.apply(&mut grid);
            let resized = everything(&grid);
            for _ in 0..2 {
                resize.reverse(&mut grid);
                assert_eq!(everything(&grid), before, "undo of {after:?}");
                resize.apply(&mut grid);
                assert_eq!(everything(&grid), resized, "redo of {after:?}");
            }
        }
    }

    #[test]
    fn steps_are_taken_back_in_the_opposite_order() {
        let mut grid = LevelGrid::new(9, 9);
        let (a, b) = (ObjectRecord::new(1.0, 1.0, 1), ObjectRecord::new(2.0, 2.0, 1));
        let id = grid.next_id();
        let steps = Command::all(vec![
            Command::object(id, None, Some(a.clone())),
            Command::object(id, Some(a), Some(b)),
        ])
        .unwrap();
        steps.apply(&mut grid);
        assert_eq!(grid.objects[&id].x, 2.0);
        steps.reverse(&mut grid);
        assert!(grid.objects.is_empty());
        assert!(Command::all(Vec::new()).is_none());
    }
}
