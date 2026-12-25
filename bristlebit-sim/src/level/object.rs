// level/object.rs — ObjectRecord: something in a level that is not ground.
//
// A chest, a guard, a door to the next level, the player: each is an object with
// a name, whether it does anything yet or not. Objects are a list, in the order
// they are made when the level starts. That order matters: it decides who comes
// first at an equal turn time, and which of several `find_by_tag` returns.
//
// THE PLAYER IS ONE OF THEM (step 1-19). Until level format 10 a level held one
// player as a record of its own, always, and a title screen had to hide it. Now
// a player is an object whose actor a player drives (`ActorRecord::player`), and
// a level may have none, or several. Nothing makes one by itself.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use super::ground::{default_layer, TileRecord};
use crate::color::Color;
use crate::layers::CollisionMask;

/// The layer a solid tile of the ground is on when it names none.
pub const SOLID: &str = "solid";

/// One object of a level.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ObjectRecord {
    /// What it is called in the editor. Scripts do not know it. Empty in a level
    /// from before objects had names, until the editor has opened it.
    #[serde(default)]
    pub name: String,
    /// Where it starts, in cells. The editor puts it in whole ones.
    pub x: f32,
    pub y: f32,
    /// 0 is Background, 1 Main and 2 Foreground.
    #[serde(default = "default_layer")]
    pub layer: u8,

    /// The character it is drawn as. A space with no colour behind it, and no
    /// picture either, is an object that cannot be seen.
    #[serde(default = "no_glyph")]
    pub glyph: char,
    #[serde(default = "default_fg")]
    pub fg: Color,
    #[serde(default = "default_tint")]
    pub bg: Color,
    /// A picture file, drawn whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    /// A picture of a tileset, as in `TileRecord::sprite`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<crate::tileset::SpriteRef>,
    /// An animation that plays all the time, as in `TileRecord::clip`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
    /// What is drawn over what: the higher number is in front. `None` is the
    /// number of its layer (`layer_order`), just in front of the ground there.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub draw_order: Option<i32>,

    #[serde(default)]
    pub solid: bool,
    #[serde(default)]
    pub trigger: bool,
    /// How big its body is, in cells. It has one when it is solid or a trigger.
    #[serde(default = "whole_cell", skip_serializing_if = "is_whole_cell")]
    pub size: (f32, f32),
    /// Which collision layer it is on. Empty is none at all, solid or not.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub collider_layer: String,
    /// What it hits. Left out of the file when it is everything.
    #[serde(default, skip_serializing_if = "CollisionMask::is_everything")]
    pub collider_mask: CollisionMask,

    /// What scripts know it by. Empty for none.
    #[serde(default)]
    pub tag: String,
    /// The camera follows it. Of several, the first in the list wins.
    #[serde(default, skip_serializing_if = "is_false")]
    pub camera_follow: bool,
    /// The `.rhai` file it runs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    /// Its node graph. `simulation/spawn.rs` turns it into a script when the
    /// level starts, together with `script` if it has both.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<crate::graph::NodeGraph>,
    /// A player who touches it goes to this level: a path, or `path#spawn`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_level: Option<String>,
    /// Makes it take turns, driven by the computer or by a player.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<ActorRecord>,
}

fn no_glyph() -> char {
    ' '
}
fn default_fg() -> Color {
    Color::White
}
fn whole_cell() -> (f32, f32) {
    (1.0, 1.0)
}
fn is_whole_cell(size: &(f32, f32)) -> bool {
    *size == whole_cell()
}
fn is_false(b: &bool) -> bool {
    !*b
}

/// How big a player's body is: small enough to slip through a gap of one cell.
const PLAYER_SIZE: (f32, f32) = (0.75, 0.75);

impl ObjectRecord {
    /// An object that only has a place: nothing to see, and nothing it does.
    pub fn new(x: f32, y: f32, layer: u8) -> Self {
        ObjectRecord {
            name: String::new(),
            x,
            y,
            layer,
            glyph: no_glyph(),
            fg: default_fg(),
            bg: Color::Reset,
            texture: None,
            sprite: None,
            clip: None,
            draw_order: None,
            solid: false,
            trigger: false,
            size: whole_cell(),
            collider_layer: String::new(),
            collider_mask: CollisionMask::Everything,
            tag: String::new(),
            camera_follow: false,
            script: None,
            graph: None,
            next_level: None,
            actor: None,
        }
    }

    /// A green `@` that player `number` (from 0) drives and the camera follows,
    /// drawn in front of the other objects of its layer.
    pub fn player(x: f32, y: f32, number: u8) -> Self {
        let layer = default_layer();
        ObjectRecord {
            glyph: '@',
            fg: Color::Green,
            draw_order: Some(layer_order(layer) + 5),
            solid: true,
            size: PLAYER_SIZE,
            tag: "player".into(),
            camera_follow: true,
            actor: Some(ActorRecord { player: Some(number), ..ActorRecord::default() }),
            ..ObjectRecord::new(x, y, layer)
        }
    }

    /// The cell it is in.
    pub fn cell(&self) -> (i32, i32) {
        (self.x.round() as i32, self.y.round() as i32)
    }

    /// The player who drives it, if one does.
    pub fn driven_by(&self) -> Option<u8> {
        self.actor.as_ref().and_then(|a| a.player)
    }

    /// What it is drawn at.
    pub fn order(&self) -> i32 {
        self.draw_order.unwrap_or_else(|| layer_order(self.layer))
    }

    /// Whether the game draws anything for it.
    pub fn can_be_seen(&self) -> bool {
        self.clip.is_some()
            || self.sprite.is_some()
            || self.texture.is_some()
            || self.bg != Color::Reset
            || !self.glyph.is_whitespace()
    }
}

/// The number the ground and the objects of a layer are drawn at. Where they are
/// equal, the ground is drawn first.
pub fn layer_order(layer: u8) -> i32 {
    i32::from(layer) * 10
}

/// A tile that is an object from now on, with the same look and settings.
impl From<TileRecord> for ObjectRecord {
    fn from(t: TileRecord) -> Self {
        let on_solid = t.solid && t.collider_layer.is_empty();
        ObjectRecord {
            glyph: t.glyph,
            fg: t.fg,
            bg: t.bg,
            texture: t.texture,
            sprite: t.sprite,
            clip: t.clip,
            solid: t.solid,
            trigger: t.trigger,
            collider_layer: if on_solid { SOLID.into() } else { t.collider_layer },
            tag: t.tag,
            ..ObjectRecord::new(t.x as f32, t.y as f32, t.layer)
        }
    }
}

// ── ActorRecord ───────────────────────────────────────────────────────────────

/// What makes an object take turns: see `ObjectRecord::actor`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ActorRecord {
    #[serde(default = "default_actor_speed")]
    pub speed: u32,
    /// Numeric gameplay stats authored per role (Step 7.5-4, docs/bristlebit-
    /// master-plan.md §5.6) — e.g. `"hp"`, `"atk"`, `"awareness_range"`.
    /// Read at runtime via `ctx.get_stat`; keys are whatever the tile's own
    /// script agrees to look for, not engine-defined. `#[serde(default)]`
    /// lets a pre-7.5-4 level (every `ActorRecord` before this step only
    /// ever had `speed`) load with an empty map, same as any other new
    /// component field this project has added.
    #[serde(default)]
    pub stats: BTreeMap<String, f64>,
    /// The tint this actor's sprite should wear once aware of the player,
    /// and while it's still asleep (Step 7.5-4) — kept OUT of `stats`
    /// deliberately: `stats` is numeric-only, and a `Color` isn't. Lets a
    /// single shared `enemy.rhai` pick its own colors from data instead of
    /// every role needing its own copy of the script just to hardcode a
    /// different pair of `set_tint` colors.
    #[serde(default = "default_tint")]
    pub tint_aware: Color,
    #[serde(default = "default_tint")]
    pub tint_asleep: Color,
    /// Opts this actor OUT of engine-side solid-collision resolution
    /// (Step 7.5-6, docs/bristlebit-master-plan.md §5.6) — copied onto the
    /// runtime `Actor.physics` field by `simulation/spawn.rs::do_on_start`.
    /// `#[serde(default = "default_physics")]` reads `true` for every
    /// pre-7.5-6 level (this field didn't exist before), matching the
    /// behavior every existing actor tile already had.
    #[serde(default = "default_physics")]
    pub physics: bool,
    /// The player who drives it, counted from 0, or `None` for the computer.
    /// This is all that makes an object a player (step 1-19).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub player: Option<u8>,
}

fn default_actor_speed() -> u32 {
    100
}

fn default_physics() -> bool {
    true
}

/// `Color::Reset` (no override) — a generic, genre-agnostic fallback for an
/// actor tile that predates Step 7.5-4 and never authored a tint pair.
/// Every enemy tile `gen_roguelike.rs` generates sets both fields
/// explicitly; this default only matters for a level saved before this
/// step existed.
fn default_tint() -> Color {
    Color::Reset
}

impl Default for ActorRecord {
    fn default() -> Self {
        ActorRecord {
            speed: default_actor_speed(),
            stats: BTreeMap::new(),
            tint_aware: default_tint(),
            tint_asleep: default_tint(),
            physics: default_physics(),
            player: None,
        }
    }
}
