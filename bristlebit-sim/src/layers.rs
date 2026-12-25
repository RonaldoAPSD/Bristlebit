// layers.rs — LayerRegistry: the name<->bit table collision-layer filtering
// runs on internally (Phase 6 Step 7, docs/bristlebit-phase6-plan.md).
//
// ── WHY THIS EXISTS ──────────────────────────────────────────────────────────
//
// `Collider.layer`/`.mask` are authored, saved, and script-visible as
// strings — `.level` files, the editor, `ctx.get_collider_layer`/
// `set_collider_layer`, node-graph codegen, all unchanged by this. But
// `World::detect_collisions`'s O(colliders²) pairwise test used to compare
// those strings directly (a `String` equality/`Vec<String>::contains` per
// pair), which meant every collidable entity's layer/mask had to be cloned
// out of `World` into a local `Vec` first — 1,704 `String` + 1,704
// `Vec<String>` clones per step at floor2 scale, on top of the string
// comparisons themselves. A `u32` bitmask makes the comparison a single AND
// and the whole `collidables` list `Copy`, at the cost of needing a
// name->bit table somewhere — this module is that table.
//
// ── WHY A REGISTRY, NOT JUST HASHING THE STRING ──────────────────────────────
//
// Hashing a layer name into a bit position would be simpler (no table to
// build or store) but nondeterministic in the one way that matters here: two
// different layer names could hash to the same bit (a collision, however
// rare), and which names collide depends on the hash function's exact
// behavior — a portability and determinism hazard for the same reason
// `bristlebit-sim` avoids transcendental math (§5.2 H2,
// docs/bristlebit-refactor-plan.md). Bit assignment by REGISTRATION ORDER
// instead — first name gets bit 0, second gets bit 1, and so on — is exact
// and reproducible: `LevelData.collision_layers` is itself a serialized
// `Vec<String>`, so its order is authored data, not runtime happenstance,
// and the same list always produces the same bits on every machine.
//
// ── WHY BUILT ONCE AT LOAD, NEVER GROWN AT RUNTIME ───────────────────────────
//
// A registry that assigned a fresh bit to a layer name the first time a
// script mentioned it would make bit assignment depend on SCRIPT EXECUTION
// ORDER — which entity's `on_update` happens to run first, which itself can
// depend on iteration order, timing, or (for two clients under future
// lockstep netcode, Phase 9) which machine got there first. That's exactly
// the class of desync this crate's whole determinism discipline exists to
// prevent. Building the registry once, from `LevelData.collision_layers`,
// before any script runs, removes the question entirely: the table is fixed
// before anything can observe it.

use serde::de::{self, Deserializer, SeqAccess, Visitor};
use serde::{Deserialize, Serialize, Serializer};
use std::collections::HashMap;

/// What a collider hits: its "hits" in the Inspector, and its mask to a script.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub enum CollisionMask {
    /// Every layer, and objects on no layer at all.
    #[default]
    Everything,
    /// The layers with these names. With no names it hits nothing.
    Only(Vec<String>),
}

impl CollisionMask {
    /// What a plain list means, in a script and in files from before this type:
    /// no names is everything.
    pub fn from_list(names: Vec<String>) -> Self {
        if names.is_empty() {
            CollisionMask::Everything
        } else {
            CollisionMask::Only(names)
        }
    }

    /// The layers it names. None for `Everything`, and none when it hits
    /// nothing.
    pub fn names(&self) -> &[String] {
        match self {
            CollisionMask::Everything => &[],
            CollisionMask::Only(names) => names,
        }
    }

    pub fn is_everything(&self) -> bool {
        *self == CollisionMask::Everything
    }

    pub fn hits_nothing(&self) -> bool {
        matches!(self, CollisionMask::Only(names) if names.is_empty())
    }
}

// In a file it is a word or a list: "everything", "nothing", or ["solid", ...].
// Both words are new in level format 10 and save format 4. A list is as it
// always was, so older files need no step of their own, and in them `[]` is
// everything. A word that is neither is an error: written by hand, a spelling
// mistake must not quietly mean something else.

const EVERYTHING: &str = "everything";
const NOTHING: &str = "nothing";

impl Serialize for CollisionMask {
    fn serialize<S: Serializer>(&self, to: S) -> Result<S::Ok, S::Error> {
        match self {
            CollisionMask::Everything => to.serialize_str(EVERYTHING),
            CollisionMask::Only(names) if names.is_empty() => to.serialize_str(NOTHING),
            CollisionMask::Only(names) => names.serialize(to),
        }
    }
}

impl<'de> Deserialize<'de> for CollisionMask {
    fn deserialize<D: Deserializer<'de>>(from: D) -> Result<Self, D::Error> {
        struct WordOrList;

        impl<'de> Visitor<'de> for WordOrList {
            type Value = CollisionMask;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                write!(f, "\"{EVERYTHING}\", \"{NOTHING}\" or a list of layer names")
            }
            fn visit_str<E: de::Error>(self, word: &str) -> Result<Self::Value, E> {
                match word {
                    EVERYTHING => Ok(CollisionMask::Everything),
                    NOTHING => Ok(CollisionMask::Only(Vec::new())),
                    _ => Err(E::invalid_value(de::Unexpected::Str(word), &self)),
                }
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut list: A) -> Result<Self::Value, A::Error> {
                let mut names = Vec::new();
                while let Some(name) = list.next_element()? {
                    names.push(name);
                }
                Ok(CollisionMask::from_list(names))
            }
        }

        from.deserialize_any(WordOrList)
    }
}

/// Bit 31 belongs to no layer. Every mask that is a list has it, so that a list
/// is never `0`, which is everything, not even one with no names in it or with
/// none that the level knows.
pub const NO_LAYER: u32 = 1 << 31;

/// How many layers a level can have. Bits 0..=30 are theirs — one short of
/// `u32`'s 32 bits, bit 31 being reserved above.
pub const MAX_LAYERS: usize = 31;

/// The name<->bit table for one loaded level. Immutable after construction
/// (see this module's header comment for why) — `Clone` is cheap (a small
/// `HashMap`, at most 31 entries) and used to give `Simulation` and
/// `ScriptEngine` each their own independent copy rather than sharing one
/// behind a reference that would otherwise have to be threaded through
/// every `WorldSnapshot`/`ScriptState` constructor.
#[derive(Debug, Clone, Default)]
pub struct LayerRegistry {
    bits: HashMap<String, u32>,
}

impl LayerRegistry {
    /// Build from `LevelData.collision_layers`, in order — the Nth name
    /// (0-indexed) gets bit N. A name repeated later in the list keeps its
    /// first bit rather than being reassigned one (`HashMap::entry` +
    /// `or_insert`, not `insert`) — an authoring mistake, not a reason to
    /// silently drop the earlier bit's meaning. Names past the 31st are
    /// dropped: nothing in this engine's content authors anywhere near that
    /// many layers, and a name that fails to register resolves to
    /// nothing when used in a mask (never a silent "matches
    /// everything") or `0` when used as a collider's own layer — both
    /// documented on the methods below.
    pub fn new(names: &[String]) -> Self {
        let mut bits = HashMap::new();
        for (i, name) in names.iter().enumerate().take(MAX_LAYERS) {
            bits.entry(name.clone()).or_insert(1u32 << i);
        }
        LayerRegistry { bits }
    }

    /// A single layer name's bit — what a `Collider`'s OWN `layer` resolves
    /// to. `0` for an empty name or one the registry doesn't recognize.
    ///
    /// `0` is no bit at all, and not `NO_LAYER`, so an
    /// entity with no meaningful layer of its own still gets excluded by
    /// any mask that's actually filtering (the AND against a nonzero mask
    /// is `0` either way) while still being caught by `Everything`.
    pub fn bit_for(&self, name: &str) -> u32 {
        if name.is_empty() {
            return 0;
        }
        self.bits.get(name).copied().unwrap_or(0)
    }

    /// A mask as bits: `0` for everything, and for a list the bits of its
    /// layers and `NO_LAYER`. Two colliders meet if each one's mask is `0` or
    /// shares a bit with the other's layer.
    ///
    /// A name the level does not know adds nothing. So a list with only a
    /// misspelt name in it hits nothing, and does not turn into everything.
    pub fn mask_bits(&self, mask: &CollisionMask) -> u32 {
        match mask {
            CollisionMask::Everything => 0,
            CollisionMask::Only(names) => {
                names.iter().fold(NO_LAYER, |bits, name| bits | self.bit_for(name))
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_get_bits_in_registration_order() {
        let reg =
            LayerRegistry::new(&["solid".to_string(), "enemy".to_string(), "pickup".to_string()]);
        assert_eq!(reg.bit_for("solid"), 1 << 0);
        assert_eq!(reg.bit_for("enemy"), 1 << 1);
        assert_eq!(reg.bit_for("pickup"), 1 << 2);
    }

    #[test]
    fn a_repeated_name_keeps_its_first_bit() {
        let reg =
            LayerRegistry::new(&["solid".to_string(), "enemy".to_string(), "solid".to_string()]);
        assert_eq!(
            reg.bit_for("solid"),
            1 << 0,
            "the second 'solid' entry must not steal or overwrite the first bit"
        );
        assert_eq!(reg.bit_for("enemy"), 1 << 1);
    }

    #[test]
    fn an_empty_or_unregistered_layer_name_resolves_to_zero() {
        let reg = LayerRegistry::new(&["solid".to_string()]);
        assert_eq!(reg.bit_for(""), 0);
        assert_eq!(reg.bit_for("no_such_layer"), 0);
    }

    #[test]
    fn everything_is_zero_and_a_list_never_is() {
        let reg = LayerRegistry::new(&["solid".to_string()]);
        assert_eq!(reg.mask_bits(&CollisionMask::Everything), 0);
        assert_eq!(reg.mask_bits(&CollisionMask::Only(Vec::new())), NO_LAYER);
    }

    #[test]
    fn a_mask_naming_an_unregistered_layer_is_not_zero() {
        let reg = LayerRegistry::new(&["solid".to_string()]);
        let bits = reg.mask_bits(&CollisionMask::Only(vec!["no_such_layer".to_string()]));
        assert_ne!(
            bits, 0,
            "an unregistered mask entry must not silently resolve to \"matches everything\""
        );
        assert_eq!(bits, NO_LAYER);
    }

    #[test]
    fn a_mask_mixing_a_registered_and_unregistered_name_ors_both_in() {
        let reg = LayerRegistry::new(&["solid".to_string()]);
        let bits = reg.mask_bits(&CollisionMask::Only(vec![
            "solid".to_string(),
            "no_such_layer".to_string(),
        ]));
        assert_eq!(bits, (1 << 0) | NO_LAYER);
    }

    #[test]
    fn more_than_max_layers_drops_the_overflow_rather_than_panicking() {
        let names: Vec<String> = (0..40).map(|i| format!("layer{}", i)).collect();
        let reg = LayerRegistry::new(&names);
        assert_eq!(reg.bit_for("layer0"), 1 << 0);
        assert_eq!(
            reg.bit_for("layer30"),
            1 << 30,
            "the 31st name (index 30) is the last real bit"
        );
        assert_eq!(reg.bit_for("layer31"), 0, "the 32nd name and beyond must not register at all");
    }
}
