// orders.rs — what each player did in one tick: `PlayerOrders`.
//
// This is all that one computer in a match ever has to tell another (step
// 1-7). A tick is made of the game as it was plus everyone's orders, so two
// computers that start the same and are given the same orders stay the same.
//
//   1. `Simulation::read_players` looks at the keyboard and mouse and runs the
//      `on_input` of the players who sit at this computer. It changes nothing
//      in the game. It only returns their orders.
//   2. `Simulation::tick_with` carries out one tick, given the orders of every
//      player, wherever they came from.
//
// `Simulation::tick` does both, for a game with everyone at one computer.
//
// The keyboard and mouse go along as well (step 1-10). A script may read them
// outside `on_input`, in `on_update` or in a scene, and then every computer has
// to give it the same answer (R182). What the screen shows does not go along.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::ui::{MenuKeys, Players, UiOp};
use crate::world::EntityId;

/// How many players a game can have: they are numbered 0 to 7.
pub const MAX_PLAYERS: u8 = 8;

/// Everyone's orders for one tick, by player number. Being sorted, they are
/// carried out in the same order on every computer.
pub type Orders = BTreeMap<u8, PlayerOrders>;

/// What one player did in one tick.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct PlayerOrders {
    /// The menu keys pressed while one of this player's menus was open.
    pub menu_keys: MenuKeys,
    /// Menus and dialogue boxes `on_input` opened or closed. They only ever
    /// touch this player's own (`UiModel::apply_from`).
    pub ui: Vec<UiOp>,
    /// What `on_input` asked for with `ctx.submit`.
    pub commands: Vec<Command>,
    /// The actor whose `on_input` stopped with an error. An error stops a
    /// script for good, so every computer has to stop it.
    pub failed: Option<EntityId>,
    /// What is pressed at this player's computer. Players who share a computer
    /// share this too: it goes with the lowest-numbered of them.
    #[serde(default)]
    pub devices: Option<Devices>,
}

impl PlayerOrders {
    /// Whether the player did something in this tick, other than sitting at a
    /// computer where keys can be pressed.
    pub fn is_idle(&self) -> bool {
        *self == PlayerOrders { devices: self.devices.clone(), ..Default::default() }
    }
}

/// The keyboard, mouse and gamepads of one computer during one tick, without
/// the keys that an open menu took.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Devices {
    /// Who sits there.
    pub players: Players,
    pub keys: InputSnapshot,
    pub mouse: MouseSnapshot,
    pub gamepad: GamepadSnapshot,
}
