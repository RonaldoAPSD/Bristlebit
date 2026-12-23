// scripting/players.rs — which player drives an actor, and an actor that
// keeps its turn: `set_controller`, `get_controller`, `get_player_slot`,
// `hold_turn`.
//
// Step 9.6-1 (docs/bristlebit-master-plan.md §5.8.6). `Controller::Player(n)`
// has existed since Phase 5, but nothing ever built a second one: the
// level's Player is always `Player(0)` and `make_actor` only makes AI
// actors. A two-player game (the tactics demo, 9.6-4) gives each side a
// **commander** actor. Under `TurnModel::Alternating` the two commanders
// take turns: a command that doesn't call `ctx.act()` keeps the turn (move
// one unit, then another), and "end turn" calls it.
//
// - `set_controller(id, "player", n)` hands an actor to player `n`
//   (0-7; the Player is player 0). `on_input` then runs for it whenever
//   it's due, like the Player's. `set_controller(id, "ai")` hands it back
//   to the computer: its `on_turn` runs unprompted. Deferred like every
//   write, and applied after the same pass's `make_actor`, so one pass can
//   spawn an actor and give it to a player. An entity that isn't an actor
//   is left alone.
// - `get_controller(id)` reads `"player"`, `"ai"` or `""` (not an actor); `get_player_slot(id)` the player number, or -1.
// - `hold_turn()`, inside `on_turn`: this turn isn't over, come back next
//   step. A player's turn already lasts until it calls `act()`; this
//   gives a computer actor the same — an AI commander can move one unit
//   per step, so the moves are animated rather than all landing in one
//   frame. `act()` wins if a script calls both.
//
// A script cannot ask which computer a player sits at (step 1-7). The answer
// would differ from one computer to the next, and so would the game.

use crate::components::Controller;

use super::api::ScriptCtx;

/// Player numbers a script can name: 0 to `MAX_PLAYERS - 1`.
const MAX_PLAYERS: i64 = crate::orders::MAX_PLAYERS as i64;

/// `slot` as a player number, if there can be such a player.
pub(super) fn player_number(slot: i64) -> Option<u8> {
    (0..MAX_PLAYERS).contains(&slot).then_some(slot as u8)
}

/// This pass's controller requests and its turn hold.
#[derive(Debug, Default)]
pub(super) struct PlayersState {
    /// `set_controller` requests, in call order.
    pub(super) pending: Vec<(i64, Controller)>,
    /// `hold_turn()` was called this pass.
    pub(super) hold_turn: bool,
    /// Requests refused at call time, logged as warnings when applied.
    pub(super) warnings: Vec<String>,
}

/// The controller `kind` and `slot` name, or why they don't name one.
pub(super) fn parse_controller(kind: &str, slot: i64) -> Result<Controller, String> {
    match kind {
        "player" => player_number(slot).map(Controller::Player).ok_or_else(|| {
            format!("set_controller: player {slot} is out of range (0 to {})", MAX_PLAYERS - 1)
        }),
        "ai" => Ok(Controller::Ai),
        other => {
            Err(format!("set_controller: unknown controller '{other}' (use \"player\" or \"ai\")"))
        }
    }
}

/// The name `get_controller` gives a controller.
pub(super) fn controller_name(c: Controller) -> &'static str {
    match c {
        Controller::Player(_) => "player",
        Controller::Ai => "ai",
    }
}

impl ScriptCtx {
    /// Hand actor `id` to player `slot` (`kind` `"player"`) or to
    /// the computer (`"ai"`, `slot` ignored).
    pub fn set_controller(&mut self, id: i64, kind: String, slot: i64) {
        let mut s = self.inner.borrow_mut();
        match parse_controller(&kind, slot) {
            Ok(c) => s.players.pending.push((id, c)),
            Err(e) => s.players.warnings.push(e),
        }
    }
    /// `set_controller(id, kind)`: player 0 for `"player"`.
    pub fn set_controller_kind(&mut self, id: i64, kind: String) {
        self.set_controller(id, kind, 0);
    }
    /// `"player"`, `"ai"`, or `""` for an entity that isn't an
    /// actor — as of the start of this pass.
    pub fn get_controller(&mut self, id: i64) -> String {
        let s = self.inner.borrow();
        s.actor_controllers.get(&id).map(|c| controller_name(*c)).unwrap_or("").to_string()
    }
    /// The player number driving `id`, or -1.
    pub fn get_player_slot(&mut self, id: i64) -> i64 {
        match self.inner.borrow().actor_controllers.get(&id) {
            Some(Controller::Player(n)) => i64::from(*n),
            _ => -1,
        }
    }
    /// Inside `on_turn`: don't end this turn; the same actor goes again
    /// next step. Ignored if the script also calls `act()`.
    pub fn hold_turn(&mut self) {
        self.inner.borrow_mut().players.hold_turn = true;
    }
}

pub(super) fn register(engine: &mut rhai::Engine) {
    engine.register_fn("set_controller", ScriptCtx::set_controller);
    engine.register_fn("set_controller", ScriptCtx::set_controller_kind);
    engine.register_fn("get_controller", ScriptCtx::get_controller);
    engine.register_fn("get_player_slot", ScriptCtx::get_player_slot);
    engine.register_fn("hold_turn", ScriptCtx::hold_turn);
}
