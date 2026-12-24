// editor/impl_state/objects.rs — what the right-click menus do with an object, a
// spawn or a place on the map.

use super::super::commands::Command;
use super::super::ui::HierarchySelection;
use super::super::{EditorState, TextInputPurpose};

impl EditorState {
    /// What Delete and the Edit menu are about: the spawn picked in the
    /// Hierarchy, or else the selected tile.
    pub(in crate::editor) fn selected_thing(&self) -> Option<HierarchySelection> {
        match self.hierarchy_sel {
            Some(spawn @ HierarchySelection::Spawn(_)) => Some(spawn),
            Some(_) => None,
            None => self.selected_tile().map(|(x, y)| HierarchySelection::Tile {
                x,
                y,
                layer: self.active_layer,
            }),
        }
    }

    pub(super) fn edit_script_of(&mut self, what: HierarchySelection) {
        let grid = &self.level.grid;
        let script = match what {
            HierarchySelection::Player => grid.player.script.clone(),
            HierarchySelection::Tile { x, y, layer } => {
                grid.get(x, y, layer).and_then(|t| t.script.clone())
            }
            HierarchySelection::Spawn(_) => None,
        };
        if let Some(script) = script {
            self.open_script(&script);
        }
    }

    pub(super) fn edit_graph_of(&mut self, what: HierarchySelection) {
        if let HierarchySelection::Tile { x, y, layer } = what {
            self.active_layer = layer;
            self.open_graph(x, y);
        }
    }

    /// A spawn gets a copy beside it. A tile gets one in the nearest free cell of
    /// its layer, looking to the right and then further and further down. The
    /// copy is selected.
    pub(super) fn duplicate(&mut self, what: HierarchySelection) {
        match what {
            HierarchySelection::Player => {}
            HierarchySelection::Spawn(n) => {
                let before = self.level.grid.extra_spawns.clone();
                let Some((name, x, y)) = before.get(n).cloned() else { return };
                let mut after = before.clone();
                after.push((format!("{name} Copy"), x + 1.0, y + 1.0));
                self.level.change(Command::UpdateExtraSpawns { before, after });
            }
            HierarchySelection::Tile { x, y, layer } => {
                self.active_layer = layer;
                let grid = &self.level.grid;
                let Some(tile) = grid.get(x, y, layer).cloned() else { return };
                let (w, h) = (grid.width as i32, grid.height as i32);
                let cells = (y..h).flat_map(|cy| {
                    let from = if cy == y { x + 1 } else { 0 };
                    (from..w).map(move |cx| (cx, cy))
                });
                let free = cells
                    .filter(|(cx, cy)| grid.get(*cx, *cy, layer).is_none())
                    .min_by_key(|(cx, cy)| ((cx - x).abs().max(cy - y), cy - y, *cx));
                let Some((cx, cy)) = free else {
                    return self.say("There is no free cell for a copy.");
                };
                if !self.may_change_layer() {
                    return;
                }
                let mut copy = tile;
                (copy.x, copy.y) = (cx, cy);
                self.level.change(Command::cell(cx, cy, layer, None, Some(copy)));
                self.selected_pos = Some((cx, cy));
            }
        }
    }

    pub(super) fn remove(&mut self, what: HierarchySelection) {
        match what {
            HierarchySelection::Player => {} // there is always one
            HierarchySelection::Spawn(n) => {
                let before = self.level.grid.extra_spawns.clone();
                if n < before.len() {
                    let mut after = before.clone();
                    after.remove(n);
                    self.level.change(Command::UpdateExtraSpawns { before, after });
                    self.hierarchy_sel = None;
                }
            }
            HierarchySelection::Tile { x, y, layer } => {
                self.active_layer = layer;
                self.edit_cell((x, y), |_| None);
            }
        }
    }

    pub(super) fn start_player_at(&mut self, x: i32, y: i32) {
        let before = self.level.grid.spawn_point;
        let after = (x as f32, y as f32);
        if before != after {
            self.level.change(Command::MoveSpawn { before, after });
        }
    }

    pub(super) fn ask_spawn_name(&mut self, gx: i32, gy: i32) {
        self.start_text_input(TextInputPurpose::SpawnNameAt { gx, gy });
    }
    /// The name has been typed.
    pub(in crate::editor) fn add_spawn_at(&mut self, name: &str, x: i32, y: i32) {
        if name.is_empty() {
            return;
        }
        let before = self.level.grid.extra_spawns.clone();
        let mut after = before.clone();
        after.push((name.to_string(), x as f32, y as f32));
        self.level.change(Command::UpdateExtraSpawns { before, after });
        self.say("Named spawn placed.");
    }
}
