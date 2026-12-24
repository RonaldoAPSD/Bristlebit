// editor/names.rs — what a placed tile is called.
//
// A level does not say which palette entry a tile was painted with. So it is
// guessed: the first entry that would paint exactly this tile. Two entries that
// look and behave the same cannot be told apart, and a tile that was changed
// after it was painted is not found any more. Step 3-2 (definitions) replaces
// the guess with a real link, and only this file has to change for that: the
// Inspector, the Hierarchy and the labels on the map all ask here.

use super::palette::{same_paint, TileDefinition};
use super::EditorState;
use bristlebit_sim::level::TileRecord;

impl EditorState {
    /// The palette entry `tile` was painted with, as far as can be told.
    pub(super) fn palette_entry(&self, tile: &TileRecord) -> Option<&TileDefinition> {
        self.palette.tiles.iter().find(|entry| same_paint(&entry.to_tile_record(0, 0), tile))
    }

    /// Its name there, or else its tag, or else its character.
    pub(super) fn tile_name(&self, tile: &TileRecord) -> String {
        match self.palette_entry(tile) {
            Some(entry) => entry.name.clone(),
            None if !tile.tag.is_empty() => tile.tag.clone(),
            None => tile.glyph.to_string(),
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
        tile.script = Some("npc.rhai".into());
        assert_eq!(
            editor.tile_name(&tile),
            entry.name,
            "where it is and what it runs do not count"
        );
        tile.solid = !tile.solid;
        tile.glyph = '&';
        assert_eq!(editor.tile_name(&tile), "&");
        tile.tag = "elder".into();
        assert_eq!(editor.tile_name(&tile), "elder");
    }
}
