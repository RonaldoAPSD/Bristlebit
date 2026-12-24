// graph/codegen.rs — turns a node graph into Rhai source.
//
// The generated script is ordinary Rhai: one lifecycle function for each kind
// of event the graph uses, plus small helper functions. Reading it top to
// bottom should tell the same story as the graph. A counter comes out as:
//
//     fn on_update(id, ctx) {
//         let mem = #{};
//         let v2_0 = mem["v:x"] ?? ctx.get_var(id, "x") ?? 0.0;
//         let v3_2 = __graph_add(v2_0, 1.000000);
//         mem["v:x"] = v3_2; ctx.set_var(id, "x", v3_2);
//     }
//
// Four ideas explain the rest of the file (step 1-4, docs/roadmap.md):
//
// 1. `mem` is a map that lives for one call of one lifecycle function. The
//    engine applies a script's writes after the script has finished, so
//    `set_var` followed by `get_var` still reads the old value. A graph's
//    author expects the new one, so every write also goes into `mem`, and
//    every read looks there first. Being a map, it is not tied to a `{ }`
//    block: what one arm of a Branch stores, the nodes after it can read.
// 2. Values are worked out once per action, into `let` lines just before it.
//    Two wires from one node then cost one evaluation, not two, and a long
//    sum never becomes one deeply nested expression.
// 3. An action that several wires lead to becomes a function of its own,
//    `__graph_node_<id>`, called from each place. Copying it instead would
//    double the script at every point where two paths meet.
// 4. Each input port says what type it wants (`DataType`), and a wired value
//    is converted on the way in. Numbers fit everywhere: into whole-number
//    inputs, and into text.
//
// A graph can come from a hand-edited level file, so nothing here trusts it:
// loops are cut, nesting is limited, and every typed text is escaped.

use super::*;
use std::collections::{BTreeMap, BTreeSet};

/// How deep actions may nest (a Branch inside a Branch...) and how long a
/// chain of value nodes may be. Far beyond anything drawn by hand; the limit
/// is there so a damaged level file cannot overflow the stack.
const MAX_NESTING: usize = 100;

/// The helper functions a generated script can call, as `(name, source)`. Only
/// the ones a graph uses are written into it.
const HELPERS: [(&str, &str); 5] = [
    // Text joins, numbers add. So "Score: " + 5 reads "Score: 5".
    (
        "__graph_add",
        r#"fn __graph_add(a, b) {
    if type_of(a) == "string" || type_of(b) == "string" {
        __graph_text(a) + __graph_text(b)
    } else {
        a + b
    }
}
"#,
    ),
    // Any number counts as true unless it is 0, like an unset value.
    (
        "__graph_bool",
        r#"fn __graph_bool(v) {
    if type_of(v) == "bool" { v } else { v != 0 && v != () && v != "" }
}
"#,
    ),
    // Drops the fraction, as positions on the grid do. The limits keep
    // `to_int` from failing on a number too large for it.
    (
        "__graph_int",
        r#"fn __graph_int(v) {
    if type_of(v) != "f64" { return v; }
    if v != v { return 0; }
    if v > 9000000000000000.0 { return 9000000000000000; }
    if v < -9000000000000000.0 { return -9000000000000000; }
    v.to_int()
}
"#,
    ),
    (
        "__graph_num",
        r#"fn __graph_num(v) {
    if type_of(v) == "i64" { v.to_float() } else { v }
}
"#,
    ),
    // A whole number shows without ".0": graph numbers are all decimals
    // inside, and nobody wants a score of "5.0".
    (
        "__graph_text",
        r#"fn __graph_text(v) {
    if type_of(v) == "string" { return v; }
    if v == () { return ""; }
    if type_of(v) == "f64" && v == v.floor() && v.abs() < 9000000000000000.0 {
        return v.to_int().to_string();
    }
    v.to_string()
}
"#,
    ),
];

/// What `generate_graph` returns: the Rhai source, the lifecycle functions it
/// defines (for `shared_functions` below), and warnings about anything
/// it had to leave out. `simulation/spawn.rs` puts the warnings in the console.
pub struct GraphSource {
    pub source: String,
    pub defined_fns: Vec<&'static str>,
    pub warnings: Vec<String>,
}

/// Everything one `generate_graph` call keeps track of.
struct Gen<'a> {
    graph: &'a NodeGraph,
    nodes: BTreeMap<NodeId, &'a Node>,
    /// Where each exec output leads, in the order the wires were drawn.
    exec: BTreeMap<(NodeId, usize), Vec<NodeId>>,
    /// Actions that more than one wire leads to: each becomes a function.
    shared: BTreeSet<NodeId>,
    /// Shared actions already called from somewhere, and those of them whose
    /// function is still to be written.
    called: BTreeSet<NodeId>,
    to_write: Vec<NodeId>,
    /// The `let` lines for the action being generated, and the name each
    /// value got. Both start empty for every action.
    setup: String,
    values: BTreeMap<(NodeId, usize), String>,
    indent: String,
    /// Value nodes being worked out right now: meeting one again is a loop.
    on_path: BTreeSet<NodeId>,
    nesting: usize,
    /// Whether `other` (what was bumped into) exists in the current function.
    has_other: bool,
    helpers: BTreeSet<&'static str>,
    warnings: Vec<String>,
}

pub fn generate_graph(graph: &NodeGraph) -> GraphSource {
    let mut gen = Gen::new(graph);
    let mut bodies: [(&'static str, &str, String); 3] = [
        ("on_start", "id, ctx", String::new()),
        ("on_update", "id, ctx", String::new()),
        ("on_collide", "id, other, ctx", String::new()),
    ];

    for node in &graph.nodes {
        // Which function the event lives in, and what has to be true first.
        let (slot, condition) = match &node.kind {
            NodeKind::OnStart => (0, None),
            NodeKind::OnUpdate => (1, None),
            NodeKind::OnKeyHeld { key } => {
                (1, Some(format!("ctx.is_held({})", escape_rhai_string(key))))
            }
            NodeKind::OnKeyPress { key } => {
                (1, Some(format!("ctx.just_pressed({})", escape_rhai_string(key))))
            }
            NodeKind::OnCollide { tag_filter } if tag_filter.is_empty() => (2, None),
            NodeKind::OnCollide { tag_filter } => {
                (2, Some(format!("ctx.get_tag(other) == {}", escape_rhai_string(tag_filter))))
            }
            _ => continue,
        };
        gen.has_other = slot == 2;
        // Every event's exec output is its first port.
        let depth = if condition.is_some() { 2 } else { 1 };
        let body = gen.chain(node.id, 0, depth);
        if body.is_empty() {
            continue;
        }
        match condition {
            Some(c) => bodies[slot].2 += &format!("    if {c} {{\n{body}    }}\n"),
            None => bodies[slot].2 += &body,
        }
    }

    // Only functions with something in them are written. Rhai refuses a script
    // that defines a function twice, so an empty `on_update` here would clash
    // with a real one in the script file on the same object.
    let mut source = String::new();
    let mut defined_fns = Vec::new();
    for (name, params, body) in bodies {
        if !body.is_empty() {
            source += &format!("fn {name}({params}) {{\n    let mem = #{{}};\n{body}}}\n");
            defined_fns.push(name);
        }
    }
    // Writing one shared action can call others for the first time, so this
    // runs until none are left. Each is written once.
    gen.has_other = true;
    while let Some(id) = gen.to_write.pop() {
        let (mut body, next) = gen.action(id, 1);
        if let Some(port) = next {
            body += &gen.chain(id, port, 1);
        }
        source +=
            &format!("fn __graph_node_{id}(id, other, ctx, mem) {{\n{body}    return mem;\n}}\n");
    }
    for (name, text) in HELPERS {
        if gen.helpers.contains(name) {
            source += text;
        }
    }
    GraphSource { source, defined_fns, warnings: gen.warnings }
}

/// Cheap textual check for whether `src` defines a Rhai function named
/// `name` — good enough for the `shared_functions` below, not a
/// substitute for actually parsing the file (this only needs to catch the
/// common case of a level author accidentally naming a script function the
/// graph already owns, R34).
fn file_defines_fn(src: &str, name: &str) -> bool {
    let needle = format!("fn {}", name);
    src.match_indices(&needle).any(|(i, _)| src[i + needle.len()..].trim_start().starts_with('('))
}

/// Which of the graph's event functions (`GraphSource::defined_fns`) the
/// object's own script file also defines (R34). Rhai refuses a script with two
/// functions of the same name, so `simulation/graph_scripts.rs` reports these
/// by name instead of joining the two and leaving the author with a parser
/// message.
pub fn shared_functions<S: AsRef<str>>(defined_fns: &[S], file_src: &str) -> Vec<String> {
    defined_fns
        .iter()
        .map(|name| name.as_ref())
        .filter(|name| file_defines_fn(file_src, name))
        .map(str::to_string)
        .collect()
}

/// Escapes `s` into a double-quoted Rhai string literal — every character
/// that would otherwise end the literal early or inject a control character
/// is backslash-escaped. Every value the author typed (a tag, a path, a
/// variable or timer name, a text node's own text) reaches the source through
/// here, so none of them can add code of their own.
fn escape_rhai_string(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out.push('"');
    out
}

/// Whether `node`'s port number `port` exists and is of this direction and kind.
fn port_is(node: &Node, port: usize, dir: PortDir, kind: PortKind) -> bool {
    ports_for(&node.kind).get(port).is_some_and(|p| p.dir == dir && p.kind == kind)
}

impl<'a> Gen<'a> {
    fn new(graph: &'a NodeGraph) -> Self {
        let nodes: BTreeMap<NodeId, &Node> = graph.nodes.iter().map(|n| (n.id, n)).collect();
        let mut exec: BTreeMap<(NodeId, usize), Vec<NodeId>> = BTreeMap::new();
        for e in &graph.edges {
            let (Some(from), Some(to)) = (nodes.get(&e.from_node), nodes.get(&e.to_node)) else {
                continue;
            };
            if port_is(from, e.from_port, PortDir::Out, PortKind::Exec)
                && port_is(to, e.to_port, PortDir::In, PortKind::Exec)
            {
                let targets = exec.entry((e.from_node, e.from_port)).or_default();
                if !targets.contains(&e.to_node) {
                    targets.push(e.to_node);
                }
            }
        }
        let mut gen = Gen {
            graph,
            nodes,
            exec,
            shared: BTreeSet::new(),
            called: BTreeSet::new(),
            to_write: Vec::new(),
            setup: String::new(),
            values: BTreeMap::new(),
            indent: String::new(),
            on_path: BTreeSet::new(),
            nesting: 0,
            has_other: false,
            helpers: BTreeSet::new(),
            warnings: Vec::new(),
        };
        gen.cut_loops_and_find_shared();
        gen
    }

    /// Follows every exec wire from the events. A wire back to an action that
    /// led here is a loop, which would never end: it is removed, with a
    /// warning. `NodeGraph::add_edge` already refuses to draw one, so only a
    /// hand-edited level has them. Then marks the actions that more than one
    /// remaining wire leads to.
    ///
    /// The walk keeps its own stack instead of calling itself, because a
    /// chain can be as long as the level file likes.
    fn cut_loops_and_find_shared(&mut self) {
        let mut outs: BTreeMap<NodeId, Vec<(usize, NodeId)>> = BTreeMap::new();
        for (&(from, port), targets) in &self.exec {
            outs.entry(from).or_default().extend(targets.iter().map(|&to| (port, to)));
        }
        let mut arrivals: BTreeMap<NodeId, usize> = BTreeMap::new();
        let mut seen: BTreeSet<NodeId> = BTreeSet::new();
        let mut active: BTreeSet<NodeId> = BTreeSet::new();
        for event in self.graph.nodes.iter().filter(|n| n.kind.is_event()) {
            if !seen.insert(event.id) {
                continue;
            }
            active.insert(event.id);
            let mut stack = vec![(event.id, 0usize)];
            while let Some((node, next)) = stack.last_mut() {
                let node = *node;
                let Some(&(port, to)) = outs.get(&node).and_then(|o| o.get(*next)) else {
                    active.remove(&node);
                    stack.pop();
                    continue;
                };
                *next += 1;
                if active.contains(&to) {
                    if let Some(targets) = self.exec.get_mut(&(node, port)) {
                        targets.retain(|&t| t != to);
                    }
                    self.warn(format!(
                        "the graph's actions run in a loop at node {to}; the wire back to it is ignored"
                    ));
                    continue;
                }
                *arrivals.entry(to).or_default() += 1;
                if seen.insert(to) {
                    active.insert(to);
                    stack.push((to, 0));
                }
            }
        }
        self.shared = arrivals.into_iter().filter(|&(_, n)| n > 1).map(|(id, _)| id).collect();
    }

    /// The code for everything wired to one exec output, following the wires
    /// to their end. Long chains are a loop here; only a fork (Branch,
    /// Sequence, or two wires on one output) goes a level deeper.
    fn chain(&mut self, from: NodeId, port: usize, depth: usize) -> String {
        if self.nesting >= MAX_NESTING {
            self.warn(format!(
                "the graph is nested too deeply at node {from}; the rest is ignored"
            ));
            return String::new();
        }
        self.nesting += 1;
        let mut out = String::new();
        let mut at = Some((from, port));
        while let Some(here) = at.take() {
            let targets = self.exec.get(&here).cloned().unwrap_or_default();
            for (i, &to) in targets.iter().enumerate() {
                if self.shared.contains(&to) {
                    if self.called.insert(to) {
                        self.to_write.push(to);
                    }
                    let other = self.other();
                    out += &format!(
                        "{}mem = __graph_node_{to}(id, {other}, ctx, mem);\n",
                        "    ".repeat(depth)
                    );
                    continue;
                }
                let (code, next) = self.action(to, depth);
                out += &code;
                if let Some(next) = next {
                    if i + 1 == targets.len() {
                        at = Some((to, next));
                    } else {
                        out += &self.chain(to, next, depth);
                    }
                }
            }
        }
        self.nesting -= 1;
        out
    }

    /// Notes a problem once, however many wires run into it.
    fn warn(&mut self, warning: String) {
        if !self.warnings.contains(&warning) {
            self.warnings.push(warning);
        }
    }

    /// What was bumped into. Outside a collision there is nothing: -1.
    fn other(&self) -> &'static str {
        if self.has_other {
            "other"
        } else {
            "-1"
        }
    }

    /// The code for one action, and the exec output that carries on from it.
    fn action(&mut self, id: NodeId, depth: usize) -> (String, Option<usize>) {
        let Some(&node) = self.nodes.get(&id) else { return (String::new(), None) };
        let ind = "    ".repeat(depth);
        self.setup.clear();
        self.values.clear();
        self.indent = ind.clone();
        let a = self.inputs(node);
        let mut out = std::mem::take(&mut self.setup);
        let exec_outs: Vec<usize> = ports_for(&node.kind)
            .iter()
            .enumerate()
            .filter(|(_, p)| p.dir == PortDir::Out && p.kind == PortKind::Exec)
            .map(|(i, _)| i)
            .collect();

        let line = match &node.kind {
            NodeKind::Branch => {
                let yes = self.chain(id, exec_outs[0], depth + 1);
                let no = self.chain(id, exec_outs[1], depth + 1);
                out += &format!("{ind}if {} {{\n{yes}{ind}}} else {{\n{no}{ind}}}\n", a[0]);
                return (out, None);
            }
            NodeKind::Sequence { .. } => {
                for port in exec_outs {
                    out += &self.chain(id, port, depth);
                }
                return (out, None);
            }
            NodeKind::SetVelocity => format!("ctx.set_velocity(id, {}, {});", a[0], a[1]),
            NodeKind::SetPosition => format!("ctx.set_position(id, {}, {});", a[0], a[1]),
            NodeKind::Despawn => "ctx.despawn(id);".into(),
            NodeKind::Spawn => format!(
                "mem[\"n:{id}\"] = ctx.spawn_entity({}, {}, {}, {});",
                a[0], a[2], a[3], a[1]
            ),
            NodeKind::LoadLevel { path } => {
                format!("ctx.load_level({});", escape_rhai_string(path))
            }
            NodeKind::PlaySound { path } => {
                format!("ctx.play_sound({});", escape_rhai_string(path))
            }
            NodeKind::Log => format!("ctx.log({});", a[0]),
            NodeKind::SetGlyph => format!("ctx.set_glyph(id, {});", a[0]),
            NodeKind::DrawHUD => {
                format!("ctx.draw_hud({}, {}, {}, \"White\", \"Reset\");", a[0], a[1], a[2])
            }
            NodeKind::SetVar { name } => {
                let (key, name) = (mem_key("v", name), escape_rhai_string(name));
                format!("mem[{key}] = {0}; ctx.set_var(id, {name}, {0});", a[0])
            }
            NodeKind::SetGlobal { name } => {
                let (key, name) = (mem_key("g", name), escape_rhai_string(name));
                format!("mem[{key}] = {0}; ctx.set_global({name}, {0});", a[0])
            }
            NodeKind::AddGlobal { name } => {
                // Gives back the new total, for the nodes after this one.
                let (key, name) = (mem_key("g", name), escape_rhai_string(name));
                format!("mem[{key}] = ctx.add_global({name}, {});", a[0])
            }
            NodeKind::SetPersistent { name } => {
                let (key, name) = (mem_key("p", name), escape_rhai_string(name));
                format!("mem[{key}] = {0}; ctx.set_persistent({name}, {0});", a[0])
            }
            NodeKind::AddPersistent { name } => {
                // Gives back the new total, for the nodes after this one.
                let (key, name) = (mem_key("p", name), escape_rhai_string(name));
                format!("mem[{key}] = ctx.add_persistent({name}, {});", a[0])
            }
            NodeKind::SetCamera => format!("ctx.set_camera({}, {});", a[0], a[1]),
            NodeKind::ShakeCamera => format!("ctx.shake_camera({}, {});", a[0], a[1]),
            NodeKind::StartTimer { name } => {
                format!("ctx.start_timer({}, {});", escape_rhai_string(name), a[0])
            }
            NodeKind::CancelTimer { name } => {
                format!("ctx.cancel_timer({});", escape_rhai_string(name))
            }
            NodeKind::SetVisible => format!("ctx.set_visible(id, {});", a[0]),
            NodeKind::SetZOrder => format!("ctx.set_layer_order(id, {});", a[0]),
            NodeKind::PlayMusic { path } => {
                format!("ctx.play_music({});", escape_rhai_string(path))
            }
            NodeKind::StopMusic => "ctx.stop_music();".into(),
            NodeKind::SetColor => format!("ctx.set_tint(id, {}, {});", a[0], a[1]),
            NodeKind::DrawBox => format!("ctx.draw_box({});", a.join(", ")),
            NodeKind::FillRect => format!("ctx.fill_rect({});", a.join(", ")),
            NodeKind::ClearHUD => "ctx.clear_hud();".into(),
            NodeKind::SetColliderLayer => format!("ctx.set_collider_layer({}, {});", a[0], a[1]),
            // Events and value nodes have no exec input, so none gets here.
            _ => return (String::new(), None),
        };
        out += &format!("{ind}{line}\n");
        (out, exec_outs.first().copied())
    }

    /// An expression for each of `node`'s data inputs, in port order.
    fn inputs(&mut self, node: &Node) -> Vec<String> {
        ports_for(&node.kind)
            .iter()
            .enumerate()
            .filter(|(_, p)| p.dir == PortDir::In && p.kind == PortKind::Data)
            .map(|(port, p)| self.input(node.id, port, p.data_type))
            .collect()
    }

    /// One data input: what is wired to it, converted to the port's type, or
    /// that type's default when nothing usable is.
    fn input(&mut self, node: NodeId, port: usize, want: DataType) -> String {
        let default = want.default_literal().to_string();
        let Some(edge) = self.graph.data_in_edge(node, port) else { return default };
        let (from, from_port) = (edge.from_node, edge.from_port);
        let Some(&source) = self.nodes.get(&from) else { return default };
        if !port_is(source, from_port, PortDir::Out, PortKind::Data) {
            return default;
        }
        if self.on_path.len() >= MAX_NESTING || !self.on_path.insert(from) {
            self.warn(format!(
                "the graph's values run in a loop, or a very long chain, at node {from}; a default value is used there"
            ));
            return default;
        }
        let value = self.value(source, from_port);
        self.on_path.remove(&from);
        self.convert(want, value)
    }

    fn convert(&mut self, want: DataType, value: String) -> String {
        let helper = match want {
            // Text and numbers typed into a node already are what they are.
            DataType::String if value.starts_with('"') => return value,
            DataType::Float if value.parse::<f64>().is_ok() => return value,
            DataType::String => self.helper("__graph_text"),
            DataType::Float => self.helper("__graph_num"),
            DataType::Int | DataType::Entity => self.helper("__graph_int"),
            DataType::Bool => self.helper("__graph_bool"),
            DataType::Array | DataType::Any => return value,
        };
        format!("{helper}({value})")
    }

    fn helper(&mut self, name: &'static str) -> &'static str {
        self.helpers.insert(name);
        name
    }

    /// A short expression for one output of a value node: a literal, or the
    /// name of a `let` this adds to `setup`.
    fn value(&mut self, node: &Node, port: usize) -> String {
        match &node.kind {
            // "inf" and "nan" are numbers to Rust, and not to Rhai.
            NodeKind::FloatLit { value } if !value.is_finite() => return "0.0".into(),
            NodeKind::FloatLit { value } => return format!("{value:.6}"),
            NodeKind::StringLit { value } => return escape_rhai_string(value),
            _ => {}
        }
        if let Some(name) = self.values.get(&(node.id, port)) {
            return name.clone();
        }
        let a = self.inputs(node);
        let expr = self.expression(node, port, &a);
        let name = format!("v{}_{port}", node.id);
        let ind = &self.indent;
        let is_random = matches!(
            node.kind,
            NodeKind::RandomInt
                | NodeKind::RandomFloat
                | NodeKind::RandomBool
                | NodeKind::RandomChoice
        );
        if is_random {
            // One roll per event, kept in `mem`: a dice node wired to both the
            // score and the screen must show the number that was scored.
            let key = format!("mem[\"n:{}\"]", node.id);
            self.setup += &format!("{ind}if {key} == () {{ {key} = {expr}; }}\n");
            self.setup += &format!("{ind}let {name} = {key};\n");
        } else {
            self.setup += &format!("{ind}let {name} = {expr};\n");
        }
        self.values.insert((node.id, port), name.clone());
        name
    }

    fn expression(&mut self, node: &Node, port: usize, a: &[String]) -> String {
        match &node.kind {
            NodeKind::GetPosition if port == 0 => "ctx.get_x(id)".into(),
            NodeKind::GetPosition => "ctx.get_y(id)".into(),
            NodeKind::GetVelocity if port == 0 => "ctx.get_vel_x(id)".into(),
            NodeKind::GetVelocity => "ctx.get_vel_y(id)".into(),
            NodeKind::GetTag => "ctx.get_tag(id)".into(),
            NodeKind::GetDelta | NodeKind::OnUpdate => "ctx.get_delta()".into(),
            NodeKind::OnCollide { .. } => self.other().into(),
            // Set when the Spawn action ran; -1, "no entity", if it has not.
            NodeKind::Spawn => format!("mem[\"n:{}\"] ?? -1", node.id),
            NodeKind::CompareFloat { op } => format!("{} {} {}", a[0], op.as_str(), a[1]),
            NodeKind::MathOp { op: MathOp::Add } => {
                self.helper("__graph_text");
                format!("{}({}, {})", self.helper("__graph_add"), a[0], a[1])
            }
            // Through decimals, so 1 / 2 is 0.5 even for two whole numbers.
            NodeKind::MathOp { op } => {
                let left = self.convert(DataType::Float, a[0].clone());
                let right = self.convert(DataType::Float, a[1].clone());
                format!("{left} {} {right}", op.as_str())
            }
            // A value nobody has set yet counts as 0 (R143, R144).
            NodeKind::GetVar { name } => {
                format!(
                    "mem[{}] ?? ctx.get_var(id, {}) ?? 0.0",
                    mem_key("v", name),
                    escape_rhai_string(name)
                )
            }
            NodeKind::GetGlobal { name } => {
                format!(
                    "mem[{}] ?? ctx.get_global({}) ?? 0.0",
                    mem_key("g", name),
                    escape_rhai_string(name)
                )
            }
            NodeKind::GetPersistent { name } => {
                format!(
                    "mem[{}] ?? ctx.get_persistent({}) ?? 0.0",
                    mem_key("p", name),
                    escape_rhai_string(name)
                )
            }
            NodeKind::GetMousePos if port == 0 => "ctx.get_mouse_world_x()".into(),
            NodeKind::GetMousePos => "ctx.get_mouse_world_y()".into(),
            NodeKind::IsSolidAt => format!("ctx.is_solid_at({}, {})", a[0], a[1]),
            NodeKind::GetEntityAt => format!("ctx.get_entity_at({}, {})", a[0], a[1]),
            NodeKind::GetDistance => format!("ctx.get_distance({}, {})", a[0], a[1]),
            NodeKind::GetAngleTo => format!("ctx.get_angle_to({}, {})", a[0], a[1]),
            NodeKind::TimerDone { name } => format!("ctx.timer_done({})", escape_rhai_string(name)),
            NodeKind::RandomInt => format!("ctx.random_int({}, {})", a[0], a[1]),
            NodeKind::RandomFloat => "ctx.random_float()".into(),
            NodeKind::RandomBool => format!("ctx.random_bool({})", a[0]),
            NodeKind::RandomChoice => format!("ctx.random_choice({})", a[0]),
            NodeKind::GetElapsed => "ctx.get_elapsed()".into(),
            NodeKind::EntityExists => format!("ctx.entity_exists({})", a[0]),
            NodeKind::HasTag => format!("ctx.has_tag({}, {})", a[0], a[1]),
            NodeKind::GetColliderLayer => format!("ctx.get_collider_layer({})", a[0]),
            NodeKind::FindEntitiesInRect => {
                format!("ctx.find_entities_in_rect({})", a.join(", "))
            }
            NodeKind::CountByTag => format!("ctx.count_by_tag({})", a[0]),
            NodeKind::FindByTag => format!("ctx.find_by_tag({})", a[0]),
            NodeKind::FindAllByTag => format!("ctx.find_all_by_tag({})", a[0]),
            NodeKind::MouseLeftPressed => "ctx.mouse_left_pressed()".into(),
            NodeKind::MouseLeftHeld => "ctx.mouse_left_held()".into(),
            // Actions other than Spawn have no data output.
            _ => "0.0".into(),
        }
    }
}

/// The key a named value has in `mem`. The prefix keeps a variable, a global
/// and a persistent value of the same name apart.
fn mem_key(prefix: &str, name: &str) -> String {
    escape_rhai_string(&format!("{prefix}:{name}"))
}

#[cfg(test)]
#[path = "codegen_tests.rs"]
mod codegen_tests;

#[cfg(test)]
#[path = "graph_run_tests.rs"]
mod graph_run_tests;
