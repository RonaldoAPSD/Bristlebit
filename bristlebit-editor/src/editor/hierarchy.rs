// editor/hierarchy.rs — what the Hierarchy lists: every object of the level and
// every spawn, in groups (R160).
//
//   People, ...  objects, in the group of the palette entry they look like. One
//                that has none stands under People when it takes turns, and else
//                under Things (`names.rs`)
//   Exits        objects that lead to another level
//   Spawns       the named places
//
// An object is listed whether it does anything yet or not. The ground never is.

use super::palette::NO_GROUP;
use super::ui::{HierarchySelection, ToolKind};
use super::{EditorMode, EditorState};
use bristlebit::renderer::color::Color;
use bristlebit_sim::level::ObjectRecord;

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

impl EditorState {
    /// The group an object stands in.
    pub(super) fn group_of(&self, object: &ObjectRecord) -> String {
        if object.next_level.is_some() {
            return EXITS.to_string();
        }
        let entry = self.object_entry(object).map(|e| e.group.clone()).filter(|g| !g.is_empty());
        let other = if object.actor.is_some() { PEOPLE } else { NO_GROUP };
        entry.unwrap_or_else(|| other.to_string())
    }

    /// Every group that has something in it with `find` in its name.
    pub(super) fn hierarchy(&self) -> Vec<Branch> {
        let grid = &self.level.grid;
        let branch = |name: &str| Branch { name: name.to_string(), things: Vec::new() };
        let mut groups = vec![branch(PEOPLE)];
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

        let mut objects: Vec<_> = grid.objects.iter().collect();
        // From the top left to the bottom right, as one reads a map.
        objects.sort_by_key(|(_, o)| (o.cell().1, o.cell().0, o.layer));
        for (id, object) in objects {
            let group = self.group_of(object);
            let glyph = match object.next_level {
                Some(_) => '>',
                None if object.glyph.is_whitespace() => '·',
                None => object.glyph,
            };
            let what = HierarchySelection::Object(*id);
            if let Some(group) = groups.iter_mut().find(|g| g.name == group) {
                let name = object.name.clone();
                group.things.push(Thing { what, name, glyph, color: object.fg });
            }
        }
        if let Some(spawns) = groups.iter_mut().find(|g| g.name == SPAWNS) {
            spawns.things.extend(grid.spawns.iter().enumerate().map(|(n, (name, _, _))| Thing {
                what: HierarchySelection::Spawn(n),
                name: name.clone(),
                glyph: '+',
                color: Color::Rgb(85, 232, 106),
            }));
        }

        let find = self.hierarchy_find.to_lowercase();
        for group in &mut groups {
            group.things.retain(|t| t.name.to_lowercase().contains(&find));
        }
        groups.retain(|g| !g.things.is_empty());
        groups
    }

    /// Where something is, in cells.
    pub(super) fn place_of(&self, what: HierarchySelection) -> Option<(i32, i32)> {
        let grid = &self.level.grid;
        match what {
            HierarchySelection::Object(id) => grid.objects.get(&id).map(ObjectRecord::cell),
            HierarchySelection::Spawn(n) => {
                grid.spawns.get(n).map(|(_, x, y)| (x.round() as i32, y.round() as i32))
            }
            HierarchySelection::Ground { x, y, layer } => grid.get(x, y, layer).map(|_| (x, y)),
        }
    }

    /// Picks a line of the Hierarchy: selects it, and shows it on the map.
    pub(super) fn select_in_hierarchy(&mut self, what: HierarchySelection) {
        let Some((x, y)) = self.place_of(what) else { return };
        self.enter_typed_text();
        if let HierarchySelection::Object(id) = what {
            // The same as clicking it on the map with the Select tool.
            self.active_layer = self.level.grid.objects[&id].layer;
            self.mode = EditorMode::Inspect;
        } else if matches!(self.mode, EditorMode::Select { .. } | EditorMode::Paste) {
            self.mode = EditorMode::Paint(ToolKind::Paint);
        }
        self.select(what);
        self.center_on(x, y);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(editor: &EditorState) -> Vec<String> {
        let line = |g: Branch| {
            let names: Vec<String> = g.things.into_iter().map(|t| t.name).collect();
            format!("{}: {}", g.name, names.join(", "))
        };
        editor.hierarchy().into_iter().map(line).collect()
    }

    fn put(editor: &mut EditorState, x: f32, change: impl FnOnce(&mut ObjectRecord)) {
        let mut object = ObjectRecord::new(x, 3.0, 1);
        change(&mut object);
        editor.level.grid.add_object(object);
    }

    /// R160: the Hierarchy listed the player and nothing else.
    #[test]
    fn r160_every_object_is_listed_in_its_group_and_no_wall() {
        let mut editor = EditorState::new("");
        assert!(editor.hierarchy().is_empty(), "a new level has nothing in it");
        editor.palette.tiles[1].group = "Nature".into();
        let bush = editor.palette.tiles[1].to_object(8, 1, 1);
        let wall = editor.palette.tiles[0].to_tile_record(4, 4);
        editor.level.grid.place(4, 4, 1, wall);
        editor.level.grid.add_object(ObjectRecord { name: "Bush".into(), ..bush });
        put(&mut editor, 7.0, |o| o.name = "second".into());
        put(&mut editor, 2.0, |o| o.name = "first".into());
        put(&mut editor, 5.0, |o| (o.name, o.actor) = ("Guard".into(), Some(Default::default())));
        put(&mut editor, 6.0, |o| {
            (o.name, o.next_level) = ("Way out".into(), Some("inn.level".into()));
        });
        editor
            .level
            .grid
            .add_object(ObjectRecord { name: "Hero".into(), ..ObjectRecord::player(1.0, 1.0, 0) });
        editor.level.grid.spawns.push(("gate".into(), 2.0, 2.0));
        let expected = [
            "People: Hero, Guard",
            "Nature: Bush",
            "Things: first, second",
            "Exits: Way out",
            "Spawns: gate",
        ];
        assert_eq!(lines(&editor), expected);

        editor.hierarchy_find = "IR".into();
        assert_eq!(lines(&editor), ["Things: first"], "capitals do not matter");
    }
}
