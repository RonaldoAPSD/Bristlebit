// tests/screen_fill.rs — step 1-21: how a game fills screens of every size, looked at
// pixel by pixel.
//
// The renderer draws into a picture here (`Renderer::for_picture`), so a 4K screen can
// be tested on any computer with a graphics card, or a driver that stands in for one.
// Without either there is nothing to look at, and the tests say so and pass.

use bristlebit::prelude::*;
use bristlebit::renderer::{Scaling, View, DEFAULT_BG};

const VIEW: (u32, u32) = (640, 360);
/// Squares of the world, in pixels of the view.
const SQUARE: u32 = 40;

/// The screens of the step, a window that was made small, one that is higher than wide,
/// and one that is smaller than the view.
const SCREENS: [(u32, u32); 13] = [
    (1280, 720),
    (1366, 768),
    (1440, 900),
    (1920, 1080),
    (1920, 1009),
    (2560, 1440),
    (3840, 2160),
    (3440, 1440),
    (5120, 1440),
    (1000, 600),
    (700, 1100),
    (640, 360),
    (400, 300),
];

/// One renderer for all the screens of a test: finding a graphics card takes longer than
/// drawing.
fn renderer() -> Option<Renderer> {
    Renderer::for_picture(1280, 720)
        .map_err(|why| eprintln!("not tested, there is nothing to draw with: {why}"))
        .ok()
}
fn use_screen(renderer: &mut Renderer, size: (u32, u32), scaling: Scaling) {
    renderer.resize_picture(size.0, size.1);
    renderer.set_view(Some(View { size: VIEW, scaling }));
}

/// Red, green and blue at a pixel.
fn at(picture: &Texture, x: u32, y: u32) -> [u8; 3] {
    let [r, g, b, _] = picture.pixels[(y * picture.width + x) as usize].to_le_bytes();
    [r, g, b]
}
fn background() -> [u8; 3] {
    let [_, r, g, b] = DEFAULT_BG.to_be_bytes();
    [r, g, b]
}

/// Each square of the view has a colour that no other one has.
fn color_of(x: u32, y: u32) -> [u8; 3] {
    [(60 + x * 12) as u8, (60 + y * 20) as u8, 200]
}
fn draw_squares(renderer: &mut Renderer) {
    renderer.clear();
    // One more on each side, which nobody may see.
    let (across, down) = ((VIEW.0 / SQUARE) as i32, (VIEW.1 / SQUARE) as i32);
    for y in -1..=down {
        for x in -1..=across {
            let inside = (0..across).contains(&x) && (0..down).contains(&y);
            let [r, g, b] = if inside { color_of(x as u32, y as u32) } else { [255, 0, 0] };
            let side = SQUARE as f32;
            let rect = Rect::new(x as f32 * side, y as f32 * side, side, side);
            renderer.fill_rect_px(rect, Color::Rgb(r, g, b));
        }
    }
    renderer.begin_text();
    renderer.present().unwrap();
}

/// Everybody sees the same squares, all of them and nothing beside them, and the mouse
/// is on the one that is drawn there: in the middle and at every edge.
#[test]
fn every_screen_shows_the_same_squares_and_the_mouse_is_on_the_one_it_points_at() {
    let Some(mut renderer) = renderer() else { return };
    for scaling in [Scaling::Fill, Scaling::WholeNumbers] {
        for size in SCREENS {
            use_screen(&mut renderer, size, scaling);
            draw_squares(&mut renderer);
            let picture = renderer.take_picture().unwrap();
            let mapping = renderer.screen_mapping();
            let near = |a: [u8; 3], b: [u8; 3]| a.iter().zip(b).all(|(a, b)| a.abs_diff(b) < 2);

            let mut seen = std::collections::BTreeSet::new();
            let places = |most: u32| (0..most).step_by(13).chain([most / 2, most - 2, most - 1]);
            for y in places(size.1) {
                for x in places(size.0) {
                    // The middle of the pixel, and as the mouse reports it, its corner.
                    let found = at(&picture, x, y);
                    let (vx, vy) = mapping.physical_to_logical((x as f32 + 0.5, y as f32 + 0.5));
                    let on_it = vx >= 0.0 && vy >= 0.0 && vx < 640.0 && vy < 360.0;
                    if !on_it {
                        assert!(near(found, background()), "{size:?} {scaling:?}: bar at {x},{y}");
                        continue;
                    }
                    let square = (vx as u32 / SQUARE, vy as u32 / SQUARE);
                    let to_edge = |v: f32| {
                        let v = v % SQUARE as f32;
                        v.min(SQUARE as f32 - v)
                    };
                    // A pixel that two squares share is a mix of them.
                    if to_edge(vx).min(to_edge(vy)) * renderer.picture_scale() < 1.0 {
                        continue;
                    }
                    let wanted = color_of(square.0, square.1);
                    assert!(near(found, wanted), "{size:?} {scaling:?} {x},{y}: {found:?}");
                    seen.insert(square);
                }
            }
            assert_eq!(seen.len(), 16 * 9, "{size:?} {scaling:?}: every square is seen");
        }
    }
}

/// The very first and last pixel of the picture belong to the first and last pixel of
/// the view: nothing is cut off, and no line of another colour runs along an edge.
#[test]
fn filling_reaches_the_edges_of_the_screen() {
    let Some(mut renderer) = renderer() else { return };
    for size in SCREENS {
        use_screen(&mut renderer, size, Scaling::Fill);
        draw_squares(&mut renderer);
        let picture = renderer.take_picture().unwrap();
        let (mx, my) = (size.0 / 2, size.1 / 2);
        let bg = background();
        let bars_x = (0..size.0).filter(|&x| at(&picture, x, my) == bg).count();
        let bars_y = (0..size.1).filter(|&y| at(&picture, mx, y) == bg).count();
        assert!(bars_x == 0 || bars_y == 0, "{size:?}: {bars_x} and {bars_y} pixels of bars");
    }
}

/// Lines that are one pixel of the art wide. However the picture is scaled, each has to
/// be as strong as all the others, wherever the camera has moved them.
#[test]
fn every_pixel_of_the_art_is_as_big_as_every_other() {
    let Some(mut renderer) = renderer() else { return };
    for size in [(1366, 768), (1440, 900), (1920, 1009), (3840, 2050), (1000, 600), (400, 300)] {
        use_screen(&mut renderer, size, Scaling::Fill);
        renderer.clear();
        for x in (4..636).step_by(8) {
            renderer.fill_rect_px(Rect::new(x as f32, 0.0, 1.0, 360.0), Color::White);
        }
        renderer.begin_text();
        renderer.present().unwrap();
        let picture = renderer.take_picture().unwrap();
        let (mapping, y) = (renderer.screen_mapping(), size.1 / 2);
        let light = |x: u32| f32::from(at(&picture, x, y)[0]) - f32::from(background()[0]);
        let mut sums = std::collections::BTreeMap::new();
        for x in 0..size.0 {
            let (vx, _) = mapping.physical_to_logical((x as f32 + 0.5, 0.0));
            if (0.0..640.0).contains(&vx) {
                *sums.entry((vx / 8.0) as u32).or_insert(0.0) += light(x);
            }
        }
        let wanted = renderer.picture_scale() * (255.0 - f32::from(background()[0]));
        for (line, sum) in sums.into_iter().filter(|(n, _)| *n < 79) {
            let off = (sum - wanted).abs() / wanted;
            assert!(off < 0.03, "{size:?}: line {line} is {sum} strong and not {wanted}");
        }
    }
}

/// Where a whole number fits, nothing is mixed: only the colours that were drawn.
#[test]
fn a_whole_number_of_times_is_exact() {
    let Some(mut renderer) = renderer() else { return };
    for size in [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160), (640, 360)] {
        use_screen(&mut renderer, size, Scaling::Fill);
        renderer.clear();
        for x in (0..640).step_by(2) {
            renderer.fill_rect_px(Rect::new(x as f32, 0.0, 1.0, 360.0), Color::White);
        }
        renderer.begin_text();
        renderer.draw_str(1, 1, "Sharp @", Color::White, Color::Black);
        renderer.present().unwrap();
        let picture = renderer.take_picture().unwrap();
        for pixel in &picture.pixels {
            let [r, g, b, _] = pixel.to_le_bytes();
            let known = [[255; 3], [0; 3], background()].contains(&[r, g, b]);
            assert!(known, "{size:?}: {r} {g} {b}");
        }
    }
}
