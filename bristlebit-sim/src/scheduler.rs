// scheduler.rs — deterministic turn order for TurnBased-mode play (Step 5f,
// docs/bristlebit-phase5-plan.md).
//
// Sim-side (no winit, no rendering) — the 5i workspace-split table lists
// `scheduler` alongside `sim`/`commands` under the future `bristlebit-sim`
// crate.
//
// DEVIATION FROM THE PLAN'S OWN SKETCH: the plan's pseudocode has this type
// itself decide "AwaitingCommand" vs "run on_turn", threaded through
// `sim::step`'s generic `GameState`/`StepResult` types. That would mean
// teaching the fully-generic `sim::step` (used by every `GameState`, not
// just `PlayState`) about `Actor`/`Controller` — a `PlayState`-specific
// concept `sim.rs` otherwise knows nothing about. Instead this type stays a
// dumb ordering primitive (`peek`/`advance`/`insert`/`remove`);
// `PlayState::update` (play.rs) owns the actual "is the front actor local,
// does it have a command yet" policy, using `World::actors` directly. Same
// observable behavior — one actor's turn resolved per step, render-and-wait
// when a local actor has nothing queued yet — for a smaller diff to the
// generic engine plumbing.

use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::components::Controller;
use crate::world::EntityId;

/// Every actor in this phase costs exactly this much "energy" per turn —
/// see the plan's `Energy`/`ActionCost`/`Declared` note in §5f; only
/// `Alternating` (uniform cost, ties broken by controller kind then id)
/// ships today. `Actor::speed` doesn't factor into this yet — see that
/// field's own doc comment.
pub const ALTERNATING_COST: u64 = 100;

/// Which formula decides how much a turn "costs" (how far `TurnScheduler`
/// pushes an actor's own due time back) when a script's own `ctx.act(cost)`
/// doesn't explicitly say — Step 7.5-7 (docs/bristlebit-master-plan.md §5.6)
/// wires up the `Energy`/`ActionCost` half of the original refactor plan's
/// own sketch (docs/archive/bristlebit-refactor-plan.md: `enum TurnModel {
/// Alternating, Energy, ActionCost, Declared }`), minus `Declared` — that
/// variant is Phase 9's netcode concern (lockstep command exchange), not a
/// local-scheduling policy, and doesn't belong here until that phase
/// actually needs it.
///
/// A project selects one via `ProjectData::turn_model` (`bristlebit::project`);
/// `Simulation::set_turn_model` is how that reaches `Simulation` (mirrors
/// `PlayState::set_pixels_per_unit`'s own threading — see that method's own
/// doc comment for why a setter, not a constructor parameter, since
/// `PlayState::from_level`/`from_save` take only a `LevelData`/`SaveState`,
/// never a `ProjectData`). Regardless of model, `ctx.act(cost)` always wins
/// when a script calls it — this only decides the FALLBACK when it doesn't
/// (see `Simulation::run_actor_turn`'s own cost computation,
/// simulation/step.rs).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum TurnModel {
    /// Every turn costs `ALTERNATING_COST` (100), regardless of `Actor::speed`
    /// or the command being acted on — the only model that ever shipped
    /// before this step, and still the default (`#[default]`) so every
    /// pre-7.5-7 project keeps its exact current behavior unless it opts
    /// into one of the other two.
    #[default]
    Alternating,
    /// Cost scales inversely with `Actor::speed`: `ALTERNATING_COST * 100 /
    /// speed`, so a speed-200 actor's due time advances half as far per
    /// turn as a speed-100 actor's — it comes back up again twice as
    /// often. The classic "the faster creature acts more often" turn
    /// order a Pokemon-style battle needs (docs/archive/bristlebit-rpg-demo-
    /// feasibility.md §2.8), with no script-side bookkeeping required:
    /// an `Actor` that never calls `ctx.act()` at all (every roguelike
    /// enemy today, `demos/roguelike/scripts/enemy.rhai`) already gets
    /// this for free the moment a project selects it.
    Energy,
    /// Cost comes from the command itself: `Command.cost` (set via
    /// `ctx.submit`'s 4-argument overload, docs/bristlebit-scripting-api.md)
    /// if the currently-resolving actor has one queued, else
    /// `ALTERNATING_COST`. Lets the ACTION chosen (a heavy attack costing
    /// more than a quick jab) drive turn order instead of the actor's own
    /// fixed speed.
    ActionCost,
}

/// Local actors sort before Ai/Remote at an equal due time. Without this, a
/// level whose enemies happen to have lower `EntityId`s than the player —
/// true for the roguelike, since `play/spawn.rs` spawns every tile
/// (enemies included) before the player — would let AI act before the
/// player's very first input ever arrives, on the very first round where
/// everyone starts at the same due time.
///
/// Step 9.6-1: local players also rank by player number, so in a two-player
/// game player 0 goes first whichever commander has the lower id (a painted
/// tile spawns before the Player). Remote players (Phase 10) the same, after
/// the computer, as before.
fn controller_rank(c: Controller) -> u8 {
    const LAST_SLOT: u8 = (crate::scripting::MAX_LOCAL_PLAYERS - 1) as u8;
    match c {
        Controller::Local(n) => n.min(LAST_SLOT),
        Controller::Ai => LAST_SLOT + 1,
        Controller::Remote(n) => LAST_SLOT + 2 + n.min(LAST_SLOT),
    }
}

/// One actor per step (plan §5f). The queue is a sorted set of `(due, rank,
/// EntityId)`, so its first entry is whose turn it is. `due` is never real
/// time, just an internal tally that increases by a turn's cost each time its
/// actor acts, so "lowest due" always means "hasn't acted this round yet" (or
/// acted longest ago) — with `rank` and `EntityId` making every tie fully
/// deterministic.
///
/// Part of `SimState`, so a save keeps the exact order in the middle of a
/// round (R7). A sorted set always saves as the same text, where the binary
/// heap this once was kept its entries in whatever order they had arrived.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TurnScheduler {
    queue: BTreeSet<(u64, u8, EntityId)>,
}

impl TurnScheduler {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    /// Schedule `actor` to join the current round — the lowest `due`
    /// value already queued, or `0` for an empty scheduler. Called once per
    /// actor when (re)building the scheduler at level load
    /// (`Simulation::rebuild_scheduler`), and for an actor a script makes
    /// mid-level, which joins whatever round is in progress rather than
    /// waiting a full cycle.
    pub fn insert(&mut self, actor: EntityId, controller: Controller) {
        let due = self.queue.first().map(|(d, _, _)| *d).unwrap_or(0);
        self.queue.insert((due, controller_rank(controller), actor));
    }

    /// Drop `actor` from the queue — call on despawn, or a dead entity's
    /// turn slot keeps cycling forever, doing nothing each time (harmless,
    /// but a leak). See `Simulation::apply_script_result`.
    pub fn remove(&mut self, actor: EntityId) {
        self.queue.retain(|(_, _, id)| *id != actor);
    }

    /// The actor whose turn it is next, without removing it — `None` only
    /// if nothing is scheduled at all (e.g. every actor has despawned).
    pub fn peek(&self) -> Option<EntityId> {
        self.queue.first().map(|(_, _, id)| *id)
    }

    /// `actor` (which must be exactly what `peek()` just returned) has
    /// finished its turn — take it out and put it back `cost` energy later.
    /// `cost` is clamped to at least 1 so a script that calls `ctx.act(0.0)`
    /// (or a negative value) can't wedge the actor at its own current due
    /// time and starve everyone behind it. An enormous cost stops at the
    /// largest due time there is instead of overflowing (R135).
    pub fn advance(&mut self, actor: EntityId, controller: Controller, cost: u64) {
        if let Some((due, _, _)) = self.queue.pop_first() {
            self.queue.insert((
                due.saturating_add(cost.max(1)),
                controller_rank(controller),
                actor,
            ));
        }
    }

    /// Step 9.6-1: `actor` changed hands (`ctx.set_controller`) — keep its
    /// place in the round, only its tiebreak rank changes (a local player
    /// still goes before the computer at an equal due time). Nothing for
    /// an actor that isn't queued.
    pub fn set_controller(&mut self, actor: EntityId, controller: Controller) {
        self.queue = std::mem::take(&mut self.queue)
            .into_iter()
            .map(|(due, rank, id)| {
                (due, if id == actor { controller_rank(controller) } else { rank }, id)
            })
            .collect();
    }

    /// The queue from exact `(actor, due)` pairs, which is what saves held
    /// before they had a version number (`save.rs`). `controller_of` gives
    /// each actor's `Controller` for the tiebreak; an entry whose actor no
    /// longer exists is skipped rather than guessed at.
    pub fn from_pairs(
        entries: &[(EntityId, u64)],
        controller_of: impl Fn(EntityId) -> Option<Controller>,
    ) -> Self {
        let queue = entries
            .iter()
            .filter_map(|&(id, due)| Some((due, controller_rank(controller_of(id)?), id)))
            .collect();
        TurnScheduler { queue }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_acts_before_ai_at_an_equal_due_time_even_with_a_higher_entity_id() {
        let mut s = TurnScheduler::new();
        // Enemies spawned (and therefore id-assigned) before the player —
        // exactly play/spawn.rs's own order — must not let a lower-id AI
        // actor act before the player's first turn.
        s.insert(1, Controller::Ai);
        s.insert(2, Controller::Ai);
        s.insert(99, Controller::Local(0));
        assert_eq!(
            s.peek(),
            Some(99),
            "the local player must be checked first despite the highest id"
        );
    }

    #[test]
    fn round_robin_cycles_every_actor_once_before_repeating() {
        let mut s = TurnScheduler::new();
        s.insert(10, Controller::Local(0));
        s.insert(20, Controller::Ai);
        s.insert(30, Controller::Ai);

        let mut order = Vec::new();
        for _ in 0..6 {
            let actor = s.peek().unwrap();
            order.push(actor);
            let controller = if actor == 10 { Controller::Local(0) } else { Controller::Ai };
            s.advance(actor, controller, ALTERNATING_COST);
        }
        assert_eq!(
            order,
            vec![10, 20, 30, 10, 20, 30],
            "with uniform cost, every actor gets exactly one turn per round, in a stable order"
        );
    }

    #[test]
    fn remove_drops_an_actor_and_it_never_comes_up_again() {
        let mut s = TurnScheduler::new();
        s.insert(1, Controller::Local(0));
        s.insert(2, Controller::Ai);
        s.remove(2);

        for _ in 0..4 {
            let actor = s.peek().unwrap();
            assert_eq!(actor, 1, "the removed actor must never be scheduled again");
            s.advance(actor, Controller::Local(0), ALTERNATING_COST);
        }
    }

    #[test]
    fn peek_on_an_empty_scheduler_returns_none() {
        let s = TurnScheduler::new();
        assert_eq!(s.peek(), None);
    }

    /// R7: a save made in the middle of a round goes on from there. Starting
    /// everyone at the same due time again would lose whose turn it was.
    #[test]
    fn a_queue_saved_in_the_middle_of_a_round_comes_back_exactly() {
        let mut s = TurnScheduler::new();
        s.insert(1, Controller::Local(0));
        s.insert(2, Controller::Ai);
        s.insert(3, Controller::Ai);
        s.advance(1, Controller::Local(0), 60);
        let back: TurnScheduler = ron::from_str(&ron::to_string(&s).unwrap()).unwrap();
        assert_eq!(back, s);
        assert_eq!(back.peek(), Some(2));
    }

    #[test]
    fn from_pairs_skips_an_entry_whose_actor_no_longer_exists() {
        let s = TurnScheduler::from_pairs(&[(1, 0), (2, 100)], |id| {
            (id == 1).then_some(Controller::Local(0))
        });
        assert_eq!(s.queue.len(), 1);
        assert_eq!(s.peek(), Some(1));
    }

    /// Step 9.6-1: at an equal due time player 0 goes before player 1
    /// whatever their ids, and both before the computer.
    #[test]
    fn local_players_go_in_player_order_then_the_computer() {
        let mut s = TurnScheduler::new();
        s.insert(3, Controller::Ai);
        s.insert(5, Controller::Local(1));
        s.insert(9, Controller::Local(0));
        assert_eq!(s.peek(), Some(9));
        s.advance(9, Controller::Local(0), ALTERNATING_COST);
        assert_eq!(s.peek(), Some(5));
        s.advance(5, Controller::Local(1), ALTERNATING_COST);
        assert_eq!(s.peek(), Some(3));
    }

    /// Step 9.6-1: handing an actor to another controller keeps its place
    /// in the round and changes only the tiebreak.
    #[test]
    fn set_controller_keeps_the_due_time_and_changes_the_rank() {
        let mut s = TurnScheduler::new();
        s.insert(1, Controller::Local(0));
        s.insert(2, Controller::Ai);
        s.advance(1, Controller::Local(0), ALTERNATING_COST); // 1 is due later now
        assert_eq!(s.peek(), Some(2));
        s.set_controller(2, Controller::Local(1));
        assert_eq!(s.queue.iter().find(|e| e.2 == 2).map(|e| e.0), Some(0));
        assert_eq!(s.peek(), Some(2), "still due first");
        s.set_controller(1, Controller::Ai);
        s.set_controller(99, Controller::Ai); // not queued: nothing happens
        assert_eq!(s.queue.len(), 2);
    }
}
