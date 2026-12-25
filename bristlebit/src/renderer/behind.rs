// renderer/behind.rs — what a character without a background of its own has behind it
// (step 1-21).
//
// A character covers the cell it stands in: an `@` on a `.` is an `@`, and not both. The
// engine used to do that with a box in the dark grey of the empty screen, which showed
// on every ground of another colour. Now the box has the colour of the ground under it.
// While something moves between two cells, each part of the box has the colour of the
// ground under that part.
//
// So whoever draws a map, a game or the editor, tells this what it draws, from the back
// to the front.

use bristlebit_sim::math::{Rect, Vec2};

use super::{screen_cell_to_pixel, Color, Renderer, CELL_H, CELL_W, DEFAULT_BG};
use crate::camera::Camera;

/// What can be seen in a cell so far, behind the signs in it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Under {
    /// The background, or a tile's own colour.
    Color(Color),
    /// A picture. There is no sign in it that would have to be covered, so a character
    /// stands right on it.
    Picture,
}

/// The same for all cells of the part of a map that is seen.
pub struct Behind {
    x: i32,
    y: i32,
    wide: i32,
    /// What is there before anything is drawn, and everywhere outside.
    empty: Under,
    cells: Vec<Under>,
}

/// The background that every game is drawn on.
pub fn background() -> Color {
    let [_, r, g, b] = DEFAULT_BG.to_be_bytes();
    Color::Rgb(r, g, b)
}

/// More than any screen shows. A map that is zoomed out further than this keeps the
/// dark boxes at its edges, which are smaller than a pixel there.
const MOST: f32 = 2000.0;

impl Behind {
    /// Nothing but the colour `empty` yet, in the cells that `seen` touches and one more
    /// all around.
    pub fn new(seen: Rect, empty: Color) -> Self {
        let side = |v: f32| (v.clamp(0.0, MOST).ceil() as i32) + 4;
        let (wide, high) = (side(seen.w), side(seen.h));
        let empty = Under::Color(empty);
        Behind {
            x: seen.x.floor() as i32 - 2,
            y: seen.y.floor() as i32 - 2,
            wide,
            empty,
            cells: vec![empty; (wide * high) as usize],
        }
    }

    fn index(&self, x: i32, y: i32) -> Option<usize> {
        let (x, y) = (x.checked_sub(self.x)?, y.checked_sub(self.y)?);
        let at = (0..self.wide).contains(&x) && y >= 0;
        at.then(|| y as usize * self.wide as usize + x as usize).filter(|i| *i < self.cells.len())
    }

    pub fn at(&self, x: i32, y: i32) -> Under {
        self.index(x, y).map_or(self.empty, |i| self.cells[i])
    }

    /// Something was drawn that fills the cells between `at` and `at + size`. Of a thing
    /// between two cells those count that it covers more than half of.
    pub fn put(&mut self, at: Vec2, size: Vec2, under: Under) {
        let cells = |from: f32, len: f32, first: i32, count: i32| {
            let from = from.clamp(-1e6, 1e6);
            let to = (from + len.clamp(0.0, 1e6)).round() as i32;
            (from.round() as i32).max(first)..to.min(first + count)
        };
        let high = self.cells.len() as i32 / self.wide;
        for y in cells(at.y, size.y, self.y, high) {
            for x in cells(at.x, size.x, self.x, self.wide) {
                if let Some(i) = self.index(x, y) {
                    self.cells[i] = under;
                }
            }
        }
    }

    /// A see-through colour was laid over a cell.
    pub fn tint(&mut self, x: i32, y: i32, color: Color, alpha: f32) {
        let Some(i) = self.index(x, y) else { return };
        if let Under::Color(below) = self.cells[i] {
            let (below, above) = (below.to_rgb(DEFAULT_BG), color.to_rgb(0xFFFFFF));
            let mix = |shift: u32| {
                let part = |rgb: u32| ((rgb >> shift) & 0xFF) as f32;
                let alpha = alpha.clamp(0.0, 1.0);
                (part(below) * (1.0 - alpha) + part(above) * alpha).round() as u8
            };
            self.cells[i] = Under::Color(Color::Rgb(mix(16), mix(8), mix(0)));
        }
    }

    /// The cells that something one cell big touches at `at`: one if it stands in it,
    /// and up to four on its way.
    pub fn touched(at: Vec2) -> impl Iterator<Item = (i32, i32)> {
        let both = |v: f32| (v.clamp(-1e6, 1e6).floor() as i32, v.clamp(-1e6, 1e6).ceil() as i32);
        let ((x0, x1), (y0, y1)) = (both(at.x), both(at.y));
        (y0..=y1).flat_map(move |y| (x0..=x1).map(move |x| (x, y)))
    }
}

impl Renderer {
    /// Draws a character of the world. One without a background of its own (`bg` is
    /// `Reset`) gets that of the ground under it, which hides the sign there.
    pub fn draw_char_over(
        &mut self,
        camera: &Camera,
        behind: &mut Behind,
        at: Vec2,
        ch: char,
        (fg, bg): (Color, Color),
    ) {
        if bg != Color::Reset {
            self.draw_char_world(camera, at, ch, fg, bg);
            return behind.put(at, Vec2::new(1.0, 1.0), Under::Color(bg));
        }
        let mut cells = Behind::touched(at);
        if let (Some((x, y)), None) = (cells.next(), cells.next()) {
            if let Under::Color(ground) = behind.at(x, y) {
                return self.draw_char_world(camera, at, ch, fg, ground);
            }
        }
        // Between two cells, each part of it has the ground of its own cell.
        for (x, y) in Behind::touched(at) {
            if let Under::Color(ground) = behind.at(x, y) {
                self.fill_common_part(camera, at, Vec2::new(x as f32, y as f32), ground);
            }
        }
        self.draw_char_world_clear(camera, at, ch, fg);
    }

    /// Fills what two cells of the world have in common, on the same pixels as a
    /// character in either of them.
    fn fill_common_part(&mut self, camera: &Camera, one: Vec2, other: Vec2, color: Color) {
        let s = camera.cells_per_unit();
        let size = Vec2::new(s.x * CELL_W as f32, s.y * CELL_H as f32);
        let corner = |cell: Vec2| {
            let (x, y) = screen_cell_to_pixel(camera.world_to_screen(cell));
            Vec2::new(x as f32, y as f32)
        };
        let (a, b, next) = (corner(one), corner(other), corner(other + Vec2::new(1.0, 1.0)));
        let (left, top) = (a.x.max(b.x), a.y.max(b.y));
        let (right, bottom) = ((a.x + size.x).min(next.x), (a.y + size.y).min(next.y));
        if right > left && bottom > top {
            self.fill_rect_px(Rect::new(left, top, right - left, bottom - top), color);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const RED: Under = Under::Color(Color::Rgb(200, 0, 0));
    const ONE: Vec2 = Vec2 { x: 1.0, y: 1.0 };

    fn map() -> Behind {
        Behind::new(Rect::new(-3.0, 0.0, 10.0, 5.0), super::background())
    }
    fn background() -> Under {
        Under::Color(super::background())
    }

    #[test]
    fn a_cell_has_what_was_drawn_in_it_last() {
        let mut map = map();
        assert_eq!(map.at(-3, 0), background());
        map.put(Vec2::new(-3.0, 0.0), ONE, RED);
        assert_eq!((map.at(-3, 0), map.at(-2, 0)), (RED, background()));
        map.put(Vec2::new(-3.0, 0.0), Vec2::new(2.0, 2.0), Under::Picture);
        assert_eq!(
            (map.at(-3, 0), map.at(-2, 1), map.at(-1, 0)),
            (Under::Picture, Under::Picture, background())
        );
        // Nearly in the cell, as an animation is at its end.
        map.put(Vec2::new(1.9, 2.1), ONE, RED);
        assert_eq!((map.at(2, 2), map.at(1, 2)), (RED, background()));
    }

    /// Scripts put things anywhere.
    #[test]
    fn places_outside_are_the_background_and_no_harm() {
        let mut map = map();
        for far in [-1e9, 1e9, f32::NAN, f32::INFINITY] {
            map.put(Vec2::new(far, 0.0), ONE, RED);
            map.put(Vec2::new(0.0, far), Vec2::new(far, far), RED);
            assert!(Behind::touched(Vec2::new(far, far)).count() <= 4);
        }
        assert_eq!(map.at(i32::MIN, i32::MAX), background());
        map.tint(i32::MAX, 0, Color::Red, 0.5);
        assert_eq!(
            Behind::new(Rect::new(0.0, 0.0, f32::NAN, -5.0), super::background()).at(900, 900),
            background()
        );
    }

    #[test]
    fn a_highlight_colours_the_ground_and_not_a_picture() {
        let mut map = map();
        map.put(Vec2::ZERO, ONE, RED);
        map.tint(0, 0, Color::Rgb(0, 100, 0), 0.5);
        assert_eq!(map.at(0, 0), Under::Color(Color::Rgb(100, 50, 0)));
        map.put(Vec2::ZERO, ONE, Under::Picture);
        map.tint(0, 0, Color::Red, 0.5);
        assert_eq!(map.at(0, 0), Under::Picture);
    }

    #[test]
    fn something_on_its_way_touches_every_cell_it_is_over() {
        let touched = |x, y| Behind::touched(Vec2::new(x, y)).collect::<Vec<_>>();
        assert_eq!(touched(3.0, 1.0), [(3, 1)]);
        assert_eq!(touched(3.5, 1.0), [(3, 1), (4, 1)]);
        assert_eq!(touched(-0.5, 1.2), [(-1, 1), (0, 1), (-1, 2), (0, 2)]);
    }
}
