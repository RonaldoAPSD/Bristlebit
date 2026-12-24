// editor/graph_layout.rs — how big a node of the graph is, where its ports are,
// and how a wire runs. Pure: no drawing, no `EditorState`. Drawing and clicking
// both ask this, so they cannot disagree. In the UI kit's units, so the graph has
// the size of the rest of the editor (R79).
//
// ── OLD GRAPHS ────────────────────────────────────────────────────────────────
//
// The level file keeps a node's place in CELLS, from when the graph was drawn in
// letters of 8 by 16. It still does, or the format would change. What a cell is on
// the screen is decided here, and chosen so that nothing had to move:
//
//   A node was at least 20 cells wide, and 2 cells higher than it has ports on its
//   fuller side. The new one is 174 units wide and 40 + 24 for each row, and never
//   has more rows than that side had ports. With cells of 10 by 24 it always fits
//   in the place the old one took. So two that did not touch still do not.
//
// `a_node_fits_where_the_old_one_was` checks that for every kind there is.

use bristlebit_sim::graph::{
    ports_for, split_ports, Node, NodeGraph, NodeId, NodeKind, PortDir, PortKind, PortSpec,
};
use bristlebit_sim::math::Rect;

use super::graph_nodes::{entry_of, value_of};

/// One cell of the level file, on the screen.
pub const CELL: (f32, f32) = (10.0, 24.0);
/// A node, as measured in docs/ui/03-node-graph.png: how wide it is, how high its
/// title is with the line above it, one row, and what is left over and under them.
pub const NODE_W: f32 = 174.0;
pub const TITLE_H: f32 = 28.0;
pub const LINE_H: f32 = 24.0;
const ABOVE: f32 = 5.0;
const BELOW: f32 = 7.0;
/// The middle of the title and of a row, where the wires go in and out.
const TITLE_MIDDLE: f32 = 13.0;
const ROW_MIDDLE: f32 = 48.0;
/// How far from the middle of a port a press still counts as on it.
const PORT_REACH: (f32, f32) = (12.0, 12.0);
/// How far a wire goes straight out of a port before it turns.
const STUB: f32 = 12.0;
/// How far from a node a wire passes that goes round it.
const ROUND: f32 = 14.0;

/// One port: its number, as wires store it, and where it is in its node.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Port {
    pub n: usize,
    pub dir: PortDir,
    pub kind: PortKind,
    pub x: f32,
    pub y: f32,
    /// Its name and the row that stands in. A port in the title has neither.
    pub label: Option<(&'static str, usize)>,
}

/// A node as it is drawn.
#[derive(Clone, Debug)]
pub struct Shape {
    pub title: String,
    pub ports: Vec<Port>,
    /// What was typed into it, which stands in the first row.
    pub value: Option<String>,
    pub rows: usize,
}

impl Shape {
    pub fn high(&self) -> f32 {
        TITLE_H + ABOVE + LINE_H * self.rows as f32 + BELOW
    }

    pub fn of(kind: &NodeKind) -> Shape {
        let specs = ports_for(kind);
        let (ins, outs) = split_ports(&specs);
        let is_exec = |p: &PortSpec| p.kind == PortKind::Exec;
        // The one that is done next goes in and out at the title. With several to
        // choose from each has a row, as the answers in the picture.
        let one_out = outs.iter().filter(|(_, p)| is_exec(p)).count() == 1;
        let value = shown_value(kind);
        let left = ins.iter().filter(|(_, p)| !is_exec(p)).count();
        let right = outs.iter().filter(|(_, p)| !(is_exec(p) && one_out)).count();
        let most = ins.len().max(outs.len()).max(1);
        // The value has a row to itself, unless the node would get higher than it
        // used to be. Then it stands beside the only port, whose name says less.
        let shares = value.is_some() && 1 + left.max(right) > most;
        let first = usize::from(value.is_some() && !shares);
        let mut ports = Vec::new();
        for (side, x) in [(&ins, 0.0), (&outs, NODE_W)] {
            let mut row = first;
            for (n, spec) in side.iter() {
                let (dir, kind) = (spec.dir, spec.kind);
                if is_exec(spec) && (dir == PortDir::In || one_out) {
                    ports.push(Port { n: *n, dir, kind, x, y: TITLE_MIDDLE, label: None });
                    continue;
                }
                let y = ROW_MIDDLE + LINE_H * row as f32;
                let label = (!shares).then_some((spec.label, row));
                ports.push(Port { n: *n, dir, kind, x, y, label });
                row += 1;
            }
        }
        let rows = first + left.max(right);
        Shape { title: title_of(kind), ports, value, rows }
    }

    pub fn port(&self, n: usize) -> Option<&Port> {
        self.ports.iter().find(|p| p.n == n)
    }
}

/// The name of a kind of node, without what was typed into it. Math and Compare
/// have their sign, because that is what they do.
pub fn title_of(kind: &NodeKind) -> String {
    match kind {
        NodeKind::MathOp { op } => format!("Math {}", op.as_str()),
        NodeKind::CompareFloat { op } => format!("Compare {}", op.as_str()),
        _ => entry_of(kind).map_or_else(|| kind.title(), |(_, name)| name.to_string()),
    }
}

/// What stands in the first row of a node: what was typed into it. The sign of Math
/// and Compare is in the title, and of a Sequence the outputs are there to be seen.
fn shown_value(kind: &NodeKind) -> Option<String> {
    use NodeKind::{CompareFloat, MathOp, Sequence};
    if matches!(kind, MathOp { .. } | CompareFloat { .. } | Sequence { .. }) {
        return None;
    }
    value_of(kind).map(|(_, text)| text)
}

// ── Places ────────────────────────────────────────────────────────────────────

/// Where a node is, in a graph whose point `view` is at (0, 0).
pub fn place_of(node: &Node, view: (f32, f32)) -> Rect {
    let (x, y) = (node.x as f32 * CELL.0 - view.0, node.y as f32 * CELL.1 - view.1);
    Rect::new(x, y, NODE_W, Shape::of(&node.kind).high())
}

/// The cell whose corner is nearest to a point of the graph.
pub fn cell_at(x: f32, y: f32) -> (i32, i32) {
    ((x / CELL.0).round() as i32, (y / CELL.1).round() as i32)
}

/// Where the view begins so that the whole graph starts in the upper left corner.
/// An old graph can have nodes left of nothing, which were out of sight.
pub fn view_of(graph: &NodeGraph) -> (f32, f32) {
    let left = graph.nodes.iter().map(|n| n.x).min().unwrap_or(0) as f32;
    let top = graph.nodes.iter().map(|n| n.y).min().unwrap_or(0) as f32;
    (left * CELL.0 - 12.0, top * CELL.1 - 24.0)
}

/// Where a port is.
pub fn port_place(node: &Node, port: usize, view: (f32, f32)) -> Option<(f32, f32)> {
    let at = place_of(node, view);
    let shape = Shape::of(&node.kind);
    shape.port(port).map(|p| (at.x + p.x, at.y + p.y))
}

/// The port under a point: its node, its number and its direction. The nearest, if
/// two nodes stand close together.
pub fn port_at(graph: &NodeGraph, view: (f32, f32), x: f32, y: f32) -> Option<(NodeId, Port)> {
    let mut best: Option<(f32, NodeId, Port)> = None;
    for node in &graph.nodes {
        let at = place_of(node, view);
        for port in Shape::of(&node.kind).ports {
            let (dx, dy) = ((at.x + port.x - x).abs(), (at.y + port.y - y).abs());
            let far = dx + dy;
            let is_on = dx <= PORT_REACH.0 && dy <= PORT_REACH.1;
            if is_on && best.as_ref().is_none_or(|(b, _, _)| far < *b) {
                best = Some((far, node.id, port));
            }
        }
    }
    best.map(|(_, id, port)| (id, port))
}

/// The node under a point, the one on top if there are several.
pub fn node_at(graph: &NodeGraph, view: (f32, f32), x: f32, y: f32) -> Option<NodeId> {
    let is_on = |n: &&Node| {
        let r = place_of(n, view);
        x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
    };
    graph.nodes.iter().rev().find(is_on).map(|n| n.id)
}

/// The cell nearest to `(x, y)`, down from there, where a node of this kind lies on
/// no other.
pub fn free_cell(graph: &NodeGraph, kind: &NodeKind, (x, y): (i32, i32)) -> (i32, i32) {
    let high = Shape::of(kind).high();
    let is_free = |y: i32| {
        let (left, top) = (x as f32 * CELL.0, y as f32 * CELL.1);
        graph.nodes.iter().all(|n| {
            let r = place_of(n, (0.0, 0.0));
            left >= r.x + r.w || left + NODE_W <= r.x || top >= r.y + r.h || top + high <= r.y
        })
    };
    // There is always one: below everything.
    (y..y.saturating_add(10_000)).find(|y| is_free(*y)).map_or((x, y), |y| (x, y))
}

/// The corners of a wire from an output to an input. To the right it goes straight
/// there, with its bend in front of the input. To the left it goes round, over or
/// under the node it goes to, which is `target` high: its top and its bottom.
pub fn wire(from: (f32, f32), to: (f32, f32), target: (f32, f32), n: usize) -> Vec<(f32, f32)> {
    // Wires that run side by side do not lie on each other.
    let aside = (n % 3) as f32 * 4.0;
    if to.0 >= from.0 + 2.0 * STUB {
        if (from.1 - to.1).abs() < 1.0 {
            return vec![from, to];
        }
        let x = to.0 - STUB - aside;
        let x = x.max(from.0 + STUB);
        return vec![from, (x, from.1), (x, to.1), to];
    }
    let (out, back) = (from.0 + STUB + aside, to.0 - STUB - aside);
    let between = if to.1 >= from.1 { target.0 - ROUND - aside } else { target.1 + ROUND + aside };
    vec![from, (out, from.1), (out, between), (back, between), (back, to.1), to]
}

/// Whether a wire goes to or from a node.
pub fn has_wires(graph: &NodeGraph, node: NodeId) -> bool {
    graph.edges.iter().any(|e| e.from_node == node || e.to_node == node)
}

#[cfg(test)]
mod tests {
    use super::super::graph_nodes::{make, NODES};
    use super::*;

    fn kinds() -> impl Iterator<Item = NodeKind> {
        let more = [2, 5, 8].map(|outputs| NodeKind::Sequence { outputs });
        NODES.iter().filter_map(|(_, key, _)| make(key)).chain(more)
    }

    /// How many cells a node took before step 1-17: at least 20 wide, and a title, a
    /// row for each port on its fuller side but two at least, and a line under them.
    fn old_size(kind: &NodeKind) -> (f32, f32) {
        let ports = ports_for(kind);
        let (ins, outs) = split_ports(&ports);
        let wide = (kind.title().chars().count() + 4).max(20);
        (wide as f32, ((1 + ins.len().max(outs.len())).max(2) + 1) as f32)
    }

    /// The promise in this file's header: graphs made before can be read, and
    /// nothing had to be moved for it.
    #[test]
    fn a_node_fits_where_the_old_one_was() {
        for kind in kinds() {
            let (wide, high) = old_size(&kind);
            let shape = Shape::of(&kind);
            assert!(NODE_W <= wide * CELL.0, "{kind:?}");
            assert!(
                shape.high() <= high * CELL.1,
                "{kind:?}: {} of {}",
                shape.high(),
                high * CELL.1
            );
        }
    }

    #[test]
    fn every_port_has_a_place_of_its_own_in_its_node() {
        for kind in kinds() {
            let shape = Shape::of(&kind);
            let mut places: Vec<(f32, f32)> = Vec::new();
            for (n, spec) in ports_for(&kind).iter().enumerate() {
                let port = shape.port(n).unwrap_or_else(|| panic!("{kind:?} has no port {n}"));
                assert_eq!((port.dir, port.kind), (spec.dir, spec.kind), "{kind:?}");
                assert!(port.y > 0.0 && port.y < shape.high(), "{kind:?} {n}");
                assert!(!places.contains(&(port.x, port.y)), "{kind:?}: two in one place");
                places.push((port.x, port.y));
            }
        }
    }

    #[test]
    fn a_new_node_covers_no_other() {
        let mut graph = NodeGraph::default();
        for _ in 0..5 {
            let kind = NodeKind::Spawn;
            let (x, y) = free_cell(&graph, &kind, (3, 3));
            graph.add_node(kind, x, y);
        }
        let places: Vec<Rect> = graph.nodes.iter().map(|n| place_of(n, (0.0, 0.0))).collect();
        for (n, a) in places.iter().enumerate() {
            for b in &places[n + 1..] {
                assert!(a.y + a.h <= b.y || b.y + b.h <= a.y, "{a:?} and {b:?}");
            }
        }
    }

    #[test]
    fn a_wire_begins_and_ends_at_its_ports() {
        let from = (100.0, 100.0);
        for to in [(300.0, 100.0), (300.0, 200.0), (50.0, 200.0), (50.0, 20.0), (110.0, 90.0)] {
            for n in 0..4 {
                let target = (to.1 - 13.0, to.1 + 60.0);
                let line = wire(from, to, target, n);
                let goes_back = to.0 < from.0 + 2.0 * STUB;
                for (a, b) in line.windows(2).map(|p| (p[0], p[1])).filter(|_| goes_back) {
                    // Only the ends touch the node.
                    let is_level = a.1 == b.1 && a.0.min(b.0) < to.0 - STUB && b != to;
                    let is_behind = a.1 > target.0 && a.1 < target.1 && a.0.max(b.0) > to.0;
                    assert!(!(is_level && is_behind && a != from), "{line:?} goes behind it");
                }
                assert_eq!((line[0], *line.last().unwrap()), (from, to));
                for pair in line.windows(2) {
                    let (a, b) = (pair[0], pair[1]);
                    assert!(a.0 == b.0 || (a.1 - b.1).abs() < 1.0, "{line:?} goes askew");
                }
                assert!(line[1].0 >= from.0, "out to the right: {line:?}");
                assert!(line[line.len() - 2].0 <= to.0, "in from the left: {line:?}");
            }
        }
    }

    /// A damaged file can hold any numbers.
    #[test]
    fn places_far_away_do_not_break_anything() {
        let mut graph = NodeGraph::default();
        graph.add_node(NodeKind::Log, i32::MAX, i32::MIN);
        graph.add_node(NodeKind::Log, i32::MIN, i32::MAX);
        let view = view_of(&graph);
        assert!(view.0.is_finite() && view.1.is_finite());
        assert_eq!(node_at(&graph, (0.0, 0.0), 5.0, 5.0), None);
        free_cell(&graph, &NodeKind::Log, cell_at(f32::MAX, f32::MAX));
    }
}
