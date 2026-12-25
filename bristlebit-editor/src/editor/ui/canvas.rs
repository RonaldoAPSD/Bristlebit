// editor/ui/canvas.rs — Drawing functions for the editor canvas.

use super::rect::UiRect;
use crate::editor::grid::LevelGrid;
use crate::editor::impl_state::Clipboard;
use crate::editor::palette::TileDefinition;
use crate::editor::sprites::SpriteAssets;
use bristlebit::renderer::{color::Color, Behind, DrawSurface, Under};
use bristlebit_sim::level::{layer_order, ObjectRecord, TileRecord};
use bristlebit_sim::math::{Rect, Vec2};
use bristlebit_sim::tileset::SpriteRef;

/// Width/height of one character cell in pixels, re-exported from
/// `bristlebit::renderer` (Phase 7 Part 1e, docs/bristlebit-phase7-plan.md, E2).
/// `grid_to_pixel` and `draw_scaled_tile` below used to hardcode `8.0`/
/// `16.0` (and `8`/`16`) independently of every other file that needed the
/// same constant — see `ui/rect.rs`'s header comment for the full history.
const CELL_W: f32 = bristlebit::renderer::CELL_W as f32;
const CELL_H: f32 = bristlebit::renderer::CELL_H as f32;

/// Where the canvas is looking and how big a grid cell is on screen —
/// everything a canvas draw or hit-test needs to map a grid cell to a pixel
/// and back. Step 9-5 (docs/bristlebit-master-plan.md §5.8) bundled the
/// `(scroll, zoom, viewport)` triple every function here used to take and
/// added `cell`: one level cell in logical pixels at zoom 1, which is the
/// project's world cell (`ProjectData::world_cell`) — 8×16 (the glyph cell)
/// unless a sprite project sets it square, so square sprites draw square
/// in the editor exactly as they do in play mode.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CanvasView {
    pub scroll: (f32, f32),
    pub zoom: f32,
    /// The Viewport panel's own content rect in logical pixels (7C-3,
    /// master plan §5.3, E4) — replaces the deleted `Layout.canvas_x`/
    /// `canvas_y`, which used to rebuild an independently-computed
    /// cell-based copy of the same origin every frame.
    pub viewport: UiRect,
    pub cell: (f32, f32),
}

impl CanvasView {
    /// A view with the classic 8×16 cell (tests, and any project that
    /// doesn't set `world_cell`).
    pub fn new(scroll: (f32, f32), zoom: f32, viewport: UiRect) -> Self {
        CanvasView { scroll, zoom, viewport, cell: (CELL_W, CELL_H) }
    }

    /// One grid cell's on-screen size in logical pixels.
    pub fn cell_px(&self) -> (f32, f32) {
        (self.cell.0 * self.zoom, self.cell.1 * self.zoom)
    }

    /// `gx`/`gy` are grid (tile) coordinates; the return value is the pixel
    /// position of that tile's top-left corner.
    pub fn grid_to_pixel(&self, gx: i32, gy: i32) -> (i32, i32) {
        let (cw, ch) = self.cell_px();
        // Not `round`, which goes away from zero on both sides of it, and would
        // leave a line between the two cells there (R219).
        let whole = |v: f32| (v + 0.5).floor() as i32;
        let px = whole((gx as f32 - self.scroll.0) * cw);
        let py = whole((gy as f32 - self.scroll.1) * ch);
        (px + self.viewport.x.round() as i32, py + self.viewport.y.round() as i32)
    }

    /// Where a cell is, up to where the next one begins. So there is never a line
    /// between two of them, at whatever zoom: a cell of 8.25 pixels is sometimes 8 wide
    /// and sometimes 9.
    pub fn cell_rect(&self, gx: i32, gy: i32) -> bristlebit_sim::math::Rect {
        let ((x, y), (nx, ny)) = (self.grid_to_pixel(gx, gy), self.grid_to_pixel(gx + 1, gy + 1));
        let side = |a: i32, b: i32| (b - a) as f32;
        bristlebit_sim::math::Rect::new(x as f32, y as f32, side(x, nx), side(y, ny))
    }

    /// The grid cell under a logical pixel position — `grid_to_pixel`'s
    /// inverse, and the one formula the cursor highlight, `mouse_to_grid`
    /// and the zoom pivot all share (E1: they must never disagree).
    pub fn pixel_to_grid(&self, px: f32, py: f32) -> (i32, i32) {
        let (cw, ch) = self.cell_px();
        let gx = ((px - self.viewport.x) / cw + self.scroll.0).floor() as i32;
        let gy = ((py - self.viewport.y) / ch + self.scroll.1).floor() as i32;
        (gx, gy)
    }

    /// How many grid cells the viewport spans, rounded up.
    pub fn visible_cells(&self) -> (i32, i32) {
        let (cw, ch) = self.cell_px();
        ((self.viewport.w / cw).ceil() as i32, (self.viewport.h / ch).ceil() as i32)
    }
}

#[allow(clippy::too_many_arguments)]
pub fn draw_scaled_tile(
    renderer: &mut dyn DrawSurface,
    gx: i32,
    gy: i32,
    glyph: char,
    fg: Color,
    bg: Color,
    view: &CanvasView,
) {
    draw_glyph(renderer, (gx, gy), glyph, (fg, Some(bg)), view);
}

/// A glyph that fills a cell. Without a `bg` what is there already stays behind it.
fn draw_glyph(
    renderer: &mut dyn DrawSurface,
    (gx, gy): (i32, i32),
    glyph: char,
    (fg, bg): (Color, Option<Color>),
    view: &CanvasView,
) {
    let (px, py) = view.grid_to_pixel(gx, gy);

    // ── Performance Skip (Entirely off-screen check) ──────────────────────
    let cx = view.viewport.x.round() as i32;
    let cy = view.viewport.y.round() as i32;
    let cw = view.viewport.w.round() as i32;
    let ch = view.viewport.h.round() as i32;

    let tw = view.cell_px().0.ceil() as i32;
    let th = view.cell_px().1.ceil() as i32;

    // If the tile is ENTIRELY outside the viewport panel, skip it.
    // If it's partially inside, the hardware scissor will handle the clipping.
    if px + tw <= cx || px >= cx + cw || py + th <= cy || py >= cy + ch {
        return;
    }

    let cell = view.cell_rect(gx, gy);
    let size = [cell.w / CELL_W, cell.h / CELL_H];
    match bg {
        Some(bg) => renderer.draw_char_sized_pixels(px, py, glyph, fg, bg, size),
        None => renderer.draw_char_clear_pixels(px, py, glyph, fg, size),
    }
}

/// What a tile or an object looks like, wherever it is.
#[derive(Clone, Copy)]
pub struct Looks<'a> {
    glyph: char,
    fg: Color,
    bg: Color,
    sprite: Option<&'a SpriteRef>,
    clip: Option<&'a String>,
}

impl<'a> From<&'a TileRecord> for Looks<'a> {
    fn from(t: &'a TileRecord) -> Self {
        let (sprite, clip) = (t.sprite.as_ref(), t.clip.as_ref());
        Looks { glyph: t.glyph, fg: t.fg, bg: t.bg, sprite, clip }
    }
}
impl<'a> From<&'a TileDefinition> for Looks<'a> {
    fn from(t: &'a TileDefinition) -> Self {
        let (sprite, clip) = (t.sprite.as_ref(), t.clip.as_ref());
        Looks { glyph: t.glyph, fg: t.fg, bg: t.bg, sprite, clip }
    }
}
impl<'a> From<&'a ObjectRecord> for Looks<'a> {
    fn from(o: &'a ObjectRecord) -> Self {
        let (sprite, clip) = (o.sprite.as_ref(), o.clip.as_ref());
        Looks { glyph: o.glyph, fg: o.fg, bg: o.bg, sprite, clip }
    }
}

/// Draws a tile or an object in a cell, as play mode does: the frame of its clip,
/// or else its picture, filling the cell, or else its glyph. A picture is tinted
/// with its colour, as in the game. One whose picture is missing shows its glyph, so
/// that a broken name is seen and not blank.
///
/// A glyph without a background has the colour of what is drawn there already, as in
/// the game (step 1-21).
pub fn draw_looks(
    renderer: &mut dyn DrawSurface,
    (gx, gy): (i32, i32),
    looks: Looks,
    (sprites, anim_time): (&SpriteAssets, f32),
    view: &CanvasView,
    behind: &mut Behind,
) {
    let at = Vec2::new(gx as f32, gy as f32);
    let one_cell = Vec2::new(1.0, 1.0);
    let clip = looks.clip.and_then(|c| sprites.clip_frame(c, anim_time));
    let image = clip.or_else(|| looks.sprite.and_then(|s| sprites.resolve(s)));
    let Some((tex, src)) = image else {
        let bg = match (looks.bg, behind.at(gx, gy)) {
            (Color::Reset, Under::Color(ground)) => Some(ground),
            (Color::Reset, Under::Picture) => None,
            (bg, _) => {
                behind.put(at, one_cell, Under::Color(bg));
                Some(bg)
            }
        };
        return draw_glyph(renderer, (gx, gy), looks.glyph, (looks.fg, bg), view);
    };
    behind.put(at, one_cell, Under::Picture);
    let dest = view.cell_rect(gx, gy);
    // Off-screen skip, same rule `draw_scaled_tile` applies.
    let vp = view.viewport;
    let is_seen = dest.x + dest.w > vp.x
        && dest.x < vp.x + vp.w
        && dest.y + dest.h > vp.y
        && dest.y < vp.y + vp.h;
    if is_seen {
        renderer.draw_texture_px(dest, tex, Some(src), looks.fg);
    }
}

/// The ground and the objects of every layer that is shown, in the order in which
/// the game draws them, on the colour `back`. Returns what a character that is drawn next
/// would have behind it.
pub fn draw_grid(
    renderer: &mut dyn DrawSurface,
    grid: &LevelGrid,
    sprites: &SpriteAssets,
    anim_time: f32,
    hidden: [bool; 3],
    view: &CanvasView,
    back: Color,
) -> Behind {
    // Only what may be on the screen.
    let (cw_grid, ch_grid) = view.visible_cells();
    let x0 = view.scroll.0.floor() as i32 - 1;
    let y0 = view.scroll.1.floor() as i32 - 1;
    let is_near =
        |(x, y): (i32, i32)| x >= x0 && x <= x0 + cw_grid + 2 && y >= y0 && y <= y0 + ch_grid + 2;
    let is_shown = |layer: u8| !hidden.get(usize::from(layer)).copied().unwrap_or(false);
    let assets = (sprites, anim_time);
    let seen = Rect::new(view.scroll.0, view.scroll.1, cw_grid as f32, ch_grid as f32);
    let mut behind = Behind::new(seen, back);
    let behind_it = &mut behind;

    let mut objects: Vec<_> = grid
        .objects
        .iter()
        .filter(|(_, o)| is_shown(o.layer) && is_near(o.cell()) && o.can_be_seen())
        .map(|(id, o)| (o.order(), *id, o))
        .collect();
    objects.sort_by_key(|(order, id, _)| (*order, *id));
    let mut objects = objects.into_iter().peekable();

    for layer in (0..3).filter(|l| is_shown(*l)) {
        while let Some((_, _, o)) = objects.next_if(|(order, ..)| *order < layer_order(layer)) {
            draw_looks(renderer, o.cell(), o.into(), assets, view, behind_it);
        }
        for (&(x, y, _), tile) in grid.tiles.iter().filter(|((.., l), _)| *l == layer) {
            if is_near((x, y)) {
                draw_looks(renderer, (x, y), tile.into(), assets, view, behind_it);
            }
        }
    }
    for (_, _, o) in objects {
        draw_looks(renderer, o.cell(), o.into(), assets, view, behind_it);
    }
    behind
}

fn dim_color(c: Color) -> Color {
    match c {
        Color::White => Color::Grey,
        Color::Grey => Color::DarkGrey,
        Color::Red => Color::DarkRed,
        Color::Green => Color::DarkGreen,
        Color::Blue => Color::DarkBlue,
        Color::Yellow => Color::DarkYellow,
        Color::Cyan => Color::DarkCyan,
        Color::Magenta => Color::DarkMagenta,
        _ => Color::DarkGrey,
    }
}

/// What a tool would put on the map, drawn as it will be, with a tint over it that says
/// that it is not there yet. A tile with a picture shows its picture (R260).
pub fn draw_not_yet(
    renderer: &mut dyn DrawSurface,
    cells: impl IntoIterator<Item = (i32, i32)>,
    looks: Looks,
    assets: (&SpriteAssets, f32),
    view: &CanvasView,
    behind: &mut Behind,
) {
    for cell in cells {
        draw_looks(renderer, cell, looks, assets, view, behind);
        renderer.fill_rect_faint_px(view.cell_rect(cell.0, cell.1), Color::Yellow, TINT);
    }
}

/// How strong the tint is.
const TINT: f32 = 0.3;

/// Every cell of a rectangle between two corners.
pub fn cells_between(a: (i32, i32), b: (i32, i32)) -> impl Iterator<Item = (i32, i32)> {
    let (xs, ys) = (a.0.min(b.0)..=a.0.max(b.0), a.1.min(b.1)..=a.1.max(b.1));
    ys.flat_map(move |y| xs.clone().map(move |x| (x, y)))
}

pub fn draw_selection_preview(
    renderer: &mut dyn DrawSurface,
    anchor: (i32, i32),
    current: (i32, i32),
    view: &CanvasView,
) {
    let x0 = anchor.0.min(current.0);
    let y0 = anchor.1.min(current.1);
    let x1 = anchor.0.max(current.0);
    let y1 = anchor.1.max(current.1);

    let fg = Color::Yellow;
    let bg = Color::DarkBlue;

    for gy in y0..=y1 {
        for gx in x0..=x1 {
            let is_corner = (gx == x0 || gx == x1) && (gy == y0 || gy == y1);
            let is_edge = gx == x0 || gx == x1 || gy == y0 || gy == y1;

            if is_corner {
                let ch = if gx == x0 && gy == y0 {
                    '┌'
                } else if gx == x1 && gy == y0 {
                    '┐'
                } else if gx == x0 && gy == y1 {
                    '└'
                } else {
                    '┘'
                };
                draw_scaled_tile(renderer, gx, gy, ch, fg, bg, view);
            } else if is_edge {
                let ch = if gx == x0 || gx == x1 { '│' } else { '─' };
                draw_scaled_tile(renderer, gx, gy, ch, fg, Color::Reset, view);
            }
        }
    }
}

/// The copied area where it would be pasted, turned and mirrored as it will be.
pub fn draw_paste_preview(
    renderer: &mut dyn DrawSurface,
    clipboard: &Clipboard,
    cursor: (i32, i32),
    turned: impl Fn(i32, i32) -> (i32, i32),
    assets: (&SpriteAssets, f32),
    view: &CanvasView,
    behind: &mut Behind,
) {
    let tiles = clipboard.tiles.iter().map(|(x, y, t)| (*x, *y, Looks::from(t)));
    let objects = clipboard.objects.iter().map(|(x, y, o)| (*x, *y, Looks::from(o)));
    for (dx, dy, looks) in tiles.chain(objects) {
        let (x, y) = turned(dx, dy);
        draw_not_yet(renderer, [(cursor.0 + x, cursor.1 + y)], looks, assets, view, behind);
    }
}

pub fn bresenham(a: (i32, i32), b: (i32, i32)) -> Vec<(i32, i32)> {
    let (mut x0, mut y0) = a;
    let (x1, y1) = b;
    let dx = (x1 - x0).abs();
    let dy = (y1 - y0).abs();
    let sx = if x0 < x1 { 1 } else { -1 };
    let sy = if y0 < y1 { 1 } else { -1 };
    let mut err = dx - dy;
    let mut points = Vec::new();
    loop {
        points.push((x0, y0));
        if x0 == x1 && y0 == y1 {
            break;
        }
        let e2 = 2 * err;
        if e2 > -dy {
            err -= dy;
            x0 += sx;
        }
        if e2 < dx {
            err += dx;
            y0 += sy;
        }
    }
    points
}

pub fn transform_offset(
    dx: i32,
    dy: i32,
    max_dx: i32,
    max_dy: i32,
    flip_x: bool,
    flip_y: bool,
    rotate: i32,
) -> (i32, i32) {
    let (dx, dy) = if flip_x { (max_dx - dx, dy) } else { (dx, dy) };
    let (dx, dy) = if flip_y { (dx, max_dy - dy) } else { (dx, dy) };
    match rotate % 4 {
        0 => (dx, dy),
        1 => (max_dy - dy, dx),
        2 => (max_dx - dx, max_dy - dy),
        3 => (dy, max_dx - dx),
        _ => (dx, dy),
    }
}

pub fn draw_physics_overlay(
    renderer: &mut dyn DrawSurface,
    grid: &LevelGrid,
    active_layer: u8,
    hidden: [bool; 3],
    view: &CanvasView,
) {
    let mut draw = |(x, y), layer: u8, glyph, solid: bool, trigger: bool, is_exit: bool| {
        if !solid && !trigger && !is_exit {
            return;
        }
        let (mut fg, mut bg) = if is_exit {
            (Color::White, Color::Cyan)
        } else if solid {
            (Color::White, Color::DarkRed)
        } else {
            (Color::Black, Color::DarkYellow)
        };
        if layer != active_layer {
            fg = dim_color(fg);
            bg = dim_color(bg);
        }
        draw_scaled_tile(renderer, x, y, glyph, fg, bg, view);
    };
    for l in (0..3).filter(|l| !hidden[*l as usize]) {
        for (&(x, y, layer), t) in grid.tiles.iter().filter(|((.., layer), _)| *layer == l) {
            draw((x, y), layer, t.glyph, t.solid, t.trigger, false);
        }
        for o in grid.objects.values().filter(|o| o.layer == l) {
            draw(o.cell(), l, o.glyph, o.solid, o.trigger, o.next_level.is_some());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The exact inverse of `grid_to_pixel`, working in raw sub-cell pixels
    /// rather than the whole-character-cell units `impl_state.rs::
    /// mouse_to_grid` quantizes real mouse input to
    /// first. Kept test-only and separate from those two: they only ever
    /// need to invert an already-cell-snapped screen position, but pinning
    /// `grid_to_pixel`'s own forward/inverse relationship (Phase 7 Part 1f,
    /// docs/bristlebit-phase7-plan.md — the test that catches E1) means
    /// operating on the unquantized pixel value `grid_to_pixel` itself
    /// returns.
    fn pixel_to_grid(px: i32, py: i32, view: &CanvasView) -> (i32, i32) {
        view.pixel_to_grid(px as f32, py as f32)
    }

    /// Between two cells there was a dark line, one after every fourth at some sizes.
    #[test]
    fn no_line_is_left_between_two_cells_at_any_zoom() {
        let viewport = UiRect::new(144.0, 64.0, 396.0, 275.0);
        for zoom in [0.25f32, 0.516, 0.62, 0.83, 1.0, 1.1, 1.331] {
            let view =
                CanvasView { cell: (16.0, 16.0), ..CanvasView::new((0.3, 0.0), zoom, viewport) };
            for n in 0..40 {
                let (one, next) = (view.cell_rect(n, n), view.cell_rect(n + 1, n + 1));
                assert_eq!((one.x + one.w, one.y + one.h), (next.x, next.y), "{zoom} {n}");
            }
        }
    }

    #[test]
    fn grid_to_pixel_round_trips_through_its_own_inverse_across_scroll_zoom_and_viewport_origin() {
        // E1 was exactly this invariant breaking: the highlight under the mouse
        // computed its grid cell with one implicit scroll (zero) and drew
        // with another (the real one), so forward and inverse silently
        // stopped agreeing at any fractional scroll. This pins that
        // `grid_to_pixel` and its inverse always agree, across every
        // combination of scroll, zoom, and viewport origin — 7C-3 (master
        // plan §5.3, E4) replaces the fixed `Layout`s this test used to
        // build with `UiRect`s standing in for the Viewport panel's own
        // rect at a couple of representative docked-panel layouts.
        let viewports = [
            UiRect::new(0.0, 32.0, 640.0, 336.0),   // (0, 2, 80, 21) cells
            UiRect::new(112.0, 48.0, 400.0, 288.0), // (14, 3, 50, 18) cells — non-zero origin, e.g. a docked Hierarchy + Inspector layout
        ];
        for &viewport in &viewports {
            for &zoom in &[0.5f32, 1.0, 2.0, 3.0] {
                for &scroll in &[(0.0f32, 0.0f32), (5.0, 3.0), (2.5, 7.5), (100.0, 60.0)] {
                    for &(gx, gy) in &[(0i32, 0i32), (1, 1), (10, 4), (39, 19)] {
                        let view = CanvasView::new(scroll, zoom, viewport);
                        let (px, py) = view.grid_to_pixel(gx, gy);
                        let (gx2, gy2) = pixel_to_grid(px, py, &view);
                        assert_eq!(
                            (gx, gy),
                            (gx2, gy2),
                            "round trip failed for zoom={}, scroll={:?}, viewport origin=({},{})",
                            zoom,
                            scroll,
                            viewport.x,
                            viewport.y
                        );
                    }
                }
            }
        }
    }

    /// A black line stood between two rows of tiles while the map was scrolled by
    /// half a pixel: -0.5 and 0.5 were rounded away from each other.
    #[test]
    fn r219_tiles_touch_at_every_scroll_position() {
        for step in 0..320 {
            let scroll = step as f32 / 32.0;
            let view = CanvasView::new((scroll, scroll), 1.0, UiRect::new(7.0, 9.0, 640.0, 336.0));
            for n in -2..14 {
                let (a, b) = (view.grid_to_pixel(n, n), view.grid_to_pixel(n + 1, n + 1));
                assert_eq!((b.0 - a.0, b.1 - a.1), (8, 16), "cell {n} at scroll {scroll}");
            }
        }
    }

    /// Step 9-5: a 16×16 world cell draws square — 16 logical pixels both
    /// ways at zoom 1, glyphs stretched (2, 1) — and still round-trips.
    #[test]
    fn a_square_world_cell_maps_grid_cells_to_square_pixels() {
        let mut view = CanvasView::new((0.0, 0.0), 1.0, UiRect::new(0.0, 0.0, 640.0, 320.0));
        view.cell = (16.0, 16.0);
        assert_eq!(view.grid_to_pixel(1, 1), (16, 16));
        assert_eq!(view.visible_cells(), (40, 20));
        view.zoom = 2.0;
        view.scroll = (3.5, 1.0);
        for &(gx, gy) in &[(4i32, 1i32), (10, 7), (39, 19)] {
            let (px, py) = view.grid_to_pixel(gx, gy);
            assert_eq!(pixel_to_grid(px, py, &view), (gx, gy));
        }
    }

    /// Step 1-21: on the map as in the game, an object without a background has the
    /// colour of the ground under it, and what is about to be placed there too.
    #[test]
    fn an_object_on_the_map_stands_on_the_colour_of_its_ground() {
        use bristlebit::renderer::{Renderer, Texture};
        let Ok(mut renderer) = Renderer::for_picture(320, 160) else {
            return eprintln!("not tested, there is nothing to draw with");
        };
        const GROUND: Color = Color::Rgb(40, 120, 40);
        const BACK: Color = Color::Rgb(11, 13, 16);
        let sign = Color::Rgb(250, 250, 250);
        let yellow = Color::Rgb(240, 220, 60);
        let mut level = bristlebit_sim::level::LevelData::empty(10, 5);
        for x in 0..5 {
            level.tiles.push(TileRecord::new(x, 1, 0, '.', sign, GROUND, false, false, ""));
        }
        for x in [2.0, 7.0] {
            let mut object = ObjectRecord::new(x, 1.0, 1);
            (object.glyph, object.fg, object.bg) = ('@', yellow, Color::Reset);
            level.objects.push(object);
        }
        // One pixel of ours is two of the picture.
        let view = CanvasView::new((0.0, 0.0), 1.0, UiRect::new(0.0, 0.0, 160.0, 80.0));
        let grid = LevelGrid::from_level_data(&level);
        let assets = SpriteAssets::default();
        renderer.clear();
        renderer.fill_rect_px(Rect::new(0.0, 0.0, 160.0, 80.0), BACK);
        let to: &mut dyn DrawSurface = &mut renderer;
        let mut behind = draw_grid(to, &grid, &assets, 0.0, [false; 3], &view, BACK);
        draw_looks(to, (4, 1), (&level.objects[0]).into(), (&assets, 0.0), &view, &mut behind);
        renderer.present().unwrap();
        let picture = renderer.take_picture().unwrap();
        let in_cell = |picture: &Texture, cell: u32| {
            let pixels = (32..64).flat_map(|y| (cell * 16..cell * 16 + 16).map(move |x| (x, y)));
            let color = |(x, y): (u32, u32)| {
                let [r, g, b, _] = picture.pixels[(y * 320 + x) as usize].to_le_bytes();
                Color::Rgb(r, g, b)
            };
            let mut found: Vec<Color> = Vec::new();
            for c in pixels.map(color) {
                if !found.contains(&c) {
                    found.push(c);
                }
            }
            found.sort_by_key(|c| c.to_rgb(0));
            found
        };
        assert_eq!(in_cell(&picture, 2), [GROUND, yellow]);
        assert_eq!(in_cell(&picture, 4), [GROUND, yellow], "where it would be put");
        assert_eq!(in_cell(&picture, 7), [BACK, yellow], "without any ground");
        assert_eq!(in_cell(&picture, 1), [GROUND, sign], "the ground beside it");
    }
}
