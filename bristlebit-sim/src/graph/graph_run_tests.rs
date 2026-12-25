// graph/graph_run_tests.rs — builds small graphs and plays them through the
// real `Simulation`, with one test for each defect step 1-4 fixed. Its sibling
// `codegen_tests.rs` looks at the generated source; these look at what the
// source does, because all of these defects were in scripts that compiled.

use super::*;
use crate::color::Color;
use crate::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::level::{LevelData, ObjectRecord, TileRecord};
use crate::level_source::LevelSource;
use crate::simulation::{Simulation, TickInput};
use rhai::Dynamic;

/// The port of `node` called `label`, counted the way wires count them.
fn port(g: &NodeGraph, node: NodeId, label: &str, dir: PortDir) -> usize {
    let ports = ports_for(&g.get(node).unwrap().kind);
    ports.iter().position(|p| p.label == label && p.dir == dir).expect(label)
}

/// Draws a wire between two ports by name.
fn wire(g: &mut NodeGraph, from: NodeId, out: &str, to: NodeId, input: &str) {
    let (o, i) = (port(g, from, out, PortDir::Out), port(g, to, input, PortDir::In));
    assert!(g.add_edge(from, o, to, i), "{out} -> {input} was refused");
}

fn node(g: &mut NodeGraph, kind: NodeKind) -> NodeId {
    g.add_node(kind, 0, 0)
}
fn num(g: &mut NodeGraph, value: f64) -> NodeId {
    node(g, NodeKind::FloatLit { value })
}
fn text(g: &mut NodeGraph, value: &str) -> NodeId {
    node(g, NodeKind::StringLit { value: value.into() })
}
/// A Log action with `value`'s output `out` wired into its message.
fn log_of(g: &mut NodeGraph, value: NodeId, out: &str) -> NodeId {
    let log = node(g, NodeKind::Log);
    wire(g, value, out, log, "Msg");
    log
}

/// The object's own script file, for the tests that need one.
struct OneScript(&'static str);
impl LevelSource for OneScript {
    fn exists(&self, path: &str) -> bool {
        path == "own.rhai"
    }
    fn read_to_string(&self, _: &str) -> Result<String, String> {
        Ok(self.0.into())
    }
    fn load_level(&self, path: &str) -> Result<LevelData, String> {
        Err(path.into())
    }
}

struct Played {
    logs: Vec<String>,
    sim: Simulation,
}

impl Played {
    fn var(&self, name: &str) -> Option<f64> {
        self.sim.state.world.vars.get(&1)?.values.get(name)?.as_float().ok()
    }
    fn global(&self, name: &str) -> Option<f64> {
        number(self.sim.globals().get(name)?)
    }
}

fn number(d: &Dynamic) -> Option<f64> {
    d.as_float().ok().or_else(|| d.as_int().ok().map(|i| i as f64))
}

/// Puts the graph on an object and plays `steps` steps. The logs leave out the
/// engine's own "script(s) compiled" line, so a clean graph with no Log node
/// logs nothing.
fn play_with(graph: NodeGraph, steps: usize, script: Option<&'static str>) -> Played {
    let mut level = LevelData::with_player(10, 10);
    level.seed = 7;
    let mut tile = ObjectRecord::from(TileRecord::new(
        2,
        2,
        0,
        'n',
        Color::White,
        Color::Reset,
        false,
        true,
        "npc",
    ));
    tile.graph = Some(graph);
    tile.script = script.map(|_| "own.rhai".into());
    level.objects.insert(0, tile);
    let mut sim = Simulation::new(level);
    sim.set_level_source(Box::new(OneScript(script.unwrap_or_default())));
    let mut logs = sim.on_start();
    for _ in 0..steps {
        let step = TickInput {
            input: &InputSnapshot::default(),
            mouse: MouseSnapshot::default(),
            gamepad: &GamepadSnapshot::default(),
            external_commands: &[],
        };
        logs.extend(sim.tick(step).logs);
    }
    let logs =
        logs.into_iter().map(|l| l.text).filter(|t| !t.contains("compiled, 0 failed")).collect();
    Played { logs, sim }
}

fn play(graph: NodeGraph, steps: usize) -> Played {
    play_with(graph, steps, None)
}

/// `event` -> `set` = `get` + 1.
fn add_one(g: &mut NodeGraph, event: NodeId, get: NodeKind, set: NodeKind) -> NodeId {
    let (get, set) = (node(g, get), node(g, set));
    let (add, one) = (node(g, NodeKind::MathOp { op: MathOp::Add }), num(g, 1.0));
    wire(g, event, "Out", set, "In");
    wire(g, get, "Value", add, "A");
    wire(g, one, "Value", add, "B");
    wire(g, add, "Result", set, "Value");
    set
}

fn get_var(name: &str) -> NodeKind {
    NodeKind::GetVar { name: name.into() }
}
fn set_var(name: &str) -> NodeKind {
    NodeKind::SetVar { name: name.into() }
}

#[test]
fn r143_a_graph_variable_keeps_its_value_between_steps() {
    let mut g = NodeGraph::default();
    let update = node(&mut g, NodeKind::OnUpdate);
    let set = add_one(&mut g, update, get_var("x"), set_var("x"));
    // Read back in the same step, it is already the new value.
    let get = node(&mut g, get_var("x"));
    let log = log_of(&mut g, get, "Value");
    wire(&mut g, set, "Out", log, "In");

    let played = play(g, 5);
    assert_eq!(played.logs, ["1", "2", "3", "4", "5"]);
    // In the object's own variables, which saved games include.
    assert_eq!(played.var("x"), Some(5.0));
}

#[test]
fn r143_two_events_share_one_variable() {
    let mut g = NodeGraph::default();
    let start = node(&mut g, NodeKind::OnStart);
    let (set, ten) = (node(&mut g, set_var("x")), num(&mut g, 10.0));
    wire(&mut g, start, "Out", set, "In");
    wire(&mut g, ten, "Value", set, "Value");
    let update = node(&mut g, NodeKind::OnUpdate);
    add_one(&mut g, update, get_var("x"), set_var("x"));

    assert_eq!(play(g, 3).var("x"), Some(13.0));
}

#[test]
fn r144_a_value_nobody_has_set_counts_as_zero() {
    let mut g = NodeGraph::default();
    let update = node(&mut g, NodeKind::OnUpdate);
    let score = || "score".to_string();
    let set = add_one(
        &mut g,
        update,
        NodeKind::GetGlobal { name: score() },
        NodeKind::SetGlobal { name: score() },
    );
    add_one(
        &mut g,
        update,
        NodeKind::GetPersistent { name: score() },
        NodeKind::SetPersistent { name: score() },
    );
    let (label, get) =
        (text(&mut g, "Score: "), node(&mut g, NodeKind::GetGlobal { name: score() }));
    let join = node(&mut g, NodeKind::MathOp { op: MathOp::Add });
    wire(&mut g, label, "Value", join, "A");
    wire(&mut g, get, "Value", join, "B");
    let log = log_of(&mut g, join, "Result");
    wire(&mut g, set, "Out", log, "In");

    let played = play(g, 3);
    assert_eq!(played.logs, ["Score: 1", "Score: 2", "Score: 3"]);
    assert_eq!(played.global("score"), Some(3.0));
    assert_eq!(played.sim.state.persistent.get("score").and_then(number), Some(3.0));
}

#[test]
fn r145_two_events_can_lead_to_the_same_action() {
    let mut g = NodeGraph::default();
    let (start, update) = (node(&mut g, NodeKind::OnStart), node(&mut g, NodeKind::OnUpdate));
    let hi = text(&mut g, "hi");
    let log = log_of(&mut g, hi, "Value");
    wire(&mut g, start, "Out", log, "In");
    wire(&mut g, update, "Out", log, "In");
    assert_eq!(g.edges.len(), 3, "the second wire must not remove the first");

    assert_eq!(play(g, 2).logs, ["hi", "hi", "hi"]);
}

#[test]
fn a_data_input_still_holds_only_one_wire() {
    let mut g = NodeGraph::default();
    let (a, b) = (text(&mut g, "a"), text(&mut g, "b"));
    let log = log_of(&mut g, a, "Value");
    wire(&mut g, b, "Value", log, "Msg");
    assert_eq!(g.edges.len(), 1);
    assert_eq!(g.edges[0].from_node, b);
}

#[test]
fn r146_number_nodes_fit_whole_number_inputs() {
    let mut g = NodeGraph::default();
    let update = node(&mut g, NodeKind::OnUpdate);
    let dice = node(&mut g, NodeKind::RandomInt);
    let (one, six) = (num(&mut g, 1.0), num(&mut g, 6.9));
    wire(&mut g, one, "Value", dice, "Min");
    wire(&mut g, six, "Value", dice, "Max");
    // A whole number and a decimal in one action: Set Position takes two
    // decimals or two whole numbers, and used to refuse one of each.
    let place = node(&mut g, NodeKind::SetPosition);
    wire(&mut g, dice, "Val", place, "X");
    wire(&mut g, update, "Out", place, "In");
    let log = log_of(&mut g, dice, "Val");
    wire(&mut g, place, "Out", log, "In");

    let played = play(g, 60);
    assert_eq!(played.logs.len(), 60);
    let rolls: BTreeSet<&str> = played.logs.iter().map(String::as_str).collect();
    assert_eq!(rolls.into_iter().collect::<Vec<_>>(), ["1", "2", "3", "4", "5", "6"]);
}

#[test]
fn one_dice_node_wired_to_two_actions_rolls_once() {
    let mut g = NodeGraph::default();
    let start = node(&mut g, NodeKind::OnStart);
    let (dice, most) = (node(&mut g, NodeKind::RandomInt), num(&mut g, 1_000_000.0));
    wire(&mut g, most, "Value", dice, "Max");
    let set = node(&mut g, NodeKind::SetGlobal { name: "dice".into() });
    wire(&mut g, start, "Out", set, "In");
    wire(&mut g, dice, "Val", set, "Value");
    let log = log_of(&mut g, dice, "Val");
    wire(&mut g, set, "Out", log, "In");

    let played = play(g, 0);
    let stored = played.global("dice").unwrap();
    assert_eq!(played.logs, [format!("{stored}")], "the number shown must be the one stored");
}

#[test]
fn r172_numbers_show_as_text() {
    for (value, shown) in [(5.0, "5"), (-2.0, "-2"), (0.5, "0.5"), (f64::INFINITY, "0")] {
        let mut g = NodeGraph::default();
        let start = node(&mut g, NodeKind::OnStart);
        let n = num(&mut g, value);
        let log = log_of(&mut g, n, "Value");
        wire(&mut g, start, "Out", log, "In");
        let hud = node(&mut g, NodeKind::DrawHUD);
        wire(&mut g, log, "Out", hud, "In");
        wire(&mut g, n, "Value", hud, "Text");
        assert_eq!(play(g, 0).logs, [shown]);
    }
}

#[test]
fn r173_two_wires_from_one_output_both_run_in_the_order_drawn() {
    let mut g = NodeGraph::default();
    let start = node(&mut g, NodeKind::OnStart);
    for word in ["first", "second"] {
        let word = text(&mut g, word);
        let log = log_of(&mut g, word, "Value");
        wire(&mut g, start, "Out", log, "In");
    }
    assert_eq!(play(g, 0).logs, ["first", "second"]);
}

#[test]
fn r176_a_graph_and_a_script_on_one_object_both_run() {
    let mut g = NodeGraph::default();
    let start = node(&mut g, NodeKind::OnStart);
    let hi = text(&mut g, "graph");
    let log = log_of(&mut g, hi, "Value");
    wire(&mut g, start, "Out", log, "In");

    let played = play_with(g, 2, Some("fn on_update(id, ctx) { ctx.log(\"script\"); }"));
    assert_eq!(played.logs, ["graph", "script", "script"]);
}

/// `Branch` with `yes` and `no` both leading to one action, `count` times over.
#[test]
fn many_branches_that_meet_again_stay_small_and_run() {
    let mut g = NodeGraph::default();
    let mut from = vec![(node(&mut g, NodeKind::OnStart), "Out")];
    for _ in 0..40 {
        let branch = node(&mut g, NodeKind::Branch);
        for (id, out) in from.drain(..) {
            wire(&mut g, id, out, branch, "In");
        }
        from = vec![(branch, "True"), (branch, "False")];
    }
    let set = node(&mut g, set_var("end"));
    let one = num(&mut g, 1.0);
    wire(&mut g, one, "Value", set, "Value");
    for (id, out) in from {
        wire(&mut g, id, out, set, "In");
    }
    g.auto_layout(); // took twice as long for every branch, too

    let size = generate_graph(&g).source.len();
    assert!(size < 20_000, "40 branches made {size} bytes of script");
    let played = play(g, 0);
    assert_eq!(played.logs, Vec::<String>::new());
    assert_eq!(played.var("end"), Some(1.0));
}

#[test]
fn a_variable_set_by_a_shared_action_is_seen_by_the_action_after_it() {
    let mut g = NodeGraph::default();
    let (start, update) = (node(&mut g, NodeKind::OnStart), node(&mut g, NodeKind::OnUpdate));
    let seq = node(&mut g, NodeKind::Sequence { outputs: 2 });
    wire(&mut g, start, "Out", seq, "In");
    let (set, five) = (node(&mut g, set_var("x")), num(&mut g, 5.0));
    wire(&mut g, five, "Value", set, "Value");
    wire(&mut g, seq, "0", set, "In");
    wire(&mut g, update, "Out", set, "In");
    let get = node(&mut g, get_var("x"));
    let log = log_of(&mut g, get, "Value");
    wire(&mut g, seq, "1", log, "In");

    assert_eq!(play(g, 0).logs, ["5"]);
}

#[test]
fn an_unset_value_works_as_a_branch_condition() {
    let mut g = NodeGraph::default();
    let start = node(&mut g, NodeKind::OnStart);
    let (branch, open) =
        (node(&mut g, NodeKind::Branch), node(&mut g, NodeKind::GetGlobal { name: "open".into() }));
    wire(&mut g, start, "Out", branch, "In");
    wire(&mut g, open, "Value", branch, "Cond");
    let shut = text(&mut g, "shut");
    let log = log_of(&mut g, shut, "Value");
    wire(&mut g, branch, "False", log, "In");
    assert_eq!(play(g, 0).logs, ["shut"]);
}

#[test]
fn math_and_compare_do_what_their_sign_says() {
    for (sign, want) in [("+", "7"), ("-", "3"), ("*", "10"), ("/", "2.5")] {
        let mut g = NodeGraph::default();
        let start = node(&mut g, NodeKind::OnStart);
        let math = node(&mut g, NodeKind::MathOp { op: MathOp::parse(sign).unwrap() });
        let (a, b) = (num(&mut g, 5.0), num(&mut g, 2.0));
        wire(&mut g, a, "Value", math, "A");
        wire(&mut g, b, "Value", math, "B");
        let log = log_of(&mut g, math, "Result");
        wire(&mut g, start, "Out", log, "In");
        assert_eq!(play(g, 0).logs, [want], "5 {sign} 2");
    }
    for (sign, want) in [(">", true), ("<", false), ("=", false), ("!=", true), ("<=", false)] {
        let mut g = NodeGraph::default();
        let start = node(&mut g, NodeKind::OnStart);
        let cmp = node(&mut g, NodeKind::CompareFloat { op: CmpOp::parse(sign).unwrap() });
        let a = num(&mut g, 5.0);
        wire(&mut g, a, "Value", cmp, "A");
        let log = log_of(&mut g, cmp, "Bool");
        wire(&mut g, start, "Out", log, "In");
        assert_eq!(play(g, 0).logs, [want.to_string()], "5 {sign} 0");
    }
}

#[test]
fn add_edge_refuses_wires_that_cannot_work() {
    let mut g = NodeGraph::default();
    let (start, log) = (node(&mut g, NodeKind::OnStart), node(&mut g, NodeKind::Log));
    assert!(!g.add_edge(start, 0, log, 1), "an exec output into a value input");
    assert!(!g.add_edge(start, 0, log, 2), "an output into an output");
    assert!(!g.add_edge(start, 0, log, 9), "a port that does not exist");
    assert!(g.edges.is_empty());
}

/// Whatever is wired to whatever, the worst that may happen is a logged error.
#[test]
fn random_graphs_play_without_crashing() {
    for seed in 0..40 {
        play(super::codegen_tests::random_graph(seed), 3);
    }
}

/// A damaged file can hold a chain of any length, and any number of outputs.
#[test]
fn absurd_graphs_from_a_damaged_file_do_not_overflow_the_stack() {
    let mut g = NodeGraph::default();
    let mut nodes = vec![Node { id: 0, kind: NodeKind::OnStart, x: 0, y: 0 }];
    let mut edges = Vec::new();
    for id in 1..5_000u32 {
        // Alternate straight chains and nesting, with a long sum beside them.
        let outputs = usize::MAX;
        let kind = if id % 2 == 0 { NodeKind::Sequence { outputs } } else { NodeKind::ClearHUD };
        let from_port = if id == 1 { 0 } else { 1 };
        nodes.push(Node { id, kind, x: 0, y: 0 });
        edges.push(Edge { from_node: id - 1, from_port, to_node: id, to_port: 0 });
    }
    for id in 5_000..10_000u32 {
        nodes.push(Node { id, kind: NodeKind::MathOp { op: MathOp::Add }, x: 0, y: 0 });
        edges.push(Edge { from_node: id + 1, from_port: 2, to_node: id, to_port: 0 });
    }
    nodes.push(Node { id: 20_000, kind: NodeKind::Log, x: 0, y: 0 });
    edges.push(Edge { from_node: 0, from_port: 0, to_node: 20_000, to_port: 0 });
    edges.push(Edge { from_node: 5_000, from_port: 2, to_node: 20_000, to_port: 1 });
    g.nodes = nodes;
    g.edges = edges;
    let result = generate_graph(&g);
    assert_eq!(result.warnings.len(), 2, "both limits are reported: {:?}", result.warnings);
}

/// Two objects with the same graph, each adding 1 to a global and a persistent
/// value every step. With Set Global one of the two was lost.
#[test]
fn r178_two_objects_can_add_to_one_global_in_the_same_step() {
    let mut g = NodeGraph::default();
    let update = node(&mut g, NodeKind::OnUpdate);
    let one = num(&mut g, 1.0);
    let add = node(&mut g, NodeKind::AddGlobal { name: "score".into() });
    let keep = node(&mut g, NodeKind::AddPersistent { name: "score".into() });
    wire(&mut g, update, "Out", add, "In");
    wire(&mut g, one, "Value", add, "Amount");
    wire(&mut g, add, "Out", keep, "In");
    wire(&mut g, one, "Value", keep, "Amount");
    // A node after it sees the new total.
    let get = node(&mut g, NodeKind::GetGlobal { name: "score".into() });
    let log = log_of(&mut g, get, "Value");
    wire(&mut g, keep, "Out", log, "In");

    let mut level = LevelData::with_player(10, 10);
    for x in [2, 4] {
        let mut tile = ObjectRecord::from(TileRecord::new(
            x,
            2,
            0,
            'n',
            Color::White,
            Color::Reset,
            false,
            true,
            "npc",
        ));
        tile.graph = Some(g.clone());
        level.objects.insert(0, tile);
    }
    let text = ron::to_string(&level).unwrap();
    let mut sim = Simulation::new(LevelData::from_ron("saved.level", &text).unwrap());
    sim.on_start();
    let mut logs = Vec::new();
    for _ in 0..3 {
        let out = sim.tick(TickInput {
            input: &InputSnapshot::default(),
            mouse: MouseSnapshot::default(),
            gamepad: &GamepadSnapshot::default(),
            external_commands: &[],
        });
        logs.extend(out.logs.into_iter().map(|l| l.text));
    }
    assert_eq!(logs, ["1", "2", "3", "4", "5", "6"]);
    assert_eq!(sim.globals().get("score").and_then(number), Some(6.0));
    assert_eq!(sim.state.persistent.get("score").and_then(number), Some(6.0));
}
