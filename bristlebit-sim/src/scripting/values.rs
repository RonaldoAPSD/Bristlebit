// scripting/values.rs — which script values the game can keep.
//
// Globals, persistent values, an object's variables and a scene's data are all
// written into saved games. Numbers, text, true and false, `()`, and arrays and
// maps of those come back as they were. Anything else Rhai has (a blob, a
// function pointer, a range, `ctx` itself) turned into a piece of text on the
// way (R179), so a game went on differently after loading than without it.
// Such a value is now refused at once, with a warning that says why.

use rhai::{Array, Dynamic, Map};

use super::api::ScriptCtx;
use crate::layers::CollisionMask;

/// Arrays inside arrays this deep are refused as well: a saved game could not
/// be read back, and a value nested without end would crash the program.
const MAX_DEPTH: usize = 48;

/// Why `value` cannot be kept, or `None` if it can.
pub(super) fn cannot_keep(value: &Dynamic) -> Option<String> {
    refusal(value, 0)
}

fn refusal(value: &Dynamic, depth: usize) -> Option<String> {
    if depth > MAX_DEPTH {
        return Some(format!("lists more than {MAX_DEPTH} deep"));
    }
    if let Some(list) = value.read_lock::<Array>() {
        return list.iter().find_map(|v| refusal(v, depth + 1));
    }
    if let Some(map) = value.read_lock::<Map>() {
        return map.values().find_map(|v| refusal(v, depth + 1));
    }
    let plain = value.is_unit()
        || value.is_bool()
        || value.is_int()
        || value.is_float()
        || value.is_char()
        || value.is_string();
    let kind = match value.type_name() {
        "Fn" => "a function pointer",
        "blob" => "a blob",
        _ if value.is::<ScriptCtx>() => "ctx",
        other => other,
    };
    (!plain).then(|| kind.to_string())
}

/// What a script's list of layer names means as a mask. An empty one is
/// everything: that is what `[]` has always meant in `set_collider_mask`,
/// `raycast` and `get_path`.
pub(super) fn mask_from_array(names: Array) -> CollisionMask {
    CollisionMask::from_list(names.into_iter().map(|name| name.to_string()).collect())
}
