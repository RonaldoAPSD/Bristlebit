// kit/state.rs — what the kit remembers from one frame to the next: which part
// has the keyboard, what is being typed, what is folded, how far lists are
// scrolled, and what lies on top.
//
// The values themselves (is it ticked, what is the name) never live here. They
// belong to whoever shows them, and each part gets and returns them.

use std::collections::BTreeMap;

use crate::renderer::{Color, Font, UiPainter};
use bristlebit_sim::math::{Rect, Vec2};

use super::input::{KitInput, KitKey};
use super::text_edit::TextEdit;

/// Names one part. Made from its label and the labels of what it is in, so a
/// part keeps its name when others come and go around it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Id(pub(super) u64);

impl Id {
    pub const ROOT: Id = Id(0xcbf2_9ce4_8422_2325);
    /// FNV-1a: short, and the same in every run.
    pub fn with(self, name: impl AsRef<[u8]>) -> Id {
        let hash = |h: u64, b: &u8| (h ^ u64::from(*b)).wrapping_mul(0x0100_0000_01b3);
        Id(name.as_ref().iter().fold(hash(self.0, &0xff), hash))
    }
}

/// One drawing that waits until everything else has been drawn.
pub(super) enum Later {
    Fill(Rect, Color),
    Text(String, Vec2, f32, Color),
    Clip(Option<Rect>),
}

/// A part that can have the keyboard.
#[derive(Debug, Clone, Copy)]
pub(super) struct Stop {
    pub id: Id,
    pub rect: Rect,
    pub layer: u8,
    /// The zone it is in (`KitState::zone`).
    pub zone: Zone,
}

/// A part of the screen with a mouse and a Tab key of its own: one panel of
/// several. A host with only one area never has to name any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Zone {
    pub name: Id,
    pub mouse: bool,
    pub keys: bool,
}

impl Default for Zone {
    fn default() -> Self {
        Zone { name: Id::ROOT, mouse: true, keys: true }
    }
}

/// See this file's header.
#[derive(Default)]
pub struct KitState {
    pub(super) input: KitInput,
    /// Collected for the next frame (`KitInput::gather`).
    pub waiting: KitInput,
    pub(super) focus: Option<Id>,
    /// Show where the keyboard is. Only after a key moved it there: someone
    /// clicking around knows where they clicked.
    pub(super) ring: bool,
    /// Bring the part with the keyboard into view.
    pub(super) reveal: bool,
    /// The part the mouse was pressed on, until it is let go.
    pub(super) active: Option<Id>,
    /// What is being typed, and into which part.
    pub(super) edit: Option<(Id, TextEdit)>,
    /// Text whose field lost the keyboard. The field collects it.
    pub(super) finished: Option<(Id, String)>,
    /// Asked for by the host, and by a part for one that is not there yet.
    first_wanted: Option<Id>,
    /// Where parts are being placed now.
    pub(super) zone: Zone,
    pub(super) given: Option<Id>,
    /// A field that has the keyboard but is not being typed in: after Enter,
    /// letters are shortcuts again.
    pub(super) resting: Option<Id>,
    /// The first letter a long field shows, and whether the mouse is placing
    /// its cursor.
    pub(super) shown_from: usize,
    pub(super) pointing: bool,
    /// Where the mouse was pressed to open the field that is typed in.
    pub(super) opened_at: Option<(f32, f32)>,
    /// Whether a button had the keyboard, last frame and so far in this one.
    pub(super) on_button: bool,
    pub(super) button_focused: bool,
    /// How many letters wide the names in forms are, if not as usual.
    pub(super) name_letters: Option<usize>,
    /// Whether the popup was opened by the press that is going on, where a
    /// context menu was asked for, and where the mouse was last.
    pub(super) popup_new: bool,
    pub(super) menu_at: (f32, f32),
    pub(super) mouse_was: Option<(f32, f32)>,
    /// The part whose list or menu is open, and the row marked in it.
    pub(super) popup: Option<(Id, usize)>,
    pub(super) popup_scroll: f32,
    popup_seen: bool,
    /// Where the rows of the open list are, in the frame drawn last.
    pub(super) popup_rows: Vec<Rect>,
    pub(super) folded: BTreeMap<Id, bool>,
    pub(super) scroll: BTreeMap<Id, f32>,
    /// In a tree: the row the keyboard is on, and the one that was marked.
    pub(super) tree_at: BTreeMap<Id, (Option<usize>, Option<usize>)>,
    /// Heights of scrolled contents, from the last frame.
    pub(super) heights: BTreeMap<Id, f32>,
    stops: Vec<Stop>,
    stops_before: Vec<Stop>,
    /// What covers other parts: popups and windows, with how high they are.
    covers: Vec<(Rect, u8)>,
    covers_before: Vec<(Rect, u8)>,
    pub(super) later: Vec<Later>,
    pub(super) tooltip: Option<(Id, f32)>,
    /// Text a part copied or cut. The host puts it on the clipboard.
    pub copied: Option<String>,
    /// What was copied last, for a host without a clipboard.
    pub(super) clipboard: String,
}

fn inside(r: Rect, (x, y): (f32, f32)) -> bool {
    x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h
}

impl KitState {
    /// Starts a frame with everything gathered since the last one. `reachable`
    /// says whether the mouse is over the kit's parts at all, and not over
    /// something else that covers them.
    pub fn begin(&mut self, reachable: bool) {
        self.input = self.waiting.take();
        let on_top = self.input.mouse.is_some_and(|m| self.is_covering(m.0, m.1));
        self.stops_before = std::mem::take(&mut self.stops);
        self.covers_before = std::mem::take(&mut self.covers);
        self.popup_seen = false;
        self.popup_rows.clear();
        self.on_button = std::mem::take(&mut self.button_focused);
        self.pointing &= self.input.down;
        self.name_letters = None;
        self.zone = Zone::default();
        self.later.clear();
        if !reachable && !on_top && self.active.is_none() {
            self.input.mouse = None;
            self.input.wheel = 0.0;
        }
        self.move_focus();
        // Pressing where nothing of the kit is takes the keyboard away.
        if self.input.pressed {
            self.opened_at = None;
            self.ring = false;
            let on_stop = |s: &Stop| self.input.mouse.is_some_and(|m| inside(s.rect, m));
            if !self.stops_before.iter().any(on_stop) && !on_top {
                self.blur();
            }
        }
    }

    /// Ends a frame, and draws what lies on top.
    pub fn finish(&mut self, painter: &mut UiPainter, font: &mut dyn Font) {
        for op in std::mem::take(&mut self.later) {
            match op {
                Later::Fill(r, c) => painter.fill(r, c),
                Later::Text(text, at, size, c) => {
                    painter.text(font, &text, at, size, c);
                }
                Later::Clip(r) => painter.clip(r),
            }
        }
        painter.clip(None);
        if !self.input.down {
            self.active = None;
        }
        // A list whose owner is gone is closed, or it would hold the keyboard.
        if !self.popup_seen {
            self.popup = None;
        }
        if let Some(zone) = self.first_wanted.take() {
            let first = self.stops.iter().find(|s| s.zone.keys && s.zone.name == zone);
            if let Some(first) = first.map(|s| s.id) {
                self.go_to(first);
            }
        }
        // A part that was given the keyboard may only come in the next frame.
        if self.given.take().is_some_and(|given| self.focus == Some(given)) {
            return;
        }
        // So is a field nobody shows any more. The host was told about its text
        // before that (`take_edit`), or did not care.
        if self.focus.is_some_and(|f| !self.stops.iter().any(|s| s.id == f && s.zone.keys)) {
            self.focus = None;
            self.edit = None;
        }
    }

    // ── For the host ───────────────────────────────────────────────────────

    /// The parts placed from here on, until the next call or the end of the
    /// frame, belong to the zone `name`. Tab and the arrows stay in the zone
    /// they are in.
    ///
    /// `mouse` says whether the mouse is this zone's. It is not while another
    /// zone lies over it: the parts under a floating panel must not light up.
    /// In a zone without `keys`, such as a tool bar, a press does its work and
    /// leaves the keyboard alone, so that the arrows still move the map.
    pub fn zone(&mut self, name: &str, mouse: bool, keys: bool) {
        self.zone = Zone { name: Id::ROOT.with(name), mouse, keys };
    }
    /// Whether letters go to a part of the kit, and must not be shortcuts.
    pub fn takes_text(&self) -> bool {
        self.edit.is_some() || self.popup.is_some()
    }
    /// Whether a part has the keyboard: arrows, Tab, Enter and Space are its.
    pub fn has_focus(&self) -> bool {
        self.focus.is_some()
    }
    /// Whether a key brought the keyboard to the part that has it, and the line
    /// around that part shows. After a click it does not.
    pub fn shows_focus(&self) -> bool {
        self.focus.is_some() && self.ring
    }
    /// Whether a popup or window of the kit lies at this place, in the frame
    /// drawn last.
    pub fn is_covering(&self, x: f32, y: f32) -> bool {
        self.covers.iter().any(|(r, _)| inside(*r, (x, y)))
    }
    pub fn popup_is_open(&self) -> bool {
        self.popup.is_some()
    }
    /// Which part has its list or menu open.
    pub fn popup_of(&self) -> Option<Id> {
        self.popup.map(|(of, _)| of)
    }
    /// Which row of the open list is marked.
    pub fn popup_at(&self) -> Option<usize> {
        self.popup.map(|(_, at)| at)
    }
    /// Where the rows of the open list are.
    pub fn popup_rows(&self) -> &[Rect] {
        &self.popup_rows
    }
    /// The text being typed. For a host that is about to stop showing the
    /// field, and wants to keep what was typed.
    pub fn take_edit(&mut self) -> Option<(Id, String)> {
        let (id, edit) = self.edit.take()?;
        self.focus = None;
        edit.changed().then(|| (id, edit.into_text()))
    }
    /// Gives the keyboard to the first part of the next frame.
    pub fn focus_first(&mut self) {
        self.first_wanted = Some(Id::ROOT);
    }
    /// The same for the first part of one zone.
    pub fn focus_first_in(&mut self, zone: &str) {
        self.first_wanted = Some(Id::ROOT.with(zone));
    }
    /// Takes the keyboard away. What was being typed counts as entered.
    pub fn blur(&mut self) {
        self.set_focus(None);
        self.popup = None;
    }
    /// Where the mouse is, in the frame being drawn or drawn last.
    pub fn mouse(&self) -> Option<(f32, f32)> {
        self.input.mouse
    }
    /// Whether the part with the keyboard is in this zone.
    pub fn has_focus_in(&self, zone: &str) -> bool {
        let zone = Id::ROOT.with(zone);
        let here = |s: &Stop| Some(s.id) == self.focus && s.zone.name == zone;
        self.focus.is_some() && self.stops.iter().any(here)
    }
    pub fn focus(&self) -> Option<Id> {
        self.focus
    }
    /// Seconds until something appears by itself: a tooltip.
    pub fn wakes_in(&self) -> Option<f32> {
        let (_, since) = self.tooltip?;
        let left = super::overlay::TOOLTIP_DELAY - (self.input.time - since);
        (left > 0.0).then_some(left)
    }
    /// Where a part was in the last frame.
    pub fn rect_of(&self, id: Id) -> Option<Rect> {
        self.stops.iter().chain(&self.stops_before).find(|s| s.id == id).map(|s| s.rect)
    }

    /// Where a part is in this frame, once it has been placed.
    pub(super) fn placed(&self, id: Id) -> Option<Rect> {
        self.stops.iter().find(|s| s.id == id).map(|s| s.rect)
    }

    // ── For the parts ──────────────────────────────────────────────────────

    pub(super) fn set_focus(&mut self, id: Option<Id>) {
        if self.focus == id {
            return;
        }
        if let Some((of, edit)) = self.edit.take() {
            if edit.changed() {
                self.finished = Some((of, edit.into_text()));
            }
        }
        self.focus = id;
        self.resting = None;
    }

    pub(super) fn add_stop(&mut self, stop: Stop) {
        self.stops.push(stop);
    }
    pub(super) fn add_cover(&mut self, rect: Rect, layer: u8) {
        self.covers.push((rect, layer));
    }
    pub(super) fn last_cover(&self) -> Option<Rect> {
        self.covers.last().map(|c| c.0)
    }
    pub(super) fn keep_popup(&mut self) {
        self.popup_seen = true;
    }

    /// Whether something higher than `layer` lies at this place.
    pub(super) fn is_hidden(&self, at: (f32, f32), layer: u8) -> bool {
        self.covers.iter().chain(&self.covers_before).any(|&(r, l)| l > layer && inside(r, at))
    }

    /// Whether a window or popup is open above `layer`, wherever it lies.
    pub(super) fn is_beneath(&self, layer: u8) -> bool {
        self.covers_before.iter().any(|(_, l)| *l > layer)
    }

    /// Tab goes to the next part. Arrows go to the nearest one in that
    /// direction, unless the part itself uses them: parts take their keys while
    /// they are placed, so `step_focus` is what is left over.
    fn move_focus(&mut self) {
        if self.popup.is_some() {
            return;
        }
        let top = self.covers_before.iter().map(|c| c.1).max().unwrap_or(0);
        let window = self.stops_before.iter().any(|s| s.layer == top && top > 0);
        let stops: Vec<Stop> = self
            .stops_before
            .iter()
            .filter(|s| s.zone.keys && (!window || s.layer == top))
            .copied()
            .collect();
        if stops.is_empty() {
            return;
        }
        let at = self.focus.and_then(|f| stops.iter().position(|s| s.id == f));
        let Some(at) = at else {
            // Into a window that has just opened. Without one, Tab belongs to
            // someone else.
            if window
                && (self.input.take_key(KitKey::Next) || self.input.take_key(KitKey::Previous))
            {
                self.go_to(stops[0].id);
            }
            return;
        };
        // Round and round in its own zone.
        let zone = stops[at].zone.name;
        let before = stops[..at].iter().filter(|s| s.zone.name != zone).count();
        let at = at - before;
        let stops: Vec<Stop> = stops.into_iter().filter(|s| s.zone.name == zone).collect();
        let n = stops.len();
        let to = if self.input.take_key(KitKey::Next) {
            (at + 1) % n
        } else if self.input.take_key(KitKey::Previous) {
            (at + n - 1) % n
        } else {
            return;
        };
        self.go_to(stops[to].id);
    }

    fn go_to(&mut self, id: Id) {
        self.set_focus(Some(id));
        self.ring = true;
        self.reveal = true;
    }

    /// Moves the keyboard to the nearest part in the direction of `key`.
    pub(super) fn step_focus(&mut self, from: Rect, layer: u8, key: KitKey) {
        let (fx, fy) = (from.x + from.w / 2.0, from.y + from.h / 2.0);
        let distance = |s: &Stop| {
            let (x, y) = (s.rect.x + s.rect.w / 2.0, s.rect.y + s.rect.h / 2.0);
            let (along, across) = match key {
                KitKey::Up => (from.y - (s.rect.y + s.rect.h), (x - fx).abs()),
                KitKey::Down => (s.rect.y - (from.y + from.h), (x - fx).abs()),
                KitKey::Left => (from.x - (s.rect.x + s.rect.w), (y - fy).abs()),
                _ => (s.rect.x - (from.x + from.w), (y - fy).abs()),
            };
            // Up and down go to the next line, wherever its parts are. Left and
            // right stay in the line. Rows touch, so a little overlap counts.
            let lines = matches!(key, KitKey::Up | KitKey::Down);
            let (a, b) = if lines { (8.0, 1.0) } else { (1.0, 8.0) };
            (along > -4.0).then_some(along.max(0.0) * a + across * b)
        };
        let nearest = self
            .stops_before
            .iter()
            .filter(|s| s.zone.keys && s.zone.name == self.zone.name)
            .filter(|s| s.layer == layer && Some(s.id) != self.focus)
            .filter_map(|s| distance(s).map(|d| (d, s.id)))
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, id)) = nearest {
            self.go_to(id);
        }
    }
}
