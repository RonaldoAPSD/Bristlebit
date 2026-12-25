// kit/tree.rs — a list whose rows are in branches that fold: the objects of a
// level, the tiles of a palette.
//
// The host makes the rows, folded ones left out, and keeps what is folded: it
// may want to save it. Only the rows on the screen are drawn, so a tree of ten
// thousand rows costs no more than one of twenty.

use bristlebit_sim::math::Rect;

use super::data::Row;
use super::input::KitKey;
use super::style::{PAD, ROW};
use super::ui::{contains, Ui};

/// One row, from the top down.
#[derive(Clone, Copy)]
pub enum TreeRow<'t> {
    /// `[-] People`, or `[+] People (3)` while it is folded.
    Branch { name: &'t str, count: usize, open: bool },
    /// Something that can be picked, `high` units high.
    Leaf { row: Row<'t>, high: f32 },
}

impl TreeRow<'_> {
    fn high(&self) -> f32 {
        match self {
            TreeRow::Branch { .. } => ROW,
            TreeRow::Leaf { high, .. } => *high,
        }
    }
}

/// What was done to a tree. Rows are meant by their place in the list.
#[derive(Default)]
pub struct TreeAnswer {
    /// A leaf, by the mouse or the arrow keys.
    pub picked: Option<usize>,
    /// The same, but only when the mouse was pressed on it: a drag may begin.
    pub pressed: Option<usize>,
    /// A branch that has to fold, or open.
    pub toggled: Option<usize>,
    /// A leaf that was double clicked, or Enter pressed on.
    pub opened: Option<usize>,
    pub right_clicked: Option<usize>,
    /// The rows on the screen, and where they are.
    pub shown: Vec<(usize, Rect)>,
}

impl Ui<'_, '_> {
    /// `at` is the leaf that is marked. The mouse wheel works in all of
    /// `wheel_area`, which may hold more than the rows: a search above them.
    pub fn tree(
        &mut self,
        name: &str,
        area: Rect,
        wheel_area: Rect,
        rows: &[TreeRow],
        at: Option<usize>,
    ) -> TreeAnswer {
        let mut answer = TreeAnswer::default();
        let id = self.id(name);
        let mut tops = Vec::with_capacity(rows.len());
        let mut high = 0.0;
        for row in rows {
            tops.push(high);
            high += row.high();
        }
        let most = (high - area.h).max(0.0);
        let mut scroll = self.state.scroll.get(&id).copied().unwrap_or(0.0).clamp(0.0, most);
        let r = self.touch(id, area, true);

        // The keyboard has a place of its own, because it also stops at branches.
        // It follows what is picked elsewhere.
        let (mut key_at, before) = self.state.tree_at.get(&id).copied().unwrap_or((None, None));
        if at != before && at.is_some() {
            key_at = at;
            reveal(&mut scroll, area.h, &tops, rows, at);
        }
        let mut key_at = key_at.filter(|n| *n < rows.len());

        let row_at = |y: f32, scroll: f32| {
            let y = y - area.y + scroll;
            let n = tops.partition_point(|top| *top <= y).checked_sub(1)?;
            (y < tops[n] + rows[n].high()).then_some(n)
        };
        let over = self.mouse().filter(|_| r.hover).and_then(|(_, y)| row_at(y, scroll));
        if let Some(n) = over {
            let leaf = matches!(rows[n], TreeRow::Leaf { .. });
            if r.pressed {
                key_at = Some(n);
                if leaf {
                    answer.picked = Some(n);
                    answer.pressed = Some(n);
                    answer.opened = r.double.then_some(n);
                } else {
                    answer.toggled = Some(n);
                }
            }
            if r.right_clicked {
                answer.right_clicked = Some(n);
            }
        }
        if r.focused && !rows.is_empty() {
            let last = rows.len() - 1;
            let page = (area.h / ROW).max(1.0) as usize;
            let now = key_at.unwrap_or(0);
            let mut to = None;
            for (key, there) in [
                (KitKey::Up, now.saturating_sub(1)),
                (KitKey::Down, if key_at.is_some() { now + 1 } else { 0 }),
                (KitKey::PageUp, now.saturating_sub(page)),
                (KitKey::PageDown, now + page),
                (KitKey::Home, 0),
                (KitKey::End, last),
            ] {
                if self.state.input.take_key(key) {
                    to = Some(there.min(last));
                }
            }
            if let Some(n) = to {
                key_at = Some(n);
                reveal(&mut scroll, area.h, &tops, rows, key_at);
                if matches!(rows[n], TreeRow::Leaf { .. }) {
                    answer.picked = Some(n);
                }
            }
            let input = &mut self.state.input;
            let enter = input.take_key(KitKey::Confirm) || input.take_key(KitKey::Space);
            let (left, right) = (input.take_key(KitKey::Left), input.take_key(KitKey::Right));
            match key_at.map(|n| (n, rows[n])) {
                Some((n, TreeRow::Branch { open, .. })) => {
                    if enter || left && open || right && !open {
                        answer.toggled = Some(n);
                    }
                }
                Some((n, TreeRow::Leaf { .. })) => {
                    if enter {
                        answer.opened = Some(n);
                    }
                    // Up to the branch it is in.
                    if left {
                        let branch = |n: &usize| matches!(rows[*n], TreeRow::Branch { .. });
                        key_at = (0..n).rev().find(branch).or(key_at);
                        reveal(&mut scroll, area.h, &tops, rows, key_at);
                    }
                }
                None => {}
            }
            self.leave_by_arrows(area);
        }
        if most > 0.0 && self.mouse().is_some_and(|m| contains(wheel_area, m)) {
            scroll -= std::mem::take(&mut self.state.input.wheel) * 2.0 * ROW;
        }
        let scroll = scroll.clamp(0.0, most).round();
        self.state.scroll.insert(id, scroll);
        // What is picked now is what the host says next time, so that only a pick
        // from elsewhere moves the keyboard's place.
        self.state.tree_at.insert(id, (key_at, answer.picked.or(at)));

        let ring = r.focused && self.state.ring;
        self.inside(area, |ui| {
            let first = tops.partition_point(|top| *top <= scroll).saturating_sub(1);
            for n in first..rows.len() {
                let y = area.y + tops[n] - scroll;
                if y >= area.y + area.h {
                    break;
                }
                let rect = Rect::new(area.x, y, area.w, rows[n].high());
                answer.shown.push((n, rect));
                let hover = over == Some(n);
                match rows[n] {
                    TreeRow::Branch { name, count, open } => {
                        ui.branch_text(rect, name, count, open, hover);
                    }
                    TreeRow::Leaf { row, .. } => ui.row_in(rect, &row, at == Some(n), hover),
                }
                if ring && key_at == Some(n) {
                    ui.ring_inside(rect);
                }
            }
        });
        self.scroll_mark(area, scroll, high);
        answer
    }

    /// A thin bar at the right that shows there is more, and where this is.
    pub(super) fn scroll_mark(&mut self, area: Rect, scroll: f32, high: f32) {
        let most = high - area.h;
        if most > 0.0 && area.h > 0.0 {
            let part = (area.h / high * area.h).max(20.0).min(area.h);
            let y = area.y + (area.h - part) * (scroll / most).clamp(0.0, 1.0);
            let s = self.style;
            self.fill(Rect::new(area.x + area.w - 5.0, y, 4.0, part), s.back);
        }
    }

    /// The words of a branch, in amber.
    pub(super) fn branch_text(
        &mut self,
        rect: Rect,
        name: &str,
        count: usize,
        open: bool,
        hover: bool,
    ) {
        let text = if open { format!("[-] {name}") } else { format!("[+] {name} ({count})") };
        let s = self.style;
        let inner = Rect::new(rect.x + PAD, rect.y, rect.w - 2.0 * PAD, rect.h);
        self.text(inner, &text, if hover { s.text } else { s.accent });
    }

    /// A branch on its own, for a page that puts something else than rows under
    /// it. `true` when it was pressed: the host folds or opens it.
    pub fn branch_line(&mut self, name: &str, count: usize, open: bool) -> bool {
        let id = self.id(name);
        let rect = self.place(None, ROW);
        let r = self.press(id, rect);
        self.branch_text(rect, name, count, open, r.hover);
        if r.focused {
            self.ring_inside(rect);
        }
        r.clicked
    }
}

/// Scrolls just so far that row `n` is on the screen.
fn reveal(scroll: &mut f32, room: f32, tops: &[f32], rows: &[TreeRow], n: Option<usize>) {
    let Some(n) = n.filter(|n| *n < rows.len()) else { return };
    let least = (tops[n] + rows[n].high() - room).max(0.0);
    *scroll = scroll.max(least).min(tops[n].max(0.0));
}
