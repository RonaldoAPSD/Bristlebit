// editor/hierarchy.rs — what the Hierarchy lists: everything in the level that
// is more than scenery, in groups (R160).
//
//   People, ...  the player, and every tile that does something. The group is
//                that of its palette entry (`names.rs`), or Things.
//   Exits        tiles that lead to another level, by where they lead
//   Spawns       the named places
//
// "Does something" is the rule the game itself uses to decide which tiles become
// objects (`TileRecord::is_static`), so a wall is never listed and a sign with a
// script always is.

use super::palette::NO_GROUP;
use super::ui::{HierarchySelection, ToolKind};
use super::{EditorMode, EditorState};
use bristlebit::renderer::color::Color;
use std::collections::BTreeMap;

const PEOPLE: &str = "People";
const EXITS: &str = "Exits";
const SPAWNS: &str = "Spawns";

/// One line of the Hierarchy.
pub(super) struct Thing {
    pub what: HierarchySelection,
    pub name: String,
    pub glyph: char,
    pub color: Color,
}

pub(super) struct Branch {
    pub name: String,
    pub things: Vec<Thing>,
}

/// Gives the second of two with the same name a 2, and so on.
fn number_twins(things: &mut [Thing]) {
    let mut seen: BTreeMap<String, usize> = BTreeMap::new();
    for thing in things {
        let n = seen.entry(thing.name.clone()).or_insert(0);
        *n += 1;
        if *n > 1 {
            thing.name = format!("{} {n}", thing.name);
        }
    }
}

/// `inn` from `inn.level#door`.
fn where_to(exit: &str) -> String {
    super::documents::short_name(exit.split('#').next().unwrap_or(exit))
}

impl EditorState {
    /// Every group that has something in it with `find` in its name.
    pub(super) fn hierarchy(&self) -> Vec<Branch> {
        let grid = &self.level.grid;
        let player = Thing {
            what: HierarchySelection::Player,
            name: "Player".to_string(),
            glyph: grid.player.glyph,
            color: Color::Rgb(85, 232, 106),
        };
        let branch = |name: &str| Branch { name: name.to_string(), things: Vec::new() };
        let mut groups = vec![branch(PEOPLE)];
        groups[0].things.push(player);
        // In the order of the palette, so that both panels have the same one.
        for entry in &self.palette.tiles {
            if !entry.group.is_empty() && !groups.iter().any(|g| g.name == entry.group) {
                groups.push(branch(&entry.group));
            }
        }
        for name in [NO_GROUP, EXITS, SPAWNS] {
            if !groups.iter().any(|g| g.name == name) {
                groups.push(branch(name));
            }
        }

        let mut objects: Vec<_> = grid.iter().filter(|(_, tile)| !tile.is_static()).collect();
        // From the top left to the bottom right, as one reads a map.
        objects.sort_by_key(|((x, y, layer), _)| (*y, *x, *layer));
        for (&(x, y, layer), tile) in objects {
            let entry = self.palette_entry(tile);
            let (group, name, glyph) = match &tile.next_level {
                Some(exit) => (EXITS, where_to(exit), '>'),
                None => {
                    let group = entry.map(|e| e.group.as_str()).filter(|g| !g.is_empty());
                    (group.unwrap_or(NO_GROUP), self.tile_name(tile), tile.glyph)
                }
            };
            let what = HierarchySelection::Tile { x, y, layer };
            if let Some(group) = groups.iter_mut().find(|g| g.name == group) {
                group.things.push(Thing { what, name, glyph, color: tile.fg });
            }
        }
        if let Some(spawns) = groups.iter_mut().find(|g| g.name == SPAWNS) {
            spawns.things.extend(grid.extra_spawns.iter().enumerate().map(|(n, (name, _, _))| {
                Thing {
                    what: HierarchySelection::Spawn(n),
                    name: name.clone(),
                    glyph: '+',
                    color: Color::Rgb(85, 232, 106),
                }
            }));
        }

        let find = self.hierarchy_find.to_lowercase();
        for group in &mut groups {
            number_twins(&mut group.things);
            group.things.retain(|t| t.name.to_lowercase().contains(&find));
        }
        groups.retain(|g| !g.things.is_empty());
        groups
    }

    /// The line that is marked: what the Inspector is about.
    pub(super) fn hierarchy_at(&self) -> Option<HierarchySelection> {
        self.hierarchy_sel.or_else(|| {
            let (x, y) = self.selected_pos.filter(|_| matches!(self.mode, EditorMode::Inspect))?;
            Some(HierarchySelection::Tile { x, y, layer: self.active_layer })
        })
    }

    /// Where something is, in cells.
    pub(super) fn place_of(&self, what: HierarchySelection) -> Option<(i32, i32)> {
        let cell = |x: f32, y: f32| (x.round() as i32, y.round() as i32);
        match what {
            HierarchySelection::Player => {
                let (x, y) = self.level.grid.spawn_point;
                Some(cell(x, y))
            }
            HierarchySelection::Spawn(n) => {
                self.level.grid.extra_spawns.get(n).map(|(_, x, y)| cell(*x, *y))
            }
            HierarchySelection::Tile { x, y, layer } => {
                self.level.grid.get(x, y, layer).map(|_| (x, y))
            }
        }
    }

    /// Picks a line of the Hierarchy: selects it, and shows it on the map.
    pub(super) fn select_in_hierarchy(&mut self, what: HierarchySelection) {
        let Some((x, y)) = self.place_of(what) else { return };
        self.enter_typed_text();
        if let HierarchySelection::Tile { layer, .. } = what {
            // The same as clicking it on the map with the Select tool.
            self.hierarchy_sel = None;
            self.active_layer = layer;
            self.selected_pos = Some((x, y));
            self.mode = EditorMode::Inspect;
        } else {
            self.hierarchy_sel = Some(what);
            if matches!(self.mode, EditorMode::Select { .. } | EditorMode::Paste) {
                self.mode = EditorMode::Paint(ToolKind::Paint);
            }
        }
        self.center_on(x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit_sim::level::old::TileRecord;

    fn put(editor: &mut EditorState, x: i32, change: impl FnOnce(&mut TileRecord)) {
        let mut tile =
            TileRecord::new(x, 3, 1, 's', Color::White, Color::Reset, false, false, "spider");
        change(&mut tile);
        editor.level.grid.place(x, 3, 1, tile);
    }
    fn lines(editor: &EditorState) -> Vec<String> {
        let line = |g: Branch| {
            let names: Vec<String> = g.things.into_iter().map(|t| t.name).collect();
            format!("{}: {}", g.name, names.join(", "))
        };
        editor.hierarchy().into_iter().map(line).collect()
    }

    /// Only the player and the spawns were listed.
    #[test]
    fn r160_every_object_is_listed_in_its_group() {
        let mut editor = EditorState::new("");
        for x in [2, 5, 7] {
            put(&mut editor, x, |t| t.script = Some("spider.rhai".into()));
        }
        put(&mut editor, 9, |_| {}); // scenery
        put(&mut editor, 11, |t| t.next_level = Some("levels/inn.level#door".into()));
        put(&mut editor, 13, |t| {
            t.tag = String::new();
            t.trigger = true;
        });
        editor.level.grid.extra_spawns.push(("gate".into(), 1.0, 1.0));
        assert_eq!(
            lines(&editor),
            [
                "People: Player",
                "Things: spider, spider 2, spider 3, s",
                "Exits: inn",
                "Spawns: gate"
            ]
        );

        // With a palette entry that paints them, they have its name and group.
        let mut entry = editor.palette.tiles[0].clone();
        (entry.name, entry.group) = ("Spider".into(), "Enemies".into());
        (entry.glyph, entry.tag, entry.solid) = ('s', "spider".into(), false);
        entry.fg = Color::White;
        entry.bg = Color::Reset;
        editor.palette.tiles.push(entry);
        assert_eq!(
            lines(&editor),
            [
                "People: Player",
                "Enemies: Spider, Spider 2, Spider 3",
                "Things: s",
                "Exits: inn",
                "Spawns: gate"
            ]
        );
        editor.hierarchy_find = "spider 2".into();
        assert_eq!(lines(&editor), ["Enemies: Spider 2"]);
    }
}
