// editor/commands.rs — the changes that can be made to a level.
//
// Every edit the user makes to a level is a `Command`: something that can be
// done to the grid (`apply`) and taken back (`reverse`). The lists of what can
// be undone and redone are the level's `History` (documents/history.rs).
//
// Adding a kind of change? Then a level can hold something new that is edited.
// Give the variant both the old and the new value, and `Box` it if it is big:
// a list has room for the biggest variant in every one of its places (R90).

use super::grid::LevelGrid;
use bristlebit_sim::level::old::{PlayerRecord, TileRecord};

/// One cell of a change: x, y, layer, what was there and what is there now.
/// `None` is an empty cell.
pub type Cell = (i32, i32, u8, Option<TileRecord>, Option<TileRecord>);

/// Named spawn points: name, x, y.
type Spawns = Vec<(String, f32, f32)>;

/// One change that can be undone.
#[derive(Debug, Clone)]
pub enum Command {
    /// Tiles placed, replaced and erased: one cell or many, but one step.
    Batch { cells: Vec<Cell> },

    /// Another size. `before_tiles` holds only the tiles the new size cut off.
    /// The spawns are kept whole (R132): resizing drops the named ones left
    /// outside and moves the player's to the edge.
    ResizeLevel {
        before_w: usize,
        before_h: usize,
        before_tiles: Vec<TileRecord>,
        before_spawn: (f32, f32),
        before_extra_spawns: Spawns,
        after_w: usize,
        after_h: usize,
    },

    /// Where the player starts.
    MoveSpawn { before: (f32, f32), after: (f32, f32) },

    /// The player's own values: tag, glyph, script and so on.
    UpdatePlayer { before: Box<PlayerRecord>, after: Box<PlayerRecord> },

    /// The named spawn points.
    UpdateExtraSpawns { before: Spawns, after: Spawns },

    /// The names of the collision layers.
    UpdateCollisionLayers { before: Vec<String>, after: Vec<String> },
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

    /// Makes the change, the first time or again.
    pub fn apply(&self, grid: &mut LevelGrid) {
        match self {
            Command::Batch { cells } => {
                for (x, y, layer, _, after) in cells {
                    set_cell(grid, (*x, *y, *layer), after);
                }
            }
            Command::ResizeLevel { after_w, after_h, .. } => grid.resize(*after_w, *after_h),
            Command::MoveSpawn { after, .. } => grid.spawn_point = *after,
            Command::UpdatePlayer { after, .. } => grid.player = (**after).clone(),
            Command::UpdateExtraSpawns { after, .. } => grid.extra_spawns = after.clone(),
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
            Command::ResizeLevel {
                before_w,
                before_h,
                before_tiles,
                before_spawn,
                before_extra_spawns,
                ..
            } => {
                grid.resize(*before_w, *before_h);
                for t in before_tiles {
                    grid.place(t.x, t.y, t.layer, t.clone());
                }
                grid.spawn_point = *before_spawn;
                grid.extra_spawns = before_extra_spawns.clone();
            }
            Command::MoveSpawn { before, .. } => grid.spawn_point = *before,
            Command::UpdatePlayer { before, .. } => grid.player = (**before).clone(),
            Command::UpdateExtraSpawns { before, .. } => grid.extra_spawns = before.clone(),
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

#[cfg(test)]
mod tests {
    use super::*;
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
}
