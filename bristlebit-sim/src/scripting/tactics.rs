// scripting/tactics.rs — weighted movement for scripts: `move_range` and
// `move_path`.
//
// Step 9.6-2 (docs/bristlebit-master-plan.md §5.8.6). The search is
// `crate::movement` (a deterministic Dijkstra); this is the script surface,
// which turns a **costs map** and an **options map** into its grid:
//
//   move_range(x, y, budget, costs)           -> [[x, y, cost], ...]
//   move_range(x, y, budget, costs, opts)
//   move_path(x, y, tx, ty, budget, costs)     -> [[x, y], ...]
//   move_path(x, y, tx, ty, budget, costs, opts)
//
// - `costs` maps a tile tag (the level tilemap's `tag_at`, the same tag
//   `get_tile_tag` reads) to what entering that cell costs: a whole number,
//   at least 1. 0, a negative number or anything that isn't a number means
//   it can't be entered. `"*"` is the cost of every tag the map doesn't
//   list; without it, an unlisted tag costs 1 — unless the cell is solid,
//   which then can't be entered (so `#{}` behaves like `reachable_within`).
// - `opts.block`: cells nobody can enter (`[[x, y], ...]` — enemy units).
//   `opts.pass`: cells that can be crossed but not stopped on (allies).
// - `move_range` lists every cell within `budget`, the start included at
//   cost 0, in row-then-column order. `move_path` gives the cheapest route
//   as the cells stepped onto, ending at the target; `[]` if the target
//   can't be reached in budget or stopped on.
//
// Coordinates may be ints or floats (a unit's `get_x`); a float is the
// cell it's in. Reads see the map as it was at the start of the pass, like
// every other read. Units are entities, not tiles, so they never block by
// themselves — the script says which cells are taken, which is also what
// decides friend from foe.

use std::collections::BTreeSet;

use rhai::{Array, Dynamic, Map};

use super::api::ScriptCtx;

/// A whole cell from an int, or the cell a float falls in.
fn cell(d: &Dynamic) -> Option<i32> {
    if let Ok(i) = d.as_int() {
        return i32::try_from(i).ok();
    }
    let f = d.as_float().ok()?.floor();
    (f.is_finite() && f >= i32::MIN as f64 && f <= i32::MAX as f64).then_some(f as i32)
}

/// `[[x, y], ...]` as a set of cells; anything else in it is skipped.
fn cells(d: Option<&Dynamic>) -> BTreeSet<(i32, i32)> {
    let Some(arr) = d.and_then(|d| d.read_lock::<Array>().map(|a| a.clone())) else {
        return BTreeSet::new();
    };
    arr.iter()
        .filter_map(|c| {
            let c = c.read_lock::<Array>()?;
            Some((cell(c.first()?)?, cell(c.get(1)?)?))
        })
        .collect()
}

/// A cost from a costs-map value: `Some(n)` for a whole number of at least
/// 1, `None` (can't enter) for anything else.
fn cost_value(d: &Dynamic) -> Option<u32> {
    let n = d
        .as_int()
        .ok()
        .or_else(|| d.as_float().ok().filter(|f| f.is_finite()).map(|f| f as i64))?;
    (n >= 1).then(|| n.min(u32::MAX as i64) as u32)
}

impl ScriptCtx {
    /// Runs `f` with the grid this query walks: the level tilemap's tags
    /// priced by `costs`, minus `opts.block`.
    fn with_move_grid<R>(
        &mut self,
        costs: &Map,
        opts: &Map,
        f: impl FnOnce(&dyn Fn(i32, i32) -> Option<u32>, &BTreeSet<(i32, i32)>) -> R,
    ) -> R {
        let s = self.inner.borrow();
        let map = s.tilemaps.values().next().cloned();
        let block = cells(opts.get("block"));
        let pass = cells(opts.get("pass"));
        let default = costs.get("*").map(cost_value);
        let grid = |x: i32, y: i32| -> Option<u32> {
            if block.contains(&(x, y)) {
                return None;
            }
            let m = map.as_ref()?;
            m.index(x, y)?;
            match costs.get(m.tag_at(x, y)) {
                Some(v) => cost_value(v),
                None => match default {
                    Some(d) => d,
                    None if m.solid_at(x, y, 0) => None,
                    None => Some(1),
                },
            }
        };
        f(&grid, &pass)
    }

    /// Every cell reachable from (x, y) within `budget`: `[[x, y, cost], ...]`.
    pub fn move_range_opts(
        &mut self,
        x: Dynamic,
        y: Dynamic,
        budget: i64,
        costs: Map,
        opts: Map,
    ) -> Array {
        let (Some(x), Some(y)) = (cell(&x), cell(&y)) else { return Array::new() };
        let budget = budget.clamp(0, crate::movement::MAX_BUDGET as i64) as u32;
        let found = self.with_move_grid(&costs, &opts, |grid, pass| {
            crate::movement::reachable((x, y), budget, grid, pass)
        });
        // Row, then column: the order a reader scans a map in.
        let mut cells: Vec<_> = found.into_iter().map(|((cx, cy), (c, _))| (cy, cx, c)).collect();
        cells.sort_unstable();
        cells
            .into_iter()
            .map(|(cy, cx, c)| {
                Dynamic::from(vec![
                    Dynamic::from(cx as i64),
                    Dynamic::from(cy as i64),
                    Dynamic::from(c as i64),
                ])
            })
            .collect()
    }
    pub fn move_range(&mut self, x: Dynamic, y: Dynamic, budget: i64, costs: Map) -> Array {
        self.move_range_opts(x, y, budget, costs, Map::new())
    }

    /// The cheapest route from (x, y) to (tx, ty) within `budget`.
    #[allow(clippy::too_many_arguments)]
    pub fn move_path_opts(
        &mut self,
        x: Dynamic,
        y: Dynamic,
        tx: Dynamic,
        ty: Dynamic,
        budget: i64,
        costs: Map,
        opts: Map,
    ) -> Array {
        let (Some(x), Some(y), Some(tx), Some(ty)) = (cell(&x), cell(&y), cell(&tx), cell(&ty))
        else {
            return Array::new();
        };
        let budget = budget.clamp(0, crate::movement::MAX_BUDGET as i64) as u32;
        let route = self.with_move_grid(&costs, &opts, |grid, pass| {
            crate::movement::path((x, y), (tx, ty), budget, grid, pass)
        });
        route
            .into_iter()
            .map(|(cx, cy)| Dynamic::from(vec![Dynamic::from(cx as i64), Dynamic::from(cy as i64)]))
            .collect()
    }
    pub fn move_path(
        &mut self,
        x: Dynamic,
        y: Dynamic,
        tx: Dynamic,
        ty: Dynamic,
        budget: i64,
        costs: Map,
    ) -> Array {
        self.move_path_opts(x, y, tx, ty, budget, costs, Map::new())
    }
}

impl ScriptCtx {
    /// Step 9.6-5: the tileset region a cell's tile on `layer` shows, as
    /// `"tileset:region"` (the form `tile_def`'s `sprite` key takes), or
    /// `""` for a glyph tile or an empty cell. What lets a script read a
    /// map painted with imported tileset regions without each palette entry
    /// needing a tag: Ember Front finds the starting units and the
    /// buildings by the regions they're painted with.
    pub fn get_tile_sprite(&mut self, x: Dynamic, y: Dynamic, layer: i64) -> String {
        let (Some(x), Some(y), Ok(layer)) = (cell(&x), cell(&y), u8::try_from(layer)) else {
            return String::new();
        };
        let s = self.inner.borrow();
        s.tilemaps
            .values()
            .find_map(|m| m.get(layer, x, y).and_then(|t| t.sprite.as_ref()))
            .map(|r| format!("{}:{}", r.tileset, r.region))
            .unwrap_or_default()
    }

    /// Step 9.6-4: the level's width in cells, as the level file says.
    pub fn get_level_width(&mut self) -> i64 {
        self.inner.borrow().level_size.0
    }
    /// Step 9.6-4: the level's height in cells.
    pub fn get_level_height(&mut self) -> i64 {
        self.inner.borrow().level_size.1
    }
}

pub(super) fn register(engine: &mut rhai::Engine) {
    engine.register_fn("get_tile_sprite", ScriptCtx::get_tile_sprite); // Step 9.6-5
    engine.register_fn("get_level_width", ScriptCtx::get_level_width);
    engine.register_fn("get_level_height", ScriptCtx::get_level_height);
    engine.register_fn("move_range", ScriptCtx::move_range);
    engine.register_fn("move_range", ScriptCtx::move_range_opts);
    engine.register_fn("move_path", ScriptCtx::move_path);
    engine.register_fn("move_path", ScriptCtx::move_path_opts);
}
