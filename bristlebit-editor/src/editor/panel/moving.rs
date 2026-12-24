// editor/panel/moving.rs — dragging a panel by its title or tab, the places it
// can be dropped in, and dragging the gaps between panels.
//
// The panel stays where it is until it is let go. What follows the mouse is a
// copy, and boxes show where it can land (docs/ui/30-moving-panels.png). So
// Escape has nothing to undo, and the boxes do not move away from the mouse.
//
// The boxes, for the panel that is dragged:
//
//   a side with nothing else   one box: the side
//   a side with one place used above it, as a tab with it, or under it
//   a side with both used      as a tab with either
//   the bottom                 the bottom, as a tab if something is there
//
// Let go anywhere else, the panel floats where it is.

use super::arrange::{between, Gap};
use super::{DockSide, PanelId, PanelManager, Place};
use crate::editor::ui::UiRect;
use bristlebit::kit::style::{BAR, GAP, PAD};
use bristlebit_sim::math::Rect;

/// How far the mouse has to go before a press on a title is a drag. A click on a
/// tab, or a double click, must not move it.
const DRAG_FROM: f32 = 6.0;
/// The least a floating panel can be made.
const LEAST: (f32, f32) = (160.0, 100.0);

/// What the mouse is moving. All in kit units.
#[derive(Clone, Copy, Default)]
pub(super) enum Moving {
    #[default]
    Nothing,
    /// Pressed on a title, and not far enough yet to be a drag.
    Pressed {
        id: PanelId,
        from: (f32, f32),
        grab: (f32, f32),
    },
    /// `at` is the copy that follows the mouse.
    Panel {
        id: PanelId,
        grab: (f32, f32),
        at: Rect,
        mouse: (f32, f32),
    },
    Gap {
        gap: Gap,
        from: (f32, f32),
        size: f32,
    },
    /// The lower right corner of a floating panel.
    Corner {
        id: PanelId,
        from: (f32, f32),
        size: (f32, f32),
    },
}

/// A place where the dragged panel can be dropped.
#[derive(Clone, Debug)]
pub struct DropBox {
    pub place: Place,
    /// The panels in that place go to the other one on their side first: the
    /// new one comes above or under them.
    makes_room: bool,
    /// Where it is drawn, in kit units.
    pub area: Rect,
    /// Letting go here counts as well.
    also: Option<Rect>,
    /// Whether it lies over the map, and not over a panel.
    pub over_map: bool,
    /// What it says, in parts that can each start a new line.
    pub says: Vec<String>,
}

impl DropBox {
    fn has(&self, (x, y): (f32, f32)) -> bool {
        let inside = |r: Rect| x >= r.x && x < r.x + r.w && y >= r.y && y < r.y + r.h;
        inside(self.area) || self.also.is_some_and(inside)
    }
}

/// `r`, a little smaller, so that two boxes beside each other can be told apart.
fn inset(r: Rect) -> Rect {
    let by = GAP.min(r.w / 4.0).min(r.h / 4.0);
    Rect::new(r.x + by, r.y + by, r.w - 2.0 * by, r.h - 2.0 * by)
}
/// The part of `r` from `from` to `to`, going down, both from 0 to 1.
fn part(r: Rect, from: f32, to: f32) -> Rect {
    inset(Rect::new(r.x, r.y + r.h * from, r.w, r.h * (to - from)))
}

impl PanelManager {
    fn to_units(&self, (px, py): (f32, f32)) -> (f32, f32) {
        (px / self.unit, py / self.unit)
    }

    // ── What the mouse does ────────────────────────────────────────────────

    /// The mouse was pressed on a panel's title or tab, at this point.
    pub fn press_title(&mut self, id: PanelId, mouse_pt: (f32, f32)) {
        if id == PanelId::Viewport {
            return;
        }
        let (x, y) = self.to_units(mouse_pt);
        let p = self.get(id);
        let (rect, float) = (p.rect, p.float_at);
        let (left, top) = self.to_units((rect.x, rect.y));
        // The copy may be narrower than the panel. It must still be under the
        // mouse.
        let across = if rect.w > 0.0 { (x - left) * self.unit / rect.w } else { 0.5 };
        let grab = (between(across * float.w, PAD, float.w - PAD), between(y - top, 0.0, BAR));
        self.moving = Moving::Pressed { id, from: (x, y), grab };
    }
    pub fn press_gap(&mut self, gap: Gap, mouse_pt: (f32, f32)) {
        let size = self.gap_size(gap);
        self.moving = Moving::Gap { gap, from: self.to_units(mouse_pt), size };
    }
    pub fn press_corner(&mut self, id: PanelId, mouse_pt: (f32, f32)) {
        let at = self.get(id).float_at;
        self.moving = Moving::Corner { id, from: self.to_units(mouse_pt), size: (at.w, at.h) };
    }

    /// The mouse is still down, and is here now.
    pub fn move_to(&mut self, mouse_pt: (f32, f32)) {
        let (x, y) = self.to_units(mouse_pt);
        match self.moving {
            Moving::Nothing => {}
            Moving::Pressed { id, from, grab } => {
                if (x - from.0).hypot(y - from.1) >= DRAG_FROM {
                    let at = self.copy_at(id, (x, y), grab);
                    self.moving = Moving::Panel { id, grab, at, mouse: (x, y) };
                }
            }
            Moving::Panel { id, grab, .. } => {
                let at = self.copy_at(id, (x, y), grab);
                self.moving = Moving::Panel { id, grab, at, mouse: (x, y) };
            }
            Moving::Gap { gap, from, size } => {
                self.set_gap(gap, size, (x - from.0, y - from.1));
                self.changed = true;
            }
            Moving::Corner { id, from, size } => {
                let at = &mut self.get_mut(id).float_at;
                at.w = (size.0 + x - from.0).max(LEAST.0);
                at.h = (size.1 + y - from.1).max(LEAST.1);
                self.changed = true;
            }
        }
    }

    /// Where the copy is while the mouse is at `mouse`: always with its title
    /// inside the window.
    fn copy_at(&self, id: PanelId, mouse: (f32, f32), grab: (f32, f32)) -> Rect {
        let size = self.get(id).float_at;
        let (w, h) = self.to_units(self.screen_size_pt);
        Rect::new(
            between(mouse.0 - grab.0, 0.0, w - size.w),
            between(mouse.1 - grab.1, self.arranged.map.y, h - BAR),
            size.w,
            size.h,
        )
    }

    /// The mouse was let go.
    pub fn let_go(&mut self) {
        if let Moving::Panel { id, at, .. } = self.moving {
            match self.drop_box_here() {
                Some(to) => self.drop_in(id, &to),
                None => self.float_at(id, at),
            }
        }
        self.moving = Moving::Nothing;
    }

    /// Escape: the panel stays where it was.
    pub fn cancel_drag(&mut self) {
        self.moving = Moving::Nothing;
    }
    pub(super) fn stop_moving(&mut self, moved: PanelId) {
        if self.dragged() == Some(moved)
            || matches!(self.moving, Moving::Corner { id, .. } if id == moved)
        {
            self.moving = Moving::Nothing;
        }
    }

    pub fn is_moving(&self) -> bool {
        !matches!(self.moving, Moving::Nothing)
    }
    /// The panel that is being dragged.
    pub fn dragged(&self) -> Option<PanelId> {
        match self.moving {
            Moving::Panel { id, .. } => Some(id),
            _ => None,
        }
    }
    /// The copy that follows the mouse, in points.
    pub fn dragged_copy(&self) -> Option<UiRect> {
        match self.moving {
            Moving::Panel { at, .. } => Some(self.to_points(at)),
            _ => None,
        }
    }
    /// The gap that is being dragged.
    pub fn moving_gap(&self) -> Option<Gap> {
        match self.moving {
            Moving::Gap { gap, .. } => Some(gap),
            _ => None,
        }
    }

    // ── Where it can go ────────────────────────────────────────────────────

    /// The boxes for the panel that is being dragged.
    pub fn drop_boxes(&self) -> Vec<DropBox> {
        let Some(id) = self.dragged() else { return Vec::new() };
        let mut boxes = Vec::new();
        self.side_boxes(id, [Place::LeftTop, Place::LeftBottom], "left side", &mut boxes);
        self.side_boxes(id, [Place::RightTop, Place::RightBottom], "right side", &mut boxes);
        self.bottom_box(id, &mut boxes);
        boxes
    }
    /// The box the mouse is on.
    pub fn drop_box_here(&self) -> Option<DropBox> {
        let Moving::Panel { mouse, .. } = self.moving else { return None };
        self.drop_boxes().into_iter().find(|b| b.has(mouse))
    }

    /// The panel in front in a place, not counting the one that is dragged.
    fn other_front(&self, place: Place, dragged: PanelId) -> Option<&'static str> {
        let front = self.front(place).filter(|f| *f != dragged);
        let other = front.or_else(|| self.tabs(place).into_iter().find(|t| *t != dragged));
        other.map(|id| self.get(id).title)
    }

    fn side_boxes(
        &self,
        id: PanelId,
        [upper, lower]: [Place; 2],
        side: &str,
        boxes: &mut Vec<DropBox>,
    ) {
        let rect_of = |place: Place| self.arranged.places[place as usize];
        let mut add = |place, makes_room, area, how: Vec<String>| {
            let mut says = vec!["Drop here:".to_string()];
            says.push(if how.is_empty() { side.to_string() } else { format!("{side},") });
            says.extend(how);
            let over_map = rect_of(upper).or(rect_of(lower)).is_none();
            boxes.push(DropBox { place, makes_room, area, also: None, over_map, says });
        };
        let tab = |with: &str| vec!["as a tab".to_string(), format!("with the {with}")];
        match (self.other_front(upper, id), self.other_front(lower, id)) {
            (None, None) => {
                // Its own column, if that is where it is. Else a box over the
                // map, near the edge.
                let own = rect_of(upper).or(rect_of(lower));
                let area = own.map(inset).unwrap_or_else(|| {
                    let map = self.arranged.map;
                    let w = 190.0_f32.min(map.w / 3.0);
                    let h = between(map.h - 200.0, 40.0, 250.0);
                    let x = if upper.side() == DockSide::Left {
                        map.x + 12.0
                    } else {
                        map.x + map.w - 12.0 - w
                    };
                    Rect::new(x, map.y + between(map.h - h - 120.0, 8.0, 80.0), w, h)
                });
                add(upper, false, area, Vec::new());
            }
            (Some(a), Some(b)) => {
                for (place, with) in [(upper, a), (lower, b)] {
                    if let Some(rect) = rect_of(place) {
                        add(place, false, inset(rect), tab(with));
                    }
                }
            }
            (a, b) => {
                let used = if a.is_some() { upper } else { lower };
                let free = if a.is_some() { lower } else { upper };
                let (Some(name), Some(rect)) = (a.or(b), rect_of(used)) else { return };
                let beside = |place: Place| {
                    vec![format!("{} the {name}", if place.is_lower() { "under" } else { "above" })]
                };
                if let Some(own) = rect_of(free) {
                    // The other half is its own, so it is shown as it is.
                    add(free, false, inset(own), beside(free));
                    add(used, false, inset(rect), tab(name));
                } else {
                    add(upper, used == upper, part(rect, 0.0, 0.25), beside(upper));
                    add(used, false, part(rect, 0.25, 0.5), tab(name));
                    add(lower, used == lower, part(rect, 0.5, 1.0), beside(lower));
                }
            }
        }
    }

    fn bottom_box(&self, id: PanelId, boxes: &mut Vec<DropBox>) {
        let here = self.arranged.places[Place::Bottom as usize];
        let shared = self.other_front(Place::Bottom, id).is_some();
        let map = self.arranged.map;
        let (w, h) = (430.0_f32.min(map.w - 24.0), 92.0_f32.min(map.h / 4.0));
        // Over the map, as in the picture. Its own place if it is alone there.
        let own = here.filter(|_| !shared);
        let area = match own {
            Some(own) => inset(own),
            None => Rect::new(map.x + (map.w - w) / 2.0, map.y + map.h - h - 16.0, w, h),
        };
        let mut says = vec!["Drop here:".to_string()];
        says.push(if shared { "bottom,".into() } else { "bottom".to_string() });
        says.extend(shared.then(|| "as a tab".to_string()));
        boxes.push(DropBox {
            place: Place::Bottom,
            makes_room: false,
            area,
            also: here,
            over_map: own.is_none(),
            says,
        });
    }

    // ── Putting it there ───────────────────────────────────────────────────

    fn drop_in(&mut self, id: PanelId, to: &DropBox) {
        if to.makes_room {
            self.swap_side(to.place, id);
        }
        self.dock(id, to.place);
    }

    /// Puts a panel in a place, as the last tab and in front (R158).
    fn dock(&mut self, id: PanelId, place: Place) {
        let mut p = self.panels.remove(self.idx(id));
        (p.place, p.floats) = (place, false);
        self.panels.push(p);
        self.show(id);
    }

    /// Everything on a side changes between above and under, except `not`.
    fn swap_side(&mut self, place: Place, not: PanelId) {
        let Some(other) = place.neighbour() else { return };
        for p in self.panels.iter_mut().skip(1).filter(|p| p.id != not) {
            if p.place == place {
                p.place = other;
            } else if p.place == other {
                p.place = place;
            }
        }
        self.fronts.swap(place as usize, other as usize);
    }

    fn float_at(&mut self, id: PanelId, at: Rect) {
        let p = self.get_mut(id);
        (p.floats, p.float_at) = (true, at);
        self.show(id);
    }

    /// For the right-click menu: lets a docked panel float, near where it was.
    pub fn float(&mut self, id: PanelId) {
        if id == PanelId::Viewport || self.get(id).floats && !self.get(id).shrunk {
            return;
        }
        let size = self.get(id).float_at;
        let map = self.arranged.map;
        let at = Rect::new(map.x + 40.0, map.y + 40.0, size.w, size.h);
        self.float_at(id, at);
    }

    /// For the right-click menu: a place of its own on that side if there is
    /// one, else a tab.
    pub fn move_to_side(&mut self, id: PanelId, side: DockSide) {
        let (upper, lower) = match side {
            DockSide::Left => (Place::LeftTop, Place::LeftBottom),
            DockSide::Right => (Place::RightTop, Place::RightBottom),
            DockSide::Bottom => (Place::Bottom, Place::Bottom),
        };
        let free = |place| self.other_front(place, id).is_none();
        self.dock(id, if free(upper) { upper } else { lower });
    }
}
