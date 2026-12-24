// editor/impl_state/objects.rs — what the right-click menus do with an object, a
// spawn or a place on the map.

use super::super::commands::Command;
use super::super::layers::{layer_name, LAYERS};
use super::super::ui::HierarchySelection;
use super::super::{EditorMode, EditorState, TextInputPurpose};

impl EditorState {
    /// What Delete and Duplicate are about: the spawn picked in the Hierarchy, or
    /// else the selected tile. Not the player, of which there is always one.
    pub(in crate::editor) fn selected_thing(&self) -> Option<HierarchySelection> {
        match self.hierarchy_sel {
            // Undo may have taken it away.
            Some(HierarchySelection::Spawn(n)) if n >= self.level.grid.extra_spawns.len() => None,
            Some(spawn @ HierarchySelection::Spawn(_)) => Some(spawn),
            Some(_) => None,
            None => self.selected_tile().map(|(x, y)| HierarchySelection::Tile {
                x,
                y,
                layer: self.active_layer,
            }),
        }
    }

    /// Why there was nothing to be `done` ("deleted") to what is selected.
    pub(super) fn say_why_not(&mut self, done: &str) {
        let ground = matches!(self.mode, EditorMode::Inspect) && self.selected_pos.is_some();
        match self.hierarchy_sel {
            Some(HierarchySelection::Player) => {
                self.say(format!("The player cannot be {done}. A level has exactly one."));
            }
            // A hidden layer may have something there.
            None if ground => {
                if self.may_change_layer() {
                    let layer = layer_name(self.active_layer);
                    self.say(format!("Nothing is there on the layer {layer}."));
                }
            }
            _ => self.say("Nothing is selected."),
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

    /// Puts a copy in the nearest free cell, and selects it.
    pub(super) fn duplicate(&mut self, what: HierarchySelection) {
        match what {
            HierarchySelection::Player => {}
            HierarchySelection::Spawn(n) => {
                let Some(from) = self.place_of(what) else { return };
                let Some((x, y)) = self.free_cell_near(from, |at| self.is_free_for_spawn(at))
                else {
                    return self.say("There is no free cell for a copy.");
                };
                let before = self.level.grid.extra_spawns.clone();
                let mut after = before.clone();
                after.push((free_name(&before, &before[n].0), x as f32, y as f32));
                self.hierarchy_sel = Some(HierarchySelection::Spawn(before.len()));
                self.level.change(Command::UpdateExtraSpawns { before, after });
            }
            HierarchySelection::Tile { x, y, layer } => {
                self.active_layer = layer;
                let Some(tile) = self.level.grid.get(x, y, layer).cloned() else { return };
                if !self.may_change_layer() {
                    return;
                }
                let grid = &self.level.grid;
                let free = self.free_cell_near((x, y), |(x, y)| grid.get(x, y, layer).is_none());
                let Some((cx, cy)) = free else {
                    return self.say("There is no free cell for a copy.");
                };
                let mut copy = tile;
                (copy.x, copy.y) = (cx, cy);
                self.level.change(Command::cell(cx, cy, layer, None, Some(copy)));
                self.selected_pos = Some((cx, cy));
            }
        }
    }

    /// The nearest cell of the level that is free: to the right and further down
    /// if there is one, else before `(x, y)`.
    fn free_cell_near(
        &self,
        (x, y): (i32, i32),
        is_free: impl Fn((i32, i32)) -> bool,
    ) -> Option<(i32, i32)> {
        let (w, h) = (self.level.grid.width as i32, self.level.grid.height as i32);
        (0..h)
            .flat_map(|cy| (0..w).map(move |cx| (cx, cy)))
            .filter(|at| *at != (x, y) && is_free(*at))
            .min_by_key(|(cx, cy)| {
                let (dx, dy) = ((cx - x).abs(), (cy - y).abs());
                ((*cy, *cx) < (y, x), dx.max(dy), dy, *cx)
            })
    }

    /// Whether someone can arrive there: nobody else does, and there is nothing
    /// but scenery to walk on. Arriving on an exit would lead straight out again.
    fn is_free_for_spawn(&self, (x, y): (i32, i32)) -> bool {
        let grid = &self.level.grid;
        let here = |at: (f32, f32)| (at.0.round() as i32, at.1.round() as i32) == (x, y);
        !here(grid.spawn_point)
            && !grid.extra_spawns.iter().any(|(_, sx, sy)| here((*sx, *sy)))
            && (0..LAYERS as u8)
                .filter_map(|layer| grid.get(x, y, layer))
                .all(|tile| tile.is_static() && !tile.solid)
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

/// `gate 2` for a copy of `gate`, or the next number that nobody has. A copy of
/// `gate 2` is `gate 3`, and not `gate 2 2`.
fn free_name(spawns: &[(String, f32, f32)], name: &str) -> String {
    let number = |s: &str| !s.is_empty() && s.chars().all(|c| c.is_ascii_digit());
    let base = name.rsplit_once(' ').filter(|(_, n)| number(n)).map_or(name, |(base, _)| base);
    let mut n = 2;
    loop {
        let new = format!("{base} {n}");
        if !spawns.iter().any(|(taken, _, _)| *taken == new) {
            return new;
        }
        n += 1;
    }
}
