// movement.rs — weighted movement over the tile grid: how far a unit can
// go on a budget, and the cheapest way there.
//
// Step 9.6-2 (docs/bristlebit-master-plan.md §5.8.6), for the tactics demo.
// `reachable_within`/`get_path` (7.5-6) treat every cell as one step and
// every solid as a wall. A tactics game needs terrain costs (forest 2,
// mountain 3, a river a tank can't cross), enemy units that block, and
// allies a unit can walk through but not stop on.
//
// A plain Dijkstra. Costs are whole numbers, and every tie is broken by a
// fixed order (cost, then row, then column), so two machines always agree
// on the range and the route — Phase 10 depends on that. No floats.
//
// The grid comes in as a closure, `cost(x, y)`: `Some(c)` to enter that
// cell for `c` (at least 1), `None` if it can't be entered at all (outside
// the map, impassable terrain, an enemy). The scripting layer
// (scripting/tactics.rs) builds that closure from tile tags.

use std::cmp::Reverse;
use std::collections::{BTreeMap, BTreeSet, BinaryHeap};

/// The largest movement budget accepted. Far past any unit's move; a bound
/// so a script's budget of 1e9 can't make one query walk the whole world.
pub const MAX_BUDGET: u32 = 1024;
/// The most cells one query settles, whatever the budget.
pub const MAX_CELLS: usize = 65_536;

/// Every cell reachable from `start` within `budget`, with the cheapest
/// cost to reach it and the cell it was reached from (`start` maps to cost
/// 0 and itself). Cells in `pass` can be crossed but are left out of the
/// result (they can't be stopped on); `start` is always included.
pub fn reachable(
    start: (i32, i32),
    budget: u32,
    cost: &dyn Fn(i32, i32) -> Option<u32>,
    pass: &BTreeSet<(i32, i32)>,
) -> BTreeMap<(i32, i32), (u32, (i32, i32))> {
    let all = settle(start, budget.min(MAX_BUDGET), cost);
    all.into_iter().filter(|(cell, _)| *cell == start || !pass.contains(cell)).collect()
}

/// The cheapest route from `start` to `goal` within `budget`, as the cells
/// stepped onto (not `start`, ending at `goal`). Empty if `goal` can't be
/// reached or can't be stopped on (it's in `pass`), or is `start` itself.
pub fn path(
    start: (i32, i32),
    goal: (i32, i32),
    budget: u32,
    cost: &dyn Fn(i32, i32) -> Option<u32>,
    pass: &BTreeSet<(i32, i32)>,
) -> Vec<(i32, i32)> {
    if goal == start || pass.contains(&goal) {
        return Vec::new();
    }
    let all = settle(start, budget.min(MAX_BUDGET), cost);
    if !all.contains_key(&goal) {
        return Vec::new();
    }
    let mut route = vec![goal];
    let mut at = goal;
    while let Some(&(_, from)) = all.get(&at) {
        if from == start {
            break;
        }
        route.push(from);
        at = from;
    }
    route.reverse();
    route
}

/// Dijkstra from `start`: cost and parent for every cell within `budget`.
fn settle(
    start: (i32, i32),
    budget: u32,
    cost: &dyn Fn(i32, i32) -> Option<u32>,
) -> BTreeMap<(i32, i32), (u32, (i32, i32))> {
    let mut best: BTreeMap<(i32, i32), (u32, (i32, i32))> = BTreeMap::new();
    let mut done: BTreeSet<(i32, i32)> = BTreeSet::new();
    // (cost, y, x): the lowest cost first, then the topmost, leftmost cell.
    let mut open = BinaryHeap::new();
    best.insert(start, (0, start));
    open.push(Reverse((0u32, start.1, start.0)));
    while let Some(Reverse((c, y, x))) = open.pop() {
        if !done.insert((x, y)) || done.len() > MAX_CELLS {
            continue;
        }
        // North, east, south, west: a fixed order, so a tie between two
        // equally cheap parents always resolves the same way.
        for (dx, dy) in [(0, -1), (1, 0), (0, 1), (-1, 0)] {
            let (nx, ny) = (x.saturating_add(dx), y.saturating_add(dy));
            if done.contains(&(nx, ny)) {
                continue;
            }
            let Some(step) = cost(nx, ny) else { continue };
            let nc = c.saturating_add(step.max(1));
            if nc > budget {
                continue;
            }
            if best.get(&(nx, ny)).is_none_or(|&(old, _)| nc < old) {
                best.insert((nx, ny), (nc, (x, y)));
                open.push(Reverse((nc, ny, nx)));
            }
        }
    }
    best
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A map from rows of characters: '.' costs 1, 'f' 2, 'm' 3, '#' and
    /// '~' can't be entered; outside the rows can't either.
    fn grid(rows: &'static [&'static str]) -> impl Fn(i32, i32) -> Option<u32> {
        move |x, y| {
            let row = rows.get(usize::try_from(y).ok()?)?;
            match *row.as_bytes().get(usize::try_from(x).ok()?)? {
                b'.' => Some(1),
                b'f' => Some(2),
                b'm' => Some(3),
                _ => None,
            }
        }
    }

    #[test]
    fn costs_add_up_and_the_budget_stops_the_range() {
        let g = grid(&["..f..", "..m..", "....."]);
        let r = reachable((0, 0), 3, &g, &BTreeSet::new());
        assert_eq!(r[&(0, 0)].0, 0);
        assert_eq!(r[&(1, 0)].0, 1);
        assert_eq!(r[&(2, 0)].0, 3, "a forest costs 2");
        assert!(!r.contains_key(&(3, 0)), "4 > budget 3");
        assert_eq!(r[&(1, 2)].0, 3);
        assert!(!r.contains_key(&(2, 1)), "the mountain costs 3 on top of 2");
    }

    #[test]
    fn walls_block_and_a_route_goes_round_them() {
        let g = grid(&[".#.", ".#.", "..."]);
        let p = path((0, 0), (2, 0), 10, &g, &BTreeSet::new());
        assert_eq!(p, vec![(0, 1), (0, 2), (1, 2), (2, 2), (2, 1), (2, 0)]);
        assert!(path((0, 0), (2, 0), 5, &g, &BTreeSet::new()).is_empty(), "6 steps > 5");
    }

    #[test]
    fn allies_can_be_crossed_but_not_stopped_on() {
        let g = grid(&["...."]);
        let ally: BTreeSet<_> = [(1, 0)].into();
        let r = reachable((0, 0), 3, &g, &ally);
        assert!(!r.contains_key(&(1, 0)), "can't end on the ally");
        assert_eq!(r[&(2, 0)].0, 2, "but can walk through it");
        assert!(path((0, 0), (1, 0), 3, &g, &ally).is_empty());
        assert_eq!(path((0, 0), (3, 0), 3, &g, &ally), vec![(1, 0), (2, 0), (3, 0)]);
    }

    #[test]
    fn the_cheaper_route_wins_and_ties_resolve_the_same_way() {
        // Straight through the forest costs 2+1; round the top costs 1+1+1+1.
        let g = grid(&["...", ".f.", "..."]);
        assert_eq!(path((1, 2), (1, 0), 10, &g, &BTreeSet::new()), vec![(1, 1), (1, 0)]);
        // Two equally cheap routes to the far corner: the same one every run.
        let open = grid(&["...", "...", "..."]);
        let first = path((0, 0), (2, 2), 10, &open, &BTreeSet::new());
        for _ in 0..10 {
            assert_eq!(path((0, 0), (2, 2), 10, &open, &BTreeSet::new()), first);
        }
        assert_eq!(first.len(), 4);
    }

    #[test]
    fn the_start_is_always_in_range_and_a_huge_budget_is_bounded() {
        let g = grid(&["#.#"]);
        let r = reachable((1, 0), u32::MAX, &g, &BTreeSet::new());
        assert_eq!(r.len(), 1);
        assert_eq!(r[&(1, 0)], (0, (1, 0)));
    }
}
