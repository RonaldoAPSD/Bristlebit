// editor/impl_state/create.rs — new objects: Add Object and Add Player, from the
// Level menu and from a right-click on the map.
//
// A new object goes on the layer in use, like everything that is put on the map.
// It never takes the place of another: from the menu it goes in the nearest free
// cell, and a cell that was clicked and has one is refused. It is selected, and the
// keyboard is in its name.
//
// A PLAYER is only an object that is filled in: a green @ that a player drives.
// The layer "player" that it is on means nothing to the engine. It is there so that
// other objects can say in "hits" that they bump into players, or do not.

use bristlebit_sim::layers::MAX_LAYERS;
use bristlebit_sim::level::{layer_order, ObjectRecord};
use bristlebit_sim::orders::MAX_PLAYERS;

use super::super::commands::Command;
use super::super::layers::layer_name;
use super::super::panel::PanelId;
use super::super::ui::{HierarchySelection, InspectorField};
use super::super::{EditorMode, EditorState};

/// The collision layer Add Player uses.
const PLAYER_LAYER: &str = "player";

/// What a new object is.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum NewObject {
    /// It cannot be seen and does nothing yet.
    Plain,
    Player,
}

impl EditorState {
    /// From the Level menu: beside what is selected, or else in the middle of what
    /// the map shows.
    pub(super) fn add_object_somewhere(&mut self, new: NewObject) {
        let selected = self.selected_pos.filter(|_| matches!(self.mode, EditorMode::Inspect));
        let (w, h) = (self.level.grid.width as i32, self.level.grid.height as i32);
        let near = selected.or(self.middle_of_view()).unwrap_or((w / 2, h / 2));
        let (grid, layer) = (&self.level.grid, self.active_layer);
        let is_free =
            |at: (i32, i32)| grid.in_bounds(at.0, at.1) && grid.object_at(at, layer).is_none();
        let free = Some(near).filter(|at| is_free(*at));
        match free.or_else(|| self.free_cell_near(near, is_free)) {
            Some(cell) => self.add_object_at(new, cell),
            None => self.say("There is no free cell for another object on this layer."),
        }
    }

    /// In this cell.
    pub(super) fn add_object_at(&mut self, new: NewObject, cell: (i32, i32)) {
        let layer = self.active_layer;
        if !self.may_change(layer) {
            return;
        }
        if self.level.grid.object_at(cell, layer).is_some() {
            return self.say(format!(
                "There is an object already in this cell, on {}.",
                layer_name(layer)
            ));
        }
        let at = (cell.0 as f32, cell.1 as f32);
        let mut steps = Vec::new();
        let mut news = None;
        let mut object = match new {
            NewObject::Plain => {
                ObjectRecord { name: "Object".into(), ..ObjectRecord::new(at.0, at.1, layer) }
            }
            NewObject::Player => {
                let Some(player) = self.new_player(at, layer) else {
                    return self.say(format!("All {MAX_PLAYERS} players have an object already."));
                };
                player
            }
        };
        if new == NewObject::Player {
            match self.with_layer(PLAYER_LAYER) {
                Ok(change) => {
                    object.collider_layer = PLAYER_LAYER.into();
                    steps.extend(change);
                }
                Err(why) => news = Some(why),
            }
        }
        object.name = self.level.grid.free_object_name(&object.name);
        let id = self.level.grid.next_id();
        steps.push(Command::object(id, None, Some(object)));
        if let Some(change) = Command::all(steps) {
            self.level.change(change);
        }
        self.mode = EditorMode::Inspect;
        self.select(HierarchySelection::Object(id));
        self.panels.show(PanelId::Inspector);
        self.inspector_memory.wanted = Some(InspectorField::Name);
        news.into_iter().for_each(|news| self.say(news));
    }

    /// The next free player. The camera follows player 1, unless another object has
    /// it already (R229).
    fn new_player(&self, at: (f32, f32), layer: u8) -> Option<ObjectRecord> {
        let objects = || self.level.grid.objects.values();
        let there = |n: u8| objects().any(|o| o.driven_by() == Some(n));
        let number = (0..MAX_PLAYERS).find(|n| !there(*n))?;
        let player = ObjectRecord::player(at.0, at.1, number);
        // As far in front of the other objects as on the layer it is made for.
        let by = layer_order(layer) - layer_order(player.layer);
        Some(ObjectRecord {
            name: "Player".into(),
            layer,
            draw_order: player.draw_order.map(|order| order + by),
            camera_follow: number == 0 && !objects().any(|o| o.camera_follow),
            ..player
        })
    }

    /// The change that adds a collision layer to the end of the level's list, or
    /// none if it is there. An error when there is no room for one more.
    fn with_layer(&self, name: &str) -> Result<Option<Command>, String> {
        let before = &self.level.grid.collision_layers;
        if before.iter().any(|l| l == name) {
            return Ok(None);
        }
        if before.len() >= MAX_LAYERS {
            return Err(format!(
                "The level has {MAX_LAYERS} collision layers, which is all there can be, so the \
                 player is on none."
            ));
        }
        let mut after = before.clone();
        after.push(name.to_string());
        Ok(Some(Command::UpdateCollisionLayers { before: before.clone(), after }))
    }
}
