// editor/palette.rs — The tile selection palette shown on the right side of the editor.
//
// ── WHAT IS A PALETTE? ────────────────────────────────────────────────────────
//
// A palette is just a list of "stamp definitions" — pre-configured tile types
// that the user can select and then click to paint onto the grid.
//
// Each entry in the palette has:
//   - A display name ("Wall", "Floor", "Item", …)
//   - A keyboard shortcut (1 = Wall, 2 = Floor, …)
//   - The visual properties: glyph, fg color, bg color
//   - The gameplay properties: solid (blocks movement), trigger (fires events)
//   - An optional tag string for game logic
//
// The palette is FIXED at startup (hard-coded here). In a future version you
// could make it configurable via a RON file.
//
// ── PANEL LAYOUT (rendered by editor/ui.rs) ───────────────────────────────────
//
//   ┌─ PALETTE ──────┐
//   │ 1: # Wall      │  ← selected entry is highlighted with a box
//   │ 2: . Floor     │
//   │ 3: * Item      │
//   │ 4: @ Spawn     │
//   │ 5: ~ Water     │
//   └────────────────┘

use bristlebit::renderer::color::Color;
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

// ── TileDefinition ────────────────────────────────────────────────────────────

/// One entry in the editor palette: a named, pre-configured tile type.
///
/// When the user selects this entry and left-clicks on the canvas, a TileRecord
/// is created from these fields and placed in the LevelGrid.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TileDefinition {
    /// Short human-readable name shown in the palette panel.
    pub name: String,

    /// The ASCII character drawn at each cell of this type.
    pub glyph: char,

    /// Foreground (glyph) color.
    pub fg: Color,

    /// Background color. Use `Color::Reset` for the engine default dark background.
    pub bg: Color,

    /// If true, the tile blocks movement (treated as a solid wall in play mode).
    pub solid: bool,

    /// If true, the tile fires Collision events when overlapped but does NOT
    /// block movement (useful for items, zone triggers, checkpoints).
    pub trigger: bool,

    /// Tag string stored in the TileRecord. Game logic can query `world.find_by_tag`.
    /// Empty string = no tag.
    pub tag: String,

    /// Step 8-2 (docs/bristlebit-master-plan.md §5.7): a tileset region this
    /// entry paints with (the importer adds one entry per named region).
    /// Copied onto every tile placed with it (`TileRecord::sprite`); the
    /// glyph above stays the fallback when the tileset can't be found.
    /// `#[serde(default)]` so every `project.palette.ron` written before
    /// 8-2 still loads (as glyph-only entries).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sprite: Option<bristlebit_sim::tileset::SpriteRef>,

    /// Step 8-3: an animation clip (`assets/clips/<name>.ron`) tiles placed
    /// with this entry play on loop — copied onto `TileRecord::clip`. The
    /// clip editor's [ Add to Palette ] creates these.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub clip: Option<String>,

    /// Step 1-16: where it stands in the Palette, and in the Hierarchy when it is
    /// an object there, such as "Nature" or "People". Empty for none, and then it
    /// is not in the file: a palette from before looks the same when it is saved.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub group: String,
}

/// What a tile or an object without a group stands under.
pub const NO_GROUP: &str = "Things";

impl TileDefinition {
    /// Build a TileRecord at position (x, y) using this definition's properties.
    ///
    /// Called when the user left-clicks on the canvas.
    pub fn to_tile_record(&self, x: i32, y: i32) -> TileRecord {
        let mut rec = TileRecord::new(
            x,
            y,
            0, // Default layer, will be overwritten by grid.place()
            self.glyph,
            self.fg,
            self.bg,
            self.solid,
            self.trigger,
            &self.tag,
        );
        rec.sprite = self.sprite.clone();
        rec.clip = self.clip.clone();
        rec
    }
}

/// R117 (Step 9-8): whether two tiles look the same to the Fill tool —
/// every property a palette entry paints (`to_tile_record` above), and not the
/// collision layer, which a tile can get afterwards in the Inspector.
pub fn same_paint(a: &TileRecord, b: &TileRecord) -> bool {
    a.glyph == b.glyph
        && a.fg == b.fg
        && a.bg == b.bg
        && a.solid == b.solid
        && a.trigger == b.trigger
        && a.tag == b.tag
        && a.sprite == b.sprite
        && a.clip == b.clip
}

impl TileDefinition {
    /// An object that looks and behaves like a tile painted with this entry.
    pub fn to_object(&self, x: i32, y: i32, layer: u8) -> ObjectRecord {
        let mut tile = self.to_tile_record(x, y);
        tile.layer = layer;
        ObjectRecord { name: self.name.clone(), ..tile.into() }
    }

    /// The same as `paints`, for an object. The Hierarchy asks it for every one.
    pub fn looks_like(&self, o: &ObjectRecord) -> bool {
        self.glyph == o.glyph
            && self.fg == o.fg
            && self.bg == o.bg
            && self.solid == o.solid
            && self.trigger == o.trigger
            && self.tag == o.tag
            && self.sprite == o.sprite
            && self.clip == o.clip
    }

    /// Whether this entry paints exactly such a tile: `same_paint`, without
    /// making a tile first.
    pub fn paints(&self, tile: &TileRecord) -> bool {
        self.glyph == tile.glyph
            && self.fg == tile.fg
            && self.bg == tile.bg
            && self.solid == tile.solid
            && self.trigger == tile.trigger
            && self.tag == tile.tag
            && self.sprite == tile.sprite
            && self.clip == tile.clip
    }
}

// ── TilePalette ───────────────────────────────────────────────────────────────

/// The full palette: a list of tile definitions and a "currently selected" index.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TilePalette {
    /// All available tile types, in the order they appear in the panel.
    /// Index 0 = key "1", index 1 = key "2", etc.
    pub tiles: Vec<TileDefinition>,

    /// Index into `tiles` for the currently selected entry.
    pub selected: usize,

    /// The groups that are folded.
    #[serde(default)]
    pub collapsed: HashSet<String>,

    /// What is looked for in the list on the page that is shown, and on the other
    /// one: the map and the tile page do not share it (`turn_search`, R256).
    #[serde(skip)]
    pub search: String,
    #[serde(skip)]
    other_search: String,
}

#[derive(Debug, Clone)]
pub enum PaletteRow {
    /// A group, and how many tiles are in it.
    Header(String, usize),
    Item(usize), // Index into `tiles`
}

impl TilePalette {
    /// Another page shows the list, with a search of its own.
    pub fn turn_search(&mut self) {
        std::mem::swap(&mut self.search, &mut self.other_search);
    }

    /// The rows of the Palette: the groups in the order they first come up, each
    /// with its tiles, and what has no group last. A palette without any groups
    /// is one plain list. A search opens every group it finds something in.
    pub fn build_layout(&self) -> Vec<PaletteRow> {
        let find = self.search.to_lowercase();
        let has = |text: &str| text.to_lowercase().contains(&find);
        let found = |t: &TileDefinition| has(&t.name) || has(&t.tag) || has(&t.group);
        let mut groups: Vec<(&str, Vec<usize>)> = Vec::new();
        let mut rest = Vec::new();
        for (n, tile) in self.tiles.iter().enumerate().filter(|(_, t)| found(t)) {
            if tile.group.is_empty() || tile.group == NO_GROUP {
                rest.push(n);
            } else if let Some((_, tiles)) = groups.iter_mut().find(|(g, _)| *g == tile.group) {
                tiles.push(n);
            } else {
                groups.push((&tile.group, vec![n]));
            }
        }
        if self.tiles.iter().all(|t| t.group.is_empty()) {
            return rest.into_iter().map(PaletteRow::Item).collect();
        }
        if !rest.is_empty() {
            groups.push((NO_GROUP, rest));
        }
        let mut layout = Vec::new();
        for (name, tiles) in groups {
            layout.push(PaletteRow::Header(name.to_string(), tiles.len()));
            if !find.is_empty() || !self.collapsed.contains(name) {
                layout.extend(tiles.into_iter().map(PaletteRow::Item));
            }
        }
        layout
    }

    /// Build the default palette with the standard tile types.
    pub fn default_palette() -> Self {
        TilePalette {
            tiles: vec![
                TileDefinition {
                    name: "Wall".into(),
                    glyph: '#',
                    fg: Color::Grey,
                    bg: Color::Reset,
                    solid: true,
                    trigger: false,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Floor".into(),
                    glyph: '.',
                    fg: Color::DarkGrey,
                    bg: Color::Reset,
                    solid: false,
                    trigger: false,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Item".into(),
                    glyph: '*',
                    fg: Color::Yellow,
                    bg: Color::Reset,
                    solid: false,
                    trigger: true,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Spawn".into(),
                    glyph: '@',
                    fg: Color::Green,
                    bg: Color::Reset,
                    solid: false,
                    trigger: false,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Water".into(),
                    glyph: '~',
                    fg: Color::Cyan,
                    bg: Color::DarkBlue,
                    solid: false,
                    trigger: true,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Door".into(),
                    glyph: '+',
                    fg: Color::DarkYellow,
                    bg: Color::Reset,
                    solid: true,
                    trigger: false,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Chest".into(),
                    glyph: '$',
                    fg: Color::Yellow,
                    bg: Color::Reset,
                    solid: false,
                    trigger: true,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Pillar".into(),
                    glyph: 'O',
                    fg: Color::White,
                    bg: Color::Reset,
                    solid: true,
                    trigger: false,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
                TileDefinition {
                    name: "Danger".into(),
                    glyph: '^',
                    fg: Color::Red,
                    bg: Color::Reset,
                    solid: false,
                    trigger: true,
                    tag: "".into(),
                    sprite: None,
                    clip: None,
                    group: String::new(),
                },
            ],
            selected: 0,
            collapsed: HashSet::new(),
            search: String::new(),
            other_search: String::new(),
        }
    }

    /// The palette as the text of its file.
    pub fn to_ron(&self) -> Result<String, String> {
        let pretty = ron::ser::PrettyConfig::default()
            .depth_limit(2)
            .separate_tuple_members(true)
            .enumerate_arrays(true);
        ron::ser::to_string_pretty(self, pretty).map_err(|e| e.to_string())
    }

    /// Load a palette from a RON file.
    ///
    /// R20 (7A-2, docs/bristlebit-master-plan.md): `current()` indexes `tiles`
    /// with no bounds check beyond a `.get()` fallback to `tiles[0]` — safe
    /// for an out-of-range `selected` (that fallback still hits a real
    /// entry) but not for an EMPTY `tiles`, which a hand-edited or corrupted
    /// RON file could produce. Guaranteeing both invariants here, at the
    /// one place a palette's data can enter the editor from outside its own
    /// code, means `current()` never needs to defend against them itself.
    pub fn load(path: &str) -> Result<Self, String> {
        let content = std::fs::read_to_string(path).map_err(|e| e.to_string())?;
        let mut palette: TilePalette = ron::de::from_str(&content).map_err(|e| e.to_string())?;
        if palette.tiles.is_empty() {
            return Err("palette has no tiles".to_string());
        }
        if palette.selected >= palette.tiles.len() {
            palette.selected = 0;
        }
        Ok(palette)
    }

    /// Select the tile at `index` (0-based). Clamps to valid range.
    pub fn select(&mut self, index: usize) {
        if index < self.tiles.len() {
            self.selected = index;
        }
    }

    /// Return a reference to the currently selected tile definition.
    pub fn current(&self) -> &TileDefinition {
        self.tiles.get(self.selected).unwrap_or(&self.tiles[0])
    }

    /// The groups there are, in the order they first come up.
    pub fn groups(&self) -> Vec<String> {
        let mut groups: Vec<String> = Vec::new();
        for tile in self.tiles.iter().filter(|t| !t.group.is_empty()) {
            if !groups.contains(&tile.group) {
                groups.push(tile.group.clone());
            }
        }
        groups
    }

    /// `Tree 2` for a copy of `Tree`, or the next number that nobody has.
    pub fn free_name(&self, name: &str) -> String {
        let is_number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
        let base = match name.rsplit_once(' ') {
            Some((base, n)) if is_number(n) => base,
            _ => name,
        };
        let mut free = (2..)
            .map(|n| format!("{base} {n}"))
            .filter(|new| !self.tiles.iter().any(|t| t.name == *new));
        free.next().unwrap_or_default()
    }

    /// Number of tile entries in the palette.
    pub fn len(&self) -> usize {
        self.tiles.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const OLD: &str = r#"(
    tiles: [
        (name: "Grass", glyph: '.', fg: White, bg: Reset, solid: false, trigger: false, tag: ""),
        (name: "Elder", glyph: '&', fg: Rgb(1, 2, 3), bg: Reset, solid: true, trigger: false, tag: "elder"),
    ],
    selected: 1,
    collapsed: [],
)"#;

    /// A palette from before step 1-16 opens as it is, and saving it adds nothing.
    #[test]
    fn a_palette_without_groups_stays_as_it_is() {
        let palette: TilePalette = ron::from_str(OLD).unwrap();
        assert!(palette.tiles.iter().all(|t| t.group.is_empty()));
        assert!(palette.build_layout().iter().all(|r| matches!(r, PaletteRow::Item(_))));
        let saved = palette.to_ron().unwrap();
        assert!(!saved.contains("group"), "{saved}");
        let again: TilePalette = ron::from_str(&saved).unwrap();
        assert_eq!((again.tiles, again.selected), (palette.tiles, palette.selected));
    }

    #[test]
    fn a_group_is_written_only_for_the_tiles_that_have_one() {
        let mut palette: TilePalette = ron::from_str(OLD).unwrap();
        palette.tiles[1].group = "People".into();
        let saved = palette.to_ron().unwrap();
        assert_eq!(saved.matches("group").count(), 1, "{saved}");
        let again: TilePalette = ron::from_str(&saved).unwrap();
        assert_eq!(again.tiles, palette.tiles);
    }

    #[test]
    fn groups_come_in_the_order_of_the_palette_and_the_rest_last() {
        let mut palette = TilePalette::default_palette();
        for (n, group) in [(1, "Ground"), (3, "Nature"), (4, "Ground")] {
            palette.tiles[n].group = group.into();
        }
        let rows = |p: &TilePalette| {
            let row = |r: PaletteRow| match r {
                PaletteRow::Header(name, count) => format!("{name} {count}"),
                PaletteRow::Item(n) => p.tiles[n].name.clone(),
            };
            p.build_layout().into_iter().map(row).collect::<Vec<_>>()
        };
        let (a, b, c) = (&palette.tiles[1].name, &palette.tiles[4].name, &palette.tiles[3].name);
        let start = ["Ground 2", a, b, "Nature 1", c, "Things 6"].map(String::from);
        assert_eq!(rows(&palette)[..6], start);
        palette.collapsed.insert("Ground".into());
        assert_eq!(rows(&palette)[..2], ["Ground 2", "Nature 1"]);
        // Found, also in a folded group, and by the name of the group.
        palette.search = "gROUND".into();
        assert_eq!(rows(&palette), start[..3]);
    }

    #[test]
    fn paints_is_the_same_as_same_paint() {
        let palette = TilePalette::default_palette();
        for a in &palette.tiles {
            for b in &palette.tiles {
                let tile = b.to_tile_record(3, 4);
                assert_eq!(a.paints(&tile), same_paint(&a.to_tile_record(0, 0), &tile));
            }
        }
    }
}
