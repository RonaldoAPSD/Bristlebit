// tests/ui_kit.rs — the test page of the UI kit (examples/ui_kit), without a
// window: thousands of random presses, at sizes nobody would choose. No size,
// text or value may crash a part (R165 was that kind of bug).

#[path = "../examples/ui_kit/page.rs"]
#[allow(dead_code)]
mod page;

use bristlebit::kit::{KeyPress, KitKey, KitState};
use bristlebit::renderer::{BitmapFont, NullRenderer, UiPainter, UiSpace};
use page::Page;
use rand::{rngs::SmallRng, Rng, SeedableRng};

const KEYS: [KitKey; 20] = [
    KitKey::Up,
    KitKey::Down,
    KitKey::Left,
    KitKey::Right,
    KitKey::Home,
    KitKey::End,
    KitKey::PageUp,
    KitKey::PageDown,
    KitKey::Next,
    KitKey::Next,
    KitKey::Previous,
    KitKey::Confirm,
    KitKey::Space,
    KitKey::Cancel,
    KitKey::Backspace,
    KitKey::Delete,
    KitKey::SelectAll,
    KitKey::Copy,
    KitKey::Cut,
    KitKey::Paste,
];

#[test]
fn nothing_the_player_does_crashes_a_part() {
    let mut rng = SmallRng::seed_from_u64(11);
    for (w, h) in [(1440, 900), (640, 360), (90, 50), (1, 1), (4000, 40)] {
        for number in 0..3 {
            let (mut page, mut kit) = (Page::new(), KitState::default());
            page.number = number;
            let mut font = BitmapFont::new();
            for step in 0..1500 {
                let mut surface = NullRenderer::new(w, h);
                let space = UiSpace::identity((w as f32, h as f32));
                let mut painter = UiPainter::new(&mut surface, space);
                let next = &mut kit.waiting;
                next.time += 0.1;
                if rng.gen_bool(0.7) {
                    let reach = |size: usize| -20.0..size as f32 + 20.0;
                    next.mouse = Some((rng.gen_range(reach(w)), rng.gen_range(reach(h))));
                }
                let down = rng.gen_bool(0.5);
                next.pressed = down && !next.down;
                next.released = !down && next.down;
                next.double = rng.gen_bool(0.2);
                next.right_pressed = rng.gen_bool(0.05);
                next.down = down;
                next.wheel = if rng.gen_bool(0.1) { rng.gen_range(-9.0..9.0) } else { 0.0 };
                if rng.gen_bool(0.4) {
                    let key = KEYS[rng.gen_range(0..KEYS.len())];
                    next.keys.push(KeyPress { key, shift: rng.gen(), ctrl: rng.gen() });
                }
                if rng.gen_bool(0.2) {
                    next.text.push_str(["a", "9", "é→字", "-", " "][rng.gen_range(0..5)]);
                }
                next.clipboard = Some("two\r\nlines ▒ é".into());
                if step % 200 == 0 {
                    kit.focus_first();
                }
                kit.begin(rng.gen_bool(0.9));
                page.draw(&mut painter, &mut font, &mut kit);
                kit.finish(&mut painter, &mut font);
            }
        }
    }
}

/// Every part the picture and the later screens need is on the page, and a
/// press on it does something.
#[test]
fn the_window_on_the_page_opens_and_closes() {
    let (mut page, mut kit) = (Page::new(), KitState::default());
    page.number = 2;
    let mut font = BitmapFont::new();
    let mut frame = |page: &mut Page, kit: &mut KitState, key: Option<KitKey>| {
        kit.waiting.keys.extend(key.map(|key| KeyPress { key, shift: false, ctrl: false }));
        let mut surface = NullRenderer::new(1440, 900);
        let mut painter = UiPainter::new(&mut surface, UiSpace::identity((1440.0, 900.0)));
        kit.begin(true);
        page.draw(&mut painter, &mut font, kit);
        kit.finish(&mut painter, &mut font);
    };
    page.window = true;
    frame(&mut page, &mut kit, None);
    frame(&mut page, &mut kit, Some(KitKey::Confirm));
    assert_eq!((page.window, page.done.as_str()), (false, "Save"));
}
