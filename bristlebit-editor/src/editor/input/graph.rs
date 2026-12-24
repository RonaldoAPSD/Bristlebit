// editor/input/graph.rs — the mouse and the keys in the node graph. The bars, the
// panels and the UI kit had their turn before this (input/pages.rs). What is changed
// goes through `graph_page.rs`, where every change is one step to undo.

use super::super::graph_layout::{cell_at, node_at, place_of, port_at, LINE_H};
use super::super::EditorState;
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::MouseState;
use bristlebit_sim::graph::{Edge, PortDir};

/// How far the arrow keys move the view, and one notch of the wheel.
const STEP: (f32, f32) = (80.0, 2.0 * LINE_H);
/// A press that moves further than this is a drag.
const DRAG: f32 = 8.0;

impl EditorState {
    /// Where the mouse is in the graph's part of the screen, from its corner.
    fn mouse_in_graph(&self, mouse: &MouseState) -> (f32, f32) {
        let (x, y) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let area = self.graph_area();
        (x - area.x, y - area.y)
    }
    /// Whether it is on the graph, and not on the strip above it or on a panel.
    fn is_on_graph(&self, mouse: &MouseState) -> bool {
        self.is_on_work(mouse) && self.mouse_in_graph(mouse).1 >= 0.0
    }
    /// The cell the mouse is on. `None` when it is not on the graph.
    pub(in crate::editor) fn graph_cell_under(&self, mouse: &MouseState) -> Option<(i32, i32)> {
        let ((x, y), view) = (self.mouse_in_graph(mouse), self.graph_page.view);
        self.is_on_graph(mouse).then(|| cell_at(x + view.0, y + view.1))
    }

    pub(super) fn handle_graph_input(&mut self, input: &InputManager, mouse: &MouseState) {
        let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
        let shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);
        if input.just_pressed(Key::Escape) {
            if self.graph_page.connecting.is_some() {
                self.stop_wire();
            } else {
                self.leave_page();
            }
            return;
        }
        if ctrl {
            if input.just_pressed(Key::C) {
                self.copy_graph_node();
            } else if input.just_pressed(Key::V) {
                self.paste_graph_node(self.graph_cell_under(mouse));
            }
        } else {
            if input.just_pressed(Key::T) {
                self.tidy_graph();
            }
            if input.just_pressed(Key::Delete) || input.just_pressed(Key::Backspace) {
                self.delete_graph_node();
            }
            if input.just_pressed(Key::Space) {
                let at = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
                match self.graph_cell_under(mouse) {
                    Some(cell) => self.open_node_menu(at, Some(cell)),
                    None => {
                        let area = self.graph_area();
                        self.open_node_menu((area.x + 40.0, area.y + 40.0), None);
                    }
                }
                return;
            }
        }
        for (key, x, y) in [
            (Key::Left, -1.0, 0.0),
            (Key::Right, 1.0, 0.0),
            (Key::Up, 0.0, -1.0),
            (Key::Down, 0.0, 1.0),
        ] {
            if input.just_pressed(key) || input.is_repeating(key) {
                self.graph_page.view.0 += x * STEP.0;
                self.graph_page.view.1 += y * STEP.1;
            }
        }
        if mouse.wheel_y != 0.0 && self.is_on_graph(mouse) {
            if shift {
                self.graph_page.view.0 -= mouse.wheel_y * STEP.0;
            } else {
                self.graph_page.view.1 -= mouse.wheel_y * STEP.1;
            }
        }
        if mouse.left_just_pressed() && self.is_on_graph(mouse) {
            self.press_in_graph(mouse);
        }
        self.drag_in_graph(mouse);
    }

    /// A press picks a node, and takes hold of it or of a wire.
    fn press_in_graph(&mut self, mouse: &MouseState) {
        let (x, y) = self.mouse_in_graph(mouse);
        let view = self.graph_page.view;
        let Some(graph) = self.graph() else { return };
        let port = port_at(graph, view, x, y);
        let node = node_at(graph, view, x, y);
        let held = node.and_then(|id| graph.get(id)).map(|n| {
            let r = place_of(n, view);
            (x - r.x, y - r.y)
        });
        let from = self.graph_page.connecting;
        self.stop_wire();
        if let Some((id, port)) = port {
            self.graph_page.selected = Some(id);
            match (port.dir, from) {
                (PortDir::Out, _) => {
                    self.graph_page.connecting = Some((id, port.n));
                    self.graph_page.pressed_at = Some((x, y));
                }
                (PortDir::In, Some((from_node, from_port))) => {
                    self.toggle_wire(Edge { from_node, from_port, to_node: id, to_port: port.n })
                }
                (PortDir::In, None) => {}
            }
            return;
        }
        self.graph_page.selected = node;
        if let (Some(id), Some(held)) = (node, held) {
            self.start_node_drag(id, held);
        }
    }

    /// A node follows the mouse. A wire that is dragged to an input is drawn, and
    /// one that is let go on nothing is dropped. After a click on an output, without a
    /// drag, it waits for a click on an input.
    fn drag_in_graph(&mut self, mouse: &MouseState) {
        let ((x, y), view) = (self.mouse_in_graph(mouse), self.graph_page.view);
        // Asked by "is it still down", and not by "was it just let go": that one is
        // only true for one drawn frame, and a frame without a step in it would lose
        // it (R195).
        let is_down = mouse.left_held();
        if self.graph_page.drag.is_some() {
            if is_down {
                self.move_dragged_node((x + view.0, y + view.1));
            } else {
                self.end_node_drag();
            }
        }
        if let (Some(from), false) = (self.graph_page.pressed_at, is_down) {
            self.graph_page.pressed_at = None;
            if (x - from.0).abs() + (y - from.1).abs() <= DRAG {
                return;
            }
            let to = self.graph().and_then(|graph| port_at(graph, view, x, y));
            let wire = self.graph_page.connecting.take();
            if let (Some((from_node, from_port)), Some((to_node, port))) = (wire, to) {
                self.toggle_wire(Edge { from_node, from_port, to_node, to_port: port.n });
            }
        }
    }
}
