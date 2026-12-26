// tests/characters.rs — step 1-21: a character without a background shows the colour of
// the ground under it, looked at pixel by pixel. It used to stand in a dark grey box.
//
// Without a graphics card there is nothing to look at, and the tests say so and pass
// (see screen_fill.rs).

mod common;

use std::collections::{BTreeMap, BTreeSet};

use bristlebit::audio::AudioEngine;
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit::renderer::{background, Scaling, View};
use bristlebit::sim::{step, Devices};

const VIEW: (u32, u32) = (640, 360);
const CELL: u32 = 16;
type Rgb = [u8; 3];
const GREEN: Rgb = [40, 120, 40];
const BLUE: Rgb = [30, 40, 160];
/// The `.` of the ground, which nobody sees under a character.
const SIGN: Rgb = [250, 250, 250];
const YELLOW: Rgb = [240, 220, 60];

fn color([r, g, b]: Rgb) -> Color {
    Color::Rgb(r, g, b)
}

/// Green ground in the columns 0 to 9 and blue from there on, 40 by 22 cells, and
/// a yellow `@` at `at`.
fn level(at: (f32, f32), bg: Color) -> LevelData {
    let mut level = LevelData::empty(40, 22);
    for (x, y) in (0..22).flat_map(|y| (0..40).map(move |x| (x, y))) {
        let ground = color(if x < 10 { GREEN } else { BLUE });
        level.tiles.push(TileRecord::new(x, y, 0, '.', color(SIGN), ground, false, false, ""));
    }
    let mut object = ObjectRecord::new(at.0, at.1, 1);
    (object.glyph, object.fg, object.bg) = ('@', color(YELLOW), bg);
    level.objects.push(object);
    level
}

/// The level as it is drawn after a tick, in a window of this size. `None` without a
/// graphics card.
fn drawn(level: LevelData, size: (u32, u32)) -> Option<Texture> {
    let mut renderer = Renderer::for_picture(size.0, size.1)
        .map_err(|why| eprintln!("not tested, there is nothing to draw with: {why}"))
        .ok()?;
    renderer.set_view(Some(View { size: VIEW, scaling: Scaling::Fill }));
    let mut play = PlayState::from_level(level, BTreeMap::new());
    let settings = PlaySettings { world_cell: (16, 16), view: VIEW, ..Default::default() };
    play.apply_play_settings(&settings);
    play.on_start(&mut EventBus::new(), 0, 0);
    let mut devices = Devices {
        input: &mut InputManager::new(),
        mouse: &mut MouseState::new(),
        gamepad: &mut GamepadState::unplugged(),
        audio: &mut AudioEngine::silent(),
    };
    step(&mut play, &mut devices, (80, 24));
    renderer.clear();
    play.render(RenderContext {
        renderer: &mut renderer,
        assets: &mut AssetManager::new(),
        mouse: &MouseState::new(),
        delta_time: 0.0,
        elapsed: 0.0,
    });
    renderer.present().unwrap();
    renderer.take_picture()
}

/// Every colour in a rectangle of the picture.
fn colors(picture: &Texture, x: u32, y: u32, w: u32, h: u32) -> BTreeSet<Rgb> {
    let at = |x: u32, y: u32| picture.pixels[(y * picture.width + x) as usize].to_le_bytes();
    (y..y + h)
        .flat_map(|y| (x..x + w).map(move |x| (x, y)))
        .map(|(x, y)| {
            let [r, g, b, _] = at(x, y);
            [r, g, b]
        })
        .collect()
}
fn cell(picture: &Texture, x: u32, y: u32) -> BTreeSet<Rgb> {
    colors(picture, x * CELL, y * CELL, CELL, CELL)
}

#[test]
fn a_character_stands_on_the_colour_of_its_ground_and_hides_the_sign_there() {
    let Some(picture) = drawn(level((3.0, 3.0), Color::Reset), VIEW) else { return };
    assert_eq!(cell(&picture, 3, 3), [GREEN, YELLOW].into());
    assert_eq!(cell(&picture, 4, 3), [GREEN, SIGN].into(), "the ground beside it");
    let picture = drawn(level((20.0, 3.0), Color::Reset), VIEW).unwrap();
    assert_eq!(cell(&picture, 20, 3), [BLUE, YELLOW].into());
}

#[test]
fn between_two_cells_each_half_has_the_colour_under_it() {
    let Some(picture) = drawn(level((9.5, 3.0), Color::Reset), VIEW) else { return };
    let (left, y, half) = (9 * CELL + CELL / 2, 3 * CELL, CELL / 2);
    assert_eq!(colors(&picture, left, y, half, CELL), [GREEN, YELLOW].into());
    assert_eq!(colors(&picture, left + half, y, half, CELL), [BLUE, YELLOW].into());
    // Between two rows as well.
    let picture = drawn(level((9.25, 3.75), Color::Reset), VIEW).unwrap();
    let all = colors(&picture, 9 * CELL + 4, 3 * CELL + 12, CELL, CELL);
    assert_eq!(all, [GREEN, BLUE, YELLOW].into());
}

#[test]
fn a_background_that_was_chosen_stays() {
    const RED: Rgb = [150, 20, 20];
    let Some(picture) = drawn(level((3.0, 3.0), color(RED)), VIEW) else { return };
    assert_eq!(cell(&picture, 3, 3), [RED, YELLOW].into());
    // Another one on top of it stands on that colour.
    let mut two = level((3.0, 3.0), color(RED));
    let mut other = ObjectRecord::new(3.0, 3.0, 2);
    (other.glyph, other.fg, other.bg) = ('x', color(SIGN), Color::Reset);
    two.objects.push(other);
    let picture = drawn(two, VIEW).unwrap();
    assert_eq!(cell(&picture, 3, 3), [RED, SIGN].into());
}

/// A picture as the ground is seen behind the character, all of it.
#[test]
fn a_character_stands_right_on_a_picture() {
    let dir = common::test_temp_dir().join("characters");
    std::fs::create_dir_all(&dir).unwrap();
    let (one, two) = ([200, 120, 60], [90, 60, 30]);
    let pixel = |x: u32, _| image::Rgb(if x.is_multiple_of(2) { one } else { two });
    image::RgbImage::from_fn(16, 16, pixel).save(dir.join("wood.png")).unwrap();
    let mut level = level((3.0, 3.0), Color::Reset);
    for tile in level.tiles.iter_mut().filter(|t| (t.x, t.y) == (3, 3)) {
        tile.texture = Some(dir.join("wood.png").to_string_lossy().into_owned());
        tile.fg = Color::White;
    }
    let Some(picture) = drawn(level, VIEW) else { return };
    assert_eq!(cell(&picture, 3, 3), [one, two, YELLOW].into());
}

/// 640 by 360 with tiles of 16 shows 22 and a half rows. What lies below a level of 22,
/// and the bars around the game, are one colour.
#[test]
fn outside_the_level_looks_like_the_bars() {
    let Some(picture) = drawn(level((3.0, 3.0), Color::Reset), (640, 400)) else { return };
    let [_, r, g, b] = bristlebit::renderer::DEFAULT_BG.to_be_bytes();
    assert_eq!(background(), Color::Rgb(r, g, b));
    let (bar, last_row) = (20, 21 * CELL);
    assert_eq!(colors(&picture, 0, 0, 640, bar), [[r, g, b]].into(), "the upper bar");
    assert!(colors(&picture, 0, bar + last_row, 640, CELL).contains(&GREEN));
    let below = bar + 22 * CELL;
    assert_eq!(colors(&picture, 0, below, 640, 400 - below), [[r, g, b]].into());
}
