// level.rs — Level file format: load and save levels as human-readable RON files.
//
// ── WHY RON? ─────────────────────────────────────────────────────────────────
//
// RON (Rusty Object Notation) is a data format designed specifically for Rust.
// It looks like Rust source code — enums, structs, tuples — so a `.level` file
// is readable and editable by hand without needing a separate tool.
//
// Compared to JSON:
//   ✓  Supports Rust enums as bare names:  `fg: Yellow`  not  `"fg": "Yellow"`
//   ✓  Trailing commas allowed             (JSON: syntax error)
//   ✓  Comments allowed with //            (JSON: not supported)
//   ✗  Less universal tooling than JSON
//
// Example `.level` file on disk:
//
//   LevelData(
//       name: "My Level",
//       width: 80,
//       height: 24,
//       spawns: { "from_cave": (40.0, 3.0) },
//       tiles: [
//           TileRecord(x: 2, y: 2, glyph: '#', fg: Grey, bg: Reset,
//                      solid: true, trigger: false, tag: "wall"),
//           TileRecord(x: 3, y: 2, glyph: '.', fg: DarkGrey, bg: Reset,
//                      solid: false, trigger: false, tag: "floor"),
//       ],
//       objects: [
//           ObjectRecord(name: "Guard", x: 5.0, y: 5.0, glyph: 'g',
//                        solid: true, script: Some("scripts/guard.rhai")),
//       ],
//   )
//
// ── HOW SERIALIZATION WORKS ───────────────────────────────────────────────────
//
// serde is Rust's universal serialization framework.
// Adding `#[derive(Serialize, Deserialize)]` to a struct or enum tells the
// Rust compiler to auto-generate all the code needed to convert it to and from
// any data format that serde supports (JSON, RON, TOML, CBOR, …).
//
// We use `ron::ser::to_string_pretty` to convert a LevelData value into a RON
// string, then write that string to a file.
// We use `ron::de::from_str` to parse a RON string back into a LevelData value.
//
// Because Color (in renderer/color.rs) also derives Serialize + Deserialize,
// it serializes to its variant name: `Yellow`, `Reset`, etc. — not a number.

use crate::components::Tilemap;
use crate::world::EntityId;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod bake;
mod ground;
mod object;
pub(crate) mod old;
mod spawns;

pub use ground::TileRecord;
pub use object::{layer_order, ActorRecord, ObjectRecord, SOLID};
pub use spawns::{split_spawn_target, PLAYER_SPAWN};

/// The level format this program writes. A file from a newer one is refused, and
/// one from an older one is turned into a level of today when it is read.
///
/// Raise it when a file changes its shape, or a value its meaning, so that an
/// older program refuses the file and does not quietly drop what it cannot read.
///
///  - 1 to 6 only added things: turns (2), collision layers (3), the baked grid
///    (4), sprites (5) and clips (6).
///  - 7 (step 9-4) has one map of spawn points, where there were two fields.
///  - 8 (step 1-4) holds the node graphs themselves.
///  - 9 (step 1-10) has two new graph nodes.
///  - 10 (R210) can say that a collider hits nothing.
///  - 11 (step 1-19) has ground and objects, and no player of its own. Everything
///    before it is read by old.rs.
pub const LEVEL_FORMAT_VERSION: u32 = 11;

/// A whole level: what the editor saves and the game starts from.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LevelData {
    /// `LEVEL_FORMAT_VERSION` of the program that wrote the file. The first
    /// files had none, which counts as 0.
    #[serde(default)]
    pub version: u32,

    /// What the level is called in the editor's title bar.
    pub name: String,

    /// How many columns of cells it has.
    pub width: usize,

    /// How many rows of cells it has.
    pub height: usize,

    /// The named places, in cells. A script reads one with
    /// `ctx.get_spawn_point(name)`, and a transition can lead to one
    /// (spawns.rs). Sorted by name, so that a file always looks the same.
    #[serde(default)]
    pub spawns: BTreeMap<String, (f32, f32)>,

    /// The spawn this visit begins at, set by the transition that led here.
    /// `None` is where the player stands in the level. Never in a file.
    #[serde(skip, default)]
    pub entry_spawn: Option<String>,

    /// The ground that is not in `tilemap`: triggers and animated tiles, in a
    /// level that has been baked. `all_tiles()` is all of it.
    #[serde(default)]
    pub tiles: Vec<TileRecord>,

    /// Everything that is not ground, in the order it is made when the level
    /// starts (object.rs).
    #[serde(default)]
    pub objects: Vec<ObjectRecord>,

    /// The file it came from. Paths of exits and scripts are relative to it.
    /// Never in a file.
    #[serde(skip, default)]
    pub path: String,

    /// Where the level's random numbers begin (D3). Chosen once, when the level
    /// is made, so that the same input always plays the same game.
    #[serde(default)]
    pub seed: u64,

    /// The names of the collision layers. The first gets bit 0, and so on, which
    /// is why their order is kept and new ones go at the end (layers.rs).
    #[serde(default = "default_collision_layers")]
    pub collision_layers: Vec<String>,

    /// All the ground that only stands there, as one grid (bake.rs). `None` when
    /// there is none, or when the level has not been baked.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tilemap: Option<Tilemap>,

    /// Only for very old saved games of a level from an old file: which entity
    /// each exit was (`exits_by_number` in old.rs). Never in a file.
    #[serde(skip, default)]
    old_exits: Vec<(EntityId, String)>,
}

/// What a level that says nothing has.
pub fn default_collision_layers() -> Vec<String> {
    vec![SOLID.to_string()]
}

/// Just the version, read from the front of any level.
#[derive(Deserialize)]
#[serde(rename = "LevelData")]
struct Version {
    #[serde(default)]
    version: u32,
}

impl LevelData {
    /// A level with nothing in it. Its seed is picked here, and then stays.
    pub fn empty(width: usize, height: usize) -> Self {
        LevelData {
            version: LEVEL_FORMAT_VERSION,
            name: String::from("Untitled"),
            width,
            height,
            spawns: BTreeMap::new(),
            entry_spawn: None,
            tiles: Vec::new(),
            objects: Vec::new(),
            path: String::new(),
            seed: rand::random(),
            collision_layers: default_collision_layers(),
            tilemap: None,
            old_exits: Vec::new(),
        }
    }

    /// A level with nothing in it but player 1, in the corner at (1, 1): what
    /// tests and tools start from. The editor never does.
    pub fn with_player(width: usize, height: usize) -> Self {
        let mut level = Self::empty(width, height);
        level.objects.push(ObjectRecord::player(1.0, 1.0, 0));
        level
    }

    // ── Persistence ───────────────────────────────────────────────────────────

    /// The level as the text of a `.level` file. `bristlebit::files` writes it
    /// to disk; this crate opens no files.
    pub fn to_ron(&self) -> Result<String, String> {
        // PrettyConfig controls the RON output formatting.
        // depth_limit controls indentation depth; new_line controls line endings.
        let config = ron::ser::PrettyConfig::new().depth_limit(4).new_line("\n".to_string());
        ron::ser::to_string_pretty(self, config).map_err(|e| e.to_string())
    }

    /// The level that `text`, the contents of the file at `path`, describes.
    /// Malformed text, or a file from a newer engine, is an error.
    pub fn from_ron(path: &str, text: &str) -> Result<Self, String> {
        let text = crate::level_source::strip_bom(text);
        // R190: looked at before the rest. What a newer version wrote may be
        // nothing this one can read.
        let Version { version } = ron::de::from_str(text).map_err(|e| e.to_string())?;
        if version > LEVEL_FORMAT_VERSION {
            return Err(format!(
                "level '{path}' was saved by a newer engine (format version {version}, this \
                 engine supports up to {LEVEL_FORMAT_VERSION})"
            ));
        }
        let mut level = if version < old::FIRST_WITH_OBJECTS {
            old::read(text)?
        } else {
            ron::de::from_str::<LevelData>(text).map_err(|e| e.to_string())?
        };
        level.path = path.to_string();
        Ok(level)
    }

    /// Which entity each exit is in a game that was saved before exits were part
    /// of a save. Of a level that has been saved since, it is worked out: each
    /// tile and object was an entity, by layer, row and column, and the player
    /// came last.
    pub(crate) fn old_exits(&self) -> Vec<(EntityId, String)> {
        if !self.old_exits.is_empty() {
            return self.old_exits.clone();
        }
        let tiles = self.all_tiles();
        let mut all: Vec<_> = tiles.iter().map(|t| ((t.layer, t.y, t.x), None)).collect();
        for o in self.objects.iter().filter(|o| o.driven_by() != Some(0)) {
            all.push(((o.layer, o.cell().1, o.cell().0), o.next_level.clone()));
        }
        all.sort_by_key(|(place, _)| *place);
        let exits = all.into_iter().enumerate();
        exits.filter_map(|(n, (_, exit))| exit.map(|path| (n as EntityId + 1, path))).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::color::Color;

    // ── Tests: R8 (7A-4, docs/bristlebit-master-plan.md) ───────────────────────

    #[test]
    fn a_level_saved_by_a_newer_engine_fails_to_load_with_a_clear_message() {
        let err = LevelData::from_ron(
            "newer.level",
            "(version: 99, name: \"x\", width: 4, height: 4, spawn_point: (1.0, 1.0), tiles: [])",
        )
        .expect_err(
            "a level from a newer format version must fail to load, not silently misbehave",
        );
        assert!(err.contains("newer engine"), "error message must explain why, got: {err}");
    }

    /// The version is read before the rest, which may be nothing this engine knows.
    #[test]
    fn r190_a_level_from_a_newer_engine_says_so_whatever_is_in_it() {
        let text = "(version: 99, name: \"x\", width: 4, height: 4, tiles: [Hexagon(3)], \
                    objects: [(graph: Some((nodes: [(kind: Teleport(to: 4))])))], moons: 2)";
        let err = LevelData::from_ron("newer.level", text).unwrap_err();
        assert!(err.contains("saved by a newer engine (format version 99"), "{err}");
    }

    /// What only `old.rs` reads is never written again, also not for a level that
    /// was read from such a file.
    #[test]
    fn a_level_is_written_without_the_fields_of_older_formats() {
        let old = "(version: 6, name: \"x\", width: 4, height: 4, spawn_point: (2.0, 3.0), \
                   extra_spawns: [(\"door\", 1.0, 1.0)], tiles: [])";
        let level = LevelData::from_ron("x.level", old).unwrap();
        let text = level.to_ron().unwrap();
        // The fields of the level itself are the lines that are four spaces in.
        let fields: Vec<&str> = text
            .lines()
            .filter(|l| l.starts_with("    ") && !l.starts_with("     "))
            .filter_map(|l| l.trim().split_once(':').map(|(name, _)| name))
            .collect();
        let today = ["version", "name", "width", "height", "spawns", "tiles", "objects", "seed"];
        assert_eq!(fields[..8], today, "{text}");
        assert_eq!(fields[8..], ["collision_layers"], "{text}");
        let back = LevelData::from_ron("x.level", &text).unwrap();
        assert_eq!((back.version, back.spawns), (LEVEL_FORMAT_VERSION, level.spawns));
        assert_eq!(back.objects.len(), 1, "the player, which is an object now");
    }

    #[test]
    fn a_new_level_has_nothing_in_it() {
        let level = LevelData::empty(9, 9);
        assert!(level.objects.is_empty() && level.all_tiles().is_empty());
        assert!(level.spawns.is_empty() && level.player().is_none());
        let back = LevelData::from_ron("x.level", &level.to_ron().unwrap()).unwrap();
        assert!(back.objects.is_empty(), "nor when it is read again");
    }

    #[test]
    fn a_version_2_level_loads_with_collision_layers_defaulted() {
        let level = LevelData::from_ron(
            "v2.level",
            "(version: 2, name: \"x\", width: 4, height: 4, spawn_point: (1.0, 1.0), tiles: [])",
        )
        .expect("an older-format level must still load");
        assert_eq!(level.collision_layers, vec!["solid".to_string()], "a version-2 level predates collision_layers entirely — it must default to the one layer name pre-Step-7 levels actually used");
    }

    // ── Tests: Step 7.5-4 (docs/bristlebit-master-plan.md §5.6) ────────────────

    #[test]
    fn a_pre_7_5_4_actor_record_loads_with_stats_and_tint_defaulted() {
        // Every `ActorRecord` written before this step only ever had `speed`.
        let ar: ActorRecord = ron::de::from_str("(speed: 100)")
            .expect("old ActorRecord shape must still deserialize");
        assert!(ar.stats.is_empty(), "a pre-7.5-4 record has no stats to default from");
        assert_eq!(ar.tint_aware, Color::Reset, "no tint authored yet must mean no override");
        assert_eq!(ar.tint_asleep, Color::Reset);
    }

    #[test]
    fn an_actor_records_stats_and_tint_round_trip_through_ron() {
        let mut ar = ActorRecord::default();
        ar.stats.insert("hp".to_string(), 6.0);
        ar.stats.insert("atk".to_string(), 2.0);
        ar.tint_aware = Color::Red;
        ar.tint_asleep = Color::DarkRed;

        let text = ron::ser::to_string(&ar).expect("serialize ActorRecord");
        let back: ActorRecord = ron::de::from_str(&text).expect("deserialize ActorRecord");
        assert_eq!(back.stats.get("hp"), Some(&6.0));
        assert_eq!(back.stats.get("atk"), Some(&2.0));
        assert_eq!(back.tint_aware, Color::Red);
        assert_eq!(back.tint_asleep, Color::DarkRed);
    }
}
