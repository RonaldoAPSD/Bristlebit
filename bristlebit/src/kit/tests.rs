// kit/tests.rs — the kit's parts without a window: what they answer to the
// mouse and the keyboard. `bristlebit/tests/ui_kit.rs` runs the whole test page.

use super::*;
use crate::renderer::draw_log::DrawOp;
use crate::renderer::{BitmapFont, NullRenderer, UiPainter, UiSpace};
use bristlebit_sim::math::Rect;

/// A screen of 400 by 300, and hands to use it with. Letters are 17 wide in the
/// built-in font at the kit's size.
struct Rig {
    kit: KitState,
    drawn: usize,
}

impl Rig {
    fn new() -> Self {
        Rig { kit: KitState::default(), drawn: 0 }
    }

    /// One frame with whatever is waiting in `kit.waiting`.
    fn frame<R>(&mut self, add: impl FnOnce(&mut Ui) -> R) -> R {
        let mut surface = NullRenderer::new(400, 300);
        surface.start_recording();
        let mut font = BitmapFont::new();
        let result = {
            let mut painter = UiPainter::new(&mut surface, UiSpace::identity((400.0, 300.0)));
            self.kit.begin(true);
            let area = Rect::new(0.0, 0.0, 400.0, 300.0);
            let style = Style::default();
            let result =
                add(&mut Ui::new(&mut painter, &mut font, style, &mut self.kit, "test", area));
            self.kit.finish(&mut painter, &mut font);
            result
        };
        self.drawn = surface.ops().iter().filter(|op| matches!(op, DrawOp::Text { .. })).count();
        result
    }

    /// Presses the mouse at a place in one frame, and lets go in the next.
    fn click<R>(&mut self, x: f32, y: f32, mut add: impl FnMut(&mut Ui) -> R) -> R {
        self.kit.waiting.mouse = Some((x, y));
        self.kit.waiting.pressed = true;
        self.kit.waiting.down = true;
        self.frame(&mut add);
        self.kit.waiting.down = false;
        self.kit.waiting.released = true;
        self.frame(add)
    }

    fn key<R>(&mut self, key: KitKey, add: impl FnOnce(&mut Ui) -> R) -> R {
        self.kit.waiting.keys.push(KeyPress { key, shift: false, ctrl: false });
        self.frame(add)
    }
    fn letters<R>(&mut self, text: &str, add: impl FnOnce(&mut Ui) -> R) -> R {
        assert!(self.kit.takes_text(), "nothing is typed in");
        self.kit.waiting.text.push_str(text);
        self.frame(add)
    }
}

#[test]
fn a_click_counts_where_it_began_and_ended() {
    let mut rig = Rig::new();
    let button = |ui: &mut Ui| ui.button("Go");
    assert!(rig.click(20.0, 10.0, button));
    assert!(!rig.click(20.0, 200.0, button), "beside it");
    // Pressed on it, let go elsewhere: changed their mind.
    rig.kit.waiting.mouse = Some((20.0, 10.0));
    rig.kit.waiting.pressed = true;
    rig.kit.waiting.down = true;
    rig.frame(button);
    rig.kit.waiting.mouse = Some((20.0, 200.0));
    rig.kit.waiting.down = false;
    rig.kit.waiting.released = true;
    assert!(!rig.frame(button));
    // A press that was over before the next frame came.
    rig.kit.waiting.mouse = Some((20.0, 10.0));
    rig.kit.waiting.pressed = true;
    rig.kit.waiting.released = true;
    assert!(rig.frame(button));
    // Something else covers the kit.
    rig.kit.waiting.pressed = true;
    rig.kit.waiting.released = true;
    rig.kit.begin(false);
    assert!(rig.kit.input.mouse.is_none());
}

#[test]
fn tab_goes_round_and_enter_and_space_press() {
    let mut rig = Rig::new();
    let mut ticks = [false; 3];
    let mut show = |rig: &mut Rig, key: Option<KitKey>| {
        rig.kit.waiting.keys.extend(key.map(|key| KeyPress { key, shift: false, ctrl: false }));
        rig.frame(|ui| {
            for (n, on) in ticks.iter_mut().enumerate() {
                ui.checkbox(["a", "b", "c"][n], on);
            }
        });
        ticks
    };
    show(&mut rig, Some(KitKey::Space));
    assert_eq!(show(&mut rig, None), [false; 3], "nothing has the keyboard yet");
    rig.kit.focus_first();
    show(&mut rig, None);
    assert_eq!(show(&mut rig, Some(KitKey::Space)), [true, false, false]);
    show(&mut rig, Some(KitKey::Next));
    assert_eq!(show(&mut rig, Some(KitKey::Confirm)), [true, true, false]);
    show(&mut rig, Some(KitKey::Down));
    show(&mut rig, Some(KitKey::Next));
    assert_eq!(show(&mut rig, Some(KitKey::Space)), [false, true, false], "past the end: first");
    show(&mut rig, Some(KitKey::Previous));
    assert_eq!(show(&mut rig, Some(KitKey::Space)), [false, true, true]);
    show(&mut rig, Some(KitKey::Cancel));
    assert!(!rig.kit.has_focus());
}

/// Two panels, the second one lying over the first.
#[test]
fn each_zone_has_its_own_mouse_and_tab_key() {
    let mut rig = Rig::new();
    let mut hits = [0; 3];
    let mut show = |rig: &mut Rig, on_top: &str, press: Option<KitKey>| {
        rig.kit.waiting.keys.extend(press.map(|key| KeyPress { key, shift: false, ctrl: false }));
        rig.frame(|ui| {
            let place = Rect::new(0.0, 0.0, 200.0, 100.0);
            for (n, zone) in ["under", "over", "bar"].into_iter().enumerate() {
                ui.state.zone(zone, zone == on_top, zone != "bar");
                ui.named(zone, |ui| {
                    ui.inside(place, |ui| {
                        hits[n] += ui.button("one") as i32;
                        hits[n] += 10 * ui.button("two") as i32;
                    })
                });
            }
        });
        hits
    };
    let mut click = |rig: &mut Rig, on_top: &str| {
        rig.kit.waiting.mouse = Some((20.0, 10.0));
        (rig.kit.waiting.pressed, rig.kit.waiting.down) = (true, true);
        show(rig, on_top, None);
        (rig.kit.waiting.released, rig.kit.waiting.down) = (true, false);
        show(rig, on_top, None)
    };
    assert_eq!(click(&mut rig, "over"), [0, 1, 0], "only the one on top has the mouse");
    assert_eq!(click(&mut rig, "under"), [1, 1, 0]);
    assert!(rig.kit.has_focus());
    assert_eq!(click(&mut rig, "bar"), [1, 1, 1]);
    assert!(!rig.kit.has_focus(), "a bar does not keep the keyboard");

    rig.kit.focus_first_in("over");
    show(&mut rig, "bar", None);
    show(&mut rig, "bar", Some(KitKey::Next));
    assert_eq!(show(&mut rig, "bar", Some(KitKey::Space)), [1, 11, 1]);
    show(&mut rig, "bar", Some(KitKey::Next));
    assert_eq!(show(&mut rig, "bar", Some(KitKey::Space)), [1, 12, 1], "round in its own zone");
    show(&mut rig, "bar", Some(KitKey::Down));
    assert_eq!(show(&mut rig, "bar", Some(KitKey::Space)), [1, 22, 1], "and so do the arrows");
}

/// The same with a gamepad: the shoulder buttons and the cross go round.
#[test]
fn a_gamepad_moves_and_presses() {
    use crate::gamepad::GamepadButton as Button;
    let mut rig = Rig::new();
    let mut ticks = [false; 3];
    let mut show = |rig: &mut Rig, button: Option<Button>| {
        rig.kit.waiting.gather_buttons(|b| Some(b) == button);
        rig.frame(|ui| {
            for (n, on) in ticks.iter_mut().enumerate() {
                ui.checkbox(["a", "b", "c"][n], on);
            }
        });
        ticks
    };
    rig.kit.focus_first();
    show(&mut rig, None);
    show(&mut rig, Some(Button::DPadDown));
    assert_eq!(show(&mut rig, Some(Button::South)), [false, true, false]);
    show(&mut rig, Some(Button::RightTrigger));
    assert_eq!(show(&mut rig, Some(Button::South)), [false, true, true]);
    show(&mut rig, Some(Button::LeftTrigger));
    assert_eq!(show(&mut rig, Some(Button::South)), [false, false, true]);
    show(&mut rig, Some(Button::East));
    assert!(!rig.kit.has_focus());
}

/// The line around the part with the keyboard is not drawn through its letters.
#[test]
fn the_ring_stands_beside_the_letters() {
    let mut rig = Rig::new();
    let mut on = false;
    rig.kit.focus_first();
    rig.frame(|ui| ui.checkbox("Solid", &mut on));
    let mut surface = NullRenderer::new(400, 300);
    surface.start_recording();
    let mut font = BitmapFont::new();
    let mut painter = UiPainter::new(&mut surface, UiSpace::identity((400.0, 300.0)));
    rig.kit.begin(true);
    let area = Rect::new(20.0, 0.0, 380.0, 300.0);
    let mut ui = Ui::new(&mut painter, &mut font, Style::default(), &mut rig.kit, "test", area);
    ui.checkbox("Solid", &mut on);
    let part = ui.last();
    rig.kit.finish(&mut painter, &mut font);
    let upright = surface.ops().iter().filter_map(|op| match op {
        DrawOp::Fill(r) if r.w <= 2.0 && r.h > 10.0 => Some(*r),
        _ => None,
    });
    let upright: Vec<Rect> = upright.collect();
    assert_eq!(upright.len(), 2, "the left and the right side");
    for line in upright {
        assert!(line.x + line.w <= part.x || line.x >= part.x + part.w, "{line:?} in {part:?}");
    }
}

#[test]
fn a_field_hands_over_its_text_once_however_it_is_left() {
    for leave in ["enter", "tab", "click"] {
        let mut rig = Rig::new();
        let fields = |ui: &mut Ui| {
            let a = ui.text_field("a", "old", 6);
            (a, ui.text_field("b", "", 6))
        };
        rig.click(30.0, 10.0, fields);
        assert_eq!(rig.letters("new", fields), (None, None), "not while typing");
        let got = match leave {
            "enter" => rig.key(KitKey::Confirm, fields),
            "tab" => rig.key(KitKey::Next, fields),
            _ => {
                rig.kit.waiting.mouse = Some((390.0, 290.0));
                rig.kit.waiting.pressed = true;
                rig.frame(fields)
            }
        };
        assert_eq!(got.0.as_deref(), Some("new"), "{leave}");
        assert_eq!(rig.frame(fields), (None, None), "{leave}: once");
        assert_eq!(rig.kit.takes_text(), leave == "tab", "{leave}");
    }
    // Never mind.
    let mut rig = Rig::new();
    let field = |ui: &mut Ui| ui.text_field("a", "old", 6);
    rig.click(30.0, 10.0, field);
    rig.letters("new", field);
    assert_eq!(rig.key(KitKey::Cancel, field), None);
    assert_eq!(rig.frame(field), None);
    // Unchanged text is not an answer either.
    rig.key(KitKey::Confirm, field);
    assert!(rig.kit.takes_text(), "Enter opens it again");
    assert_eq!(rig.key(KitKey::Confirm, field), None);
}

#[test]
fn numbers_stay_in_range_and_nonsense_changes_nothing() {
    let field = |v: f64| move |ui: &mut Ui| ui.number("n", v, (0.0, 10.0), 0.1, 4);
    for (typed, expected) in
        [("3,5", Some(3.5)), ("99", Some(10.0)), ("-4", Some(0.0)), ("two", None), ("NaN", None)]
    {
        let mut rig = Rig::new();
        rig.click(30.0, 10.0, field(5.0));
        rig.letters(typed, field(5.0));
        assert_eq!(rig.key(KitKey::Confirm, field(5.0)), expected, "{typed}");
    }
    let mut rig = Rig::new();
    rig.click(30.0, 10.0, field(0.2));
    assert_eq!(rig.key(KitKey::Up, field(0.2)), Some(0.3), "and not 0.30000000000000004");
}

#[test]
fn a_dropdown_opens_over_other_parts_and_keeps_their_clicks() {
    let mut rig = Rig::new();
    let (mut at, mut pressed) = (0, 0);
    let mut show = |rig: &mut Rig, click: Option<(f32, f32)>, key: Option<KitKey>| {
        let mut add = |ui: &mut Ui| {
            let items: Vec<Item> = ["one", "two", "three"].map(Item::new).to_vec();
            if let Some(n) = ui.dropdown("d", items[at].text.as_str(), 12, &items, Some(at)) {
                at = n;
            }
            pressed += usize::from(ui.button("Under the list"));
        };
        match (click, key) {
            (Some((x, y)), _) => rig.click(x, y, add),
            (_, Some(key)) => rig.key(key, add),
            _ => rig.frame(&mut add),
        }
        (at, pressed)
    };
    show(&mut rig, Some((30.0, 10.0)), None);
    assert!(rig.kit.popup_is_open());
    assert_eq!(show(&mut rig, Some((30.0, 26.0 + 2.0 + 30.0)), None), (1, 0), "the second row");
    assert!(!rig.kit.popup_is_open());
    // A press beside it only closes it.
    show(&mut rig, Some((30.0, 10.0)), None);
    assert_eq!(show(&mut rig, Some((390.0, 40.0)), None), (1, 0));
    assert!(!rig.kit.popup_is_open());
    assert_eq!(show(&mut rig, Some((30.0, 40.0)), None), (1, 1), "now the button gets it");
    // By keyboard, also with the first letter.
    rig.kit.focus_first();
    show(&mut rig, None, None);
    show(&mut rig, None, Some(KitKey::Confirm));
    show(&mut rig, None, Some(KitKey::Down));
    assert_eq!(show(&mut rig, None, Some(KitKey::Confirm)).0, 2);
    show(&mut rig, None, Some(KitKey::Confirm));
    rig.kit.waiting.text.push('o');
    assert_eq!(show(&mut rig, None, Some(KitKey::Confirm)).0, 2, "Enter came before the letter");
    show(&mut rig, None, Some(KitKey::Confirm));
    rig.kit.waiting.text.push('o');
    show(&mut rig, None, None);
    assert_eq!(show(&mut rig, None, Some(KitKey::Confirm)).0, 0);
}

#[test]
fn only_the_rows_on_the_screen_are_drawn() {
    let mut rig = Rig::new();
    let mut at = Some(0);
    let mut show = |rig: &mut Rig, key: Option<KitKey>, count: usize| {
        rig.kit.waiting.keys.extend(key.map(|key| KeyPress { key, shift: false, ctrl: false }));
        rig.frame(|ui| {
            ui.list("l", 260.0, 26.0, count, &mut at, |_| Row { text: "row", ..Row::default() })
        });
        at
    };
    show(&mut rig, None, 20);
    let few = rig.drawn;
    show(&mut rig, None, 10_000);
    assert_eq!(rig.drawn, few, "ten thousand cost as much as twenty");
    rig.kit.focus_first();
    show(&mut rig, None, 10_000);
    assert_eq!(show(&mut rig, Some(KitKey::End), 10_000), Some(9_999));
    assert_eq!(show(&mut rig, Some(KitKey::Down), 10_000), Some(9_999));
    assert_eq!(show(&mut rig, Some(KitKey::PageUp), 10_000), Some(9_989));
    // The list got shorter while its last row was marked.
    show(&mut rig, Some(KitKey::Up), 3);
    show(&mut rig, Some(KitKey::Up), 0);
}

#[test]
fn a_window_covers_what_is_under_it() {
    let mut rig = Rig::new();
    let mut under = 0;
    let mut open = true;
    let mut answers = Vec::new();
    let mut show = |rig: &mut Rig, click: Option<(f32, f32)>, key: Option<KitKey>| {
        let mut add = |ui: &mut Ui| {
            under += usize::from(ui.button("Under"));
            if open {
                let area = Rect::new(0.0, 0.0, 380.0, 200.0);
                let closed = ui.window("Sure?", area, |ui| {
                    if ui.primary("Yes") {
                        answers.push("yes");
                    }
                    if ui.button("No") {
                        answers.push("no");
                    }
                });
                open &= !closed;
            }
        };
        match (click, key) {
            (Some((x, y)), _) => rig.click(x, y, add),
            (_, Some(key)) => rig.key(key, add),
            _ => rig.frame(&mut add),
        }
        (under, open, answers.clone())
    };
    show(&mut rig, None, None);
    assert_eq!(show(&mut rig, Some((60.0, 18.0)), None).0, 0, "it is behind the window");
    assert_eq!(show(&mut rig, None, Some(KitKey::Confirm)).2, ["yes"], "Enter: the amber button");
    assert!(!show(&mut rig, None, Some(KitKey::Cancel)).1, "Escape closes it");
    show(&mut rig, None, None);
    assert_eq!(show(&mut rig, Some((60.0, 10.0)), None).0, 1);
}

/// The part that opened a window still has the keyboard when it opens. Escape
/// must close the window, and Tab go into it.
#[test]
fn an_open_window_gets_the_keys_before_what_opened_it() {
    let mut rig = Rig::new();
    let (mut open, mut inside) = (false, 0);
    let mut show = |rig: &mut Rig, key: Option<KitKey>| {
        rig.kit.waiting.keys.extend(key.map(|key| KeyPress { key, shift: false, ctrl: false }));
        rig.frame(|ui| {
            open |= ui.button("Open");
            if open {
                let area = Rect::new(0.0, 100.0, 380.0, 150.0);
                open = ui.sheet_under(area, |ui| inside += usize::from(ui.button("In")));
            }
        });
        (open, inside)
    };
    rig.kit.focus_first();
    show(&mut rig, None);
    assert!(show(&mut rig, Some(KitKey::Confirm)).0);
    show(&mut rig, None);
    assert_eq!(show(&mut rig, Some(KitKey::Next)), (true, 0));
    assert_eq!(show(&mut rig, Some(KitKey::Confirm)), (true, 1));
    show(&mut rig, Some(KitKey::Cancel));
    assert!(!show(&mut rig, Some(KitKey::Cancel)).0);
}

#[test]
fn a_section_folds_by_mouse_and_by_arrows() {
    let mut rig = Rig::new();
    let show = |ui: &mut Ui| {
        let mut open = false;
        ui.section("Body", "two rows", true, |_| open = true);
        open
    };
    assert!(rig.frame(show));
    rig.click(30.0, 10.0, show);
    assert!(!rig.frame(show));
    rig.key(KitKey::Right, show);
    assert!(rig.frame(show));
    rig.key(KitKey::Right, show);
    assert!(rig.frame(show), "it is open already");
    rig.key(KitKey::Left, show);
    assert!(!rig.frame(show));
}

#[test]
fn typed_text_can_be_taken_before_its_field_goes() {
    let mut rig = Rig::new();
    let field = |ui: &mut Ui| ui.named("one", |ui| ui.text_field("t", "", 6));
    rig.click(30.0, 10.0, field);
    rig.letters("half", field);
    let (_, text) = rig.kit.take_edit().expect("text was being typed");
    assert_eq!(text, "half");
    // The field of another object, with the same label, must not get it.
    assert_eq!(rig.frame(|ui| ui.named("two", |ui| ui.text_field("t", "", 6))), None);
    assert!(!rig.kit.takes_text());
}

/// Two areas that scroll, one below the other: the keyboard going to a part of the
/// lower one must not scroll the upper one, and has to scroll its own.
#[test]
fn a_scrolled_area_only_follows_the_parts_that_are_in_it() {
    let mut rig = Rig::new();
    let page = |ui: &mut Ui| {
        let mut last = None;
        for (n, name) in ["upper", "lower"].into_iter().enumerate() {
            ui.scrolled(name, Rect::new(0.0, 150.0 * n as f32, 200.0, 100.0), |ui| {
                for part in 0..8 {
                    ui.button(&format!("{name} {part}"));
                }
                if n == 1 {
                    last = Some((ui.id("lower 7"), ui.last()));
                }
            });
        }
        last.unwrap()
    };
    let (id, before) = rig.frame(page);
    assert!(before.y > 250.0, "out of view");
    rig.frame(|ui| ui.give_keyboard(id));
    for _ in 0..3 {
        rig.frame(page);
    }
    let (_, after) = rig.frame(page);
    assert!(after.y >= 150.0 && after.y + after.h <= 250.0, "{after:?}");
}
