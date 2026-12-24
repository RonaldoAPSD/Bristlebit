// editor/panel/mod.rs — the panels around the map: which there are, where each
// one belongs, and which of them the user can see.
//
// There are five PLACES around the work area: two on the left, two on the right
// and one at the bottom (docs/ui/29-panels.png). A place holds any number of
// panels as tabs, and the one in FRONT is drawn. When only one of the two
// places on a side is in use, it gets the whole side.
//
// A panel is in one of four states:
//
//   docked   in its place, in front or behind another tab
//   floating over the map, wherever the user let it go
//   shrunk   only its name is left, in a strip at the edge
//   closed   gone, until it is opened from the View menu or with its key
//
// It always keeps its place, also while it floats, is shrunk or is closed, so
// there is always somewhere for it to go back to.
//
// The rest is in the files beside this one:
//
//   arrange.rs  how big everything is in a window of a given size
//   moving.rs   dragging a panel, where it can be dropped, moving the gaps
//   saved.rs    the layout as it is kept in the user's preferences
//
// UNITS: sizes are kept in the UI kit's units, which are pixels of the agreed
// pictures. They stay right when the interface scale changes, and so does a
// layout that was saved. Everything asked from outside (`rect`, `panel_at`) is
// in the editor's older points, which the start screen and the drawing of the
// map still use. `unit` is how many points one kit unit is.

use super::pages::PageId;
use super::ui::UiRect;
pub use super::ui::{DockSide, PanelId};
use bristlebit_sim::math::Rect;

mod arrange;
mod moving;
mod saved;
pub use arrange::{Gap, Sizes, EDGE};
pub use moving::DropBox;
pub use saved::{SavedLayout, SavedPanel};

/// One of the five places around the work area.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Place {
    LeftTop,
    LeftBottom,
    RightTop,
    RightBottom,
    Bottom,
}

impl Place {
    pub const ALL: [Place; 5] =
        [Place::LeftTop, Place::LeftBottom, Place::RightTop, Place::RightBottom, Place::Bottom];

    pub fn side(self) -> DockSide {
        match self {
            Place::LeftTop | Place::LeftBottom => DockSide::Left,
            Place::RightTop | Place::RightBottom => DockSide::Right,
            Place::Bottom => DockSide::Bottom,
        }
    }
    /// The other place on the same side.
    pub fn neighbour(self) -> Option<Place> {
        match self {
            Place::LeftTop => Some(Place::LeftBottom),
            Place::LeftBottom => Some(Place::LeftTop),
            Place::RightTop => Some(Place::RightBottom),
            Place::RightBottom => Some(Place::RightTop),
            Place::Bottom => None,
        }
    }
    pub fn is_lower(self) -> bool {
        matches!(self, Place::LeftBottom | Place::RightBottom)
    }
}

#[derive(Clone, Debug)]
pub struct Panel {
    pub id: PanelId,
    pub title: &'static str,
    /// Where it is docked, or goes back to.
    pub place: Place,
    pub open: bool,
    pub floats: bool,
    pub shrunk: bool,
    /// Where it floats, and how big it is while it is dragged. In kit units.
    float_at: Rect,
    /// Which floating panel lies on top.
    z: usize,
    /// Where it is on the screen, title included, and what is left below the
    /// title. In points, as of the last `apply_layout`.
    pub rect: UiRect,
    content: UiRect,
}

impl Panel {
    fn new(id: PanelId, title: &'static str, place: Place, float_size: (f32, f32)) -> Self {
        let nowhere = UiRect::new(0.0, 0.0, 0.0, 0.0);
        Panel {
            id,
            title,
            place,
            open: true,
            floats: false,
            shrunk: false,
            float_at: Rect::new(400.0, 160.0, float_size.0, float_size.1),
            z: 0,
            rect: nowhere,
            content: nowhere,
        }
    }

    /// The part below the title, in points. For the map: below the level tabs and
    /// the tools.
    pub fn content_rect(&self) -> UiRect {
        self.content
    }
    pub fn contains(&self, px: f32, py: f32) -> bool {
        self.rect.contains(px, py)
    }
    fn is_docked(&self) -> bool {
        self.open && !self.floats && !self.shrunk
    }
}

#[derive(Clone)]
pub struct PanelManager {
    /// Each page has its own panels and its own layout.
    page: PageId,
    /// The work area first (`Viewport`: on the map page, the map), then the panels. Tabs stand in this order.
    panels: Vec<Panel>,
    /// The panel in front in each place, by `Place as usize`. It may name one
    /// that has left: `front` only believes it if it is still there.
    fronts: [Option<PanelId>; 5],
    sizes: Sizes,
    /// Closed panels, the last one closed at the end.
    closed: Vec<PanelId>,
    next_z: usize,
    arranged: arrange::Arranged,
    moving: moving::Moving,
    /// The window's size in points, and how many points one kit unit is.
    screen_size_pt: (f32, f32),
    unit: f32,
    /// Something changed that belongs in the saved layout.
    changed: bool,
}

impl Default for PanelManager {
    fn default() -> Self {
        Self::new()
    }
}

impl PanelManager {
    /// The map page, as in docs/ui/01-map.png.
    pub fn new() -> Self {
        Self::for_page(PageId::Map)
    }

    /// The standard layout of a page. Nothing has a size until `apply_layout` is
    /// told how big the window is.
    pub fn for_page(page: PageId) -> Self {
        let mut work = Panel::new(PanelId::Viewport, "Map", Place::Bottom, (0.0, 0.0));
        work.floats = true; // in none of the five places
        let mut panels = vec![work];
        for &(id, title, place) in page.panels() {
            // How big it is when it floats: about as big as it is docked.
            let size = match id {
                PanelId::Viewport => continue,
                _ if place == Place::Bottom => (480.0, 240.0),
                PanelId::Hierarchy => (272.0, 320.0),
                PanelId::Palette => (272.0, 420.0),
                PanelId::Inspector => (344.0, 520.0),
                PanelId::FileBrowser | PanelId::Console => (480.0, 240.0),
            };
            panels.push(Panel::new(id, title, place, size));
        }
        PanelManager {
            page,
            panels,
            fronts: [None; 5],
            sizes: Sizes {
                left_split: page.left_split(),
                bottom: page.bottom_high(),
                ..Sizes::default()
            },
            closed: Vec::new(),
            next_z: 1,
            arranged: Default::default(),
            moving: Default::default(),
            screen_size_pt: (0.0, 0.0),
            unit: 1.0,
            changed: false,
        }
    }

    /// Back to the standard layout.
    pub fn reset(&mut self) {
        let (size, unit) = (self.screen_size_pt, self.unit);
        *self = Self::for_page(self.page);
        (self.screen_size_pt, self.unit) = (size, unit);
        self.changed = true;
    }

    /// Whether the layout changed since this was last asked. Not while
    /// something is still being dragged: only the end result counts.
    pub fn take_changed(&mut self) -> bool {
        !self.is_moving() && std::mem::take(&mut self.changed)
    }

    // ── Asking ─────────────────────────────────────────────────────────────

    fn idx(&self, id: PanelId) -> usize {
        self.panels
            .iter()
            .position(|p| p.id == id)
            .unwrap_or_else(|| panic!("PanelManager: unknown PanelId: {id:?}"))
    }
    /// Whether this page has such a panel at all, open or closed.
    pub fn has(&self, id: PanelId) -> bool {
        id != PanelId::Viewport && self.panels.iter().any(|p| p.id == id)
    }
    pub fn get(&self, id: PanelId) -> &Panel {
        &self.panels[self.idx(id)]
    }
    fn get_mut(&mut self, id: PanelId) -> &mut Panel {
        let i = self.idx(id);
        &mut self.panels[i]
    }
    /// The work area, which fills what the panels leave: on its page, the map.
    pub fn viewport(&self) -> &Panel {
        &self.panels[0]
    }
    pub fn screen_size_pt(&self) -> (f32, f32) {
        self.screen_size_pt
    }
    /// How many points one kit unit is.
    pub fn unit(&self) -> f32 {
        self.unit
    }

    /// Every panel, without the map.
    pub fn all(&self) -> impl Iterator<Item = &Panel> {
        self.panels.iter().skip(1)
    }

    /// The panels in a place, in the order of their tabs.
    pub fn tabs(&self, place: Place) -> Vec<PanelId> {
        self.all().filter(|p| p.is_docked() && p.place == place).map(|p| p.id).collect()
    }
    /// The panel the user sees in a place. When the one that was in front has
    /// left, it is the first that is still there.
    pub fn front(&self, place: Place) -> Option<PanelId> {
        let tabs = self.tabs(place);
        self.fronts[place as usize].filter(|id| tabs.contains(id)).or(tabs.first().copied())
    }
    /// The panels shrunk to an edge.
    pub fn shrunk_at(&self, side: DockSide) -> Vec<PanelId> {
        self.all().filter(|p| p.open && p.shrunk && p.place.side() == side).map(|p| p.id).collect()
    }

    /// The panels on the screen, back to front: the map, the docked ones, and
    /// the floating ones on top. Not those behind another tab.
    pub fn in_draw_order(&self) -> Vec<PanelId> {
        let mut order = vec![PanelId::Viewport];
        order.extend(Place::ALL.into_iter().filter_map(|place| self.front(place)));
        let mut floating: Vec<&Panel> =
            self.all().filter(|p| p.open && p.floats && !p.shrunk).collect();
        floating.sort_by_key(|p| p.z);
        order.extend(floating.into_iter().map(|p| p.id));
        order
    }
    /// Whether `id` is on the screen: open, not shrunk, and not behind another
    /// tab.
    pub fn is_drawn(&self, id: PanelId) -> bool {
        self.in_draw_order().contains(&id)
    }

    /// The panel the user sees at `(px, py)`. The one answer to "which panel is
    /// here" for clicks, the wheel and drops: a panel behind another tab must
    /// never be given anything meant for the one in front (R157).
    pub fn panel_at(&self, px: f32, py: f32) -> Option<PanelId> {
        self.in_draw_order().into_iter().rev().find(|&id| self.get(id).contains(px, py))
    }
    /// Whether a panel other than the map is at `(px, py)`.
    pub fn is_point_on_panel(&self, px: f32, py: f32) -> bool {
        self.panel_at(px, py).is_some_and(|id| id != PanelId::Viewport)
    }

    // ── Opening and closing ────────────────────────────────────────────────

    /// Opens a panel where the user can see it: in front of the other tabs, on
    /// top of other floating panels, and no longer shrunk.
    pub fn show(&mut self, id: PanelId) {
        if !self.has(id) {
            return;
        }
        let p = self.get_mut(id);
        (p.open, p.shrunk) = (true, false);
        let place = p.place;
        if !p.floats {
            self.fronts[place as usize] = Some(id);
        }
        self.closed.retain(|c| *c != id);
        self.bring_to_front(id);
        self.changed = true;
    }

    pub fn hide(&mut self, id: PanelId) {
        if !self.has(id) || !self.get(id).open {
            return;
        }
        let p = self.get_mut(id);
        (p.open, p.shrunk) = (false, false);
        self.closed.push(id);
        self.stop_moving(id);
        self.changed = true;
    }

    /// For a panel's key and its line in the View menu. A panel behind another
    /// tab, or shrunk, comes to the front first: closing something nobody can
    /// see would look as if the key did nothing.
    pub fn toggle(&mut self, id: PanelId) {
        if self.is_drawn(id) {
            self.hide(id);
        } else {
            self.show(id);
        }
    }

    /// Closes the other tabs in the same place.
    pub fn hide_others(&mut self, id: PanelId) {
        for other in self.tabs(self.get(id).place) {
            if other != id {
                self.hide(other);
            }
        }
    }

    /// Whether there is a closed panel to bring back.
    pub fn can_reopen(&self) -> bool {
        !self.closed.is_empty()
    }
    /// Opens the panel that was closed last.
    pub fn reopen_closed(&mut self) {
        if let Some(id) = self.closed.last().copied() {
            self.show(id);
        }
    }

    /// Leaves only the panel's name, at the edge of its side.
    pub fn shrink(&mut self, id: PanelId) {
        if !self.has(id) || !self.get(id).open {
            return;
        }
        self.get_mut(id).shrunk = true;
        self.stop_moving(id);
        self.changed = true;
    }

    pub fn bring_to_front(&mut self, id: PanelId) {
        let z = self.next_z;
        self.next_z += 1;
        self.get_mut(id).z = z;
    }
}

#[cfg(test)]
mod tests;
