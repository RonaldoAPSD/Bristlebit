// editor/impl_render/graph_page.rs — the page of the node graph, as in
// docs/ui/03-node-graph.png: a strip with its name, and the nodes with their wires.
// The list of nodes and the Inspector are in `graph_lists.rs`.
//
// The nodes are not parts of the UI kit, because they lie anywhere and are dragged
// about. But they are drawn in its units, with its colours and letters, so they
// have the size of the rest of the editor (R79). `graph_layout.rs` says where
// everything is, here and for the clicks (input/graph.rs).

use bristlebit::kit::style::{BAR, FONT_SMALL, LINE, PAD};
use bristlebit::kit::{Style, Ui};
use bristlebit::mouse::MouseState;
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::graph::{Node, NodeGraph, PortDir, PortKind};
use bristlebit_sim::math::Rect;

use super::super::graph_layout::{place_of, port_at, port_place, wire, Shape, LINE_H, TITLE_H};
use super::super::graph_nodes::{entry_of, Group};
use super::super::panel::PanelId;
use super::super::ui::{ToolbarAction, WidgetId};
use super::super::EditorState;

/// Wires, measured in the picture. Those that carry a value are blue.
const WIRE: Color = Color::Rgb(185, 191, 202);
const VALUE_WIRE: Color = Color::Rgb(74, 156, 181);
/// The lines behind the graph are this far apart.
const GRID: f32 = 26.0;
/// The mark on a port, which the picture does not have: wires are drawn by hand
/// here, so there has to be something to take hold of.
const MARK: f32 = 8.0;

/// The colour of a node's title.
pub(super) fn colour_of(group: Group, s: &Style) -> Color {
    match group {
        Group::Events => Color::Rgb(255, 157, 92),
        Group::Flow => Color::Rgb(229, 140, 240),
        Group::Actions => Color::Rgb(95, 200, 232),
        Group::Values => s.start,
        Group::Variables => s.accent,
    }
}

impl EditorState {
    pub(super) fn draw_graph_page(&mut self, painter: &mut UiPainter, mouse: &MouseState) {
        self.draw_graph_strip(painter);
        let area = self.graph_area();
        let style = Style::from_theme(&self.theme);
        let Some(graph) = self.graph().cloned() else { return };
        // Only while it is on the graph, and not on something that lies over it.
        let (x, y) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let is_here = self.is_on_work(mouse) && y >= area.y && !self.kit.is_covering(x, y);
        let at = Some((x - area.x, y - area.y)).filter(|_| is_here);
        let page = &self.graph_page;
        let (view, selected, from) = (page.view, page.selected, page.connecting);

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "graph", area);
        ui.fill(area, style.field);
        let first = |view: f32| -(view.rem_euclid(GRID));
        for n in 0..=(area.w / GRID) as usize + 1 {
            let x = (area.x + first(view.0) + GRID * n as f32).round();
            ui.fill(Rect::new(x, area.y, 1.0, area.h), style.panel);
        }
        for n in 0..=(area.h / GRID) as usize + 1 {
            let y = (area.y + first(view.1) + GRID * n as f32).round();
            ui.fill(Rect::new(area.x, y, area.w, 1.0), style.panel);
        }

        let port = |id, n| {
            let node = graph.get(id)?;
            port_place(node, n, view).map(|(x, y)| (area.x + x, area.y + y))
        };
        let kind_of = |id, n: usize| {
            let node: &Node = graph.get(id)?;
            Shape::of(&node.kind).port(n).map(|p| p.kind)
        };
        for (n, edge) in graph.edges.iter().enumerate() {
            let ends = (port(edge.from_node, edge.from_port), port(edge.to_node, edge.to_port));
            let (Some(a), Some(b)) = ends else { continue };
            let is_marked = selected.is_some_and(|s| s == edge.from_node || s == edge.to_node);
            let color = match kind_of(edge.from_node, edge.from_port) {
                _ if is_marked => style.accent,
                Some(PortKind::Data) => VALUE_WIRE,
                _ => WIRE,
            };
            let target = graph.get(edge.to_node).map(|node| {
                let r = place_of(node, view);
                (area.y + r.y, area.y + r.y + r.h)
            });
            draw_line(&mut ui, &wire(a, b, target.unwrap_or((b.1, b.1)), n), color);
        }
        let over = at.and_then(|(x, y)| port_at(&graph, view, x, y));
        for node in &graph.nodes {
            draw_node(&mut ui, node, view, area, selected == Some(node.id));
        }
        // The port the mouse is on, and the wire that is being drawn.
        let lit = over.filter(|(_, p)| from.is_none() || p.dir == PortDir::In);
        let lit = lit.and_then(|(id, p)| port(id, p.n));
        if let Some((x, y)) = lit {
            mark(&mut ui, x, y, MARK + 4.0, style.accent);
        }
        if let Some((id, n)) = from {
            if let (Some(a), Some((x, y))) = (port(id, n), at) {
                let to = lit.unwrap_or((area.x + x, area.y + y));
                draw_line(&mut ui, &wire(a, to, (to.1, to.1), 0), style.accent);
            }
        }
        if graph.nodes.is_empty() {
            let text = Rect::new(area.x, area.y + 40.0, area.w, BAR);
            ui.text_middle(text, "Click a node in the list at the left to add it.", style.dim);
        }
        painter.clip(None);
        self.note_nodes(&graph, area);
    }

    /// Where the nodes are, so that a click finds the one that is on top.
    fn note_nodes(&mut self, graph: &NodeGraph, area: Rect) {
        let view = self.graph_page.view;
        let places = graph.nodes.iter().map(|node| {
            let r = place_of(node, view);
            (WidgetId::GraphNode(node.id), Rect::new(area.x + r.x, area.y + r.y, r.w, r.h))
        });
        let places = places.collect();
        self.note_places(area, places);
    }

    /// `Graph: Elder`, what is going on, and `[ Tidy ]`.
    fn draw_graph_strip(&mut self, painter: &mut UiPainter) {
        let all = self.kit_rect(self.panels.viewport().rect);
        let strip = Rect::new(all.x, all.y, all.w, BAR.min(all.h));
        let name = format!("Graph: {}", self.graph_name());
        let news = match (self.graph_page.notice, self.graph_page.connecting) {
            (Some(why), _) => why,
            (None, Some(_)) => "Now an input. The same wire again takes it away.",
            (None, None) => "",
        };
        self.enter_zone(PanelId::Viewport);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "graph strip", strip);
        ui.fill(strip, style.title);
        let button = "[ Tidy ]";
        let wide = ui.width(button);
        let at = Rect::new(strip.x + strip.w - PAD - wide, strip.y, wide, strip.h);
        let room = (at.x - strip.x - 2.0 * PAD).max(0.0);
        let long = ui.text(Rect::new(strip.x + PAD, strip.y, room, strip.h), &name, style.text);
        let left = Rect::new(strip.x + 3.0 * PAD + long, strip.y, room - long - 3.0 * PAD, strip.h);
        ui.text(Rect { w: left.w.max(0.0), ..left }, news, style.accent);
        let id = ui.id("Tidy");
        let r = ui.touch(id, at, false);
        ui.text(at, button, if r.hover { style.accent } else { style.text });
        painter.clip(None);
        self.note_places(strip, vec![(WidgetId::GraphTidy, at)]);
        if r.clicked {
            self.asked = Some(ToolbarAction::TidyGraph);
        }
    }
}

/// A wire, `LINE` thick, around its corners.
fn draw_line(ui: &mut Ui, line: &[(f32, f32)], color: Color) {
    let half = LINE / 2.0;
    for pair in line.windows(2) {
        let ((ax, ay), (bx, by)) = (pair[0], pair[1]);
        let (x, y) = (ax.min(bx) - half, ay.min(by) - half);
        let r = Rect::new(x, y, (ax - bx).abs() + LINE, (ay - by).abs() + LINE);
        if ui.is_shown(r) {
            ui.fill(r, color);
        }
    }
}

fn mark(ui: &mut Ui, x: f32, y: f32, size: f32, color: Color) {
    ui.fill(Rect::new(x - size / 2.0, y - size / 2.0, size, size), color);
}

fn draw_node(ui: &mut Ui, node: &Node, view: (f32, f32), area: Rect, is_selected: bool) {
    let r = place_of(node, view);
    let r = Rect::new(area.x + r.x, area.y + r.y, r.w, r.h);
    if !ui.is_shown(Rect::new(r.x - MARK, r.y - MARK, r.w + 2.0 * MARK, r.h + 2.0 * MARK)) {
        return;
    }
    let s = ui.style;
    let shape = Shape::of(&node.kind);
    if is_selected {
        let around = Rect::new(r.x - 3.0, r.y - 3.0, r.w + 6.0, r.h + 6.0);
        ui.fill(around, s.accent);
    }
    ui.fill(r, s.back);
    ui.fill(Rect::new(r.x + LINE, r.y + LINE, r.w - 2.0 * LINE, r.h - 2.0 * LINE), s.field);
    let group = entry_of(&node.kind).map_or(Group::Actions, |(group, _)| group);
    let title = Rect::new(r.x + LINE, r.y + LINE, r.w - 2.0 * LINE, TITLE_H - LINE);
    ui.fill(title, colour_of(group, &s));
    let text = Rect::new(r.x + PAD, title.y, r.w - 2.0 * PAD, title.h);
    ui.text_sized(text, &shape.title, FONT_SMALL, s.on_accent);

    let row = |n: usize| {
        let y = r.y + TITLE_H + 5.0 + LINE_H * n as f32;
        Rect::new(r.x + PAD, y, r.w - 2.0 * PAD, LINE_H)
    };
    if let Some(value) = &shape.value {
        let (text, color) =
            if value.is_empty() { ("(nothing)", s.dim) } else { (value.as_str(), s.text) };
        ui.text_sized(row(0), text, FONT_SMALL, color);
    }
    for port in &shape.ports {
        let is_exec = port.kind == PortKind::Exec;
        if let Some((label, n)) = port.label {
            let at = row(n);
            if port.dir == PortDir::In {
                ui.text_sized(at, label, FONT_SMALL, s.text);
            } else {
                // As the answers in the picture: a > where something is done next.
                let label = if is_exec { format!("{label} >") } else { label.to_string() };
                let wide = ui.width(&label) * FONT_SMALL / bristlebit::kit::style::FONT;
                let x = at.x + (at.w - wide).max(0.0);
                ui.text_sized(Rect::new(x, at.y, wide + 1.0, at.h), &label, FONT_SMALL, s.text);
            }
        }
        let color = if is_exec { WIRE } else { VALUE_WIRE };
        mark(ui, r.x + port.x, r.y + port.y, MARK, color);
    }
}
