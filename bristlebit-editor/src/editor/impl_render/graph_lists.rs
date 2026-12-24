// editor/impl_render/graph_lists.rs — the panels beside a graph, as in
// docs/ui/03-node-graph.png: the nodes there are, in groups with a search, and the
// Inspector with what is typed into the node that is selected.
//
// Outputs and help in the Inspector come with step 5-4, which knows both.

use bristlebit::kit::style::{INDENT, PAD, ROW};
use bristlebit::kit::{Id, Item, Row, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::graph::NodeKind;
use bristlebit_sim::math::Rect;

use super::super::graph_layout::{has_wires, title_of};
use super::super::graph_nodes::{value_of, Group, COMPARE, MATH, NODES};
use super::super::panel::PanelId;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::{EditorState, Typed};
use super::lists::find_room;

/// How many letters a value has room for.
const VALUE_ROOM: usize = 17;

impl EditorState {
    /// A click adds the node in the middle of what is shown.
    pub(super) fn draw_node_list(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Palette);
        let style = Style::from_theme(&self.theme);
        let page = &mut self.graph_page;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "nodes", area);
        ui.fill(area, style.panel);
        let (mut chosen, mut toggled) = (None, None);
        let (mut places, mut around) = (Vec::new(), Vec::new());
        ui.space(4.0);
        ui.padded(|ui| {
            let room = find_room(ui, area.w);
            ui.search("Find", &mut page.find, room);
            around.push((WidgetId::GraphFind, ui.last()));
        });
        let wanted = page.find.to_lowercase();
        let is_wanted = |name: &str| name.to_lowercase().contains(&wanted);
        let list = ui.rest();
        let mut any = false;
        ui.scrolled_by("list", list, area, |ui| {
            for group in Group::ALL {
                let of = |(_, (g, _, name)): &(usize, &(Group, &str, &str))| {
                    *g == group && is_wanted(name)
                };
                let nodes: Vec<_> = NODES.iter().enumerate().filter(of).collect();
                if nodes.is_empty() {
                    continue;
                }
                any = true;
                // What is found is shown, also in a group that is folded.
                let open = !wanted.is_empty() || !page.folded.contains(group.name());
                if ui.branch_line(group.name(), nodes.len(), open) && wanted.is_empty() {
                    toggled = Some(group.name());
                }
                places.push((WidgetId::GraphGroup(group as usize), ui.last()));
                for (n, (_, key, name)) in nodes.into_iter().filter(|_| open) {
                    let row = Row { text: name, indent: INDENT, ..Row::default() };
                    let r = ui.named(*key, |ui| ui.pick_row("row", row, false, ROW));
                    if r.clicked {
                        chosen = Some(*key);
                    }
                    places.push((WidgetId::GraphKind(n), r.rect));
                }
            }
            if !any {
                ui.padded(|ui| ui.note("None is called that."));
            }
        });
        painter.clip(None);
        self.note_places(area, around);
        self.note_places(list, places);
        if let Some(name) = toggled {
            if !self.graph_page.folded.remove(name) {
                self.graph_page.folded.insert(name);
            }
        }
        if let Some(key) = chosen {
            // The keys are the graph's after that: Del takes the new node away.
            self.kit.blur();
            self.asked = Some(ToolbarAction::AddNode { key, at: None });
        }
    }

    pub(super) fn draw_graph_inspector(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Inspector);
        let style = Style::from_theme(&self.theme);
        let at = self.graph_page.at;
        let graph = self.graph();
        let node = self.graph_page.selected.and_then(|id| graph?.get(id)).cloned();
        let is_wired = node.as_ref().is_some_and(|n| graph.is_some_and(|g| has_wires(g, n.id)));
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "node", area);
        ui.fill(area, style.panel);
        let (mut typing, mut entered, mut places) = (None, None, Vec::new());
        match (&node, at) {
            (Some(node), Some(at)) => {
                ui.headline(&title_of(&node.kind).to_uppercase(), "");
                let rest = ui.rest();
                // The fields of each node have names of their own, so that text typed
                // for one can never end up in the next.
                ui.named(format!("{at:?} {}", node.id), |ui| {
                    ui.scrolled("fields", rest, |ui| {
                        ui.space(6.0);
                        let Some((name, value)) = value_of(&node.kind) else {
                            let news = "Nothing is typed into this one. Wires bring what it needs.";
                            return note(ui, news);
                        };
                        ui.section("Inputs", "", true, |ui| {
                            ui.line(name, |ui| {
                                let (id, new) = value_field(ui, &node.kind, &value);
                                places.push((WidgetId::GraphValue, ui.last()));
                                if ui.has_keyboard(id) && !is_sign(&node.kind) {
                                    typing = Some((id, Typed::Node(at, node.id)));
                                }
                                entered = new.map(|text| (at, node.id, text));
                            });
                        });
                        if is_wired {
                            note(ui, "Draw a wire a second time to take it away.");
                        }
                    });
                });
            }
            _ => {
                ui.space(6.0);
                note(&mut ui, "Click a node to see what is typed into it.");
            }
        }
        painter.clip(None);
        self.note_places(area, places);
        self.typing = typing;
        if let Some((at, id, text)) = entered {
            self.set_node_value(at, id, &text);
        }
    }
}

fn is_sign(kind: &NodeKind) -> bool {
    matches!(kind, NodeKind::MathOp { .. } | NodeKind::CompareFloat { .. })
}

/// The field for the value of a node, which starts with what it has now. A sign is
/// picked from a list. Returns the name of the field, and the new text.
fn value_field(ui: &mut Ui, kind: &NodeKind, now: &str) -> (Id, Option<String>) {
    let id = ui.id("value");
    let signs: Vec<&str> = match kind {
        NodeKind::MathOp { .. } => MATH.iter().map(|op| op.as_str()).collect(),
        NodeKind::CompareFloat { .. } => COMPARE.iter().map(|op| op.as_str()).collect(),
        _ => return (id, ui.text_field("value", now, VALUE_ROOM)),
    };
    let items: Vec<Item> = signs.iter().map(|sign| Item::new(*sign)).collect();
    let at = signs.iter().position(|sign| *sign == now);
    let picked = ui.dropdown("value", now, 6, &items, at);
    (id, picked.map(|n| signs[n].to_string()))
}

fn note(ui: &mut Ui, text: &str) {
    let color = ui.style.dim;
    let wide = ui.rest().w - 2.0 * PAD;
    let at = ui.rest();
    let lines = ui.wrap(text, wide);
    for (n, line) in lines.iter().enumerate() {
        ui.text(Rect::new(at.x + PAD, at.y + ROW * n as f32, wide, ROW), line, color);
    }
    ui.space(ROW * lines.len() as f32);
}
