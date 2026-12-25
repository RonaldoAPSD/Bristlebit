// bristlebit-editor/tests/editor_graph.rs — step 1-4's proof: a counter, a
// score and a dice roll built in the node graph editor with the mouse and
// keyboard, saved, loaded again and played. The graph tests in
// `bristlebit-sim` draw their wires in code, and that is how R171 stayed
// hidden: the editor numbered ports differently from the code they tested.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit_editor::editor::graph_nodes::{COMPARE, MATH, NODES};
use bristlebit_editor::editor::ui::{InspectorField, MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::graph::{ports_for, NodeGraph, NodeId, NodeKind, PortDir};
use bristlebit_sim::level::LevelData;
use bristlebit_sim::simulation::{Simulation, TickInput};
use common::{
    canvas_pixel_for_grid, click_menu_item, ensure_workspace_root_cwd, open_menu, press,
    EditorHarness,
};

struct GraphEditor {
    h: EditorHarness,
    level_path: std::path::PathBuf,
}

impl GraphEditor {
    /// A new level with one tile, and the graph editor open on it.
    fn open(test: &str) -> Self {
        ensure_workspace_root_cwd();
        let dir =
            std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(test);
        std::fs::create_dir_all(&dir).unwrap();
        let level_path = dir.join("graph.level");
        let _ = std::fs::remove_file(&level_path);
        let mut h = EditorHarness::with_state(EditorState::new(level_path.to_str().unwrap()));
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.click(x, y);
        open_menu(&mut h, MenuKind::Tools);
        click_menu_item(&mut h, MenuKind::Tools, |a| matches!(a, ToolbarAction::EnterInspect));
        common::make_object(&mut h, 5, 5);
        common::click_field(&mut h, InspectorField::GraphBtn);
        h.frame();
        assert!(matches!(h.state.mode(), EditorMode::Graph));
        GraphEditor { h, level_path }
    }

    fn graph(&self) -> &NodeGraph {
        self.h.state.grid().objects.values().find_map(|o| o.graph.as_ref()).expect("the graph")
    }

    /// Adds a node from the right-click menu, its corner at this cell.
    fn add(&mut self, name: &str, col: i32, row: i32) -> NodeId {
        let (x, y) = self.h.state.graph_cell_place((col, row));
        self.h.right_click(x, y);
        let steps = NODES.iter().position(|(_, _, label)| *label == name).expect(name);
        for _ in 0..steps {
            self.h.key(Key::Down);
        }
        self.h.key(Key::Enter);
        self.h.frame();
        let node = self.graph().nodes.last().unwrap();
        assert_eq!((node.x, node.y), (col, row), "{name}");
        node.id
    }

    /// Clicks a node, which only selects it, and types its value in the Inspector. A
    /// sign is picked from its list.
    fn set(&mut self, node: NodeId, text: &str) {
        let r = self.h.state.graph_node_place(node).unwrap();
        self.h.click(r.x + r.w / 2.0, r.y + r.h - 4.0);
        self.h.frame();
        assert_eq!(self.h.state.graph_selected(), Some(node));
        press(&mut self.h, WidgetId::GraphValue);
        let signs: Vec<&str> = match self.graph().get(node).unwrap().kind {
            NodeKind::MathOp { .. } => MATH.iter().map(|op| op.as_str()).collect(),
            NodeKind::CompareFloat { .. } => COMPARE.iter().map(|op| op.as_str()).collect(),
            _ => {
                self.h.type_text(text);
                return self.h.key(Key::Enter);
            }
        };
        let n = signs.iter().position(|sign| *sign == text).expect("a sign");
        let (r, k) = (self.h.state.kit().popup_rows()[n], self.h.state.kit_pixels());
        self.h.click((r.x + 20.0) * k, (r.y + r.h / 2.0) * k);
        self.h.frame();
    }

    fn port(&self, node: NodeId, label: &str, dir: PortDir) -> (f32, f32) {
        let ports = ports_for(&self.graph().get(node).unwrap().kind);
        let n = ports.iter().position(|p| p.label == label && p.dir == dir).expect(label);
        self.h.state.graph_port_place(node, n).unwrap()
    }

    fn wire(&mut self, from: NodeId, out: &str, to: NodeId, input: &str) {
        let (x, y) = self.port(from, out, PortDir::Out);
        self.h.click(x, y);
        let (x, y) = self.port(to, input, PortDir::In);
        self.h.click(x, y);
    }

    /// Leaves the graph, saves with Ctrl+S, loads the file and plays it,
    /// pressing Space on every step. Returns the log.
    fn save_and_play(mut self, steps: usize) -> Vec<String> {
        self.h.key(Key::Escape);
        self.h.press_key(Key::LeftCtrl);
        self.h.key(Key::S);
        self.h.release_key(Key::LeftCtrl);
        let level = LevelData::load(self.level_path.to_str().unwrap()).expect("the saved level");
        let _ = std::fs::remove_file(&self.level_path);

        let mut sim = Simulation::new(level);
        let mut logs = sim.on_start();
        let keys: std::collections::BTreeSet<String> = ["space".to_string()].into();
        for _ in 0..steps {
            let step = TickInput {
                input: &InputSnapshot { held: keys.clone(), pressed: keys.clone() },
                mouse: MouseSnapshot::default(),
                gamepad: &GamepadSnapshot::default(),
                external_commands: &[],
            };
            logs.extend(sim.tick(step).logs);
        }
        logs.into_iter().map(|l| l.text).filter(|t| !t.contains("compiled, 0 failed")).collect()
    }
}

/// `event` -> `set` = `get` + 1 -> Log `get`. The Log comes after another
/// action, which is what never ran before R171 was fixed.
fn build_count(g: &mut GraphEditor, event: &str, get: &str, set: &str) -> NodeId {
    let event = g.add(event, 5, 4);
    let set = g.add(set, 80, 4);
    let log = g.add("Log", 110, 4);
    let read = g.add(get, 5, 14);
    let one = g.add("Float Literal", 5, 20);
    let add = g.add("Math Op", 40, 16);
    g.set(one, "1");
    g.wire(event, "Out", set, "In");
    g.wire(read, "Value", add, "A");
    g.wire(one, "Value", add, "B");
    g.wire(add, "Result", set, "Value");
    g.wire(set, "Out", log, "In");
    g.wire(read, "Value", log, "Msg");
    assert_eq!(g.graph().edges.len(), 6);
    add
}

#[test]
fn r171_a_counter_built_in_the_editor_counts() {
    let mut g = GraphEditor::open("r171_counter");
    build_count(&mut g, "On Update", "Get Variable", "Set Variable");
    assert_eq!(g.save_and_play(5), ["1", "2", "3", "4", "5"]);
}

#[test]
fn a_score_built_in_the_editor_adds_up() {
    let mut g = GraphEditor::open("graph_score");
    build_count(&mut g, "Key Press", "Get Global", "Set Global");
    assert_eq!(g.save_and_play(3), ["1", "2", "3"]);
}

#[test]
fn a_dice_roll_built_in_the_editor_rolls_and_branches() {
    let mut g = GraphEditor::open("graph_dice");
    let key = g.add("Key Press", 5, 4);
    let branch = g.add("Branch", 80, 4);
    let (small, big) = (g.add("Log", 110, 4), g.add("Log", 110, 12));
    let (one, six) = (g.add("Float Literal", 5, 14), g.add("Float Literal", 5, 20));
    let dice = g.add("Random Int", 30, 16);
    let (four, less) = (g.add("Float Literal", 30, 24), g.add("Compare Float", 55, 18));
    let (label, join) = (g.add("String Literal", 5, 30), g.add("Math Op", 55, 28));
    for (node, value) in [(one, "1"), (six, "6"), (four, "4"), (less, "<"), (label, "big ")] {
        g.set(node, value);
    }
    g.wire(key, "Out", branch, "In");
    g.wire(one, "Value", dice, "Min");
    g.wire(six, "Value", dice, "Max");
    g.wire(dice, "Val", less, "A");
    g.wire(four, "Value", less, "B");
    g.wire(less, "Bool", branch, "Cond");
    g.wire(label, "Value", join, "A");
    g.wire(dice, "Val", join, "B");
    g.wire(branch, "True", small, "In");
    g.wire(dice, "Val", small, "Msg");
    g.wire(branch, "False", big, "In");
    g.wire(join, "Result", big, "Msg");
    assert_eq!(g.graph().edges.len(), 12);

    let mut rolls = g.save_and_play(100);
    assert_eq!(rolls.len(), 100, "every press must roll once");
    rolls.sort();
    rolls.dedup();
    assert_eq!(rolls, ["1", "2", "3", "big 4", "big 5", "big 6"]);
}

#[test]
fn r175_the_sign_of_a_math_or_compare_node_can_be_changed() {
    let mut g = GraphEditor::open("r175_signs");
    let (math, compare) = (g.add("Math Op", 5, 4), g.add("Compare Float", 40, 4));
    g.set(math, "-");
    g.set(compare, "<=");
    assert_eq!(g.graph().get(math).unwrap().kind.title(), "Sub");
    assert_eq!(g.graph().get(compare).unwrap().kind.title(), "Compare LE");
}

#[test]
fn drawing_a_wire_again_removes_it_and_a_wrong_one_is_refused() {
    let mut g = GraphEditor::open("graph_unwire");
    let (start, log) = (g.add("On Start", 5, 4), g.add("Log", 40, 4));
    g.wire(start, "Out", log, "In");
    assert_eq!(g.graph().edges.len(), 1);
    g.wire(start, "Out", log, "In");
    assert_eq!(g.graph().edges.len(), 0, "the same wire again takes it away");

    let undo = g.h.state.undo_len();
    g.wire(start, "Out", log, "Msg");
    assert_eq!(g.graph().edges.len(), 0, "an event cannot be a message");
    assert_eq!(g.h.state.undo_len(), undo, "and nothing changed, so there is nothing to undo");
}

/// R201: a click on a node was a change to the level, although nothing moved:
/// one more step to undo, and a level that asked to be saved.
#[test]
fn r201_clicking_a_node_without_moving_it_changes_nothing() {
    let mut g = GraphEditor::open("r201");
    let node = g.add("On Start", 20, 10);
    let steps = g.h.state.undo_len();
    let r = g.h.state.graph_node_place(node).unwrap();
    let from = (r.x + 30.0, r.y + 6.0);
    g.h.click(from.0, from.1);
    assert_eq!(g.h.state.undo_len(), steps);

    // Still held when the window closes: the drag counts as finished.
    g.h.press_left_at(from.0, from.1);
    g.h.move_held(from.0 + 25.0, from.1 + 24.0);
    let _ = bristlebit::engine::GameState::close_requested(&mut g.h.state);
    assert_eq!(g.h.state.undo_len(), steps + 1, "it is a change before the question is answered");
    g.h.key(Key::Escape);
    g.h.release_left();
    assert_eq!(g.h.state.undo_len(), steps + 1, "one drag, one step");
}

/// R195: a node let go in a drawn frame without a step in it was still being
/// dragged, so the move was not in the undo list and the level not unsaved.
/// What is done to the graph in the middle of a drag comes after it.
#[test]
fn r195_a_node_let_go_between_two_steps_has_been_moved() {
    let mut g = GraphEditor::open("r195");
    let node = g.add("On Start", 20, 10);
    let steps = g.h.state.undo_len();
    // Five cells to the right and two down.
    let begin = |g: &mut GraphEditor| {
        let r = g.h.state.graph_node_place(node).unwrap();
        let k = g.h.state.kit_pixels();
        g.h.press_left_at(r.x + 30.0, r.y + 6.0);
        g.h.move_held(r.x + 30.0 + 50.0 * k, r.y + 6.0 + 48.0 * k);
    };
    begin(&mut g);
    g.h.release_left_between_steps();
    assert_eq!(g.h.state.undo_len(), steps + 1);

    begin(&mut g);
    g.h.key(Key::Delete);
    g.h.release_left();
    assert!(g.graph().nodes.is_empty());
    assert_eq!(g.h.state.undo_len(), steps + 3, "the move, and then the deleting");
    g.h.key(Key::Escape);
    g.h.ctrl(Key::Z);
    let x = |g: &GraphEditor| g.graph().get(node).map(|n| n.x);
    let moved = x(&g).expect("the node is back");
    g.h.ctrl(Key::Z);
    assert_eq!(x(&g), Some(moved - 5), "where it was before the second drag");
}
