// editor/graph_page.rs — the page of the node graph: which graph it shows, what is
// selected in it, and every change to it. How big a node is and where a wire runs
// is in graph_layout.rs; the drawing in impl_render/graph_page.rs; the keys and the
// mouse in input/graph.rs.
//
// ── WHOSE GRAPH ───────────────────────────────────────────────────────────────
//
// A graph is a part of its tile, and has no file and no undo of its own. The page
// belongs to ONE tile in ONE level (`GraphAt`). When that is gone, because the
// level was read again from its file or another one is in front, there is nothing to
// show any more: the page goes back to the map and says why (`check_graph`).
//
// Undo here takes back a step of the level only if that step changed this graph and
// nothing else. Any other step is about something that is not on the screen, so it
// changes nothing and says so (R177).

use std::collections::BTreeSet;

use bristlebit_sim::graph::{Edge, Node, NodeGraph, NodeId, NodeKind};
use bristlebit_sim::level::old::TileRecord;
use bristlebit_sim::math::Rect;

use super::commands::Command;
use super::graph_layout::{
    cell_at, free_cell, place_of, port_place, title_of, view_of, CELL, NODE_W,
};
use super::graph_nodes::{make, set_value};
use super::pages::PageId;
use super::ui::{HierarchySelection, ToolKind};
use super::{EditorMode, EditorState};

/// The tile whose graph is shown.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct GraphAt {
    /// The level's number in `EditorState::level`.
    pub level: u32,
    pub x: i32,
    pub y: i32,
    pub layer: u8,
}

/// A node that follows the mouse. The whole way is one step to undo.
pub struct Drag {
    pub node: NodeId,
    /// Where in the node it is held.
    pub held: (f32, f32),
    /// The tile as it was before.
    before: TileRecord,
}

#[derive(Default)]
pub struct GraphPage {
    pub at: Option<GraphAt>,
    /// How often that level had been read again from its file.
    reads: u32,
    /// The point of the graph in the upper left corner, in the kit's units.
    pub view: (f32, f32),
    pub selected: Option<NodeId>,
    /// The output a wire is being drawn from, and where the mouse was pressed on it.
    pub connecting: Option<(NodeId, usize)>,
    pub pressed_at: Option<(f32, f32)>,
    pub drag: Option<Drag>,
    /// Why the last wire could not be drawn. Until the next click.
    pub notice: Option<&'static str>,
    pub clipboard: Option<Node>,
    /// What is looked for in the list of nodes, and the groups that are folded.
    pub find: String,
    pub folded: BTreeSet<&'static str>,
}

impl EditorState {
    /// The tile the page is about.
    fn graph_tile(&self) -> Option<&TileRecord> {
        let at = self.graph_page.at.filter(|at| self.level.front() == Some(at.level))?;
        self.level.grid.get(at.x, at.y, at.layer)
    }
    /// The graph on the page.
    pub(super) fn graph(&self) -> Option<&NodeGraph> {
        self.graph_tile()?.graph.as_ref()
    }
    /// What its tile is called.
    pub(super) fn graph_name(&self) -> String {
        self.graph_tile().map(|t| self.tile_name(t)).unwrap_or_default()
    }

    /// Opens the graph of a tile, making an empty one if it has none. One that is
    /// there is only looked at: nothing in it moves, and the level has no change.
    pub(super) fn open_graph(&mut self, gx: i32, gy: i32) {
        let layer = self.active_layer;
        let has_one = self.level.grid.get(gx, gy, layer).is_some_and(|t| t.graph.is_some());
        if !self.may_change_layer() {
            return;
        }
        if !has_one {
            self.edit_tile(gx, gy, |t| {
                t.graph.get_or_insert_with(Default::default);
            });
        }
        let Some(level) = self.level.front() else { return };
        self.show_graph_at(GraphAt { level, x: gx, y: gy, layer });
    }

    fn show_graph_at(&mut self, at: GraphAt) {
        let is_other = self.graph_page.at != Some(at);
        self.graph_page.at = Some(at);
        self.graph_page.reads = self.level.reads;
        self.mode = EditorMode::Graph;
        if is_other {
            self.stop_wire();
            self.graph_page.selected = None;
            self.graph_page.view = self.graph().map(view_of).unwrap_or_default();
        }
        self.forget_gone_nodes();
    }

    /// Whether the Graph tab leads back to the graph that was shown last. From another
    /// page it does, as the Script tab does to its script. On the map the tab is
    /// about the tile that is selected.
    pub(super) fn can_go_back_to_graph(&self) -> bool {
        self.page != PageId::Map && self.graph().is_some()
    }
    pub(super) fn go_back_to_graph(&mut self) {
        let Some(at) = self.graph_page.at else { return };
        let before = std::mem::replace(&mut self.active_layer, at.layer);
        if self.may_change_layer() {
            self.show_graph_at(at);
        } else {
            self.active_layer = before;
        }
    }

    /// A line of the Hierarchy was clicked on this page: its graph, if it has one.
    /// None is made: that would change the level.
    pub(super) fn show_graph_of(&mut self, what: HierarchySelection) {
        let HierarchySelection::Tile { x, y, layer } = what else {
            return self.say("Only a tile can have a graph.");
        };
        let Some(tile) = self.level.grid.get(x, y, layer) else { return };
        if tile.graph.is_none() {
            let name = self.tile_name(tile);
            return self.say(format!("{name} has no graph. Its Inspector on the map makes one."));
        }
        self.enter_typed_text();
        self.end_node_drag();
        let before = std::mem::replace(&mut self.active_layer, layer);
        if !self.may_change_layer() {
            self.active_layer = before;
            return;
        }
        self.inspected_pos = Some((x, y));
        self.selected_pos = Some((x, y));
        if let Some(level) = self.level.front() {
            self.show_graph_at(GraphAt { level, x, y, layer });
        }
    }

    /// The line of the Hierarchy that is marked on this page.
    pub(super) fn graph_in_hierarchy(&self) -> Option<HierarchySelection> {
        let GraphAt { x, y, layer, .. } = self.graph_page.at?;
        Some(HierarchySelection::Tile { x, y, layer })
    }

    /// Goes to the map when the graph on the page is gone, and says why. After every
    /// step.
    pub(super) fn check_graph(&mut self) {
        if !matches!(self.mode, EditorMode::Graph) {
            return;
        }
        if self.graph().is_some() {
            self.graph_page.reads = self.level.reads;
            return self.forget_gone_nodes();
        }
        let Some(at) = self.graph_page.at.take() else { return self.leave_page() };
        let place = format!("({},{})", at.x, at.y);
        let what = match self.level.grid.get(at.x, at.y, at.layer) {
            Some(tile) => format!("{} at {place} has no graph there", self.tile_name(tile)),
            None => format!("the tile at {place} is not there"),
        };
        let news = if self.level.front() != Some(at.level) {
            "Another level is open now, so its graph is closed.".to_string()
        } else if self.level.reads != self.graph_page.reads {
            format!("The level was read again from its file, and {what}.")
        } else {
            format!("The graph is closed: {what} any more.")
        };
        self.graph_page.drag = None;
        self.stop_wire();
        self.graph_page.selected = None;
        self.kit.blur();
        self.typing = None;
        self.mode = EditorMode::Paint(ToolKind::Paint);
        self.ignore_drag = true;
        self.console_log.push(bristlebit_sim::scripting::LogEntry::warn(news.clone()));
        self.say(news);
    }

    /// The page is about to be left. What was half done is done.
    pub(super) fn leave_graph(&mut self) {
        self.end_node_drag();
        self.stop_wire();
    }

    /// Which tile the page is about.
    pub fn graph_at(&self) -> Option<GraphAt> {
        self.graph_page.at
    }
    /// The node that is selected.
    pub fn graph_selected(&self) -> Option<NodeId> {
        self.graph_page.selected
    }
    /// Where a node is on the screen, in logical pixels, for a test that clicks it.
    pub fn graph_node_place(&self, id: NodeId) -> Option<Rect> {
        let r = place_of(self.graph()?.get(id)?, self.graph_page.view);
        let (area, k) = (self.graph_area(), self.kit_pixels());
        Some(Rect::new((area.x + r.x) * k, (area.y + r.y) * k, r.w * k, r.h * k))
    }
    /// The same for the middle of a port.
    pub fn graph_port_place(&self, id: NodeId, port: usize) -> Option<(f32, f32)> {
        let (x, y) = port_place(self.graph()?.get(id)?, port, self.graph_page.view)?;
        let (area, k) = (self.graph_area(), self.kit_pixels());
        Some(((area.x + x) * k, (area.y + y) * k))
    }
    /// The same for the corner of a cell, on the graph or beside it.
    pub fn graph_cell_place(&self, (x, y): (i32, i32)) -> (f32, f32) {
        let (area, k, view) = (self.graph_area(), self.kit_pixels(), self.graph_page.view);
        ((area.x + x as f32 * CELL.0 - view.0) * k, (area.y + y as f32 * CELL.1 - view.1) * k)
    }
    /// Where the graph is drawn, in the kit's units.
    pub(super) fn graph_area(&self) -> Rect {
        self.kit_rect(self.panels.viewport().content_rect())
    }

    /// Undo, or reading the level again, can take the selected node away.
    fn forget_gone_nodes(&mut self) {
        let is_there = |id: NodeId| self.graph().is_some_and(|g| g.get(id).is_some());
        let selected = self.graph_page.selected.filter(|id| is_there(*id));
        let connecting = self.graph_page.connecting.filter(|(id, _)| is_there(*id));
        self.graph_page.selected = selected;
        self.graph_page.connecting = connecting;
    }

    // ── Changes ───────────────────────────────────────────────────────────────

    /// Changes the graph on the page, as one step to undo. A change that changes
    /// nothing is none.
    pub(super) fn change_graph<R>(
        &mut self,
        change: impl FnOnce(&mut NodeGraph) -> R,
    ) -> Option<R> {
        // A node still being dragged was moved before this, and so comes first in
        // the undo list, as a stroke does on the map (R206).
        self.end_node_drag();
        let at = self.graph_page.at?;
        let before = self.graph_tile()?.clone();
        let mut after = before.clone();
        let result = change(after.graph.as_mut()?);
        if !is_same_graph(&before, &after) {
            let change = Command::cell(at.x, at.y, at.layer, Some(before), Some(after));
            self.level.change(change);
        }
        Some(result)
    }

    pub(super) fn start_node_drag(&mut self, node: NodeId, held: (f32, f32)) {
        if let Some(before) = self.graph_tile().cloned() {
            self.graph_page.drag = Some(Drag { node, held, before });
        }
    }

    /// The node follows the mouse, which is at this point of the graph.
    pub(super) fn move_dragged_node(&mut self, (x, y): (f32, f32)) {
        let (Some(at), Some(drag)) = (self.graph_page.at, &self.graph_page.drag) else { return };
        let (id, to) = (drag.node, cell_at(x - drag.held.0, y - drag.held.1));
        let Some(mut tile) = self.graph_tile().cloned() else { return };
        let Some(node) = tile.graph.as_mut().and_then(|g| g.get_mut(id)) else { return };
        if (node.x, node.y) != to {
            (node.x, node.y) = to;
            self.level.grid.place(at.x, at.y, at.layer, tile);
        }
    }

    /// The node being dragged stays where it is now, and the whole drag is one step
    /// to undo. A click that moved nothing is none (R201).
    pub(super) fn end_node_drag(&mut self) {
        let Some(Drag { before, .. }) = self.graph_page.drag.take() else { return };
        let (Some(at), Some(after)) = (self.graph_page.at, self.graph_tile().cloned()) else {
            return;
        };
        if !is_same_graph(&before, &after) {
            self.level.record(Command::cell(at.x, at.y, at.layer, Some(before), Some(after)));
        }
    }

    /// Draws a wire, or removes it when it is already there: an exec input keeps
    /// every wire it is given (R145), so there has to be a way to take one back. A
    /// wire that cannot work changes nothing and says why.
    pub(super) fn toggle_wire(&mut self, wire: Edge) {
        let Some(mut changed) = self.graph().cloned() else { return };
        if changed.remove_edge(&wire)
            || changed.add_edge(wire.from_node, wire.from_port, wire.to_node, wire.to_port)
        {
            self.change_graph(|graph| *graph = changed);
        } else {
            self.graph_page.notice =
                Some("These two do not fit, or it would go round in a circle.");
        }
    }

    pub(super) fn stop_wire(&mut self) {
        self.graph_page.connecting = None;
        self.graph_page.pressed_at = None;
        self.graph_page.notice = None;
    }

    /// Adds a node of the kind that is called `key` in the list, and selects it.
    pub(super) fn add_graph_node(&mut self, key: &str, cell: Option<(i32, i32)>) {
        if let Some(kind) = make(key) {
            self.put_graph_node(kind, cell);
        }
    }

    /// Without a cell it goes in the middle of what is shown, where it covers no
    /// other node.
    fn put_graph_node(&mut self, kind: NodeKind, cell: Option<(i32, i32)>) {
        let Some(graph) = self.graph() else { return };
        let area = self.graph_area();
        let view = self.graph_page.view;
        let middle = || {
            let at = (view.0 + (area.w - NODE_W) / 2.0, view.1 + area.h / 3.0);
            free_cell(graph, &kind, cell_at(at.0.max(view.0), at.1))
        };
        let (x, y) = cell.unwrap_or_else(middle);
        let id = self.change_graph(|graph| graph.add_node(kind, x, y));
        self.graph_page.selected = id;
    }

    pub(super) fn copy_graph_node(&mut self) {
        let node = self.graph_page.selected.and_then(|id| self.graph()?.get(id)).cloned();
        if let Some(node) = node {
            let name = title_of(&node.kind);
            self.say(format!("Copied {name}. Ctrl+V puts it where the mouse is."));
            self.graph_page.clipboard = Some(node);
        }
    }
    pub(super) fn paste_graph_node(&mut self, cell: Option<(i32, i32)>) {
        if let Some(node) = self.graph_page.clipboard.clone() {
            self.put_graph_node(node.kind, cell);
        }
    }
    pub(super) fn delete_graph_node(&mut self) {
        if let Some(id) = self.graph_page.selected.take() {
            self.change_graph(|graph| graph.remove_node(id));
        }
    }

    /// `[ Tidy ]`: everything in columns, from the events on. The view goes along.
    pub(super) fn tidy_graph(&mut self) {
        self.change_graph(NodeGraph::auto_layout);
        self.graph_page.view = self.graph().map(view_of).unwrap_or_default();
    }

    /// A value was typed in the Inspector, for a node of the graph at `at`.
    pub(super) fn set_node_value(&mut self, at: GraphAt, id: NodeId, text: &str) {
        if self.graph_page.at != Some(at) {
            return;
        }
        let set = |graph: &mut NodeGraph| match graph.get_mut(id) {
            Some(node) => set_value(&mut node.kind, text),
            None => Ok(()),
        };
        if let Some(Err(why)) = self.change_graph(set) {
            self.say(why);
        }
    }

    // ── Undo ──────────────────────────────────────────────────────────────────

    /// Undo and Redo on this page. See this file's header.
    pub(super) fn step_graph(&mut self, forward: bool) -> bool {
        self.enter_typed_text();
        self.end_node_drag();
        let word = if forward { "redone" } else { "undone" };
        let Some(at) = self.graph_page.at else { return false };
        let history = &self.level.history;
        let next = if forward { history.next_redo() } else { history.next_undo() };
        let Some(step) = next else {
            self.say(format!("There is nothing to be {word}."));
            return false;
        };
        if !is_only_about(step, at) {
            self.say(format!(
                "Nothing is {word}: the next step is not about this graph. It can be {word} on \
                 the map."
            ));
            return false;
        }
        let done = if forward { self.level.redo() } else { self.level.undo() };
        self.forget_gone_nodes();
        done
    }
}

/// Whether two states of a tile have the same graph.
fn is_same_graph(a: &TileRecord, b: &TileRecord) -> bool {
    format!("{:?}", a.graph) == format!("{:?}", b.graph)
}

/// Whether a step changed the graph at `at` and nothing else. The step that made
/// the graph is not one: taking it back would close the page.
fn is_only_about(step: &Command, at: GraphAt) -> bool {
    let Command::Batch { cells } = step else { return false };
    let [(x, y, layer, Some(before), Some(after))] = cells.as_slice() else { return false };
    if (*x, *y, *layer) != (at.x, at.y, at.layer) {
        return false;
    }
    let without = |tile: &TileRecord| {
        let mut tile = tile.clone();
        tile.graph = None;
        format!("{tile:?}")
    };
    before.graph.is_some() && after.graph.is_some() && without(before) == without(after)
}
