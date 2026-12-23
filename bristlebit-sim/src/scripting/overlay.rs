// scripting/overlay.rs — world-space overlays: highlighted cells and marks
// drawn over the map and under the units, redrawn every frame.
//
// Step 9.6-3 (docs/bristlebit-master-plan.md §5.8.6). A tactics game shows a
// unit's move range (blue), its attack range (red), the route it'll walk
// and a cursor. Painting tiles for that covers the units and changes the
// map; `draw_hud` is screen-space, so it slides off the map when the camera
// moves. These are drawn in world cells, at `OVERLAY_Z` — over the
// Background and Main tile layers (z 0 and 10) and anything else at layer
// order 10 or below, under the Player (15), Foreground tiles (20) and any
// entity at layer order 11 or more.
//
//   highlight_cell(x, y, colour[, alpha])     a see-through tint of a cell
//   highlight_cells(cells, colour[, alpha])   the same for [[x, y, ...], ...]
//                                             (move_range's result as is)
//   draw_world(x, y, glyph, fg, bg)           a glyph in a cell (a cursor,
//                                             a path arrow); "Reset" bg =
//                                             transparent
//
// Like the HUD they're cleared at the start of each frame's `on_update`
// pass and drawn until the next, so a script redraws them every frame from
// `on_update`; one drawn from `on_input`/`on_turn` is gone before it's
// seen. Alpha is 0 to 1 (default 0.45). Presentation only — nothing here
// touches the simulation, so it can't make two machines disagree.

use rhai::{Array, Dynamic};

use super::api::ScriptCtx;
use super::types::parse_color;
use crate::color::Color;

/// Where overlays sit in the draw order — see the header.
pub const OVERLAY_Z: i32 = 11;
/// A highlight's alpha when the script doesn't give one.
pub const DEFAULT_TINT_ALPHA: f32 = 0.45;
/// The most overlays one frame keeps; past it they're dropped (a script
/// highlighting a huge map every frame mustn't grow without bound).
pub const MAX_OVERLAYS: usize = 16_384;

/// One overlay, in world cells.
#[derive(Debug, Clone, PartialEq)]
pub enum WorldOverlay {
    /// A see-through fill over the whole cell.
    Tint { x: i32, y: i32, color: Color, alpha: f32 },
    /// A glyph in the cell.
    Mark { x: i32, y: i32, ch: char, fg: Color, bg: Color },
}

/// A whole cell from an int, or the cell a float falls in.
fn cell(d: &Dynamic) -> Option<i32> {
    if let Ok(i) = d.as_int() {
        return i32::try_from(i).ok();
    }
    let f = d.as_float().ok()?.floor();
    (f.is_finite() && f >= i32::MIN as f64 && f <= i32::MAX as f64).then_some(f as i32)
}

fn alpha_of(a: f64) -> f32 {
    if a.is_finite() {
        a.clamp(0.0, 1.0) as f32
    } else {
        DEFAULT_TINT_ALPHA
    }
}

impl ScriptCtx {
    fn push_overlay(&mut self, o: WorldOverlay) {
        let mut s = self.inner.borrow_mut();
        if s.pending_overlays.len() < MAX_OVERLAYS {
            s.pending_overlays.push(o);
        }
    }

    /// Tint cell (x, y) with `colour` at `alpha` (0 to 1).
    pub fn highlight_cell_alpha(&mut self, x: Dynamic, y: Dynamic, colour: String, alpha: f64) {
        let (Some(x), Some(y)) = (cell(&x), cell(&y)) else { return };
        let color = parse_color(&colour);
        self.push_overlay(WorldOverlay::Tint { x, y, color, alpha: alpha_of(alpha) });
    }
    pub fn highlight_cell(&mut self, x: Dynamic, y: Dynamic, colour: String) {
        self.highlight_cell_alpha(x, y, colour, DEFAULT_TINT_ALPHA as f64);
    }

    /// `highlight_cell` for every `[x, y, ...]` in `cells` — the result of
    /// `move_range` as it comes. Entries that aren't cells are skipped.
    pub fn highlight_cells_alpha(&mut self, cells: Array, colour: String, alpha: f64) {
        let color = parse_color(&colour);
        let alpha = alpha_of(alpha);
        for c in &cells {
            let Some(xy) =
                c.read_lock::<Array>().and_then(|a| Some((cell(a.first()?)?, cell(a.get(1)?)?)))
            else {
                continue;
            };
            self.push_overlay(WorldOverlay::Tint { x: xy.0, y: xy.1, color, alpha });
        }
    }
    pub fn highlight_cells(&mut self, cells: Array, colour: String) {
        self.highlight_cells_alpha(cells, colour, DEFAULT_TINT_ALPHA as f64);
    }

    /// The first character of `glyph` in cell (x, y).
    pub fn draw_world(&mut self, x: Dynamic, y: Dynamic, glyph: String, fg: String, bg: String) {
        let (Some(x), Some(y), Some(ch)) = (cell(&x), cell(&y), glyph.chars().next()) else {
            return;
        };
        self.push_overlay(WorldOverlay::Mark {
            x,
            y,
            ch,
            fg: parse_color(&fg),
            bg: parse_color(&bg),
        });
    }
}

pub(super) fn register(engine: &mut rhai::Engine) {
    engine.register_fn("highlight_cell", ScriptCtx::highlight_cell);
    engine.register_fn("highlight_cell", ScriptCtx::highlight_cell_alpha);
    engine.register_fn("highlight_cells", ScriptCtx::highlight_cells);
    engine.register_fn("highlight_cells", ScriptCtx::highlight_cells_alpha);
    engine.register_fn("draw_world", ScriptCtx::draw_world);
}
