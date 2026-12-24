// graph/ops.rs — the signs a Compare node and a Math node can have, and reading
// them from what the author types into the node.

use serde::{Deserialize, Serialize};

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
