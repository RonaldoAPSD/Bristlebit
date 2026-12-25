// editor/projects/picture.rs — a small picture of a project: a part of its level,
// drawn as the map draws it, or a picture of the running game for a demo.
//
// The pixels of the art are always a whole number of the screen's, so they stay
// sharp at every scale. What does not fit is left out, around the middle of what
// matters.

use std::path::Path;

use bristlebit::renderer::{Color, DrawSurface, Texture, UiSpace};
use bristlebit_sim::level::LevelData;
use bristlebit_sim::math::Rect;

use super::super::grid::LevelGrid;
use super::super::sprites::SpriteAssets;
use super::super::ui::{draw_grid, CanvasView, UiRect};

/// How many units of the UI kit a pixel of the art is, as in the agreed pictures.
const ZOOM: f32 = 2.0;
/// No picture shows more cells than this to each side of its middle.
const REACH: i32 = 64;

pub enum Preview {
    Level(Box<LevelView>),
    /// A picture of the running game, and the pixel to look at when only a part fits.
    Shot(Texture, (f32, f32)),
}

pub struct LevelView {
    grid: LevelGrid,
    sprites: SpriteAssets,
    /// A cell of the level, in pixels of the art.
    cell: (f32, f32),
    /// The cell in the middle.
    middle: (f32, f32),
}

impl Preview {
    /// Whether anything of the level can be seen before the game runs.
    pub fn shows_something(level: &LevelData) -> bool {
        level.objects.iter().any(|o| o.can_be_seen()) || !level.all_tiles().is_empty()
    }

    pub fn of_level(level: &LevelData, folder: &str, cell: (f32, f32)) -> Self {
        let mut grid = LevelGrid::from_level_data(level);
        let middle = middle_of(&grid);
        let near = |(x, y): (i32, i32)| {
            (x as f32 - middle.0).abs() <= REACH as f32
                && (y as f32 - middle.1).abs() <= REACH as f32
        };
        grid.tiles.retain(|&(x, y, _), _| near((x, y)));
        grid.objects.retain(|_, o| near(o.cell()));
        let mut sprites = SpriteAssets::default();
        // What is missing shows as its character. Opening the project says why.
        sprites.reload(Some(folder));
        Preview::Level(Box::new(LevelView { grid, sprites, cell, middle }))
    }

    /// The picture that comes with a demo, `preview.png`.
    pub fn of_demo(folder: &Path, look_at: (f32, f32)) -> Option<Self> {
        let texture = Texture::load(folder.join("preview.png")).ok()?;
        Some(Preview::Shot(texture, look_at))
    }

    /// Whether there is nothing to see in it.
    pub fn is_empty(&self) -> bool {
        match self {
            Preview::Shot(..) => false,
            Preview::Level(view) => {
                view.grid.tiles.is_empty() && !view.grid.objects.values().any(|o| o.can_be_seen())
            }
        }
    }

    /// Draws it in `area`, only where `clip` is. Both are in the units of `space`.
    pub fn draw(&self, surface: &mut dyn DrawSurface, space: UiSpace, area: Rect, clip: Rect) {
        let (x, y) = (area.x.max(clip.x), area.y.max(clip.y));
        let right = (area.x + area.w).min(clip.x + clip.w);
        let bottom = (area.y + area.h).min(clip.y + clip.h);
        if right <= x || bottom <= y {
            return;
        }
        let seen = Rect::new(x, y, right - x, bottom - y);
        let area = space.rect_to_logical(space.snap_rect(area));
        surface.set_scissor(Some(space.rect_to_logical(space.snap_rect(seen))));
        // One pixel of the art on the screen, in the surface's own units.
        let sharp = space.raster_to_logical();
        let pixel = (ZOOM * space.pt_to_logical() / sharp).round().max(1.0) * sharp;
        match self {
            Preview::Shot(texture, look_at) => shot(surface, texture, *look_at, area, sharp),
            Preview::Level(view) => view.draw(surface, area, pixel),
        }
        surface.set_scissor(None);
    }
}

/// All of a screenshot in the middle of `area`, as big as it can be, or the part
/// around `look_at` if there is only room for that. `sharp` is a pixel of the screen.
fn shot(
    surface: &mut dyn DrawSurface,
    texture: &Texture,
    look_at: (f32, f32),
    area: Rect,
    sharp: f32,
) {
    let (w, h) = (texture.width as f32, texture.height as f32);
    let fits = (area.w / (w * sharp)).min(area.h / (h * sharp)).floor();
    let pixel = fits.max(1.0) * sharp;
    let (sw, sh) = ((area.w / pixel).min(w).floor(), (area.h / pixel).min(h).floor());
    let from = |at: f32, part: f32, all: f32| (at - part / 2.0).clamp(0.0, all - part).floor();
    let src = Rect::new(from(look_at.0, sw, w), from(look_at.1, sh, h), sw, sh);
    let in_middle =
        |start: f32, room: f32, size: f32| start + ((room - size) / 2.0 / sharp).round() * sharp;
    let to = Rect::new(
        in_middle(area.x, area.w, sw * pixel),
        in_middle(area.y, area.h, sh * pixel),
        sw * pixel,
        sh * pixel,
    );
    surface.draw_texture_px(to, texture, Some(src), Color::White);
}

/// Where the player stands, or else the middle of all there is.
fn middle_of(grid: &LevelGrid) -> (f32, f32) {
    if let Some(player) = grid.player().and_then(|id| grid.objects.get(&id)) {
        let (x, y) = player.cell();
        return (x as f32 + 0.5, y as f32 + 0.5);
    }
    let seen = grid.objects.values().filter(|o| o.can_be_seen()).map(|o| o.cell());
    let cells = grid.tiles.keys().map(|&(x, y, _)| (x, y)).chain(seen);
    let around = cells.fold(None, |acc: Option<(i32, i32, i32, i32)>, (x, y)| {
        let (l, t, r, b) = acc.unwrap_or((x, y, x, y));
        Some((l.min(x), t.min(y), r.max(x), b.max(y)))
    });
    let (l, t, r, b) = around.unwrap_or((0, 0, 0, 0));
    ((l as f32 + r as f32 + 1.0) / 2.0, (t as f32 + b as f32 + 1.0) / 2.0)
}

impl LevelView {
    fn draw(&self, surface: &mut dyn DrawSurface, area: Rect, pixel: f32) {
        let cells = (area.w / (self.cell.0 * pixel), area.h / (self.cell.1 * pixel));
        // At the edge of the level the picture stays inside it, if it can.
        let from = |middle: f32, room: f32, size: usize| {
            let start = middle - room / 2.0;
            let last = size as f32 - room;
            if last > 0.0 {
                start.clamp(0.0, last)
            } else {
                last / 2.0
            }
        };
        let view = CanvasView {
            scroll: (
                from(self.middle.0, cells.0, self.grid.width),
                from(self.middle.1, cells.1, self.grid.height),
            ),
            zoom: pixel,
            viewport: UiRect::new(area.x, area.y, area.w, area.h),
            cell: self.cell,
        };
        let back = bristlebit::renderer::background();
        draw_grid(surface, &self.grid, &self.sprites, 0.0, [false; 3], &view, back);
    }
}
