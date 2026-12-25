// level/old.rs — levels from before objects: level formats 0 to 10.
//
// Until step 1-19 a cell of a layer held one tile, which was ground or did
// something, and the player was a record of its own with its place among the
// spawn points. `read` turns such a file into a level of today, and what it says
// has to play exactly as it did:
//
//   - A tile that does something becomes an object, in the same order. The player
//     becomes the last one, as it was made last.
//   - A solid tile that named no collision layer was on "solid", and becomes an
//     object that says so. The player was always solid and could be on no layer
//     at all, and stays so.
//   - The player was drawn at its own number, 15 unless the level said otherwise.
//
// `bristlebit/tests/recordings.rs` plays whole games in old levels. Nothing here
// changes any more, except to be read differently by a newer format.

use std::collections::BTreeMap;

use serde::{Deserialize, Deserializer, Serialize};

use super::bake::{self, Cell};
use super::ground::default_layer;
use super::object::{ActorRecord, ObjectRecord, SOLID};
use super::spawns::PLAYER_SPAWN;
use super::{default_collision_layers, LevelData, LEVEL_FORMAT_VERSION};
use crate::color::Color;
use crate::components::{TileDef, Tilemap};
use crate::layers::CollisionMask;
use crate::world::EntityId;

/// The first format that has objects.
pub(super) const FIRST_WITH_OBJECTS: u32 = 11;

/// Where a player started in a level that did not say.
const FALLBACK_SPAWN: (f32, f32) = (1.0, 1.0);

/// An old level file, with everything any of its formats could say.
#[derive(Deserialize)]
#[serde(rename = "LevelData")]
struct OldLevel {
    name: String,
    width: usize,
    height: usize,
    /// Formats 7 to 10. The player's start is the one called "player".
    #[serde(default)]
    spawns: BTreeMap<String, (f32, f32)>,
    /// Up to format 6: the player's start by itself. An old file holds a bare
    /// `(x, y)`, which RON refuses as an `Option` without a `Some(..)`.
    #[serde(default, deserialize_with = "bare_point")]
    spawn_point: Option<(f32, f32)>,
    /// Up to format 6: the named spawns. Two could have one name.
    #[serde(default)]
    extra_spawns: Vec<(String, f32, f32)>,
    tiles: Vec<TileRecord>,
    #[serde(default)]
    player: PlayerRecord,
    #[serde(default)]
    seed: u64,
    #[serde(default = "default_collision_layers")]
    collision_layers: Vec<String>,
    #[serde(default)]
    tilemap: Option<Tilemap>,
}

fn bare_point<'de, D: Deserializer<'de>>(d: D) -> Result<Option<(f32, f32)>, D::Error> {
    <(f32, f32)>::deserialize(d).map(Some)
}

/// The level that the text of an old file describes.
pub(super) fn read(text: &str) -> Result<LevelData, String> {
    ron::de::from_str::<OldLevel>(text).map(OldLevel::into_level).map_err(|e| e.to_string())
}

impl OldLevel {
    fn into_level(self) -> LevelData {
        let mut level = LevelData::empty(self.width, self.height);
        level.version = LEVEL_FORMAT_VERSION;
        level.name = self.name;
        level.seed = self.seed;
        level.collision_layers = self.collision_layers;
        level.old_exits = exits_by_number(self.tilemap.as_ref(), &self.tiles);

        // The baked cells first, so that they win a cell that a tile of the
        // list wants as well. That one becomes an object: it was an entity.
        let mut cells: Vec<Cell> = self.tilemap.as_ref().map(bake::cells_of).unwrap_or_default();
        let baked = cells.len();
        cells.extend(self.tiles.iter().map(TileRecord::to_cell));
        let (tilemap, rest) = bake::build(&cells);
        level.tilemap = tilemap;
        for n in rest {
            level.objects.extend(match n.checked_sub(baked) {
                Some(n) => Some(ObjectRecord::from(self.tiles[n].clone())),
                None => cells[n].to_tile().map(ObjectRecord::from),
            });
        }

        level.spawns = self.spawns;
        let named_start = level.spawns.remove(PLAYER_SPAWN);
        let start = self.spawn_point.or(named_start).unwrap_or(FALLBACK_SPAWN);
        // The name was the player's own. A spawn that had it too gets a number.
        level.spawns.insert(PLAYER_SPAWN.to_string(), start);
        for (name, x, y) in self.extra_spawns {
            level.add_spawn(&name, (x, y));
        }
        level.spawns.remove(PLAYER_SPAWN);

        let mut player = ObjectRecord::from(self.player);
        (player.x, player.y) = start;
        // Not in the place of another object, which only the editor would mind.
        // The number it is drawn at does not depend on its layer.
        let free = |layer: &u8| {
            !level.objects.iter().any(|o| o.layer == *layer && o.cell() == player.cell())
        };
        player.layer = [1, 2, 0].into_iter().find(free).unwrap_or(1);
        level.objects.push(player);
        level
    }
}

/// Which entity every exit was, in a game that was saved before exits were part
/// of a save (`Simulation::restore_legacy_exits`). In such a game every tile was
/// an entity, numbered from 1: in the order of the file, or by layer, row and
/// column once the file had been baked.
fn exits_by_number(baked: Option<&Tilemap>, tiles: &[TileRecord]) -> Vec<(EntityId, String)> {
    let mut order: Vec<((u8, i32, i32), Option<&String>)> = Vec::new();
    if let Some(map) = baked {
        order.extend(map.iter_tiles().map(|(layer, x, y, _)| ((layer, y, x), None)));
    }
    order.extend(tiles.iter().map(|t| ((t.layer, t.y, t.x), t.next_level.as_ref())));
    if baked.is_some() {
        order.sort_by_key(|(place, _)| *place);
    }
    let exits = order
        .iter()
        .enumerate()
        .filter_map(|(n, (_, exit))| exit.map(|path| (n as EntityId + 1, path.clone())));
    exits.collect()
}

// ── The records ───────────────────────────────────────────────────────────────

/// One tile of an old level: ground, or something that does something.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TileRecord {
    /// Column in character-cell space (0 = leftmost column).
    pub x: i32,

    /// Row in character-cell space (0 = topmost row).
    pub y: i32,

    /// The ASCII character displayed at this cell (e.g. '#', '.', '*').
    pub glyph: char,

    /// Foreground (text/glyph) color.
    pub fg: Color,

    /// Background color. Use `Color::Reset` for the engine default.
    pub bg: Color,

    /// If true, the physics system treats this tile as a solid wall.
    /// Moving entities that overlap it are pushed back.
    #[serde(default)]
    pub solid: bool,

    /// If true, this tile fires a Collision event when overlapped,
    /// but does NOT block movement (e.g. a collectible item or a zone).
    #[serde(default)]
    pub trigger: bool,

    /// Optional semantic label used by game logic (e.g. "wall", "floor", "item").
    /// Empty string means no tag.
    #[serde(default)]
    pub tag: String,

    /// The draw layer (0=Background, 1=Main, 2=Foreground).
    #[serde(default = "default_layer")]
    pub layer: u8,

    /// Optional path to a .rhai script file run every frame for this entity.
    ///
    /// `#[serde(default)]` means existing .level files that don't have this
    /// field will deserialize it as `None` rather than failing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,

    /// Optional collision layer name.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub collider_layer: String,

    /// What this tile interacts with. Left out of the file when it is
    /// everything.
    #[serde(default, skip_serializing_if = "CollisionMask::is_everything")]
    pub collider_mask: CollisionMask,

    /// If true, the play-mode camera centers on this entity's position.
    /// Only one entity should have this set at a time; the first one wins.
    #[serde(default, skip_serializing_if = "is_false")]
    pub camera_follow: bool,

    /// If set, walking into this trigger in play mode loads this level file path.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_level: Option<String>,

    /// Blueprint-style node graph, saved with the level so it can be edited
    /// again later. `simulation/spawn.rs` turns it into Rhai when the level
    /// starts, together with `script` if the object has both.
    ///
    /// Formats 1 to 7 left it out: saving wrote the generated Rhai to a file
    /// beside the level and pointed `script` at that, so the graph was gone
    /// once the level was closed (R174). Those levels still play from the
    /// generated files.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub graph: Option<crate::graph::NodeGraph>,

    /// Optional path to a texture file (for Sprites2D mode).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,

    /// Step 8-2 (docs/bristlebit-master-plan.md §5.7, format v5): this tile's
    /// sprite as a region of a tileset (`assets/tilesets/<tileset>.ron`) —
    /// looked up by NAME when the level loads, so re-slicing the tileset
    /// updates every tile painted with it (see `crate::tileset`'s header).
    /// Takes precedence over `glyph` for drawing; the glyph stays as the
    /// fallback when the tileset or region can't be found, and as what the
    /// tile looks like to anything that only knows glyphs.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<crate::tileset::SpriteRef>,

    /// Step 8-3 (format v6): an animation clip (`assets/clips/<name>.ron`,
    /// `crate::clip_asset`) this tile plays on loop in game — a torch, water,
    /// a flag. Takes precedence over `sprite` and `glyph` for drawing (both
    /// stay fallbacks if the clip can't be found). A tile with a clip is
    /// never collapsed into the tilemap (`is_static`): a cell can't animate.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,

    /// Makes it take turns (`ObjectRecord::actor`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub actor: Option<ActorRecord>,
}

fn is_false(b: &bool) -> bool {
    !*b
}

impl TileRecord {
    /// Construct a TileRecord with all fields explicit.
    pub fn new(
        x: i32,
        y: i32,
        layer: u8,
        glyph: char,
        fg: Color,
        bg: Color,
        solid: bool,
        trigger: bool,
        tag: impl Into<String>,
    ) -> Self {
        TileRecord {
            x,
            y,
            layer,
            glyph,
            fg,
            bg,
            solid,
            trigger,
            tag: tag.into(),
            script: None,
            collider_layer: String::new(),
            collider_mask: CollisionMask::Everything,
            camera_follow: false,
            next_level: None,
            graph: None,
            texture: None,
            sprite: None,
            clip: None,
            actor: None,
        }
    }
}

impl TileRecord {
    /// Whether it was ground: nothing about it ran, moved, reacted or needed a
    /// number of its own. The rule is that of format 10, and part of how old
    /// levels are read.
    pub fn is_static(&self) -> bool {
        self.script.is_none()
            && self.graph.is_none()
            && !self.trigger
            && self.actor.is_none()
            && self.next_level.is_none()
            && self.collider_mask.is_everything()
            && !self.camera_follow
            && self.clip.is_none()
    }

    /// Whether the brush of today could have painted it.
    pub fn is_ground(&self) -> bool {
        TileRecord { trigger: false, clip: None, ..self.clone() }.is_static()
    }

    fn to_cell(&self) -> Cell {
        let def = self.is_static().then(|| TileDef {
            glyph: self.glyph,
            fg: self.fg,
            bg: self.bg,
            solid: self.solid,
            tag: self.tag.clone(),
            collider_layer: self.collider_layer.clone(),
            texture: self.texture.clone(),
            sprite: self.sprite.clone(),
            src: None,
            name: String::new(),
        });
        Cell { layer: self.layer, x: self.x, y: self.y, def }
    }
}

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
            collider_mask: t.collider_mask,
            tag: t.tag,
            camera_follow: t.camera_follow,
            script: t.script,
            graph: t.graph,
            next_level: t.next_level,
            actor: t.actor,
            ..ObjectRecord::new(t.x as f32, t.y as f32, t.layer)
        }
    }
}

/// The player of an old level. There was always exactly one.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PlayerRecord {
    #[serde(default = "default_player_glyph")]
    pub glyph: char,
    #[serde(default = "default_player_fg")]
    pub fg: Color,
    #[serde(default = "default_player_bg")]
    pub bg: Color,
    #[serde(default)]
    pub solid: bool,
    #[serde(default)]
    pub trigger: bool,
    #[serde(default = "default_player_tag")]
    pub tag: String,
    #[serde(default = "bool_true")]
    pub camera_follow: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub script: Option<String>,
    #[serde(default)]
    pub collider_layer: String,
    #[serde(default)]
    pub collider_mask: CollisionMask,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,

    /// Player hitbox size in world units. Phase 4
    /// (docs/bristlebit-refactor-plan.md): this used to be a `Collider::new(0.75,
    /// 0.75)` hardcoded in `play/spawn.rs`, regardless of what a project's
    /// player actually needed. `#[serde(default = "default_player_collider_size")]`
    /// preserves that exact 0.75 value for every level saved before these
    /// fields existed.
    #[serde(default = "default_player_collider_size")]
    pub collider_w: f32,
    #[serde(default = "default_player_collider_size")]
    pub collider_h: f32,

    /// Player draw order. Step 4g: this used to be a hardcoded `Z_PLAYER: i32
    /// = 15` constant in `play.rs`, same shape as `collider_w`/`collider_h`
    /// above — `#[serde(default = "default_player_layer")]` preserves that
    /// exact 15 value for every level saved before this field existed.
    #[serde(default = "default_player_layer")]
    pub layer: i32,
}

fn default_player_glyph() -> char {
    '@'
}
fn default_player_fg() -> Color {
    Color::Green
}
fn default_player_bg() -> Color {
    Color::Reset
}
fn default_player_tag() -> String {
    "player".to_string()
}
fn bool_true() -> bool {
    true
}
fn default_player_collider_size() -> f32 {
    0.75
}
fn default_player_layer() -> i32 {
    15
}

impl Default for PlayerRecord {
    fn default() -> Self {
        PlayerRecord {
            glyph: '@',
            fg: Color::Green,
            bg: Color::Reset,
            solid: false,
            trigger: false,
            tag: "player".to_string(),
            camera_follow: true,
            script: None,
            collider_layer: String::new(),
            collider_mask: CollisionMask::Everything,
            texture: None,
            collider_w: default_player_collider_size(),
            collider_h: default_player_collider_size(),
            layer: default_player_layer(),
        }
    }
}

impl From<PlayerRecord> for ObjectRecord {
    fn from(p: PlayerRecord) -> Self {
        ObjectRecord {
            glyph: p.glyph,
            fg: p.fg,
            bg: p.bg,
            texture: p.texture,
            draw_order: Some(p.layer),
            // Whatever the record said: the game never asked.
            solid: true,
            size: (p.collider_w, p.collider_h),
            collider_layer: p.collider_layer,
            collider_mask: p.collider_mask,
            tag: p.tag,
            camera_follow: p.camera_follow,
            script: p.script,
            actor: Some(ActorRecord { player: Some(0), ..ActorRecord::default() }),
            ..ObjectRecord::new(0.0, 0.0, 1)
        }
    }
}

#[cfg(test)]
#[path = "old_tests.rs"]
mod old_tests;
