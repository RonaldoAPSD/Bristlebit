// editor/panel/arrange.rs — how big everything is in a window of a given size.
//
// The sizes and gaps are measured in docs/ui/01-map.png and 30-moving-panels.
// Going from the edge of the window inwards, each side has a strip with the
// names of shrunk panels, if any, and then its column. What the columns and the
// bottom leave is the map's.

use super::{DockSide, PanelId, PanelManager, Place};
use crate::editor::ui::{ChromeMetrics, UiRect};
use bristlebit::kit::style::{BAR, GAP};
use bristlebit_sim::math::Rect;

/// How wide the strip of shrunk panels is on the left and right.
pub const EDGE: f32 = 34.0;
/// The least a panel is given, and the least the map keeps.
const LEAST_W: f32 = 120.0;
const LEAST_H: f32 = 84.0;
const MAP_W: f32 = 200.0;
const MAP_H: f32 = 120.0;

/// The sizes the user can change, in kit units.
#[derive(Clone, Copy, PartialEq, Debug)]
pub struct Sizes {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    /// How much of a side its upper panel gets, from 0 to 1.
    pub left_split: f32,
    pub right_split: f32,
}

impl Default for Sizes {
    fn default() -> Self {
        Sizes {
            left: 272.0,
            right: 344.0,
            // 176 in the picture. The Files panel still has its old rows, which
            // are higher, and would show only two of them (until step 1-16).
            bottom: 240.0,
            left_split: 0.415,
            right_split: 0.5,
        }
    }
}

/// A gap between two areas. Dragging it makes one bigger and the other smaller.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Gap {
    Left,
    Right,
    Bottom,
    LeftSplit,
    RightSplit,
}

/// Where everything went, in kit units, as of the last `apply_layout`.
#[derive(Clone)]
pub(super) struct Arranged {
    pub map: Rect,
    pub left: Rect,
    pub right: Rect,
    /// Of each place with a panel in it, by `Place as usize`.
    pub places: [Option<Rect>; 5],
    pub gaps: Vec<(Gap, Rect)>,
    pub strips: Vec<(DockSide, Rect)>,
}

impl Default for Arranged {
    fn default() -> Self {
        let nowhere = Rect::new(0.0, 0.0, 0.0, 0.0);
        Arranged {
            map: nowhere,
            left: nowhere,
            right: nowhere,
            places: [None; 5],
            gaps: Vec::new(),
            strips: Vec::new(),
        }
    }
}

/// `value` between two limits. The upper one wins when a tiny window leaves no
/// room between them, where `f32::clamp` would panic.
pub(super) fn between(value: f32, least: f32, most: f32) -> f32 {
    value.max(least).min(most).max(0.0)
}

impl PanelManager {
    /// Works out every rect for a window of this many points. `unit` is how many
    /// points one kit unit is. Called every frame before drawing.
    pub fn apply_layout(
        &mut self,
        screen_w: f32,
        screen_h: f32,
        metrics: &ChromeMetrics,
        unit: f32,
    ) {
        self.screen_size_pt = (screen_w, screen_h);
        self.unit = unit;
        // Between the menu bar and the status bar, which are still in points.
        let top = (metrics.chrome_top() / unit).round() + GAP;
        let bottom = (metrics.chrome_bottom(screen_h) / unit).round() - GAP;
        let area = Rect::new(
            GAP,
            top,
            (screen_w / unit - 2.0 * GAP).round().max(0.0),
            (bottom - top).max(0.0),
        );
        self.arranged = self.arrange(area);

        for i in 0..self.panels.len() {
            let p = &self.panels[i];
            let rect = if p.id == PanelId::Viewport {
                self.arranged.map
            } else if p.floats {
                // A window that got smaller must not leave its title outside:
                // that is what it is dragged back by.
                let (w, h) = (p.float_at.w.min(area.w), p.float_at.h.min(area.h));
                let x = between(p.float_at.x, area.x, area.x + area.w - w);
                let y = between(p.float_at.y, area.y, area.y + area.h - h);
                Rect::new(x, y, w, h)
            } else {
                match self.arranged.places[p.place as usize] {
                    Some(rect) => rect,
                    None => continue,
                }
            };
            let title = if p.id == PanelId::Viewport { 0.0 } else { BAR.min(rect.h) };
            let content = Rect::new(rect.x, rect.y + title, rect.w, rect.h - title);
            let (rect, content) = (self.to_points(rect), self.to_points(content));
            let p = &mut self.panels[i];
            (p.rect, p.content) = (rect, content);
        }
    }

    fn arrange(&self, area: Rect) -> Arranged {
        let mut out = Arranged::default();
        let used = |place: Place| self.front(place).is_some();
        let (mut x, mut right_edge) = (area.x, area.x + area.w);

        // The strips of shrunk panels.
        if !self.shrunk_at(DockSide::Left).is_empty() {
            out.strips.push((DockSide::Left, Rect::new(x, area.y, EDGE, area.h)));
            x += EDGE + GAP;
        }
        if !self.shrunk_at(DockSide::Right).is_empty() {
            right_edge -= EDGE;
            out.strips.push((DockSide::Right, Rect::new(right_edge, area.y, EDGE, area.h)));
            right_edge -= GAP;
        }

        // The columns. When the window is too narrow for both, each gives up its
        // share, but what the user chose is kept for a wider one.
        let left = used(Place::LeftTop) || used(Place::LeftBottom);
        let right = used(Place::RightTop) || used(Place::RightBottom);
        let mut left_w = if left { self.sizes.left.max(LEAST_W) } else { 0.0 };
        let mut right_w = if right { self.sizes.right.max(LEAST_W) } else { 0.0 };
        let gaps = GAP * (left as u8 + right as u8) as f32;
        let room = (right_edge - x - gaps - MAP_W).max(0.0);
        if left_w + right_w > room {
            let part = room / (left_w + right_w);
            (left_w, right_w) = ((left_w * part).floor(), (right_w * part).floor());
        }
        if left {
            out.left = Rect::new(x, area.y, left_w, area.h);
            out.gaps.push((Gap::Left, Rect::new(x + left_w, area.y, GAP, area.h)));
            x += left_w + GAP;
        }
        if right {
            right_edge -= right_w;
            out.right = Rect::new(right_edge, area.y, right_w, area.h);
            right_edge -= GAP;
            out.gaps.push((Gap::Right, Rect::new(right_edge, area.y, GAP, area.h)));
        }
        let columns = [
            (left, out.left, Place::LeftTop, Place::LeftBottom, self.sizes.left_split),
            (right, out.right, Place::RightTop, Place::RightBottom, self.sizes.right_split),
        ];
        for (there, column, upper, lower, split) in columns {
            if !there {
                continue;
            }
            if used(upper) && used(lower) {
                let both = (column.h - GAP).max(0.0);
                let first = between((both * split).round(), LEAST_H, both - LEAST_H);
                let gap = Rect::new(column.x, column.y + first, column.w, GAP);
                let which = if upper == Place::LeftTop { Gap::LeftSplit } else { Gap::RightSplit };
                out.gaps.push((which, gap));
                out.places[upper as usize] = Some(Rect::new(column.x, column.y, column.w, first));
                out.places[lower as usize] =
                    Some(Rect::new(column.x, gap.y + GAP, column.w, (both - first).max(0.0)));
            } else {
                let only = if used(upper) { upper } else { lower };
                out.places[only as usize] = Some(column);
            }
        }

        // The bottom, between the columns.
        let w = (right_edge - x).max(0.0);
        let mut floor = area.y + area.h;
        if !self.shrunk_at(DockSide::Bottom).is_empty() {
            floor -= BAR;
            out.strips.push((DockSide::Bottom, Rect::new(x, floor, w, BAR)));
            floor -= GAP;
        }
        if used(Place::Bottom) {
            let h = between(self.sizes.bottom, LEAST_H, floor - area.y - GAP - MAP_H);
            floor -= h;
            out.places[Place::Bottom as usize] = Some(Rect::new(x, floor, w, h));
            floor -= GAP;
            out.gaps.push((Gap::Bottom, Rect::new(x, floor, w, GAP)));
        }
        out.map = Rect::new(x, area.y, w, (floor - area.y).max(0.0));
        out
    }

    pub(super) fn to_points(&self, r: Rect) -> UiRect {
        let k = self.unit;
        UiRect::new(r.x * k, r.y * k, r.w * k, r.h * k)
    }

    /// The gaps that can be dragged, in kit units.
    pub fn gaps(&self) -> &[(Gap, Rect)] {
        &self.arranged.gaps
    }
    /// The strips with the names of shrunk panels, in kit units.
    pub fn strips(&self) -> &[(DockSide, Rect)] {
        &self.arranged.strips
    }

    /// A gap being dragged: it was at `size` and the mouse went `by` since.
    pub(super) fn set_gap(&mut self, gap: Gap, size: f32, by: (f32, f32)) {
        let a = &self.arranged;
        let map = a.map;
        // No bigger than what the map can give, or the gap would stop following
        // the mouse and then jump when it is dragged back.
        let wide = |column: Rect| between(column.w + map.w - MAP_W, LEAST_W, f32::MAX);
        let part = |column: Rect| {
            let both = (column.h - GAP).max(1.0);
            between((size + by.1) / both, LEAST_H / both, 1.0 - LEAST_H / both)
        };
        match gap {
            Gap::Left => self.sizes.left = between(size + by.0, LEAST_W, wide(a.left)),
            Gap::Right => self.sizes.right = between(size - by.0, LEAST_W, wide(a.right)),
            Gap::Bottom => {
                let now = a.places[Place::Bottom as usize].map_or(0.0, |r| r.h);
                let most = between(now + map.h - MAP_H, LEAST_H, f32::MAX);
                self.sizes.bottom = between(size - by.1, LEAST_H, most);
            }
            Gap::LeftSplit => self.sizes.left_split = part(a.left),
            Gap::RightSplit => self.sizes.right_split = part(a.right),
        }
    }

    /// What a gap decides, as it is on the screen now.
    pub(super) fn gap_size(&self, gap: Gap) -> f32 {
        let a = &self.arranged;
        let high = |place: Place| a.places[place as usize].map_or(0.0, |r| r.h);
        match gap {
            Gap::Left => a.left.w,
            Gap::Right => a.right.w,
            Gap::Bottom => high(Place::Bottom),
            Gap::LeftSplit => high(Place::LeftTop),
            Gap::RightSplit => high(Place::RightTop),
        }
    }
}
