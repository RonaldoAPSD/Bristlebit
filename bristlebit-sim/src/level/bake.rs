// level/bake.rs — the ground of a level as one compact grid, and back.
//
// A level is mostly ground, and most of the ground only stands there. A file
// keeps those tiles as one `Tilemap`, and in the game they are one entity (step
// 8-1). The few that cannot be a cell of it (`TileRecord::is_static`) stay a
// list, `LevelData::tiles`.
//
//   - The editor calls `all_tiles` when it opens a level and `bake_tilemap` when
//     it saves one. In between it only knows single tiles.
//   - The game calls `split_static` when the level starts.
//   - old.rs sorts the tiles of an old level into ground and objects.

use super::{LevelData, TileRecord};
use crate::components::{TileDef, Tilemap, TilemapBuilder};

impl TileRecord {
    fn to_cell(&self) -> Cell {
        let def = self.is_static().then(|| TileDef {
            glyph: self.glyph,
            fg: self.fg,
            bg: self.bg,
            solid: self.solid,
            tag: self.tag.clone(),
            collider_layer: self.collider_layer.clone(),
            texture: self.texture.clone(),
            sprite: self.sprite.clone(),
            src: None,
            name: String::new(),
        });
        Cell { layer: self.layer, x: self.x, y: self.y, def }
    }
}

/// A tile on its way into the grid. Without a `def` it is one that cannot be in
/// it, and only its place in the list counts.
pub(super) struct Cell {
    pub layer: u8,
    pub x: i32,
    pub y: i32,
    pub def: Option<TileDef>,
}

impl Cell {
    /// The tile it was, if it can be in the grid.
    pub fn to_tile(&self) -> Option<TileRecord> {
        let def = self.def.clone()?;
        Some(TileRecord {
            x: self.x,
            y: self.y,
            layer: self.layer,
            glyph: def.glyph,
            fg: def.fg,
            bg: def.bg,
            solid: def.solid,
            trigger: false,
            tag: def.tag,
            collider_layer: def.collider_layer,
            texture: def.texture,
            sprite: def.sprite,
            clip: None,
        })
    }
}

/// The cells of a grid, by layer, row and column.
pub(super) fn cells_of(map: &Tilemap) -> Vec<Cell> {
    map.iter_tiles()
        .map(|(layer, x, y, def)| Cell { layer, x, y, def: Some(def.clone()) })
        .collect()
}

/// Puts `cells` in one `Tilemap`. Also returned, in order, are the numbers of
/// those that are not in it: the ones without a `def`, and any the grid refused,
/// such as the second of two in one place (`TilemapBuilder::add`).
pub(super) fn build(cells: &[Cell]) -> (Option<Tilemap>, Vec<usize>) {
    let bounds = cells.iter().filter(|c| c.def.is_some()).fold(
        None,
        |acc: Option<(i32, i32, i32, i32)>, c| {
            Some(match acc {
                None => (c.x, c.y, c.x, c.y),
                Some((x0, y0, x1, y1)) => (x0.min(c.x), y0.min(c.y), x1.max(c.x), y1.max(c.y)),
            })
        },
    );
    let mut builder = bounds.and_then(|(x0, y0, x1, y1)| {
        let w = (x1 as i64 - x0 as i64 + 1).clamp(0, u32::MAX as i64) as u32;
        let h = (y1 as i64 - y0 as i64 + 1).clamp(0, u32::MAX as i64) as u32;
        TilemapBuilder::new((x0, y0), w, h)
    });

    let mut rest = Vec::new();
    for (n, c) in cells.iter().enumerate() {
        let is_in = match (&c.def, &mut builder) {
            (Some(def), Some(builder)) => builder.add(c.layer, c.x, c.y, def.clone()),
            _ => false,
        };
        if !is_in {
            rest.push(n);
        }
    }
    (builder.and_then(TilemapBuilder::finish), rest)
}

impl LevelData {
    /// All the ground as single tiles, sorted by layer, row and column: the
    /// inverse of `bake_tilemap`.
    pub fn all_tiles(&self) -> Vec<TileRecord> {
        let baked = self.tilemap.as_ref().map(cells_of).unwrap_or_default();
        let mut out: Vec<TileRecord> = baked.iter().filter_map(Cell::to_tile).collect();
        out.extend(self.tiles.iter().cloned());
        out.sort_by_key(|t| (t.layer, t.y, t.x));
        out
    }

    /// Moves everything that can be in it into `self.tilemap`. Baking twice is
    /// the same as baking once.
    pub fn bake_tilemap(&mut self) {
        let all = self.all_tiles();
        let cells: Vec<Cell> = all.iter().map(TileRecord::to_cell).collect();
        let (map, rest) = build(&cells);
        self.tiles = rest.into_iter().map(|n| all[n].clone()).collect();
        self.tilemap = map;
    }

    /// What the game starts from: the grid, and the tiles that are not in it. A
    /// level that was not baked, such as one a test made, is baked on the way.
    /// The grid's caches are not built yet, so it needs a `Tilemap::refresh`.
    pub fn split_static(&self) -> (Option<Tilemap>, Vec<TileRecord>) {
        if !self.tiles.iter().any(TileRecord::is_static) {
            return (self.tilemap.clone(), self.tiles.clone());
        }
        // The baked cells first: they win a place that a single tile wants too.
        let mut cells = self.tilemap.as_ref().map(cells_of).unwrap_or_default();
        let baked = cells.len();
        cells.extend(self.tiles.iter().map(TileRecord::to_cell));
        let (map, rest) = build(&cells);
        let tile = |n: usize| match n.checked_sub(baked) {
            Some(n) => Some(self.tiles[n].clone()),
            None => cells[n].to_tile(),
        };
        (map, rest.into_iter().filter_map(tile).collect())
    }
}
