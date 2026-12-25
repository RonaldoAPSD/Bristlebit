// tests/editor_quick_input.rs — nothing the user does gets lost, however quick it
// is and however fast the screen (step 1-20: R241, R242).
//
// Clicks, keys and turns of the wheel come from the system between two drawn
// frames. The logic runs in steps of a sixtieth of a second: at 30 Hz each frame has
// two of them, at 144 Hz most frames have none. The tests go through the engine's
// own loop (`at_hz`) and do one thing at a time.

mod common;

use bristlebit::input::Key;
use bristlebit::mouse::MouseButton;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{InspectorField, ToolKind, WidgetId};
use bristlebit_editor::editor::EditorMode;
use common::{canvas_pixel_for_grid, make_object, EditorHarness};

/// The usual screens, and an editor that rests: it looks every 50 ms.
const RATES: [f32; 5] = [30.0, 60.0, 74.0, 144.0, 20.0];

/// The button goes down and up before anything else can happen.
fn tap(h: &mut EditorHarness, hz: f32, at: (f32, f32)) {
    h.move_mouse(at.0, at.1);
    h.at_hz(hz, |_, mouse| {
        mouse.handle_pressed(MouseButton::Left);
        mouse.handle_released(MouseButton::Left);
    });
}

/// R241: a list box wanted the button to be down still when it was drawn.
#[test]
fn r241_a_very_short_click_opens_a_list_and_picks_from_it() {
    for hz in RATES {
        let mut h = EditorHarness::new();
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.click(x, y);
        let id = make_object(&mut h, 5, 5);
        h.frame();
        let r = h.state.inspector_place(InspectorField::Layer).expect("drawn");
        for n in [0, 1, 0, 1] {
            tap(&mut h, hz, (r.x + 8.0, r.y + r.h / 2.0));
            assert!(h.state.kit().popup_is_open(), "{hz} Hz, row {n}");
            let (row, k) = (h.state.kit().popup_rows()[n], h.state.kit_pixels());
            tap(&mut h, hz, ((row.x + 20.0) * k, (row.y + row.h / 2.0) * k));
            assert!(!h.state.kit().popup_is_open(), "{hz} Hz: the row was only marked");
            let (is, all) = (&h.state.grid().objects[&id].collider_layer, h.state.grid());
            assert_eq!(*is, ["", &all.collision_layers[0]][n], "{hz} Hz");
        }
    }
}

/// R242: a turn that fell into a frame without a step was thrown away, and one in a
/// frame with two steps counted twice.
#[test]
fn r242_every_turn_of_the_wheel_counts_once() {
    for hz in RATES {
        let mut h = EditorHarness::new();
        let at = canvas_pixel_for_grid(&h, 10, 10);
        h.move_mouse(at.0, at.1);
        for n in 1..=12 {
            h.at_hz(hz, |_, mouse| mouse.handle_scroll(0.0, 1.0));
            let zoom = 1.1f32.powi(n);
            assert!((h.state.zoom() - zoom).abs() < 0.01, "{hz} Hz, turn {n}: {}", h.state.zoom());
        }
        // Two turns before the next step are two.
        h.at_hz(hz, |_, mouse| {
            mouse.handle_scroll(0.0, -1.0);
            mouse.handle_scroll(0.0, -1.0);
        });
        assert!((h.state.zoom() - 1.1f32.powi(10)).abs() < 0.01, "{hz} Hz");
    }
}

/// The same over a list, which the UI kit scrolls while it is drawn.
#[test]
fn r242_every_turn_of_the_wheel_moves_a_list() {
    let moved = |hz: f32| {
        let mut h = EditorHarness::new();
        h.resize(1280, 420); // too low for all of the palette
        let panel = h.state.panels().get(PanelId::Palette).rect;
        h.move_mouse(panel.x + 60.0, panel.y + panel.h / 2.0);
        h.frame();
        let top =
            |h: &EditorHarness| h.state.ui_frame().rect_of(WidgetId::PaletteRow(3)).map(|r| r.y);
        let before = top(&h).expect("drawn");
        for _ in 0..2 {
            h.at_hz(hz, |_, mouse| mouse.handle_scroll(0.0, -0.5));
        }
        before - top(&h).expect("still drawn")
    };
    let right = moved(60.0);
    assert!(right > 0.0);
    for hz in RATES {
        assert_eq!(moved(hz), right, "{hz} Hz");
    }
}

/// A key that is down and up again before the next step, with Ctrl and without.
#[test]
fn r241_a_very_short_key_press_counts_with_what_is_held() {
    let tap = |h: &mut EditorHarness, hz: f32, with: Option<Key>, key: Key| {
        h.at_hz(hz, |input, _| {
            with.into_iter().for_each(|k| input.handle_pressed(k));
            input.handle_pressed(key);
            input.handle_released(key);
            with.into_iter().for_each(|k| input.handle_released(k));
        });
    };
    for hz in RATES {
        let mut h = EditorHarness::new();
        tap(&mut h, hz, None, Key::F);
        assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Fill)), "{hz} Hz");
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.key(Key::B);
        h.click(x, y);
        assert_eq!(h.state.grid().tiles.len(), 1);
        // Z alone resizes the level.
        tap(&mut h, hz, Some(Key::LeftCtrl), Key::Z);
        assert!(matches!(h.state.mode(), EditorMode::Paint(_)), "{hz} Hz: Ctrl was not seen");
        assert_eq!(h.state.grid().tiles.len(), 0, "{hz} Hz: Ctrl+Z was lost");
    }
}

/// Two clicks between two steps are two clicks, each where the mouse was.
#[test]
fn r241_quick_clicks_in_two_places_land_in_both() {
    for hz in RATES {
        let mut h = EditorHarness::new();
        let (a, b) = (canvas_pixel_for_grid(&h, 5, 5), canvas_pixel_for_grid(&h, 9, 7));
        let mapping = h.mapping();
        h.at_hz(hz, |_, mouse| {
            for (x, y) in [a, b] {
                mouse.handle_move(x * 2.0, y * 2.0, mapping);
                mouse.handle_pressed(MouseButton::Left);
                mouse.handle_released(MouseButton::Left);
            }
            mouse.handle_move(a.0 * 2.0, a.1 * 2.0 + 60.0, mapping);
        });
        let cells: Vec<_> = h.state.grid().tiles.keys().map(|(x, y, _)| (*x, *y)).collect();
        assert_eq!(cells, [(5, 5), (9, 7)], "{hz} Hz");
    }
}

/// What is typed right after the key that opens a window goes in the window.
#[test]
fn r240_letters_typed_in_the_same_moment_as_the_n_are_the_name() {
    for hz in RATES {
        let mut h = EditorHarness::new();
        h.at_hz(hz, |input, _| {
            // The next key goes down before the last one is up, as in fast typing.
            for (key, text) in [(Key::N, "n"), (Key::R, "r"), (Key::O, "o")] {
                input.handle_typed(key, text);
            }
            for key in [Key::N, Key::R, Key::O] {
                input.handle_released(key);
            }
        });
        let EditorMode::Prompt(p) = h.state.mode() else { panic!("{hz} Hz: {:?}", h.state.mode()) };
        assert_eq!(p.text, "ro", "{hz} Hz");
    }
}

/// Text, Tab and text again in one go: each goes in its own field.
#[test]
fn r241_text_and_tab_in_one_go_stay_in_order() {
    for hz in RATES {
        let mut h = EditorHarness::new();
        h.key(Key::Z); // Resize: two numbers
        h.frame();
        h.at_hz(hz, |input, _| {
            for (key, text) in [
                (Key::Key4, "4"),
                (Key::Key4, "4"),
                (Key::Tab, ""),
                (Key::Key3, "3"),
                (Key::Key3, "3"),
            ] {
                input.handle_typed(key, text);
                input.handle_released(key);
            }
        });
        h.key(Key::Enter);
        h.frame();
        h.frame();
        assert_eq!((h.state.grid().width, h.state.grid().height), (44, 33), "{hz} Hz");
    }
}
