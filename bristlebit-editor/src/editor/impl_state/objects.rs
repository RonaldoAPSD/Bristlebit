// editor/impl_state/objects.rs — selecting something on the map, and what the
// right-click menus, Delete and Duplicate do with it: an object, a spawn or a
// tile of the ground.
//
// An object and the ground under it are apart. Nothing here that is about the
// one changes the other, except `make_object`, which is asked for by its name.

use bristlebit::renderer::color::Color;
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use bristlebit_sim::orders::MAX_PLAYERS;

use super::super::commands::Command;
use super::super::grid::{free_name, ObjectId};
use super::super::layers::{layer_name, LAYERS};
use super::super::ui::HierarchySelection;
use super::super::{EditorMode, EditorState, TextInputPurpose};

impl EditorState {
    // ── What is selected ──────────────────────────────────────────────────────

    /// What Delete and Duplicate are about, and the Inspector while the Select
    /// tool is in use.
    pub(in crate::editor) fn selected_thing(&self) -> Option<HierarchySelection> {
        // Undo may have taken it away.
        let there = |what: &HierarchySelection| self.place_of(*what).is_some();
        match self.hierarchy_sel {
            Some(what) => Some(what).filter(there),
            None => self.selected_tile(),
        }
    }

    /// Selects something. A tile of the ground is selected by its cell, which
    /// stays selected when the tile goes away or another layer is chosen.
    pub(in crate::editor) fn select(&mut self, what: HierarchySelection) {
        let ground = matches!(what, HierarchySelection::Ground { .. });
        self.hierarchy_sel = Some(what).filter(|_| !ground);
        self.selected_pos = self.place_of(what);
    }

    /// Everything in a cell, from the front to the back: the objects of every
    /// layer that is shown, the spawns, and the ground of the layer in use.
    pub(in crate::editor) fn things_at(&self, cell: (i32, i32)) -> Vec<HierarchySelection> {
        let grid = &self.level.grid;
        let mut objects: Vec<_> = grid
            .objects
            .iter()
            .filter(|(_, o)| o.cell() == cell && !self.is_layer_hidden(o.layer))
            .map(|(id, o)| (o.order(), *id))
            .collect();
        objects.sort_by(|a, b| b.cmp(a));
        let objects = objects.into_iter().map(|(_, id)| HierarchySelection::Object(id));
        let spawns = (0..grid.spawns.len()).map(HierarchySelection::Spawn);
        let mut all: Vec<_> =
            objects.chain(spawns.filter(|s| self.place_of(*s) == Some(cell))).collect();
        all.extend(self.shown_ground(cell));
        all
    }

    /// The tile in a cell of the layer in use, unless that layer is hidden.
    pub(in crate::editor) fn shown_ground(&self, (x, y): (i32, i32)) -> Option<HierarchySelection> {
        self.shown_tile((x, y)).map(|_| HierarchySelection::Ground {
            x,
            y,
            layer: self.active_layer,
        })
    }

    /// A click with the Select tool: what is in front in that cell. A click on what
    /// is selected already goes on to what is behind it: the ground under an object.
    pub(in crate::editor) fn pick_at(&mut self, cell: (i32, i32)) {
        let here = self.things_at(cell);
        let now = self.selected_thing().and_then(|now| here.iter().position(|t| *t == now));
        let next = match now {
            Some(n) => here.get((n + 1) % here.len()),
            None => here.first(),
        };
        match next.copied() {
            Some(what) => self.select(what),
            None => {
                self.hierarchy_sel = None;
                self.selected_pos = Some(cell);
            }
        }
    }

    /// What is under the mouse, for the Inspector and for the keys that are about
    /// it. A spawn has nothing to change, so it does not hide the ground.
    pub(in crate::editor) fn thing_under(&self, cell: (i32, i32)) -> Option<HierarchySelection> {
        let is_spawn = |t: &HierarchySelection| matches!(t, HierarchySelection::Spawn(_));
        self.things_at(cell).into_iter().find(|t| !is_spawn(t))
    }

    /// Why there was nothing to be `done` ("deleted") to what is selected.
    pub(super) fn say_why_not(&mut self, done: &str) {
        if matches!(self.mode, EditorMode::Inspect) && self.selected_pos.is_some() {
            // A hidden layer may have something there.
            if self.may_change_layer() {
                let layer = layer_name(self.active_layer);
                self.say(format!("Nothing is there on the layer {layer}."));
            }
        } else {
            self.say(format!("Nothing is selected, so nothing was {done}."));
        }
    }

    // ── Changing one object ───────────────────────────────────────────────────

    /// One undoable change to an object. A change that changes nothing is none.
    pub(in crate::editor) fn edit_object(
        &mut self,
        id: ObjectId,
        change: impl FnOnce(&mut ObjectRecord),
    ) {
        let Some(before) = self.level.grid.objects.get(&id).cloned() else { return };
        let mut after = before.clone();
        change(&mut after);
        if after == before || !self.may_change(before.layer) {
            return;
        }
        // The game tints a picture with the object's colour. The first picture an
        // object gets comes in its own colours, not in those of the letter before.
        let has_picture = |o: &ObjectRecord| o.sprite.is_some() || o.clip.is_some();
        if has_picture(&after) && !has_picture(&before) && after.fg == before.fg {
            after.fg = Color::White;
        }
        // A wall that nobody put on a layer is on "solid". An object says so, and
        // it can be taken off again (level/object.rs in bristlebit-sim).
        if after.solid && !before.solid && after.collider_layer.is_empty() {
            after.collider_layer = bristlebit_sim::level::SOLID.into();
        }
        self.level.change(Command::object(id, Some(before), Some(after)));
    }

    pub(super) fn edit_script_of(&mut self, what: HierarchySelection) {
        let HierarchySelection::Object(id) = what else { return };
        let script = self.level.grid.objects.get(&id).and_then(|o| o.script.clone());
        if let Some(script) = script {
            self.open_script(&script);
        }
    }

    pub(super) fn edit_graph_of(&mut self, what: HierarchySelection) {
        if let HierarchySelection::Object(id) = what {
            self.open_graph(id);
        }
    }

    // ── Copies ────────────────────────────────────────────────────────────────

    /// Makes `object` ready to be put in the level beside those in `others`, as
    /// a copy or as one that was cut. Its name gets a number if it is taken. A
    /// player that somebody else is already becomes the next one, and the camera
    /// stays with an object that has it. So one that was cut comes back as it was.
    /// Returns something to say.
    pub(super) fn settle_in(
        &self,
        object: &mut ObjectRecord,
        others: &[ObjectRecord],
    ) -> Option<String> {
        let there = || self.level.grid.objects.values().chain(others);
        object.name = free_name(&object.name, |name| there().any(|o| o.name == name));
        if object.camera_follow && there().any(|o| o.camera_follow) {
            object.camera_follow = false;
        }
        let number = object.driven_by()?;
        let is_taken = |n: u8| there().any(|o| o.driven_by() == Some(n));
        if !is_taken(number) {
            return None;
        }
        let free = (0..MAX_PLAYERS).find(|n| !is_taken(*n));
        if let Some(actor) = &mut object.actor {
            actor.player = free;
        }
        free.is_none().then(|| {
            let name = &object.name;
            format!("All {MAX_PLAYERS} players have an object already, so nobody plays {name}.")
        })
    }

    /// Puts a copy in the nearest free cell, and selects it.
    pub(super) fn duplicate(&mut self, what: HierarchySelection) {
        let Some(from) = self.place_of(what) else { return };
        let grid = &self.level.grid;
        let free = match what {
            HierarchySelection::Object(id) => {
                let layer = grid.objects[&id].layer;
                self.free_cell_near(from, |at| grid.object_at(at, layer).is_none())
            }
            HierarchySelection::Spawn(_) => {
                self.free_cell_near(from, |at| self.is_free_for_spawn(at))
            }
            HierarchySelection::Ground { layer, .. } => {
                self.free_cell_near(from, |(x, y)| grid.get(x, y, layer).is_none())
            }
        };
        let Some((x, y)) = free else { return self.say("There is no free cell for a copy.") };
        match what {
            HierarchySelection::Object(id) => {
                let mut copy = grid.objects[&id].clone();
                (copy.x, copy.y) = (x as f32, y as f32);
                if self.may_change(copy.layer) {
                    let news = self.settle_in(&mut copy, &[]);
                    let id = self.level.grid.next_id();
                    self.level.change(Command::object(id, None, Some(copy)));
                    self.select(HierarchySelection::Object(id));
                    news.into_iter().for_each(|news| self.say(news));
                }
            }
            HierarchySelection::Spawn(n) => {
                let before = grid.spawns.clone();
                let name = free_name(&before[n].0, |new| before.iter().any(|(old, ..)| old == new));
                let mut after = before.clone();
                after.push((name, x as f32, y as f32));
                self.level.change(Command::UpdateSpawns { after, before });
                self.select(HierarchySelection::Spawn(self.level.grid.spawns.len() - 1));
            }
            HierarchySelection::Ground { x: from_x, y: from_y, layer } => {
                let Some(mut copy) = grid.get(from_x, from_y, layer).cloned() else { return };
                self.active_layer = layer;
                if self.may_change_layer() {
                    (copy.x, copy.y) = (x, y);
                    self.level.change(Command::cell(x, y, layer, None, Some(copy)));
                    self.selected_pos = Some((x, y));
                }
            }
        }
    }

    /// The nearest cell of the level that is free: to the right and further down
    /// if there is one, else before `(x, y)`.
    pub(super) fn free_cell_near(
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

    /// Whether someone can arrive there: nobody else does, no object is there, and
    /// the ground can be walked on. Arriving on an exit would lead straight out
    /// again.
    fn is_free_for_spawn(&self, (x, y): (i32, i32)) -> bool {
        let grid = &self.level.grid;
        !(0..grid.spawns.len()).any(|n| self.place_of(HierarchySelection::Spawn(n)) == Some((x, y)))
            && !grid.objects.values().any(|o| o.cell() == (x, y))
            && (0..LAYERS as u8)
                .filter_map(|layer| grid.get(x, y, layer))
                .all(|tile| tile.is_static() && !tile.solid)
    }

    // ── Taking away, and making an object of a tile ───────────────────────────

    pub(super) fn remove(&mut self, what: HierarchySelection) {
        match what {
            HierarchySelection::Object(id) => {
                let Some(gone) = self.level.grid.objects.get(&id).cloned() else { return };
                if self.may_change(gone.layer) {
                    let name = gone.name.clone();
                    self.level.change(Command::object(id, Some(gone), None));
                    // Not the ground under it: the next Del would take that away.
                    self.hierarchy_sel = None;
                    self.selected_pos = None;
                    self.say(format!("{name} is deleted. Ctrl+Z brings it back."));
                }
            }
            HierarchySelection::Spawn(n) => {
                let before = self.level.grid.spawns.clone();
                if n < before.len() {
                    let mut after = before.clone();
                    after.remove(n);
                    self.level.change(Command::UpdateSpawns { before, after });
                    // Not the ground there either (R227).
                    self.hierarchy_sel = None;
                    self.selected_pos = None;
                }
            }
            HierarchySelection::Ground { x, y, layer } => {
                self.edit_ground((x, y, layer), |_| None);
            }
        }
    }

    /// `Make Object`: the tile in a cell of the layer in use is an object from now
    /// on, with the same look and settings. One step to undo.
    pub(super) fn make_object(&mut self, x: i32, y: i32) {
        let layer = self.active_layer;
        let Some(tile) = self.level.grid.get(x, y, layer).cloned() else { return };
        if !self.may_change(layer) {
            return;
        }
        if self.level.grid.object_at((x, y), layer).is_some() {
            let layer = layer_name(layer);
            return self.say(format!("There is an object already in this cell, on {layer}."));
        }
        let name = self.tile_name(&tile);
        let name = self.level.grid.free_object_name(&name);
        let object = ObjectRecord { name, ..tile.clone().into() };
        let id = self.level.grid.next_id();
        self.level.change(Command::Steps(vec![
            Command::cell(x, y, layer, Some(tile), None),
            Command::object(id, None, Some(object)),
        ]));
        self.mode = EditorMode::Inspect;
        self.select(HierarchySelection::Object(id));
    }

    // ── The ground ────────────────────────────────────────────────────────────

    /// Changes the tile in a cell of a layer, as one step to undo. `None` takes it
    /// away. A change that changes nothing is none.
    pub(in crate::editor) fn edit_ground(
        &mut self,
        (x, y, layer): (i32, i32, u8),
        change: impl FnOnce(&TileRecord) -> Option<TileRecord>,
    ) {
        let Some(before) = self.level.grid.get(x, y, layer).cloned() else { return };
        let after = change(&before);
        if after.as_ref() == Some(&before) || !self.may_change(layer) {
            return;
        }
        self.level.change(Command::cell(x, y, layer, Some(before), after));
    }

    // ── Spawns ────────────────────────────────────────────────────────────────

    pub(super) fn ask_spawn_name(&mut self, gx: i32, gy: i32) {
        self.start_text_input(TextInputPurpose::SpawnNameAt { gx, gy });
    }
    /// The name has been typed.
    pub(in crate::editor) fn add_spawn_at(&mut self, name: &str, x: i32, y: i32) {
        if name.is_empty() {
            return;
        }
        let before = self.level.grid.spawns.clone();
        let mut after = before.clone();
        after.push((name.to_string(), x as f32, y as f32));
        self.level.change(Command::UpdateSpawns { before, after });
        self.say("Named spawn placed.");
    }
}
