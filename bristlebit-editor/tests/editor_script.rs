// bristlebit-editor/tests/editor_script.rs — script editor regression tests
// (7D-3 checkpoint 5, docs/bristlebit-master-plan.md §5.4), driven through
// `EditorHarness` (tests/common/mod.rs). See each test's own comment for
// which defect it pins.

mod common;

use bristlebit::input::Key;
use bristlebit::kit::style::ROW;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{Page, WidgetId};
use bristlebit_editor::editor::EditorMode;
use common::{click_page, select_dock_tab, EditorHarness};

/// Opens `content` as `<dir>/script.rhai` by clicking it in the Files panel.
fn open_script(h: &mut EditorHarness, dir: &std::path::Path, content: &str) {
    std::fs::write(dir.join("script.rhai"), content).expect("test script file must be writable");
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    select_dock_tab(h, PanelId::FileBrowser);
    let row_rect = h
        .state
        .ui_frame()
        .rect_of(bristlebit_editor::editor::ui::WidgetId::FileBrowserRow(0))
        .expect("script.rhai's row was not drawn");
    h.click(row_rect.x + 1.0, row_rect.y + 1.0);
    assert!(
        matches!(h.state.mode(), EditorMode::Script),
        "opening a .rhai file must open the script editor"
    );
}

/// The middle of a letter's place in the script, in logical pixels, by what the page
/// itself says. `row` counts the rows on the screen.
fn place(h: &mut EditorHarness, col: usize, row: usize) -> (f32, f32) {
    let layout = h.state.script_layout();
    let k = h.state.kit_pixels();
    let y = layout.text.y + ROW * row as f32 + ROW / 2.0;
    ((layout.x_of(col) + 1.0) * k, y * k)
}

/// Step 1-13: there is no script panel beside the map. The Script tab goes back to
/// the script that is open, and says so when there is none.
#[test]
fn the_script_tab_goes_back_to_the_open_script() {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join("editor_script_view_scripter");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    let mut h = EditorHarness::new();
    click_page(&mut h, Page::Script);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)), "there is nothing to show");

    open_script(&mut h, &dir, "let a = 1;\n");
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    click_page(&mut h, Page::Script);
    assert!(matches!(h.state.mode(), EditorMode::Script));
    assert_eq!(h.state.script_buffer()[0], "let a = 1;");
}

/// R67 (§3 in the master plan): the script panel's first click used its own
/// formula — a fixed `gutter_w = 4` (cells) with no `hscroll` term at all —
/// instead of the real, dynamic gutter `draw_script_editor`/`ScriptLayout` use.
/// That panel is gone since step 1-13; the same must hold for the script editor
/// that fills the window.
#[test]
fn r67_the_first_click_in_a_script_lands_in_the_exact_column_clicked() {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join("editor_script_r67_first_click_repro");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");

    let mut h = EditorHarness::new();
    open_script(&mut h, &dir, "ab\ncd\n");

    // Column 1 of line 0 ("ab"), and not column 0, so that a mistake of even one
    // letter in the width of the numbers would be seen.
    let (px, py) = place(&mut h, 1, 0);
    h.click(px, py);

    assert_eq!(
        h.state.script_cursor(),
        (1, 0),
        "the first click into a script must land exactly where `ScriptLayout` (and the draw side) say column 1 of line 0 is"
    );
}

/// R67: a click on the message of a mistake could find a line under it. The message
/// has a row of its own, right under the line it is about.
#[test]
fn r67_clicking_the_message_of_a_mistake_does_not_move_the_cursor() {
    let mut h = EditorHarness::new();
    open_script(&mut h, &temp_dir("r67_message"), "let a = 1;\nlet b = (;\nlet c = 3;\n");
    assert_eq!(h.state.script_error().map(|(line, _)| line), Some(1));
    let (x, y) = place(&mut h, 3, 0);
    h.click(x, y);
    assert_eq!(h.state.script_cursor(), (3, 0));
    let (x, y) = place(&mut h, 5, 2);
    h.click(x, y);
    assert_eq!(h.state.script_cursor(), (3, 0), "the row of the message");
    let (x, y) = place(&mut h, 5, 3);
    h.click(x, y);
    assert_eq!(h.state.script_cursor(), (5, 2), "the line after it is one row further down");
}

/// R68: the wheel reaches the last line of a script with more than 999, whose
/// numbers are wider.
#[test]
fn r68_the_focused_script_editor_wheel_can_scroll_to_the_last_line_of_a_1000_plus_line_file() {
    let lines: String = (0..1005).map(|i| format!("let x{i} = {i};\n")).collect();
    let mut h = EditorHarness::new();
    open_script(&mut h, &temp_dir("r68_wide"), &lines);
    assert_eq!(h.state.script_layout().digits, 4);
    let (x, y) = place(&mut h, 0, 0);
    // Each notch is two lines, whatever it says.
    for _ in 0..600 {
        h.wheel(x, y, -2.0);
    }
    let layout = h.state.script_layout();
    let row = layout.row_of(1004).expect("it is not scrolled past");
    assert_eq!(row + 1, layout.rows, "the last line is at the bottom");
}

/// R73 (§3 in the master plan): selection highlighting used to be a
/// per-TOKEN background decision the syntax highlighter made while
/// drawing each token (checked once, at the token's first character) —
/// a selection boundary landing mid-token highlighted the whole token
/// instead of just the selected characters. Fixed by painting the
/// selection as its own exact per-character background FILL before any
/// text draws. This selects half of the identifier "identifier" (chars
/// 6..10, "enti") and confirms the recorded `Fill` is exactly 4 characters
/// wide — not the whole 10-character token.
#[test]
fn r73_a_selection_starting_mid_token_highlights_only_the_selected_characters() {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join("editor_script_r73_mid_token_selection_repro");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");

    let mut h = EditorHarness::new();
    // "let identifier = 5;" — "identifier" spans chars 4..14; this selects
    // chars 6..10 ("enti"), squarely inside that one token.
    open_script(&mut h, &dir, "let identifier = 5;\n");

    // A click places the cursor at char 6.
    let (x, y) = place(&mut h, 6, 0);
    h.click(x, y);
    assert_eq!(h.state.script_cursor(), (6, 0));

    h.press_key(Key::LeftShift);
    for _ in 0..4 {
        h.press_key(Key::Right);
        h.release_key(Key::Right);
    }
    h.release_key(Key::LeftShift);
    assert_eq!(h.state.script_cursor(), (10, 0), "Shift+Right x4 must select exactly 4 characters");

    h.start_recording();
    h.frame();

    let (layout, k) = (h.state.script_layout(), h.state.kit_pixels());
    let expected = bristlebit_sim::math::Rect::new(
        layout.x_of(6) * k,
        layout.text.y * k,
        4.0 * layout.char_w * k,
        ROW * k,
    );
    let found = h.draw_ops().iter().any(|op| match op {
        DrawOp::Fill(r) => {
            (r.x - expected.x).abs() < 0.5
                && (r.y - expected.y).abs() < 0.5
                && (r.w - expected.w).abs() < 0.5
                && (r.h - expected.h).abs() < 0.5
        }
        _ => false,
    });
    assert!(
        found,
        "expected an exact 4-character-wide selection Fill at {:?}, got: {:?}",
        expected,
        h.draw_ops().iter().filter(|op| matches!(op, DrawOp::Fill(_))).collect::<Vec<_>>()
    );
}

fn temp_dir(tag: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    dir
}

fn find(h: &mut EditorHarness, text: &str) {
    h.press_key(Key::LeftCtrl);
    h.key(Key::F);
    h.release_key(Key::LeftCtrl);
    h.type_text(text);
}

/// R208: Find looked in a lower-case copy of the line and used the place it
/// found in the line itself. The small letter of "\u{130}" takes more room than
/// the capital, so the place was past the end, and the editor crashed.
#[test]
fn r208_find_works_after_letters_whose_small_form_is_longer() {
    let mut h = EditorHarness::new();
    open_script(&mut h, &temp_dir("r208"), "\u{130}\u{130}x\nlet Speed = 1;\n");
    find(&mut h, "x");
    assert_eq!(h.state.script_selection(), Some(((2, 0), (3, 0))));
    h.key(Key::Escape);
    find(&mut h, "sPEED");
    assert_eq!(h.state.script_selection(), Some(((4, 1), (9, 1))), "capitals make no difference");
}

/// R212: Backspace at the start of a script and Delete at its end change
/// nothing, but each was a step to undo, and threw away what could be redone.
#[test]
fn r212_backspace_and_delete_that_change_nothing_are_no_step() {
    let mut h = EditorHarness::new();
    open_script(&mut h, &temp_dir("r212"), "ab\n");
    h.key(Key::End);
    h.type_text("c");
    h.press_key(Key::LeftCtrl);
    h.key(Key::Z);
    h.release_key(Key::LeftCtrl);
    let steps = |h: &EditorHarness| (h.state.script_undo_len(), h.state.script_redo_len());
    assert_eq!(steps(&h), (0, 1), "there is something to redo");
    h.key(Key::End);
    h.key(Key::Delete);
    assert_eq!(steps(&h), (0, 1), "Delete at the end");
    h.key(Key::Home);
    h.key(Key::Backspace);
    assert_eq!(steps(&h), (0, 1), "Backspace at the start");
    // A selection that was made and taken back again holds nothing.
    h.press_key(Key::LeftShift);
    h.key(Key::Right);
    h.key(Key::Left);
    h.release_key(Key::LeftShift);
    assert_eq!(h.state.script_selection(), None);
    h.key(Key::Backspace);
    assert_eq!(steps(&h), (0, 1), "Backspace with an empty selection");
    h.key(Key::Delete);
    assert_eq!((h.state.script_buffer()[0].as_str(), steps(&h)), ("b", (1, 0)), "a real one is");
}
