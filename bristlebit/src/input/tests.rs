// input/tests.rs — the keyboard, without a window.

use super::*;

#[test]
fn consumed_once_even_across_multiple_steps_in_one_frame() {
    let mut input = InputManager::new();
    input.handle_pressed(Key::Space);

    input.consume_step(); // first sim step this (heavy) frame
    assert!(input.just_pressed(Key::Space));

    input.consume_step(); // second sim step, same frame
    assert!(!input.just_pressed(Key::Space), "a second step must not see the same press again");
}

#[test]
fn survives_a_frame_that_runs_zero_steps() {
    let mut input = InputManager::new();
    input.handle_pressed(Key::Space);

    // Light frame: no simulation step runs, so nothing consumes it —
    // only the per-frame decay ticks the buffer down.
    input.decay(1.0 / 240.0);
    assert!(
        !input.just_pressed(Key::Space),
        "no step ran yet, so nothing should be marked just-pressed"
    );

    // Next frame, a step finally runs and should still see the press.
    input.consume_step();
    assert!(input.just_pressed(Key::Space), "a press must survive a frame that ran zero steps");
}

#[test]
fn expires_if_unclaimed_past_the_buffer_window() {
    let mut input = InputManager::new();
    input.handle_pressed(Key::Space);

    // Starve it past INPUT_BUFFER_WINDOW without any step consuming it.
    input.decay(INPUT_BUFFER_WINDOW + 0.01);

    input.consume_step();
    assert!(
        !input.just_pressed(Key::Space),
        "an unclaimed press should eventually expire, not buffer forever"
    );
}

#[test]
fn press_and_release_within_one_frame_still_registers() {
    let mut input = InputManager::new();
    input.handle_pressed(Key::Space);
    input.handle_released(Key::Space);

    input.consume_step();
    assert!(
        input.just_pressed(Key::Space) && input.is_held(Key::Space),
        "a tap shorter than one frame must still register as a press"
    );
    input.consume_step();
    assert!(!input.is_held(Key::Space) && input.just_released(Key::Space));
}

#[test]
fn is_held_stays_from_the_press_to_the_release() {
    let mut input = InputManager::new();
    assert!(!input.is_held(Key::W));
    input.handle_pressed(Key::W);
    for _ in 0..3 {
        input.consume_step();
        assert!(input.is_held(Key::W), "is_held must stay true after the press was taken");
    }
    input.handle_released(Key::W);
    input.consume_step();
    assert!(!input.is_held(Key::W));
}

/// R246: Windows sends the text of a program that types for the user as a press
/// of no key at all, with the letter beside it.
#[test]
fn r246_text_that_comes_without_a_key_is_typed() {
    use winit::keyboard::{Key as Logical, NativeKey};
    let packet = Logical::Unidentified(NativeKey::Windows(0xe7));
    assert_eq!(Key::typed_text(&packet, Some("é")), "é");
    assert_eq!(Key::typed_text(&packet, Some("\r")), "");
    assert_eq!(Key::typed_text(&packet, None), "");
    let mut input = InputManager::new();
    input.handle_text("dict");
    input.handle_typed(Key::Backspace, "");
    input.handle_released(Key::Backspace);
    input.handle_text("ation");
    input.begin_text_capture();
    input.finish_text_capture();
    let mut steps = Vec::new();
    for _ in 0..3 {
        input.consume_step();
        input.begin_text_capture();
        steps.push((input.take_text(), input.just_pressed(Key::Backspace)));
        input.finish_text_capture();
    }
    assert_eq!(steps[0], ("dict".to_string(), true));
    assert_eq!(steps[1], ("ation".to_string(), false));
}

// ── Test: Step 5e snapshot() (docs/bristlebit-phase5-plan.md) — moved from
// scripting/types.rs's snapshot_keys, which this replaces. ────────────

#[test]
fn snapshot_uses_lowercase_names() {
    // Regression test: the old KEY_MAP this moved from previously
    // emitted "W"/"Up"/"Enter" while both the documented API
    // (bristlebit-scripting-api.md §3) and every demo script call
    // ctx.is_held("w") / ctx.just_pressed("enter") in lowercase. The
    // mismatch meant scripts gating on movement/menu keys silently
    // never matched — e.g. the original demo's player script
    // (docs/archive/demo/scripts/player.rhai) had a tutorial gate that
    // never dismissed, which zeroed player velocity every frame.
    let mut input = InputManager::new();
    input.handle_pressed(Key::W);
    input.handle_pressed(Key::Enter);
    input.consume_step();

    let snap = input.snapshot();
    assert!(snap.is_held("w"), "held set should use lowercase key names");
    assert!(snap.just_pressed("enter"), "just_pressed set should use lowercase key names");
    assert!(
        !snap.is_held("W") && !snap.just_pressed("Enter"),
        "no capitalized names should leak through"
    );
}

#[test]
fn r108_every_letter_key_reaches_scripts() {
    let letters = [
        Key::A,
        Key::B,
        Key::C,
        Key::D,
        Key::E,
        Key::F,
        Key::G,
        Key::H,
        Key::I,
        Key::J,
        Key::K,
        Key::L,
        Key::M,
        Key::N,
        Key::O,
        Key::P,
        Key::Q,
        Key::R,
        Key::S,
        Key::T,
        Key::U,
        Key::V,
        Key::W,
        Key::X,
        Key::Y,
        Key::Z,
    ];
    for (key, name) in letters.into_iter().zip('a'..='z') {
        let mut input = InputManager::new();
        input.handle_pressed(key);
        input.consume_step();
        let snap = input.snapshot();
        assert!(snap.just_pressed(&name.to_string()), "{name} never reached scripts");
        assert!(snap.is_held(&name.to_string()));
    }
}

// ── Tests: R12 (7A-2, docs/bristlebit-master-plan.md) — text_buffer must
// not survive a frame nothing asked to capture it ──────────────────────

#[test]
fn text_buffer_is_cleared_after_a_frame_with_no_capture_request() {
    let mut input = InputManager::new();
    input.text_buffer.push_str("stray keystrokes");
    input.finish_text_capture();
    assert!(input.text_buffer.is_empty(), "with no begin_text_capture call this frame, leftover text must not survive into a later, unrelated consumer");
}

#[test]
fn text_buffer_survives_a_frame_that_requested_capture() {
    let mut input = InputManager::new();
    input.text_buffer.push_str("hello");
    input.begin_text_capture();
    input.finish_text_capture();
    assert_eq!(
        input.text_buffer, "hello",
        "a widget that called begin_text_capture this frame must still see its text"
    );
}

#[test]
fn a_capture_request_does_not_carry_over_to_the_next_frame() {
    let mut input = InputManager::new();
    input.begin_text_capture();
    input.finish_text_capture(); // consumes this frame's request
    input.text_buffer.push_str("typed after focus moved away");
    input.finish_text_capture(); // no request renewed this frame
    assert!(input.text_buffer.is_empty(), "begin_text_capture must be renewed every frame — a stale request from an earlier frame must not protect a later one");
}

// ── Tests: R44 (7A-11, docs/bristlebit-master-plan.md) — Space must reach
// text_buffer even though winit reports it as a Named key, not a
// Character ──────────────────────────────────────────────────────────

#[test]
fn logical_key_text_produces_a_space_for_the_named_space_key() {
    let key = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Space);
    assert_eq!(Key::typed_text(&key, None), " ");
}

#[test]
fn logical_key_text_passes_through_an_ordinary_character_key() {
    let key = winit::keyboard::Key::Character("a".into());
    assert_eq!(Key::typed_text(&key, None), "a");
}

#[test]
fn logical_key_text_strips_control_characters_from_a_character_key() {
    // Some IME/compose sequences can hand back a control character
    // inside `Key::Character` — filtered here the same way the
    // original inline match in `Engine::poll_events` always did.
    let key = winit::keyboard::Key::Character("\u{7}".into());
    assert_eq!(Key::typed_text(&key, None), "");
}

#[test]
fn logical_key_text_is_empty_for_other_named_keys() {
    // Enter/Backspace/Tab/arrows etc. are handled through their own
    // physical-key `just_pressed` paths elsewhere (script_editor.rs) —
    // this function must not also inject them as text.
    let key = winit::keyboard::Key::Named(winit::keyboard::NamedKey::Enter);
    assert_eq!(Key::typed_text(&key, None), "");
}
