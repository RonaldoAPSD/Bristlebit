// editor/documents/open.rs — the open files of one kind, one of them in front.
//
// The one in front is what the user sees and edits, so the list stands for it:
// `self.level.grid` is the grid of the level in front. Nothing else in the
// editor has to know that there may be more.

use std::ops::{Deref, DerefMut};

pub struct Open<D> {
    /// In the order they were opened, each with its own number. A number is
    /// never used twice, so it cannot come to mean another file.
    docs: Vec<(u32, D)>,
    /// The place of the front one in `docs`.
    front: usize,
    next: u32,
    /// Stands in front when nothing is open. Never shown and never saved.
    blank: D,
}

impl<D> Open<D> {
    pub fn new(blank: D) -> Self {
        Open { docs: Vec::new(), front: 0, next: 1, blank }
    }

    /// Adds `doc` and puts it in front.
    pub fn open(&mut self, doc: D) -> u32 {
        let n = self.next;
        self.next += 1;
        self.docs.push((n, doc));
        self.front = self.docs.len() - 1;
        n
    }

    /// Puts an open one in front.
    pub fn show(&mut self, n: u32) {
        if let Some(at) = self.docs.iter().position(|(m, _)| *m == n) {
            self.front = at;
        }
    }

    /// Takes one away. If it was in front, the one opened before it is next.
    pub fn close(&mut self, n: u32) {
        let Some(at) = self.docs.iter().position(|(m, _)| *m == n) else { return };
        self.docs.remove(at);
        if self.front >= at {
            self.front = self.front.saturating_sub(1);
        }
    }

    pub fn is_empty(&self) -> bool {
        self.docs.is_empty()
    }

    /// The number of the one in front.
    pub fn front(&self) -> Option<u32> {
        self.docs.get(self.front).map(|(n, _)| *n)
    }

    pub fn get(&self, n: u32) -> Option<&D> {
        self.iter().find(|(m, _)| *m == n).map(|(_, doc)| doc)
    }

    pub fn get_mut(&mut self, n: u32) -> Option<&mut D> {
        self.docs.iter_mut().find(|(m, _)| *m == n).map(|(_, doc)| doc)
    }

    pub fn iter(&self) -> impl Iterator<Item = (u32, &D)> {
        self.docs.iter().map(|(n, doc)| (*n, doc))
    }

    /// The first one `is_it` says yes to.
    pub fn find(&self, is_it: impl Fn(&D) -> bool) -> Option<u32> {
        self.iter().find(|(_, doc)| is_it(doc)).map(|(n, _)| n)
    }
}

impl<D> Deref for Open<D> {
    type Target = D;
    fn deref(&self) -> &D {
        self.docs.get(self.front).map_or(&self.blank, |(_, doc)| doc)
    }
}

impl<D> DerefMut for Open<D> {
    fn deref_mut(&mut self) -> &mut D {
        self.docs.get_mut(self.front).map_or(&mut self.blank, |(_, doc)| doc)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_one_in_front_stays_in_front_when_another_is_closed() {
        let mut open = Open::new('-');
        assert_eq!(*open, '-', "nothing is open");
        let (a, b, c) = (open.open('a'), open.open('b'), open.open('c'));
        open.show(b);
        open.close(a);
        assert_eq!((*open, open.front()), ('b', Some(b)));
        open.close(c);
        assert_eq!(*open, 'b');
        open.close(b);
        assert!(open.is_empty());
        assert_eq!((*open, open.front()), ('-', None));
        assert_ne!(open.open('d'), c, "numbers are not used again");
    }
}
