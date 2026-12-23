// scripting/locals.rs — state that belongs to this screen, not to the game:
// `set_local`, `get_local`, `has_local`, `clear_local`.
//
// Step 9.6-4 (docs/bristlebit-master-plan.md §5.8.6). A cursor's position, the
// highlighted row of a menu, "is the hand-over curtain still up" — what the
// person at this screen is doing, not what has happened in the game. Kept
// in globals, that state is part of the simulation: saved with the game,
// and, once Phase 10 runs a match on two machines, different on each (only
// the machine whose player is moving the cursor changes it) — which a
// desync check would rightly flag. Locals live beside the simulation
// instead:
//
// - **Written at once**, not deferred like every other write: nothing in
//   the game reads them, so there's no pass ordering to protect, and a
//   menu that reacts on the same frame feels right.
// - **Never saved, never compared, never sent.** A new level starts with
//   none (each level's `Simulation` has its own).
// - **Never feed them into the game.** A local may decide what's drawn and
//   which order a script submits; the order itself (`ctx.submit`) is what
//   changes the game, on every machine alike.

use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

use rhai::Dynamic;

use super::api::ScriptCtx;

/// One screen's locals, shared by every pass of one `ScriptEngine`.
pub type LocalStore = Rc<RefCell<BTreeMap<String, Dynamic>>>;

/// The most locals one screen keeps: past it, new keys are refused (an
/// existing key can still be written). A runaway script can't grow it
/// without bound.
pub const MAX_LOCALS: usize = 4096;

impl ScriptCtx {
    /// Set `key` for this screen only — at once, never saved.
    pub fn set_local(&mut self, key: String, value: Dynamic) {
        let store = Rc::clone(&self.inner.borrow().locals);
        let mut map = store.borrow_mut();
        if map.len() < MAX_LOCALS || map.contains_key(&key) {
            map.insert(key, value);
        }
    }
    /// `key`'s value, or `()` if it isn't set.
    pub fn get_local(&mut self, key: String) -> Dynamic {
        let store = Rc::clone(&self.inner.borrow().locals);
        let v = store.borrow().get(&key).cloned();
        v.unwrap_or(Dynamic::UNIT)
    }
    pub fn has_local(&mut self, key: String) -> bool {
        let store = Rc::clone(&self.inner.borrow().locals);
        let has = store.borrow().contains_key(&key);
        has
    }
    /// Forget `key`.
    pub fn clear_local(&mut self, key: String) {
        let store = Rc::clone(&self.inner.borrow().locals);
        store.borrow_mut().remove(&key);
    }
}

pub(super) fn register(engine: &mut rhai::Engine) {
    engine.register_fn("set_local", ScriptCtx::set_local);
    engine.register_fn("get_local", ScriptCtx::get_local);
    engine.register_fn("has_local", ScriptCtx::has_local);
    engine.register_fn("clear_local", ScriptCtx::clear_local);
}
