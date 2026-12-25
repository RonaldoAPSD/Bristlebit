// level/ground.rs — TileRecord: one cell of the ground, which the brush paints.
//
// The ground is what a level is made of: floor, walls, water, spikes. It never
// has a script, an exit or a turn. What does something of its own is an object
// (object.rs), and it can stand on the ground of its own cell and layer (step
// 1-19). Before, a cell of a layer held one tile, which was either.
//
// Nearly all of it is baked into one grid (bake.rs). Two kinds cannot be:
//
//   - a trigger, because whoever touches it has to be told what they touched;
//   - an animated tile, because a cell of the grid stands still.
//
// Those two become entities when the level starts, just under the objects of
// their layer, and a script can remove one like any other entity.

use serde::{Deserialize, Serialize};

use crate::color::Color;

/// One tile of the ground.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileRecord {
    /// The column, counted from 0 at the left.
    pub x: i32,
    /// The row, counted from 0 at the top.
    pub y: i32,
    pub glyph: char,
    pub fg: Color,
    /// The colour behind the glyph. `Color::Reset` is none.
    pub bg: Color,
    /// A wall: whoever walks into it is pushed back.
    #[serde(default)]
    pub solid: bool,
    /// It lets everyone through and tells them that they touched it: a coin,
    /// spikes, water.
    #[serde(default)]
    pub trigger: bool,
    /// What scripts know it by. Empty for none.
    #[serde(default)]
    pub tag: String,
    /// 0 is Background, 1 Main and 2 Foreground.
    #[serde(default = "default_layer")]
    pub layer: u8,
    /// Which collision layer it is on. A solid tile without one is on "solid".
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub collider_layer: String,
    /// A picture file, drawn whole.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub texture: Option<String>,
    /// A picture of a tileset (`assets/tilesets/<tileset>.ron`). It is looked up
    /// by its name when the level starts, so cutting the sheet anew changes
    /// every tile that was painted with it. It is drawn in place of the glyph,
    /// which is still there for when the picture is missing.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<crate::tileset::SpriteRef>,
    /// An animation (`assets/clips/<name>.ron`) that plays all the time, in
    /// place of the sprite and the glyph.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,
}

pub(super) fn default_layer() -> u8 {
    1
}

impl TileRecord {
    /// A tile with nothing but its look, its body and its tag.
    #[allow(clippy::too_many_arguments)]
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
            collider_layer: String::new(),
            texture: None,
            sprite: None,
            clip: None,
        }
    }

    /// Whether it can be a cell of the baked grid. See this file's header.
    pub fn is_static(&self) -> bool {
        !self.trigger && self.clip.is_none()
    }
}
