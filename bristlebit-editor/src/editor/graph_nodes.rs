// editor/graph_nodes.rs — the kinds of node there are: how the list calls them, the
// groups they stand in, and the one value that is typed into some of them.
//
// Step 5-4 replaces the list with the catalogue of all actions (3-1).

use std::mem::{discriminant, Discriminant};
use std::sync::OnceLock;

use bristlebit_sim::graph::{CmpOp, MathOp, NodeKind};

/// The groups of the Nodes panel. Each has a colour of its own.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Group {
    Events,
    Flow,
    Actions,
    Values,
    Variables,
}

impl Group {
    pub const ALL: [Group; 5] =
        [Group::Events, Group::Flow, Group::Actions, Group::Values, Group::Variables];

    pub fn name(self) -> &'static str {
        match self {
            Group::Events => "Events",
            Group::Flow => "Flow",
            Group::Actions => "Actions",
            Group::Values => "Values",
            Group::Variables => "Variables",
        }
    }
}

/// Every kind: its group, what the program calls it, and what the user sees.
pub const NODES: [(Group, &str, &str); 65] = [
    (Group::Events, "OnStart", "On Start"),
    (Group::Events, "OnUpdate", "On Update"),
    (Group::Events, "OnKeyHeld", "Key Held"),
    (Group::Events, "OnKeyPress", "Key Press"),
    (Group::Events, "OnCollide", "On Collide"),
    (Group::Flow, "Branch", "Branch"),
    (Group::Flow, "Sequence", "Sequence"),
    (Group::Actions, "SetVelocity", "Set Velocity"),
    (Group::Actions, "SetPosition", "Set Position"),
    (Group::Actions, "Despawn", "Despawn"),
    (Group::Actions, "Spawn", "Spawn"),
    (Group::Actions, "LoadLevel", "Load Level"),
    (Group::Actions, "PlaySound", "Play Sound"),
    (Group::Actions, "Log", "Log"),
    (Group::Actions, "SetGlyph", "Set Glyph"),
    (Group::Actions, "DrawHUD", "Draw HUD"),
    (Group::Actions, "SetCamera", "Set Camera"),
    (Group::Actions, "ShakeCamera", "Shake Camera"),
    (Group::Actions, "StartTimer", "Start Timer"),
    (Group::Actions, "CancelTimer", "Cancel Timer"),
    (Group::Actions, "SetVisible", "Set Visible"),
    (Group::Actions, "SetZOrder", "Set Z-Order"),
    (Group::Actions, "PlayMusic", "Play Music"),
    (Group::Actions, "StopMusic", "Stop Music"),
    (Group::Actions, "SetColor", "Set Color"),
    (Group::Actions, "DrawBox", "Draw Box"),
    (Group::Actions, "FillRect", "Fill Rect"),
    (Group::Actions, "ClearHUD", "Clear HUD"),
    (Group::Actions, "SetColliderLayer", "Set Layer"),
    (Group::Values, "FloatLit", "Float Literal"),
    (Group::Values, "StringLit", "String Literal"),
    (Group::Values, "CompareFloat", "Compare Float"),
    (Group::Values, "MathOp", "Math Op"),
    (Group::Values, "GetPosition", "Get Position"),
    (Group::Values, "GetVelocity", "Get Velocity"),
    (Group::Values, "GetTag", "Get Tag"),
    (Group::Values, "GetDelta", "Get Delta"),
    (Group::Values, "GetMousePos", "Mouse Pos"),
    (Group::Values, "IsSolidAt", "Is Solid At"),
    (Group::Values, "GetEntityAt", "Get Entity At"),
    (Group::Values, "GetDistance", "Get Distance"),
    (Group::Values, "GetAngleTo", "Get Angle To"),
    (Group::Values, "TimerDone", "Timer Done"),
    (Group::Values, "RandomInt", "Random Int"),
    (Group::Values, "RandomFloat", "Random Float"),
    (Group::Values, "RandomBool", "Random Bool"),
    (Group::Values, "RandomChoice", "Random Choice"),
    (Group::Values, "GetElapsed", "Get Elapsed"),
    (Group::Values, "EntityExists", "Entity Exists"),
    (Group::Values, "HasTag", "Has Tag"),
    (Group::Values, "GetColliderLayer", "Get Layer"),
    (Group::Values, "FindEntitiesInRect", "In Rect"),
    (Group::Values, "CountByTag", "Count Tagged"),
    (Group::Values, "FindByTag", "Find Tagged"),
    (Group::Values, "FindAllByTag", "Find All Tag"),
    (Group::Values, "MouseLeftPressed", "Mouse L-Press"),
    (Group::Values, "MouseLeftHeld", "Mouse L-Held"),
    (Group::Variables, "GetVar", "Get Variable"),
    (Group::Variables, "SetVar", "Set Variable"),
    (Group::Variables, "GetGlobal", "Get Global"),
    (Group::Variables, "SetGlobal", "Set Global"),
    (Group::Variables, "AddGlobal", "Add to Global"),
    (Group::Variables, "GetPersistent", "Get Persist"),
    (Group::Variables, "SetPersistent", "Set Persist"),
    (Group::Variables, "AddPersistent", "Add to Persist"),
];

/// A new node of the kind called `key`, with the values it starts with.
pub fn make(key: &str) -> Option<NodeKind> {
    Some(match key {
        "OnStart" => NodeKind::OnStart,
        "OnUpdate" => NodeKind::OnUpdate,
        "OnKeyHeld" => NodeKind::OnKeyHeld { key: "space".into() },
        "OnKeyPress" => NodeKind::OnKeyPress { key: "space".into() },
        "OnCollide" => NodeKind::OnCollide { tag_filter: "player".into() },
        "Branch" => NodeKind::Branch,
        "Sequence" => NodeKind::Sequence { outputs: 3 },
        "SetVelocity" => NodeKind::SetVelocity,
        "SetPosition" => NodeKind::SetPosition,
        "Despawn" => NodeKind::Despawn,
        "Spawn" => NodeKind::Spawn,
        "LoadLevel" => NodeKind::LoadLevel { path: String::new() },
        "PlaySound" => NodeKind::PlaySound { path: String::new() },
        "Log" => NodeKind::Log,
        "SetGlyph" => NodeKind::SetGlyph,
        "DrawHUD" => NodeKind::DrawHUD,
        "FloatLit" => NodeKind::FloatLit { value: 0.0 },
        "StringLit" => NodeKind::StringLit { value: String::new() },
        "CompareFloat" => NodeKind::CompareFloat { op: CmpOp::Gt },
        "MathOp" => NodeKind::MathOp { op: MathOp::Add },
        "GetPosition" => NodeKind::GetPosition,
        "GetVelocity" => NodeKind::GetVelocity,
        "GetTag" => NodeKind::GetTag,
        "GetDelta" => NodeKind::GetDelta,
        "GetVar" => NodeKind::GetVar { name: "x".into() },
        "SetVar" => NodeKind::SetVar { name: "x".into() },
        "GetGlobal" => NodeKind::GetGlobal { name: "score".into() },
        "SetGlobal" => NodeKind::SetGlobal { name: "score".into() },
        "AddGlobal" => NodeKind::AddGlobal { name: "score".into() },
        "GetPersistent" => NodeKind::GetPersistent { name: "gold".into() },
        "SetPersistent" => NodeKind::SetPersistent { name: "gold".into() },
        "AddPersistent" => NodeKind::AddPersistent { name: "gold".into() },
        "GetMousePos" => NodeKind::GetMousePos,
        "IsSolidAt" => NodeKind::IsSolidAt,
        "GetEntityAt" => NodeKind::GetEntityAt,
        "GetDistance" => NodeKind::GetDistance,
        "GetAngleTo" => NodeKind::GetAngleTo,
        "SetCamera" => NodeKind::SetCamera,
        "ShakeCamera" => NodeKind::ShakeCamera,
        "StartTimer" => NodeKind::StartTimer { name: "cd".into() },
        "TimerDone" => NodeKind::TimerDone { name: "cd".into() },
        "CancelTimer" => NodeKind::CancelTimer { name: "cd".into() },
        "SetVisible" => NodeKind::SetVisible,
        "SetZOrder" => NodeKind::SetZOrder,
        "PlayMusic" => NodeKind::PlayMusic { path: String::new() },
        "StopMusic" => NodeKind::StopMusic,
        "SetColor" => NodeKind::SetColor,
        "DrawBox" => NodeKind::DrawBox,
        "FillRect" => NodeKind::FillRect,
        "ClearHUD" => NodeKind::ClearHUD,
        "SetColliderLayer" => NodeKind::SetColliderLayer,
        "RandomInt" => NodeKind::RandomInt,
        "RandomFloat" => NodeKind::RandomFloat,
        "RandomBool" => NodeKind::RandomBool,
        "RandomChoice" => NodeKind::RandomChoice,
        "GetElapsed" => NodeKind::GetElapsed,
        "EntityExists" => NodeKind::EntityExists,
        "HasTag" => NodeKind::HasTag,
        "GetColliderLayer" => NodeKind::GetColliderLayer,
        "FindEntitiesInRect" => NodeKind::FindEntitiesInRect,
        "CountByTag" => NodeKind::CountByTag,
        "FindByTag" => NodeKind::FindByTag,
        "FindAllByTag" => NodeKind::FindAllByTag,
        "MouseLeftPressed" => NodeKind::MouseLeftPressed,
        "MouseLeftHeld" => NodeKind::MouseLeftHeld,
        _ => return None,
    })
}

/// The group and the name of a kind, whatever was typed into it.
pub fn entry_of(kind: &NodeKind) -> Option<(Group, &'static str)> {
    type Known = Vec<(Discriminant<NodeKind>, Group, &'static str)>;
    static ALL: OnceLock<Known> = OnceLock::new();
    let all = ALL.get_or_init(|| {
        let known = |(group, key, name): &(Group, &str, &'static str)| {
            Some((discriminant(&make(key)?), *group, *name))
        };
        NODES.iter().filter_map(known).collect()
    });
    let it = all.iter().find(|(d, _, _)| *d == discriminant(kind))?;
    Some((it.1, it.2))
}

/// The signs of a Math and of a Compare node, in the order of their lists.
pub const MATH: [MathOp; 4] = [MathOp::Add, MathOp::Sub, MathOp::Mul, MathOp::Div];
pub const COMPARE: [CmpOp; 6] = [CmpOp::Eq, CmpOp::Ne, CmpOp::Lt, CmpOp::Le, CmpOp::Gt, CmpOp::Ge];

/// The value of a node that is typed or picked: what it is called, and what it is
/// now, as text. `None` for a kind that gets everything by its wires.
pub fn value_of(kind: &NodeKind) -> Option<(&'static str, String)> {
    use NodeKind::*;
    Some(match kind {
        OnKeyHeld { key } | OnKeyPress { key } => ("key", key.clone()),
        OnCollide { tag_filter } => ("tag", tag_filter.clone()),
        LoadLevel { path } => ("level", path.clone()),
        PlaySound { path } => ("sound", path.clone()),
        PlayMusic { path } => ("music", path.clone()),
        FloatLit { value } => ("number", value.to_string()),
        StringLit { value } => ("text", value.clone()),
        Sequence { outputs } => ("outputs", outputs.to_string()),
        MathOp { op } => ("sign", op.as_str().to_string()),
        CompareFloat { op } => ("sign", op.as_str().to_string()),
        GetVar { name } | SetVar { name } | GetGlobal { name } | SetGlobal { name } => {
            ("name", name.clone())
        }
        AddGlobal { name } | GetPersistent { name } | SetPersistent { name } => {
            ("name", name.clone())
        }
        AddPersistent { name }
        | StartTimer { name }
        | TimerDone { name }
        | CancelTimer { name } => ("name", name.clone()),
        _ => return None,
    })
}

/// Puts what was typed into a node. What cannot be used changes nothing, and the
/// answer says why.
pub fn set_value(kind: &mut NodeKind, text: &str) -> Result<(), String> {
    use NodeKind::*;
    let number = || text.trim().replace(',', ".");
    match kind {
        OnKeyHeld { key: v } | OnKeyPress { key: v } | OnCollide { tag_filter: v } => {
            *v = text.to_string()
        }
        LoadLevel { path: v } | PlaySound { path: v } | PlayMusic { path: v } => {
            *v = text.to_string()
        }
        StringLit { value: v } => *v = text.to_string(),
        GetVar { name: v } | SetVar { name: v } | GetGlobal { name: v } | SetGlobal { name: v } => {
            *v = text.to_string()
        }
        AddGlobal { name: v } | GetPersistent { name: v } | SetPersistent { name: v } => {
            *v = text.to_string()
        }
        AddPersistent { name: v }
        | StartTimer { name: v }
        | TimerDone { name: v }
        | CancelTimer { name: v } => *v = text.to_string(),
        FloatLit { value } => {
            let new = number().parse::<f64>().ok().filter(|n| n.is_finite());
            *value = new.ok_or_else(|| format!("{text} is no number."))?;
        }
        Sequence { outputs } => {
            let new = number().parse::<usize>().map_err(|_| format!("{text} is no number."))?;
            *outputs = new.clamp(2, 8);
        }
        MathOp { op } => {
            *op = bristlebit_sim::graph::MathOp::parse(text)
                .ok_or_else(|| format!("{text} is none of + - * /"))?;
        }
        CompareFloat { op } => {
            *op = CmpOp::parse(text).ok_or_else(|| format!("{text} compares nothing."))?;
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_in_the_list_can_be_made_and_is_called_that() {
        for (group, key, name) in NODES {
            let kind = make(key).unwrap_or_else(|| panic!("{key} cannot be made"));
            assert_eq!(entry_of(&kind), Some((group, name)));
            assert!(Group::ALL.contains(&group));
        }
    }

    /// What a field starts with is what the node has, and putting that back changes
    /// nothing.
    #[test]
    fn a_value_goes_out_and_in_again() {
        let mut typed = 0;
        for (_, key, _) in NODES {
            let mut kind = make(key).unwrap();
            let before = format!("{kind:?}");
            let Some((_, text)) = value_of(&kind) else { continue };
            typed += 1;
            assert_eq!(set_value(&mut kind, &text), Ok(()), "{key}");
            assert_eq!(format!("{kind:?}"), before, "{key}");
        }
        assert_eq!(typed, 22);
        let mut number = NodeKind::FloatLit { value: 2.5 };
        assert!(set_value(&mut number, "lots").is_err());
        assert_eq!(value_of(&number).unwrap().1, "2.5", "a mistake changes nothing");
        set_value(&mut number, "0,25").unwrap();
        assert_eq!(value_of(&number).unwrap().1, "0.25");
    }
}
