// editor/panel/saved.rs — the layout as it is kept in the user's preferences.
//
// Panels and places are written as words and not as Rust values, so that a file
// from a newer Bristlebit, with a panel this one does not have, still loads. A
// word that is not known is skipped, a number that makes no sense is replaced
// by the standard one, and a panel the file does not name goes where it is in
// the standard layout. So any file gives a layout that works.

use super::{PanelId, PanelManager, Place, Sizes};
use bristlebit_sim::math::Rect;
use serde::{Deserialize, Serialize};

/// Sizes and positions, in kit units.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedLayout {
    pub left: f32,
    pub right: f32,
    pub bottom: f32,
    pub left_split: f32,
    pub right_split: f32,
    /// In the order of their tabs.
    pub panels: Vec<SavedPanel>,
}

#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SavedPanel {
    pub name: String,
    pub place: String,
    pub open: bool,
    /// In front of the other tabs.
    pub front: bool,
    pub floats: bool,
    pub shrunk: bool,
    /// Where it floats: left, top, width, height.
    pub at: (f32, f32, f32, f32),
}

const PLACES: [(Place, &str); 5] = [
    (Place::LeftTop, "left top"),
    (Place::LeftBottom, "left bottom"),
    (Place::RightTop, "right top"),
    (Place::RightBottom, "right bottom"),
    (Place::Bottom, "bottom"),
];

fn name_of(id: PanelId) -> &'static str {
    match id {
        PanelId::Viewport => "map",
        PanelId::Hierarchy => "hierarchy",
        PanelId::Palette => "palette",
        PanelId::Inspector => "inspector",
        PanelId::Console => "console",
        PanelId::FileBrowser => "files",
    }
}

/// `value` if it is a size a panel could have.
fn size_or(value: f32, standard: f32) -> f32 {
    if value.is_finite() && (1.0..=10_000.0).contains(&value) {
        value
    } else {
        standard
    }
}
/// The same for a position, which can be 0.
fn at_or(value: f32, standard: f32) -> f32 {
    if value == 0.0 {
        0.0
    } else {
        size_or(value, standard)
    }
}
fn part_or(value: f32, standard: f32) -> f32 {
    if value.is_finite() && value > 0.0 && value < 1.0 {
        value
    } else {
        standard
    }
}

impl PanelManager {
    pub fn saved(&self) -> SavedLayout {
        let s = self.sizes;
        SavedLayout {
            left: s.left,
            right: s.right,
            bottom: s.bottom,
            left_split: s.left_split,
            right_split: s.right_split,
            panels: self
                .all()
                .map(|p| SavedPanel {
                    name: name_of(p.id).to_string(),
                    place: PLACES[p.place as usize].1.to_string(),
                    open: p.open,
                    front: self.front(p.place) == Some(p.id),
                    floats: p.floats,
                    shrunk: p.shrunk,
                    at: (p.float_at.x, p.float_at.y, p.float_at.w, p.float_at.h),
                })
                .collect(),
        }
    }

    /// Takes over a saved layout. See this file's header for one that is
    /// damaged.
    pub fn restore(&mut self, saved: &SavedLayout) {
        self.reset();
        self.changed = false;
        let d = Sizes::default();
        self.sizes = Sizes {
            left: size_or(saved.left, d.left),
            right: size_or(saved.right, d.right),
            bottom: size_or(saved.bottom, d.bottom),
            left_split: part_or(saved.left_split, d.left_split),
            right_split: part_or(saved.right_split, d.right_split),
        };
        let mut done: Vec<PanelId> = Vec::new();
        for s in &saved.panels {
            let known = self.all().map(|p| p.id).find(|id| name_of(*id) == s.name);
            let Some(id) = known.filter(|id| !done.contains(id)) else { continue };
            // The tabs come in the order of the file.
            let mut p = self.panels.remove(self.idx(id));
            if let Some((place, _)) = PLACES.iter().find(|(_, word)| *word == s.place) {
                p.place = *place;
            }
            (p.open, p.floats, p.shrunk) = (s.open, s.floats, s.shrunk && s.open);
            let (x, y, w, h) = s.at;
            let d = p.float_at;
            p.float_at = Rect::new(at_or(x, d.x), at_or(y, d.y), size_or(w, d.w), size_or(h, d.h));
            if !p.open {
                self.closed.push(id);
            }
            if s.front && p.is_docked() {
                self.fronts[p.place as usize] = Some(id);
            }
            done.push(id);
            self.panels.insert(done.len(), p);
        }
    }
}
