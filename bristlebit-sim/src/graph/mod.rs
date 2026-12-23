// graph/mod.rs — Node graph data model and Rhai codegen.
//
// Was `editor/node_graph/` until Step 5a (docs/bristlebit-phase5-plan.md) moved
// it to the crate root: `level.rs`'s `TileRecord.graph` field and
// `play/spawn.rs`'s runtime combine both need these types and
// `generate_graph`, and neither should depend on the editor to get them —
// that dependency edge (`level.rs` → `editor::node_graph`) was one of the
// ones blocking the eventual `bristlebit-sim` / `bristlebit` / `bristlebit-editor`
// workspace split (Phase 5 plan §5.5/step 5i).
//
// This module is data + codegen only — no rendering. The node graph
// *editor's* drawing and hit-testing (what used to be `node_graph/ui.rs`)
// stayed behind in `editor::graph_ui`, which depends on this module plus
// the renderer.

use serde::{Deserialize, Serialize};

mod codegen;

pub use codegen::*;

pub type NodeId = u32;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum CmpOp {
    Gt,
    Lt,
    Eq,
    Ne,
    Ge,
    Le,
}

impl CmpOp {
    pub fn as_str(self) -> &'static str {
        match self {
            CmpOp::Gt => ">",
            CmpOp::Lt => "<",
            CmpOp::Eq => "==",
            CmpOp::Ne => "!=",
            CmpOp::Ge => ">=",
            CmpOp::Le => "<=",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            CmpOp::Gt => "GT",
            CmpOp::Lt => "LT",
            CmpOp::Eq => "EQ",
            CmpOp::Ne => "NE",
            CmpOp::Ge => "GE",
            CmpOp::Le => "LE",
        }
    }
    /// Reads what the author typed into the node: a sign, or the label above.
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text.trim().to_ascii_uppercase().as_str() {
            ">" | "GT" => CmpOp::Gt,
            "<" | "LT" => CmpOp::Lt,
            "=" | "==" | "EQ" => CmpOp::Eq,
            "!=" | "<>" | "NE" => CmpOp::Ne,
            ">=" | "GE" => CmpOp::Ge,
            "<=" | "LE" => CmpOp::Le,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MathOp {
    Add,
    Sub,
    Mul,
    Div,
}

impl MathOp {
    pub fn as_str(self) -> &'static str {
        match self {
            MathOp::Add => "+",
            MathOp::Sub => "-",
            MathOp::Mul => "*",
            MathOp::Div => "/",
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            MathOp::Add => "Add",
            MathOp::Sub => "Sub",
            MathOp::Mul => "Mul",
            MathOp::Div => "Div",
        }
    }
    /// Reads what the author typed into the node: a sign, or the label above.
    pub fn parse(text: &str) -> Option<Self> {
        Some(match text.trim().to_ascii_uppercase().as_str() {
            "+" | "ADD" => MathOp::Add,
            "-" | "SUB" => MathOp::Sub,
            "*" | "X" | "MUL" => MathOp::Mul,
            "/" | "DIV" => MathOp::Div,
            _ => return None,
        })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum NodeKind {
    OnStart,
    OnUpdate,
    OnKeyHeld { key: String },
    OnKeyPress { key: String },
    OnCollide { tag_filter: String },
    Branch,
    Sequence { outputs: usize },
    SetVelocity,
    SetPosition,
    Despawn,
    Spawn,
    LoadLevel { path: String },
    PlaySound { path: String },
    Log,
    SetGlyph,
    DrawHUD,
    GetPosition,
    GetVelocity,
    GetTag,
    GetDelta,
    FloatLit { value: f64 },
    StringLit { value: String },
    CompareFloat { op: CmpOp },
    MathOp { op: MathOp },
    GetVar { name: String },
    SetVar { name: String },

    // V0.4 Additions
    GetGlobal { name: String },
    SetGlobal { name: String },
    GetPersistent { name: String },
    SetPersistent { name: String },
    GetMousePos,
    IsSolidAt,
    GetEntityAt,
    GetDistance,
    GetAngleTo,
    SetCamera,
    ShakeCamera,
    StartTimer { name: String },
    TimerDone { name: String },
    CancelTimer { name: String },
    SetVisible,
    SetZOrder,

    // Final Parity Additions
    PlayMusic { path: String },
    StopMusic,
    SetColor,
    DrawBox,
    FillRect,
    ClearHUD,
    RandomInt,
    RandomFloat,
    RandomBool,
    RandomChoice,
    GetElapsed,
    EntityExists,
    HasTag,
    GetColliderLayer,
    SetColliderLayer,
    FindEntitiesInRect,
    CountByTag,
    FindByTag,
    FindAllByTag,
    MouseLeftPressed,
    MouseLeftHeld,
}

impl NodeKind {
    pub fn title(&self) -> String {
        match self {
            NodeKind::OnStart => "On Start".into(),
            NodeKind::OnUpdate => "On Update".into(),
            NodeKind::OnKeyHeld { key } => format!("Key Held [{}]", key),
            NodeKind::OnKeyPress { key } => format!("Key Press [{}]", key),
            NodeKind::OnCollide { tag_filter } => format!("On Collide [{}]", tag_filter),
            NodeKind::Branch => "Branch".into(),
            NodeKind::Sequence { .. } => "Sequence".into(),
            NodeKind::SetVelocity => "Set Velocity".into(),
            NodeKind::SetPosition => "Set Position".into(),
            NodeKind::Despawn => "Despawn".into(),
            NodeKind::Spawn => "Spawn".into(),
            NodeKind::LoadLevel { path } => format!("Load Level [{}]", path),
            NodeKind::PlaySound { path } => format!("Play Sound [{}]", path),
            NodeKind::Log => "Log".into(),
            NodeKind::SetGlyph => "Set Glyph".into(),
            NodeKind::DrawHUD => "Draw HUD".into(),
            NodeKind::GetPosition => "Get Position".into(),
            NodeKind::GetVelocity => "Get Velocity".into(),
            NodeKind::GetTag => "Get Tag".into(),
            NodeKind::GetDelta => "Get Delta".into(),
            NodeKind::FloatLit { value } => format!("Float {:.2}", value),
            NodeKind::StringLit { value } => format!("Str \"{}\"", value),
            NodeKind::CompareFloat { op } => format!("Compare {}", op.label()),
            NodeKind::MathOp { op } => op.label().into(),
            NodeKind::GetVar { name } => format!("Get {}", name),
            NodeKind::SetVar { name } => format!("Set {}", name),

            NodeKind::GetGlobal { name } => format!("Get Global [{}]", name),
            NodeKind::SetGlobal { name } => format!("Set Global [{}]", name),
            NodeKind::GetPersistent { name } => format!("Get Persist [{}]", name),
            NodeKind::SetPersistent { name } => format!("Set Persist [{}]", name),
            NodeKind::GetMousePos => "Mouse Pos".into(),
            NodeKind::IsSolidAt => "Is Solid At".into(),
            NodeKind::GetEntityAt => "Get Entity At".into(),
            NodeKind::GetDistance => "Get Distance".into(),
            NodeKind::GetAngleTo => "Get Angle To".into(),
            NodeKind::SetCamera => "Set Camera".into(),
            NodeKind::ShakeCamera => "Shake Camera".into(),
            NodeKind::StartTimer { name } => format!("Start Timer [{}]", name),
            NodeKind::TimerDone { name } => format!("Timer Done [{}]", name),
            NodeKind::CancelTimer { name } => format!("Cancel Timer [{}]", name),
            NodeKind::SetVisible => "Set Visible".into(),
            NodeKind::SetZOrder => "Set Z-Order".into(),

            NodeKind::PlayMusic { path } => format!("Play Music [{}]", path),
            NodeKind::StopMusic => "Stop Music".into(),
            NodeKind::SetColor => "Set Color".into(),
            NodeKind::DrawBox => "Draw Box".into(),
            NodeKind::FillRect => "Fill Rect".into(),
            NodeKind::ClearHUD => "Clear HUD".into(),
            NodeKind::RandomInt => "Random Int".into(),
            NodeKind::RandomFloat => "Random Float".into(),
            NodeKind::RandomBool => "Random Bool".into(),
            NodeKind::RandomChoice => "Random Choice".into(),
            NodeKind::GetElapsed => "Get Elapsed".into(),
            NodeKind::EntityExists => "Entity Exists".into(),
            NodeKind::HasTag => "Has Tag".into(),
            NodeKind::GetColliderLayer => "Get Layer".into(),
            NodeKind::SetColliderLayer => "Set Layer".into(),
            NodeKind::FindEntitiesInRect => "Entities In Rect".into(),
            NodeKind::CountByTag => "Count Tagged".into(),
            NodeKind::FindByTag => "Find Tagged".into(),
            NodeKind::FindAllByTag => "Find All Tagged".into(),
            NodeKind::MouseLeftPressed => "Mouse L-Press".into(),
            NodeKind::MouseLeftHeld => "Mouse L-Held".into(),
        }
    }
    pub fn is_event(&self) -> bool {
        matches!(
            self,
            NodeKind::OnStart
                | NodeKind::OnUpdate
                | NodeKind::OnKeyHeld { .. }
                | NodeKind::OnKeyPress { .. }
                | NodeKind::OnCollide { .. }
        )
    }
    pub fn is_terminal(&self) -> bool {
        matches!(self, NodeKind::Despawn | NodeKind::LoadLevel { .. })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortDir {
    In,
    Out,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PortKind {
    Exec,
    Data,
}

/// The type of value a data input wants. `codegen.rs` uses it twice: for the
/// default when nothing is wired in, and to convert whatever is (R146). A
/// number then works in a whole-number input or a text one. Most inputs are
/// plain numbers, which is what `data_in` gives; `data_in_typed` is for the
/// rest. Outputs do not say what they carry yet; typed wires are step 5-4.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DataType {
    Float,
    Int,
    Bool,
    String,
    /// An entity id — the sentinel for "no entity" is `-1` everywhere in
    /// the scripting API (§4.3, 7.5-1), not `0`.
    Entity,
    Array,
    /// Takes whatever comes, unconverted: the inputs of Set Variable, Math and
    /// Compare, which work on text as well as numbers. Unwired, it is 0.
    Any,
}

impl DataType {
    pub fn default_literal(self) -> &'static str {
        match self {
            DataType::Float | DataType::Any => "0.0",
            DataType::Int => "0",
            DataType::Bool => "false",
            DataType::String => "\"\"",
            DataType::Entity => "-1",
            DataType::Array => "[]",
        }
    }
}

#[derive(Debug, Clone)]
pub struct PortSpec {
    pub label: &'static str,
    pub dir: PortDir,
    pub kind: PortKind,
    pub data_type: DataType,
}

impl PortSpec {
    const fn exec_in(label: &'static str) -> Self {
        PortSpec { label, dir: PortDir::In, kind: PortKind::Exec, data_type: DataType::Float }
    }
    const fn exec_out(label: &'static str) -> Self {
        PortSpec { label, dir: PortDir::Out, kind: PortKind::Exec, data_type: DataType::Float }
    }
    const fn data_in(label: &'static str) -> Self {
        PortSpec { label, dir: PortDir::In, kind: PortKind::Data, data_type: DataType::Float }
    }
    const fn data_out(label: &'static str) -> Self {
        PortSpec { label, dir: PortDir::Out, kind: PortKind::Data, data_type: DataType::Float }
    }
    /// Same as `data_in`, for an input that wants something other than a
    /// plain number; see `DataType` above.
    const fn data_in_typed(label: &'static str, data_type: DataType) -> Self {
        PortSpec { label, dir: PortDir::In, kind: PortKind::Data, data_type }
    }
}

pub fn ports_for(kind: &NodeKind) -> Vec<PortSpec> {
    use PortSpec as P;
    match kind {
        NodeKind::OnStart => vec![P::exec_out("Out")],
        NodeKind::OnUpdate => vec![P::exec_out("Out"), P::data_out("Delta")],
        NodeKind::OnKeyHeld { .. } | NodeKind::OnKeyPress { .. } => vec![P::exec_out("Out")],
        NodeKind::OnCollide { .. } => vec![P::exec_out("Out"), P::data_out("Other")],
        NodeKind::Branch => {
            vec![
                P::exec_in("In"),
                P::data_in_typed("Cond", DataType::Bool),
                P::exec_out("True"),
                P::exec_out("False"),
            ]
        }
        NodeKind::Sequence { outputs } => {
            let mut v = vec![P::exec_in("In")];
            // The editor allows up to 8. A damaged file could ask for billions.
            for i in 0..(*outputs).min(8) {
                v.push(P::exec_out(match i {
                    0 => "0",
                    1 => "1",
                    2 => "2",
                    3 => "3",
                    _ => "N",
                }));
            }
            v
        }
        NodeKind::SetVelocity => {
            vec![P::exec_in("In"), P::data_in("VX"), P::data_in("VY"), P::exec_out("Out")]
        }
        NodeKind::SetPosition => {
            vec![P::exec_in("In"), P::data_in("X"), P::data_in("Y"), P::exec_out("Out")]
        }
        NodeKind::Despawn => vec![P::exec_in("In")],
        NodeKind::Spawn => vec![
            P::exec_in("In"),
            P::data_in_typed("Glyph", DataType::String),
            P::data_in_typed("Tag", DataType::String),
            P::data_in("X"),
            P::data_in("Y"),
            P::exec_out("Out"),
            P::data_out("Entity"),
        ],
        NodeKind::LoadLevel { .. } => vec![P::exec_in("In")],
        NodeKind::PlaySound { .. } => vec![P::exec_in("In"), P::exec_out("Out")],
        NodeKind::Log => {
            vec![P::exec_in("In"), P::data_in_typed("Msg", DataType::String), P::exec_out("Out")]
        }
        NodeKind::SetGlyph => {
            vec![P::exec_in("In"), P::data_in_typed("Glyph", DataType::String), P::exec_out("Out")]
        }
        NodeKind::DrawHUD => vec![
            P::exec_in("In"),
            P::data_in("X"),
            P::data_in("Y"),
            P::data_in_typed("Text", DataType::String),
            P::exec_out("Out"),
        ],
        NodeKind::GetPosition => vec![P::data_out("X"), P::data_out("Y")],
        NodeKind::GetVelocity => vec![P::data_out("VX"), P::data_out("VY")],
        NodeKind::GetTag => vec![P::data_out("Tag")],
        NodeKind::GetDelta => vec![P::data_out("Delta")],
        NodeKind::FloatLit { .. } => vec![P::data_out("Value")],
        NodeKind::StringLit { .. } => vec![P::data_out("Value")],
        NodeKind::CompareFloat { .. } => {
            vec![
                P::data_in_typed("A", DataType::Any),
                P::data_in_typed("B", DataType::Any),
                P::data_out("Bool"),
            ]
        }
        NodeKind::MathOp { .. } => vec![
            P::data_in_typed("A", DataType::Any),
            P::data_in_typed("B", DataType::Any),
            P::data_out("Result"),
        ],
        NodeKind::GetVar { .. } => vec![P::data_out("Value")],
        NodeKind::GetGlobal { .. } | NodeKind::GetPersistent { .. } => vec![P::data_out("Value")],
        NodeKind::SetVar { .. } | NodeKind::SetGlobal { .. } | NodeKind::SetPersistent { .. } => {
            vec![P::exec_in("In"), P::data_in_typed("Value", DataType::Any), P::exec_out("Out")]
        }
        NodeKind::GetMousePos => vec![P::data_out("X"), P::data_out("Y")],
        NodeKind::IsSolidAt => vec![P::data_in("X"), P::data_in("Y"), P::data_out("Bool")],
        NodeKind::GetEntityAt => vec![P::data_in("X"), P::data_in("Y"), P::data_out("Entity")],
        NodeKind::GetDistance => vec![
            P::data_in_typed("A", DataType::Entity),
            P::data_in_typed("B", DataType::Entity),
            P::data_out("Dist"),
        ],
        NodeKind::GetAngleTo => vec![
            P::data_in_typed("A", DataType::Entity),
            P::data_in_typed("B", DataType::Entity),
            P::data_out("Rad"),
        ],
        NodeKind::SetCamera => {
            vec![P::exec_in("In"), P::data_in("X"), P::data_in("Y"), P::exec_out("Out")]
        }
        NodeKind::ShakeCamera => {
            vec![P::exec_in("In"), P::data_in("Pwr"), P::data_in("Dur"), P::exec_out("Out")]
        }
        NodeKind::StartTimer { .. } => {
            vec![P::exec_in("In"), P::data_in("Sec"), P::exec_out("Out")]
        }
        NodeKind::TimerDone { .. } => vec![P::data_out("Bool")],
        NodeKind::SetVisible => {
            vec![P::exec_in("In"), P::data_in_typed("Bool", DataType::Bool), P::exec_out("Out")]
        }
        NodeKind::SetZOrder => vec![P::exec_in("In"), P::data_in("Z"), P::exec_out("Out")],

        NodeKind::CancelTimer { .. } => vec![P::exec_in("In"), P::exec_out("Out")],
        NodeKind::PlayMusic { .. } => vec![P::exec_in("In"), P::exec_out("Out")],
        NodeKind::StopMusic => vec![P::exec_in("In"), P::exec_out("Out")],
        NodeKind::SetColor => {
            vec![
                P::exec_in("In"),
                P::data_in_typed("FG", DataType::String),
                P::data_in_typed("BG", DataType::String),
                P::exec_out("Out"),
            ]
        }
        NodeKind::DrawBox => vec![
            P::exec_in("In"),
            P::data_in("X"),
            P::data_in("Y"),
            P::data_in("W"),
            P::data_in("H"),
            P::data_in_typed("FG", DataType::String),
            P::data_in_typed("BG", DataType::String),
            P::exec_out("Out"),
        ],
        NodeKind::FillRect => vec![
            P::exec_in("In"),
            P::data_in("X"),
            P::data_in("Y"),
            P::data_in("W"),
            P::data_in("H"),
            P::data_in_typed("Char", DataType::String),
            P::data_in_typed("FG", DataType::String),
            P::data_in_typed("BG", DataType::String),
            P::exec_out("Out"),
        ],
        NodeKind::ClearHUD => vec![P::exec_in("In"), P::exec_out("Out")],
        NodeKind::RandomInt => vec![
            P::data_in_typed("Min", DataType::Int),
            P::data_in_typed("Max", DataType::Int),
            P::data_out("Val"),
        ],
        NodeKind::RandomFloat => vec![P::data_out("Val")],
        NodeKind::RandomBool => vec![P::data_in("Prob"), P::data_out("Val")],
        NodeKind::RandomChoice => {
            vec![P::data_in_typed("Arr", DataType::Array), P::data_out("Val")]
        }
        NodeKind::GetElapsed => vec![P::data_out("Val")],
        NodeKind::EntityExists => {
            vec![P::data_in_typed("ID", DataType::Entity), P::data_out("Bool")]
        }
        NodeKind::HasTag => vec![
            P::data_in_typed("ID", DataType::Entity),
            P::data_in_typed("Tag", DataType::String),
            P::data_out("Bool"),
        ],
        NodeKind::GetColliderLayer => {
            vec![P::data_in_typed("ID", DataType::Entity), P::data_out("Lyr")]
        }
        NodeKind::SetColliderLayer => {
            vec![
                P::exec_in("In"),
                P::data_in_typed("ID", DataType::Entity),
                P::data_in_typed("Lyr", DataType::String),
                P::exec_out("Out"),
            ]
        }
        NodeKind::FindEntitiesInRect => vec![
            P::data_in("X"),
            P::data_in("Y"),
            P::data_in("W"),
            P::data_in("H"),
            P::data_out("Arr"),
        ],
        NodeKind::CountByTag => vec![P::data_in_typed("Tag", DataType::String), P::data_out("Val")],
        NodeKind::FindByTag => vec![P::data_in_typed("Tag", DataType::String), P::data_out("ID")],
        NodeKind::FindAllByTag => {
            vec![P::data_in_typed("Tag", DataType::String), P::data_out("Arr")]
        }
        NodeKind::MouseLeftPressed => vec![P::data_out("Bool")],
        NodeKind::MouseLeftHeld => vec![P::data_out("Bool")],
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Node {
    pub id: NodeId,
    pub kind: NodeKind,
    pub x: i32,
    pub y: i32,
}

/// One wire. A port number is the port's place in `ports_for`'s whole list,
/// inputs and outputs together: Log's "Out" is port 2, after "In" and "Msg".
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Edge {
    pub from_node: NodeId,
    pub from_port: usize,
    pub to_node: NodeId,
    pub to_port: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct NodeGraph {
    pub nodes: Vec<Node>,
    pub edges: Vec<Edge>,
    next_id: NodeId,
}

impl NodeGraph {
    pub fn add_node(&mut self, kind: NodeKind, x: i32, y: i32) -> NodeId {
        let id = self.next_id;
        self.next_id += 1;
        self.nodes.push(Node { id, kind, x, y });
        id
    }
    pub fn remove_node(&mut self, id: NodeId) {
        self.nodes.retain(|n| n.id != id);
        self.edges.retain(|e| e.from_node != id && e.to_node != id);
    }
    pub fn get(&self, id: NodeId) -> Option<&Node> {
        self.nodes.iter().find(|n| n.id == id)
    }
    pub fn get_mut(&mut self, id: NodeId) -> Option<&mut Node> {
        self.nodes.iter_mut().find(|n| n.id == id)
    }
    /// Draws a wire. Returns `false`, and changes nothing, when it cannot
    /// work: it must run from an output to an input of the same kind, and must
    /// not close a loop, because running a loop would never end (R34).
    ///
    /// A data input holds one wire, so a new one replaces the old. An exec
    /// input takes any number: several events may lead to one action (R145).
    pub fn add_edge(
        &mut self,
        from_node: NodeId,
        from_port: usize,
        to_node: NodeId,
        to_port: usize,
    ) -> bool {
        let port =
            |id, port: usize| self.get(id).and_then(|n| ports_for(&n.kind).get(port).cloned());
        let (Some(from), Some(to)) = (port(from_node, from_port), port(to_node, to_port)) else {
            return false;
        };
        if from.dir != PortDir::Out || to.dir != PortDir::In || from.kind != to.kind {
            return false;
        }
        if self.path_exists(to_node, from_node) {
            return false;
        }
        let edge = Edge { from_node, from_port, to_node, to_port };
        if to.kind == PortKind::Data {
            self.edges.retain(|e| !(e.to_node == to_node && e.to_port == to_port));
        }
        if !self.edges.contains(&edge) {
            self.edges.push(edge);
        }
        true
    }
    /// Removes one wire. `false` if there was no such wire.
    pub fn remove_edge(&mut self, edge: &Edge) -> bool {
        let before = self.edges.len();
        self.edges.retain(|e| e != edge);
        self.edges.len() != before
    }
    /// Is there already a directed path (over every edge, exec or data)
    /// from `from` to `to`? `from == to` trivially counts, so this also
    /// catches a node wired directly to its own input. Used only by
    /// `add_edge`'s cycle check above.
    fn path_exists(&self, from: NodeId, to: NodeId) -> bool {
        if from == to {
            return true;
        }
        let mut stack = vec![from];
        // Lookup-only membership set (DFS "already queued"), never
        // iterated — order can't affect the boolean result, so this is
        // exempt from the sim's no-HashSet-iteration rule in spirit, but
        // uses `BTreeSet` anyway to stay clear of the crate's
        // `disallowed_types` lint without needing a per-site `#[allow]`.
        let mut seen: std::collections::BTreeSet<NodeId> = std::collections::BTreeSet::new();
        while let Some(n) = stack.pop() {
            if !seen.insert(n) {
                continue;
            }
            for e in &self.edges {
                if e.from_node == n {
                    if e.to_node == to {
                        return true;
                    }
                    stack.push(e.to_node);
                }
            }
        }
        false
    }
    pub fn remove_edges_for(&mut self, id: NodeId) {
        self.edges.retain(|e| e.from_node != id && e.to_node != id);
    }
    pub fn data_in_edge(&self, to_node: NodeId, to_port: usize) -> Option<&Edge> {
        self.edges.iter().find(|e| e.to_node == to_node && e.to_port == to_port)
    }

    pub fn auto_layout(&mut self) {
        let roots: Vec<NodeId> =
            self.nodes.iter().filter(|n| n.kind.is_event()).map(|n| n.id).collect();
        let mut col: std::collections::HashMap<NodeId, i32> = std::collections::HashMap::new();
        let mut row_in_col: std::collections::HashMap<i32, i32> = std::collections::HashMap::new();
        let mut queue = std::collections::VecDeque::new();
        for (r, &id) in roots.iter().enumerate() {
            col.insert(id, 0);
            queue.push_back((id, 0i32, r as i32));
        }
        while let Some((nid, c, _r)) = queue.pop_front() {
            let ports = self
                .nodes
                .iter()
                .find(|n| n.id == nid)
                .map(|n| ports_for(&n.kind))
                .unwrap_or_default();
            let out_exec: Vec<usize> = ports
                .iter()
                .enumerate()
                .filter(|(_, p)| p.dir == PortDir::Out && p.kind == PortKind::Exec)
                .map(|(i, _)| i)
                .collect();
            for (slot, &port_i) in out_exec.iter().enumerate() {
                let wires = self.edges.iter();
                for e in wires.filter(|e| e.from_node == nid && e.from_port == port_i) {
                    // Each node is placed the first time it is reached. Going
                    // through it again would take twice as long at every
                    // point where two paths meet.
                    if let std::collections::hash_map::Entry::Vacant(spot) = col.entry(e.to_node) {
                        spot.insert(c + 1);
                        queue.push_back((e.to_node, c + 1, slot as i32));
                    }
                }
            }
        }
        for node in &self.nodes {
            if !col.contains_key(&node.id) && !node.kind.is_event() {
                col.insert(node.id, -1);
            }
        }
        let col_w = 26i32;
        let row_h = 10i32;
        let node_ids: Vec<NodeId> = self.nodes.iter().map(|n| n.id).collect();
        for id in node_ids {
            let c = *col.get(&id).unwrap_or(&0);
            let r = row_in_col.entry(c).or_insert(0);
            let x = c * col_w + 2;
            let y = *r * row_h + 2;
            if let Some(n) = self.get_mut(id) {
                n.x = x;
                n.y = y;
            }
            *r += 1;
        }
    }
}

pub fn split_ports(ports: &[PortSpec]) -> (Vec<(usize, &PortSpec)>, Vec<(usize, &PortSpec)>) {
    let ins: Vec<_> = ports.iter().enumerate().filter(|(_, p)| p.dir == PortDir::In).collect();
    let outs: Vec<_> = ports.iter().enumerate().filter(|(_, p)| p.dir == PortDir::Out).collect();
    (ins, outs)
}
