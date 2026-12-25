// editor/names.rs — what things are called.
//
// AN OBJECT has a name of its own (step 1-19). Objects of a level from before that
// have none in the file. `name_objects` gives them the names the Hierarchy used to
// show for them, once, when the level is open and the palette is known.
//
// A TILE of the ground has no name. A level does not say which palette entry it
// was painted with, so it is guessed: the first entry that would paint exactly
// this tile. Two entries that look and behave the same cannot be told apart. The
// group of an object, such as People, is found in the same way. Step 3-2
// (definitions) replaces the guess with a real link, and only this file has to
// change for that.

use std::collections::BTreeMap;

use super::grid::ObjectId;
use super::palette::TileDefinition;
use super::EditorState;
use bristlebit_sim::level::{ObjectRecord, TileRecord};

/// What an object without a palette entry is called: its tag, or else its
/// character.
fn plain_name(tag: &str, glyph: char) -> String {
    match (tag, glyph) {
        ("", glyph) if glyph.is_whitespace() => "Object".to_string(),
        ("", glyph) => glyph.to_string(),
        (tag, _) => tag.to_string(),
    }
}

/// `inn` from `inn.level#door`.
pub(super) fn where_to(exit: &str) -> String {
    super::documents::short_name(exit.split('#').next().unwrap_or(exit))
}

impl EditorState {
    /// The palette entry `tile` was painted with, as far as can be told.
    pub(super) fn palette_entry(&self, tile: &TileRecord) -> Option<&TileDefinition> {
        self.palette.tiles.iter().find(|entry| entry.paints(tile))
    }

    /// The palette entry an object looks like.
    pub(super) fn object_entry(&self, object: &ObjectRecord) -> Option<&TileDefinition> {
        self.palette.tiles.iter().find(|entry| entry.looks_like(object))
    }

    /// The name of a tile's palette entry, or else its tag, or else its character.
    pub(super) fn tile_name(&self, tile: &TileRecord) -> String {
        match self.palette_entry(tile) {
            Some(entry) => entry.name.clone(),
            None => plain_name(&tile.tag, tile.glyph),
        }
    }

    pub(super) fn object_name(&self, id: ObjectId) -> String {
        self.level.grid.objects.get(&id).map(|o| o.name.clone()).unwrap_or_default()
    }

    /// Names the objects of the level in front that have no name. It is no change
    /// to the level: nothing was done to it, and the names are the ones it had on
    /// the screen all along. They are saved when it is saved.
    pub(super) fn name_objects(&mut self) {
        if self.level.grid.objects.values().all(|o| !o.name.is_empty()) {
            return;
        }
        let player = self.level.grid.player();
        let mut nameless: Vec<_> =
            self.level.grid.objects.iter().filter(|(_, o)| o.name.is_empty()).collect();
        // The second of two with one name in a group got a 2, from the top left to
        // the bottom right.
        nameless.sort_by_key(|(_, o)| (o.cell().1, o.cell().0, o.layer));
        // How many of a name there were in a group. Counted, because a level can
        // have thousands of coins.
        let mut seen: BTreeMap<(String, String), usize> = BTreeMap::new();
        let mut names = Vec::new();
        for (id, object) in nameless {
            let name = match &object.next_level {
                _ if player == Some(*id) => "Player".to_string(),
                Some(exit) => where_to(exit),
                None => match self.object_entry(object) {
                    Some(entry) => entry.name.clone(),
                    None => plain_name(&object.tag, object.glyph),
                },
            };
            let n = seen.entry((self.group_of(object), name.clone())).or_insert(0);
            *n += 1;
            names.push((*id, if *n > 1 { format!("{name} {n}") } else { name }));
        }
        for (id, name) in names {
            if let Some(object) = self.level.grid.objects.get_mut(&id) {
                object.name = name;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_tile_has_the_name_of_its_palette_entry_or_its_tag_or_its_character() {
        let editor = EditorState::new("");
        let entry = editor.palette.tiles[3].clone();
        let mut tile = entry.to_tile_record(4, 2);
        tile.layer = 1;
        tile.collider_layer = "enemy".into();
        assert_eq!(editor.tile_name(&tile), entry.name, "where it is does not count");
        tile.solid = !tile.solid;
        tile.glyph = '&';
        assert_eq!(editor.tile_name(&tile), "&");
        tile.tag = "elder".into();
        assert_eq!(editor.tile_name(&tile), "elder");
    }

    /// The names an old level had in the Hierarchy become its objects' own.
    #[test]
    fn objects_of_an_old_level_get_the_names_the_hierarchy_showed() {
        let mut editor = EditorState::new("");
        let mut add = |x: f32, change: &dyn Fn(&mut ObjectRecord)| {
            let mut o = ObjectRecord { glyph: 's', ..ObjectRecord::new(x, 3.0, 1) };
            change(&mut o);
            editor.level.grid.add_object(o)
        };
        let ids = [
            add(9.0, &|o| o.tag = "spider".into()),
            add(1.0, &|o| o.tag = "spider".into()),
            add(2.0, &|o| o.next_level = Some("maps/inn.level#door".into())),
            add(3.0, &|o| {
                (o.tag, o.actor) = ("hero".into(), ObjectRecord::player(0.0, 0.0, 0).actor)
            }),
            add(4.0, &|_| ()),
            add(5.0, &|o| o.name = "Bob".into()),
        ];
        editor.name_objects();
        let names = ids.map(|id| editor.object_name(id));
        assert_eq!(names, ["spider 2", "spider", "inn", "Player", "s", "Bob"]);
        assert!(!editor.level.is_unsaved(), "and the level has no change by it");
    }
}
