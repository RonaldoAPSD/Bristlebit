// editor/grid.rs — the level the editor works on: `LevelGrid`.
//
// `LevelData` (bristlebit-sim) is a level as it is in a file: the ground baked
// into one grid, and lists. `LevelGrid` is the same level in a shape that is quick
// to change: every tile of the ground by its place, and every object by a number.
// `from_level_data` and `to_level_data` go from one to the other.
//
// Only cells with a tile are in `tiles`, so an empty level has none. Both are
// `BTreeMap`s, never `HashMap`s: they are looped over in a fixed order, so the
// same level is always saved as the same file (D18).
//
// OBJECTS are in the order in which the game makes them (level/object.rs in
// bristlebit-sim), which is the order of their numbers. A new one comes last. An
// object keeps its number while it is moved, renamed and changed, and gets it
// back when undo brings it back. The numbers are only for the open level: they
// are not in the file.

use std::collections::BTreeMap;

use bristlebit_sim::level::{LevelData, ObjectRecord, TileRecord};

/// Which object of an open level.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ObjectId(pub u32);

/// The editor's working copy of a level.
pub struct LevelGrid {
    /// Width of the level in columns of cells.
    pub width: usize,

    /// Height of the level in rows of cells.
    pub height: usize,

    /// The ground, by column, row and layer.
    pub tiles: BTreeMap<(i32, i32, u8), TileRecord>,

    /// Everything that is not ground.
    pub objects: BTreeMap<ObjectId, ObjectRecord>,

    /// The named places, as name, column, row.
    pub spawns: Vec<(String, f32, f32)>,

    /// The level's name, in the title bar and in the file.
    pub name: String,

    /// Where the level's random numbers begin (`LevelData::seed`). Kept as it is,
    /// so that saving a level does not change its luck.
    pub seed: u64,

    /// The names of the collision layers, in their order
    /// (`LevelData::collision_layers`).
    pub collision_layers: Vec<String>,
}

impl LevelGrid {
    /// A level of this size with nothing in it.
    pub fn new(width: usize, height: usize) -> Self {
        LevelGrid {
            width,
            height,
            tiles: BTreeMap::new(),
            objects: BTreeMap::new(),
            spawns: Vec::new(),
            name: "Untitled".to_string(),
            seed: rand::random(),
            collision_layers: bristlebit_sim::level::default_collision_layers(),
        }
    }

    // ── The ground ────────────────────────────────────────────────────────────

    /// Puts a tile at a place. Returns the one that was there, for undo.
    pub fn place(&mut self, x: i32, y: i32, layer: u8, mut tile: TileRecord) -> Option<TileRecord> {
        tile.layer = layer;
        self.tiles.insert((x, y, layer), tile)
    }

    /// Takes the tile at a place away. Returns it, for undo.
    pub fn erase(&mut self, x: i32, y: i32, layer: u8) -> Option<TileRecord> {
        self.tiles.remove(&(x, y, layer))
    }

    /// The tile at a place.
    pub fn get(&self, x: i32, y: i32, layer: u8) -> Option<&TileRecord> {
        self.tiles.get(&(x, y, layer))
    }

    /// Whether a cell is in the level.
    pub fn in_bounds(&self, x: i32, y: i32) -> bool {
        x >= 0 && y >= 0 && (x as usize) < self.width && (y as usize) < self.height
    }

    // ── Objects ───────────────────────────────────────────────────────────────

    /// Puts an object at the end of the list, and returns its number.
    pub fn add_object(&mut self, object: ObjectRecord) -> ObjectId {
        let id = self.next_id();
        self.objects.insert(id, object);
        id
    }

    /// The number that the next new object gets.
    pub fn next_id(&self) -> ObjectId {
        ObjectId(self.objects.keys().next_back().map_or(1, |last| last.0 + 1))
    }

    /// The object in a cell of a layer. There is one at most, except in a level
    /// from before that rule, and then it is the first.
    pub fn object_at(&self, (x, y): (i32, i32), layer: u8) -> Option<ObjectId> {
        self.objects.iter().find(|(_, o)| o.layer == layer && o.cell() == (x, y)).map(|(id, _)| *id)
    }

    /// The object that enters the level for player 1, as in the game
    /// (`LevelData::player`).
    pub fn player(&self) -> Option<ObjectId> {
        let first = |tagged: bool| {
            let mut all = self.objects.iter();
            all.find(|(_, o)| o.driven_by() == Some(0) && (!tagged || o.tag == "player"))
        };
        first(true).or_else(|| first(false)).map(|(id, _)| *id)
    }

    /// `name`, or with a number behind it if another object has it.
    pub fn free_object_name(&self, name: &str) -> String {
        free_name(name, |new| self.objects.values().any(|o| o.name == new))
    }

    // ── The whole level ───────────────────────────────────────────────────────

    /// What would not be in the level any more with another size: tiles, objects
    /// and spawns. What was outside before, as the player of an old level can be,
    /// is not lost by it.
    pub fn outside_of(&self, w: usize, h: usize) -> Outside {
        let gone = |x: i32, y: i32| {
            self.in_bounds(x, y) && !(x < w as i32 && y < h as i32) // both are above 0
        };
        let cell = |x: f32, y: f32| (x.round() as i32, y.round() as i32);
        Outside {
            tiles: self.tiles.keys().filter(|(x, y, _)| gone(*x, *y)).copied().collect(),
            objects: self
                .objects
                .iter()
                .filter(|(_, o)| gone(o.cell().0, o.cell().1))
                .map(|(id, _)| *id)
                .collect(),
            spawns: (0..self.spawns.len())
                .filter(|n| {
                    let (_, x, y) = &self.spawns[*n];
                    let (x, y) = cell(*x, *y);
                    gone(x, y)
                })
                .collect(),
        }
    }

    /// Gives the level another size, without what is outside of it then.
    pub fn resize(&mut self, w: usize, h: usize) {
        let outside = self.outside_of(w, h);
        for at in outside.tiles {
            self.tiles.remove(&at);
        }
        for id in outside.objects {
            self.objects.remove(&id);
        }
        for n in outside.spawns.into_iter().rev() {
            self.spawns.remove(n);
        }
        (self.width, self.height) = (w, h);
    }

    /// The level as it goes in a file and to the game: the ground sorted by layer,
    /// row and column and then baked, and the objects in their order.
    pub fn to_level_data(&self) -> LevelData {
        let mut data = LevelData::empty(self.width, self.height);
        data.name = self.name.clone();
        data.seed = self.seed;
        data.collision_layers = self.collision_layers.clone();
        data.tiles = self.tiles.values().cloned().collect();
        data.tiles.sort_by_key(|t| (t.layer, t.y, t.x));
        data.objects = self.objects.values().cloned().collect();
        // A second one with the same name gets a number, and is not lost.
        for (name, x, y) in &self.spawns {
            data.add_spawn(name, (*x, *y));
        }
        data.bake_tilemap();
        data
    }

    /// The level that a file holds.
    pub fn from_level_data(data: &LevelData) -> Self {
        let mut grid = LevelGrid::new(data.width, data.height);
        grid.name = data.name.clone();
        grid.seed = data.seed;
        grid.collision_layers = data.collision_layers.clone();
        grid.spawns = data.spawns.iter().map(|(name, &(x, y))| (name.clone(), x, y)).collect();
        grid.tiles = data.all_tiles().into_iter().map(|t| ((t.x, t.y, t.layer), t)).collect();
        for object in &data.objects {
            grid.add_object(object.clone());
        }
        grid
    }
}

/// What a smaller level leaves out (`LevelGrid::outside_of`).
#[derive(Default)]
pub struct Outside {
    pub tiles: Vec<(i32, i32, u8)>,
    pub objects: Vec<ObjectId>,
    /// By their place in `spawns`.
    pub spawns: Vec<usize>,
}

/// `name` if it is free, or else with the next number that nobody has: `gate 2`
/// for a second `gate`, and `gate 3`, not `gate 2 2`, for a second `gate 2`.
pub fn free_name(name: &str, taken: impl Fn(&str) -> bool) -> String {
    if !taken(name) {
        return name.to_string();
    }
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let base = name.rsplit_once(' ').filter(|(_, n)| number(n)).map_or(name, |(base, _)| base);
    let mut n = 2;
    loop {
        let new = format!("{base} {n}");
        if !taken(&new) {
            return new;
        }
        n += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::renderer::color::Color;

    /// D18 (7C-6, docs/bristlebit-master-plan.md §5.3): `to_level_data` used
    /// to collect a `HashMap`'s `.values()` directly with no sort at all —
    /// saving the same grid twice (in the same process, in two different
    /// processes, or after any edit that happened to rebuild the map in a
    /// different insertion order) could write tiles in a different order
    /// each time. Placed here in an order that's already sorted by
    /// insertion (so a bug that only sorted correctly by accident would
    /// still be caught by inserting out of order too, below).
    #[test]
    fn to_level_data_sorts_tiles_by_layer_then_y_then_x_regardless_of_insertion_order() {
        let mut grid = LevelGrid::new(10, 10);
        // Insert deliberately out of (layer, y, x) order.
        grid.place(
            5,
            0,
            1,
            TileRecord::new(5, 0, 1, 'e', Color::White, Color::Reset, false, false, ""),
        );
        grid.place(
            0,
            0,
            0,
            TileRecord::new(0, 0, 0, 'a', Color::White, Color::Reset, false, false, ""),
        );
        grid.place(
            1,
            0,
            1,
            TileRecord::new(1, 0, 1, 'c', Color::White, Color::Reset, false, false, ""),
        );
        grid.place(
            0,
            5,
            1,
            TileRecord::new(0, 5, 1, 'd', Color::White, Color::Reset, false, false, ""),
        );
        grid.place(
            9,
            0,
            0,
            TileRecord::new(9, 0, 0, 'b', Color::White, Color::Reset, false, false, ""),
        );

        // Step 8-1: every tile here is static, so after `to_level_data`'s
        // bake they all live in `data.tilemap`, not `data.tiles` —
        // `all_tiles()` is the whole level, in the same (layer, y, x) order.
        let data = grid.to_level_data();
        let glyphs: Vec<char> = data.all_tiles().iter().map(|t| t.glyph).collect();
        assert_eq!(
            glyphs,
            vec!['a', 'b', 'c', 'e', 'd'],
            "expected (layer, y, x) order: (0,0,0)='a' (0,0,9)='b' (1,0,1)='c' (1,0,5)='e' (1,5,0)='d'"
        );
    }

    /// The same grid saved twice (no edits in between) must produce
    /// byte-identical `LevelData` — the actual "Test" this step's own plan
    /// entry names ("open/save floor1.level with no edits -> git diff
    /// empty"), pinned at the `LevelGrid` level rather than needing a real
    /// file on disk.
    #[test]
    fn saving_the_same_grid_twice_produces_identical_tile_order() {
        let mut grid = LevelGrid::new(10, 10);
        grid.place(
            3,
            2,
            1,
            TileRecord::new(3, 2, 1, '#', Color::White, Color::Reset, true, false, ""),
        );
        grid.place(
            1,
            1,
            0,
            TileRecord::new(1, 1, 0, '.', Color::White, Color::Reset, false, false, ""),
        );

        let first = grid.to_level_data();
        let second = grid.to_level_data();
        let positions = |data: &LevelData| {
            data.all_tiles().iter().map(|t| (t.layer, t.y, t.x)).collect::<Vec<_>>()
        };
        assert_eq!(positions(&first), positions(&second));
        // Step 8-1: the baked tilemap itself (palette order, cell values)
        // must be just as deterministic as the tile order.
        assert_eq!(format!("{:?}", first.tilemap), format!("{:?}", second.tilemap));
    }

    /// A second spawn with the same name gets a number and is not lost.
    #[test]
    fn spawns_go_into_the_file_and_back_without_losing_a_duplicate() {
        let mut grid = LevelGrid::new(10, 10);
        grid.spawns = vec![("door".into(), 1.0, 1.0), ("door".into(), 4.0, 4.0)];
        let back = LevelGrid::from_level_data(&grid.to_level_data());
        assert_eq!(back.spawns, [("door".into(), 1.0, 1.0), ("door_2".into(), 4.0, 4.0)]);
    }

    fn object(name: &str, x: f32, y: f32) -> ObjectRecord {
        ObjectRecord { name: name.into(), ..ObjectRecord::new(x, y, 1) }
    }
    fn names(grid: &LevelGrid) -> Vec<&str> {
        grid.objects.values().map(|o| o.name.as_str()).collect()
    }

    /// The order decides who moves first in the game. Tiles are sorted by their
    /// place when a level is saved, and objects never.
    #[test]
    fn objects_keep_their_order_and_stand_on_the_ground_of_their_own_cell() {
        let mut grid = LevelGrid::new(10, 10);
        for (name, x) in [("b", 9.0), ("a", 5.0), ("c", 1.0)] {
            grid.add_object(object(name, x, 9.0 - x));
        }
        let tile = TileRecord::new(5, 4, 1, '.', Color::White, Color::Reset, false, false, "");
        grid.place(5, 4, 1, tile);
        let back = LevelGrid::from_level_data(&grid.to_level_data());
        assert_eq!(names(&back), ["b", "a", "c"]);
        assert_eq!(back.object_at((5, 4), 1), Some(ObjectId(2)));
        assert_eq!(back.get(5, 4, 1).map(|t| t.glyph), Some('.'), "and the ground is there too");
        assert_eq!(back.object_at((5, 4), 0), None, "each layer has its own");
    }

    #[test]
    fn a_smaller_level_leaves_out_what_is_outside_and_nothing_else() {
        let mut grid = LevelGrid::new(10, 10);
        for (name, x) in [("in", 3.0), ("out", 8.0), ("was outside before", 40.0)] {
            grid.add_object(object(name, x, 1.0));
            grid.spawns.push((name.into(), x, 1.0));
        }
        grid.resize(5, 5);
        assert_eq!(names(&grid), ["in", "was outside before"]);
        assert_eq!(grid.spawns.len(), 2);
    }

    #[test]
    fn a_name_that_is_taken_gets_the_next_number() {
        let mut grid = LevelGrid::new(5, 5);
        for name in ["gate", "gate 2", "gate 4", "7"] {
            grid.add_object(object(name, 0.0, 0.0));
        }
        let free = |name: &str| grid.free_object_name(name);
        assert_eq!([free("door"), free("gate"), free("gate 2")], ["door", "gate 3", "gate 3"]);
        assert_eq!(free("7"), "7 2");
    }
}
