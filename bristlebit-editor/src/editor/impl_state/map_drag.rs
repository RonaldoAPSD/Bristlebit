// editor/impl_state/map_drag.rs — with the Select tool: a click selects, and an
// object or a spawn that is pressed and pulled goes along to another cell.
//
// The press only remembers what it was on. It becomes a drag when the mouse comes
// to another cell, and a click when the button comes up before that. Nothing in the
// level changes until it is let go, so Escape has nothing to take back, and the
// whole way is one step to undo.

use super::super::commands::Command;
use super::super::layers::layer_name;
use super::super::ui::HierarchySelection;
use super::super::{EditorMode, EditorState};

/// Something on the map that is being pressed, and perhaps pulled.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MapDrag {
    pub what: HierarchySelection,
    /// The cell it was pressed in, which is also where it is.
    from: (i32, i32),
    /// The mouse has been in another cell since. Coming back does not make it a
    /// click again.
    pub active: bool,
    /// It was selected before the press. Then a click goes on to what is behind it.
    was_selected: bool,
}

impl EditorState {
    /// The left button went down on a cell, with the Select tool.
    pub(in crate::editor) fn press_on_map(&mut self, cell: (i32, i32)) {
        let here = self.things_at(cell);
        let selected = self.selected_thing().filter(|what| here.contains(what));
        match selected.or(here.first().copied()) {
            Some(what) if !matches!(what, HierarchySelection::Ground { .. }) => {
                let was_selected = selected.is_some();
                self.select(what);
                self.map_drag = Some(MapDrag { what, from: cell, active: false, was_selected });
            }
            _ => self.pick_at(cell),
        }
    }

    /// Once a step while something is pressed. `over` is the cell the mouse is on,
    /// or `None` away from the map.
    pub(in crate::editor) fn update_map_drag(&mut self, over: Option<(i32, i32)>, held: bool) {
        let Some(mut drag) = self.map_drag.take() else { return };
        // Undo, Del or another tool may have come between.
        let is_there = self.place_of(drag.what) == Some(drag.from);
        if !is_there || !matches!(self.mode, EditorMode::Inspect) {
            return;
        }
        drag.active |= over != Some(drag.from);
        if held {
            self.map_drag = Some(drag);
        } else if !drag.active {
            if drag.was_selected {
                self.pick_at(drag.from);
            }
        } else if let Some(cell) = over {
            self.move_thing(drag.what, cell);
        }
    }

    /// Whether something was being dragged, which now stays where it was.
    pub(in crate::editor) fn cancel_map_drag(&mut self) -> bool {
        self.map_drag.take().is_some_and(|drag| drag.active)
    }

    /// What is dragged, for drawing it where it would land.
    pub(in crate::editor) fn dragged_on_map(&self) -> Option<HierarchySelection> {
        self.map_drag.filter(|drag| drag.active).map(|drag| drag.what)
    }

    /// Why something cannot be put in a cell. An object never takes the place of
    /// another one.
    pub(in crate::editor) fn why_not_there(
        &self,
        what: HierarchySelection,
        cell: (i32, i32),
    ) -> Option<String> {
        let grid = &self.level.grid;
        if !grid.in_bounds(cell.0, cell.1) {
            return Some("That is outside the level.".to_string());
        }
        let HierarchySelection::Object(id) = what else { return None };
        let layer = grid.objects.get(&id)?.layer;
        if let Some(why) = self.why_not_layer(layer) {
            return Some(why);
        }
        let other = grid.object_at(cell, layer).filter(|other| *other != id)?;
        let name = self.object_name(other);
        Some(format!("{name} is in that cell already, on {}.", layer_name(layer)))
    }

    /// Puts an object or a spawn in another cell, as one step to undo.
    pub(in crate::editor) fn move_thing(&mut self, what: HierarchySelection, cell: (i32, i32)) {
        if self.place_of(what) == Some(cell) {
            return;
        }
        if let Some(why) = self.why_not_there(what, cell) {
            return self.say(why);
        }
        let (x, y) = (cell.0 as f32, cell.1 as f32);
        match what {
            HierarchySelection::Object(id) => self.edit_object(id, |o| (o.x, o.y) = (x, y)),
            HierarchySelection::Spawn(n) => {
                let before = self.level.grid.spawns.clone();
                let mut after = before.clone();
                if let Some(spawn) = after.get_mut(n) {
                    (spawn.1, spawn.2) = (x, y);
                    self.level.change(Command::UpdateSpawns { before, after });
                }
            }
            HierarchySelection::Ground { .. } => return,
        }
        self.select(what);
    }
}
