// editor/documents/history.rs — undo and redo for one document.
//
// Two lists: what can be undone, and what has been undone and can be done
// again. A new change empties the second one.
//
// What a step holds differs. A level can be big, so its steps are `Command`s
// that say what changed. Everything else is small, and a step is simply the
// whole thing as it was before (`Watched`, below).
//
// Every state the document has been in has a number. The one that was saved is
// remembered, so undoing back to it means there is nothing to save, and no
// code has to set or clear an "unsaved" flag.

use std::collections::VecDeque;

/// How many steps are kept. The oldest goes first.
const MOST: usize = 200;

pub struct History<T> {
    undo: VecDeque<Step<T>>,
    redo: Vec<Step<T>>,
    /// The number of the state the document is in, and the highest one used.
    now: u64,
    newest: u64,
    /// The state that is in the file. `None` when no state is.
    saved: Option<u64>,
}

struct Step<T> {
    change: T,
    /// The state on the other side of the change.
    leads_to: u64,
}

impl<T> Default for History<T> {
    /// No steps, and the document is as its file has it.
    fn default() -> Self {
        History { undo: VecDeque::new(), redo: Vec::new(), now: 0, newest: 0, saved: Some(0) }
    }
}

impl<T> History<T> {
    /// Notes a change the user made.
    pub fn record(&mut self, change: T) {
        self.redo.clear();
        if self.undo.len() >= MOST {
            self.undo.pop_front();
        }
        self.undo.push_back(Step { change, leads_to: self.now });
        self.newest += 1;
        self.now = self.newest;
    }

    /// Goes one step back and returns that step. `to_redo` makes, from it, what
    /// redoing will need.
    pub fn undo(&mut self, to_redo: impl FnOnce(&T) -> T) -> Option<T> {
        let step = self.undo.pop_back()?;
        self.redo.push(Step { change: to_redo(&step.change), leads_to: self.now });
        self.now = step.leads_to;
        Some(step.change)
    }

    /// Goes one step forward again. `to_undo` is `to_redo` the other way.
    pub fn redo(&mut self, to_undo: impl FnOnce(&T) -> T) -> Option<T> {
        let step = self.redo.pop()?;
        self.undo.push_back(Step { change: to_undo(&step.change), leads_to: self.now });
        self.now = step.leads_to;
        Some(step.change)
    }

    /// How many steps can be undone and redone.
    pub fn steps(&self) -> (usize, usize) {
        (self.undo.len(), self.redo.len())
    }
    /// What `undo` and `redo` would go through next, to look at it first.
    pub fn next_undo(&self) -> Option<&T> {
        self.undo.back().map(|step| &step.change)
    }
    pub fn next_redo(&self) -> Option<&T> {
        self.redo.last().map(|step| &step.change)
    }

    pub fn is_saved(&self) -> bool {
        self.saved == Some(self.now)
    }

    /// The state it is in now is the one in the file.
    pub fn mark_saved(&mut self) {
        self.saved = Some(self.now);
    }

    /// No state is in the file any more, however far the user undoes: the file
    /// is gone, or something changed that has no undo.
    pub fn forget_saved(&mut self) {
        self.saved = None;
    }
}

/// Undo, redo and the unsaved mark for something small, found by looking at it
/// after every update step instead of being told about each change. Whatever
/// changes it, nothing can be forgotten.
pub struct Watched<T> {
    /// What it was at the last look.
    seen: T,
    /// What the file holds. `None` when there is no file.
    saved: Option<T>,
    history: History<T>,
    /// What the user was typing in at the last change. More of the same goes
    /// in the same step, so a word is undone at once and not by the letter.
    typing_in: Option<TypedIn>,
}

/// A text field: which one, and which of several things it belongs to.
pub type TypedIn = (u8, usize);

impl<T: Clone + PartialEq> Watched<T> {
    /// Begins with `now`, which is what the file holds or a fresh start that
    /// is not worth saving yet.
    pub fn new(now: T) -> Self {
        Watched {
            seen: now.clone(),
            saved: Some(now),
            history: History::default(),
            typing_in: None,
        }
    }

    /// Call after every step in which it can have changed.
    pub fn look(&mut self, now: &T, typing_in: Option<TypedIn>) {
        if *now != self.seen {
            let before = std::mem::replace(&mut self.seen, now.clone());
            if typing_in.is_none() || typing_in != self.typing_in {
                self.history.record(before);
            }
            self.typing_in = typing_in;
        } else if typing_in != self.typing_in {
            self.typing_in = None;
        }
    }

    /// What it was one step ago. The caller puts that in place.
    pub fn undo(&mut self, now: &T) -> Option<T> {
        self.step(now, |history, seen| history.undo(|_| seen))
    }

    pub fn redo(&mut self, now: &T) -> Option<T> {
        self.step(now, |history, seen| history.redo(|_| seen))
    }

    fn step(&mut self, now: &T, go: impl FnOnce(&mut History<T>, T) -> Option<T>) -> Option<T> {
        self.look(now, None);
        self.typing_in = None;
        let other = go(&mut self.history, self.seen.clone())?;
        self.seen = other.clone();
        Some(other)
    }

    pub fn steps(&self) -> (usize, usize) {
        self.history.steps()
    }

    pub fn is_unsaved(&self, now: &T) -> bool {
        self.saved.as_ref() != Some(now)
    }

    /// `now` is what the file holds.
    pub fn mark_saved(&mut self, now: &T) {
        self.saved = Some(now.clone());
    }

    /// The file is gone.
    pub fn forget_saved(&mut self) {
        self.saved = None;
    }

    /// Changes every state it remembers, for something undo may not touch any more:
    /// the name of a clip that has a file now. A step that was only about that comes
    /// to nothing, and is dropped. Call `look` first.
    pub fn rewrite(&mut self, change: impl Fn(&mut T)) {
        change(&mut self.seen);
        if let Some(saved) = &mut self.saved {
            change(saved);
        }
        // Both ways outwards from now, so that each is compared with its neighbour.
        let mut beside = self.seen.clone();
        for at in (0..self.history.undo.len()).rev() {
            change(&mut self.history.undo[at].change);
            if self.history.undo[at].change == beside {
                self.history.undo.remove(at);
            } else {
                beside = self.history.undo[at].change.clone();
            }
        }
        let mut beside = self.seen.clone();
        for at in (0..self.history.redo.len()).rev() {
            change(&mut self.history.redo[at].change);
            if self.history.redo[at].change == beside {
                self.history.redo.remove(at);
            } else {
                beside = self.history.redo[at].change.clone();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn undoing_back_to_what_was_saved_leaves_nothing_to_save() {
        let mut h = History::default();
        h.record('a');
        h.mark_saved();
        h.record('b');
        assert!(!h.is_saved());
        assert_eq!(h.undo(|c| *c), Some('b'));
        assert!(h.is_saved(), "back at the saved state");
        assert_eq!(h.undo(|c| *c), Some('a'));
        assert!(!h.is_saved(), "before the saved state");
        assert_eq!(h.redo(|c| *c), Some('a'));
        assert!(h.is_saved());
    }

    #[test]
    fn another_way_to_the_same_number_of_steps_is_not_the_saved_state() {
        let mut h = History::default();
        h.record('a');
        h.mark_saved();
        h.undo(|c| *c);
        h.record('b'); // one step again, but not the saved one
        assert!(!h.is_saved());
        assert_eq!(h.steps(), (1, 0), "a new change empties what could be redone");
    }

    #[test]
    fn only_so_many_steps_are_kept_and_the_mark_stays_right() {
        let mut h = History::default();
        for n in 0..MOST + 5 {
            h.record(n);
        }
        assert_eq!(h.steps().0, MOST);
        while h.undo(|c| *c).is_some() {}
        assert!(!h.is_saved(), "the saved state is further back than the steps go");
    }

    #[test]
    fn typing_in_one_field_is_one_step() {
        let mut text = String::new();
        let mut w = Watched::new(text.clone());
        for (letter, field) in [('a', 1), ('b', 1), ('c', 2)] {
            text.push(letter);
            w.look(&text, Some((field, 0)));
        }
        assert_eq!(w.steps().0, 2);
        text = w.undo(&text).unwrap();
        assert_eq!(text, "ab");
        text = w.undo(&text).unwrap();
        assert_eq!(text, "");
        assert!(!w.is_unsaved(&text));
        text = w.redo(&text).unwrap();
        assert_eq!(text, "ab");
        // Typed in the same field after an undo: a step of its own.
        text.push('d');
        w.look(&text, Some((1, 0)));
        assert_eq!(w.steps(), (2, 0));
    }

    #[test]
    fn a_field_that_was_left_begins_a_new_step() {
        let mut w = Watched::new(0);
        w.look(&1, Some((1, 0)));
        w.look(&1, None);
        w.look(&2, Some((1, 0)));
        assert_eq!(w.steps().0, 2);
    }

    #[test]
    fn what_undo_may_not_touch_any_more_is_changed_in_every_step() {
        let mut w = Watched::new(("old", 0));
        for now in [("old", 1), ("new", 1), ("new", 2), ("new", 3)] {
            w.look(&now, None);
        }
        assert_eq!(w.undo(&("new", 3)), Some(("new", 2)));
        assert_eq!(w.steps(), (3, 1));
        w.rewrite(|state| state.0 = "new");
        assert_eq!(w.steps(), (2, 1), "the step from one name to the other is gone");
        assert_eq!(w.redo(&("new", 2)), Some(("new", 3)));
        for n in [2, 1, 0] {
            assert_eq!(w.undo(&("new", n + 1)), Some(("new", n)));
        }
        assert_eq!(w.undo(&("new", 0)), None);
        assert!(!w.is_unsaved(&("new", 0)));
    }
}
