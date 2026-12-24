// tests/editor_bottom.rs — the Files panel and the Console (step 1-16), by mouse
// and by keyboard, through the real editor. Dragging out of Files is tested in
// editor_assets.rs.

mod common;

use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::WidgetId;
use bristlebit_editor::editor::{ConsoleFilter, EditorMode, EditorState};
use bristlebit_sim::scripting::LogEntry;
use common::{canvas_pixel_for_grid, press, select_dock_tab, EditorHarness};
use std::path::PathBuf;

fn project(tag: &str, files: &[&str]) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("bottom_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    for file in files {
        let path = dir.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "").unwrap();
    }
    std::fs::create_dir_all(&dir).unwrap();
    let mut state = EditorState::new(dir.join("start.level").to_str().unwrap());
    state.open_project_folder(dir.to_string_lossy().into_owned());
    (EditorHarness::with_state(state), dir)
}
fn texts(h: &mut EditorHarness) -> Vec<String> {
    h.start_recording();
    h.frame();
    let text = |op: &DrawOp| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    h.draw_ops().iter().filter_map(text).collect()
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    texts(h).iter().any(|t| t == words)
}
/// The card with this in its line of the list.
fn card(h: &EditorHarness, name: &str) -> WidgetId {
    let n = h.state.file_browser_files().iter().position(|f| f.contains(name));
    WidgetId::FileBrowserRow(n.unwrap_or_else(|| panic!("{name} is not listed")))
}

// ── Files ────────────────────────────────────────────────────────────────────

#[test]
fn folders_are_cards_and_the_one_you_are_in_is_named() {
    let (mut h, dir) = project("folders", &["scripts/ai/spider.rhai", "scripts/player.rhai"]);
    let root = dir.file_name().unwrap().to_string_lossy().into_owned();
    assert!(shows(&mut h, &root));
    let scripts = card(&h, "/ scripts");
    press(&mut h, scripts);
    assert!(shows(&mut h, &format!("{root} / scripts")));
    assert!(shows(&mut h, "player") && shows(&mut h, "script"), "its name and its kind");
    let ai = card(&h, "/ ai");
    press(&mut h, ai);
    assert!(shows(&mut h, &format!("{root} / scripts / ai")));
    for _ in 0..2 {
        let up = card(&h, "[UP]");
        press(&mut h, up);
    }
    assert!(shows(&mut h, &root));
    assert!(!h.state.file_browser_files().iter().any(|f| f.contains("[UP]")), "at the top");
}

#[test]
fn a_file_opens_with_the_keyboard() {
    let (mut h, _) = project("keys", &["a.png", "b.rhai"]);
    // A picture does not open: the click only gives it the keyboard.
    let picture = card(&h, "a.png");
    press(&mut h, picture);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    h.key(Key::Tab);
    h.key(Key::Enter);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Script));
}

/// The grid was hidden under the tiles, and nothing showed that there were more
/// files than fit.
#[test]
fn r100_the_grid_lies_over_the_tiles_and_files_show_that_they_scroll() {
    let many: Vec<String> = (0..40).map(|n| format!("f{n}.rhai")).collect();
    let many: Vec<&str> = many.iter().map(String::as_str).collect();
    let (mut h, _) = project("r100", &many);
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(x, y);
    h.key(Key::Tab);
    h.start_recording();
    h.frame();
    let ops = h.draw_ops();
    let glyph = h.state.palette_tile(h.state.palette_selected()).glyph;
    let is_tile = |op: &DrawOp| matches!(op, DrawOp::Char { ch, .. } if *ch == glyph);
    let last_tile = ops.iter().rposition(is_tile).expect("the tile is drawn");
    let long = |op: &DrawOp| matches!(op, DrawOp::Fill(r) if r.w <= 1.0 && r.h > 100.0);
    assert!(ops[last_tile..].iter().filter(|op| long(op)).count() > 10, "lines after the tiles");

    let k = h.state.ui_space().pt_to_logical();
    let files = h.state.panels().get(PanelId::FileBrowser).content_rect();
    let right = files.right() * k;
    let bar = |op: &DrawOp| match op {
        DrawOp::Fill(r) => r.x > right - 4.0 && r.x < right && r.h > 4.0 && r.h < files.h * k,
        _ => false,
    };
    assert!(ops.iter().any(bar), "a bar at the right edge");
}

/// Right-click > New Folder did nothing, and said nothing.
#[test]
fn r202_new_folder_makes_a_folder_and_goes_there() {
    let (mut h, dir) = project("new_folder", &["a.rhai"]);
    let make = |h: &mut EditorHarness, name: &str| {
        let r = h.state.panels().get(PanelId::FileBrowser).content_rect();
        h.right_click(r.right() - 4.0, r.y + 30.0);
        let menu = h.state.context_menu().expect("a menu");
        let line = menu.items.iter().position(|(name, _)| *name == "New Folder").unwrap();
        press(h, WidgetId::ContextMenuRow(line));
        h.type_text(name);
        h.key(Key::Enter);
        h.frame();
    };
    make(&mut h, "levels");
    assert!(dir.join("levels").is_dir());
    assert!(texts(&mut h).iter().any(|t| t.ends_with(" / levels")), "and it is shown");
    make(&mut h, "deep");
    assert!(dir.join("levels/deep").is_dir(), "in the folder that is shown");
    let said = |h: &mut EditorHarness, words: &str| texts(h).iter().any(|t| t.contains(words));
    // Names that would lead somewhere else, or that are taken.
    for bad in ["../out", "a/b", "..", "c:x"] {
        make(&mut h, bad);
        assert!(said(&mut h, "cannot be called"), "{bad}");
        // The window says so and stays, to try another name.
        assert!(matches!(h.state.mode(), EditorMode::Prompt(_)));
        h.key(Key::Escape);
    }
    assert!(!dir.join("out").exists() && !dir.parent().unwrap().join("out").exists());
    let up = card(&h, "[UP]");
    press(&mut h, up);
    make(&mut h, "deep");
    assert!(said(&mut h, "already something called deep"));
}

// ── The Console ──────────────────────────────────────────────────────────────

fn console(tag: &str) -> EditorHarness {
    let (mut h, _) = project(tag, &[]);
    select_dock_tab(&mut h, PanelId::Console);
    h
}

#[test]
fn the_console_shows_problems_or_everything() {
    let mut h = console("filter");
    h.state.receive_log(vec![
        LogEntry::info("Town loaded"),
        LogEntry::warn("no such layer"),
        LogEntry::error("rat, line 12"),
    ]);
    let line = |h: &mut EditorHarness| {
        let all = texts(h);
        ["Town loaded", "no such layer", "rat, line 12"].map(|t| all.iter().any(|x| x == t))
    };
    assert_eq!(line(&mut h), [true, true, true]);
    assert!(shows(&mut h, "[Problems 2]"));
    press(&mut h, WidgetId::ConsoleShow(ConsoleFilter::Problems));
    assert_eq!(line(&mut h), [false, true, true]);
    press(&mut h, WidgetId::ConsoleShow(ConsoleFilter::Log));
    assert_eq!(line(&mut h), [true, false, false]);
    press(&mut h, WidgetId::ConsoleClear);
    assert!(h.state.console_log().is_empty());
    assert!(shows(&mut h, "Nothing to show."));
}

/// The Console could not scroll back, and cut long messages.
#[test]
fn r161_the_console_scrolls_back_and_shows_all_of_a_message() {
    let mut h = console("scroll");
    let long = "word ".repeat(60) + "END";
    h.state.receive_log((0..50).map(|n| LogEntry::info(format!("message {n}"))).collect());
    h.state.receive_log(vec![LogEntry::error(long)]);
    let all = texts(&mut h);
    assert!(all.iter().any(|t| t.ends_with("END")), "the end of the newest is there: {all:?}");
    assert!(!all.iter().any(|t| t == "message 0"));

    let r = h.state.panels().get(PanelId::Console).content_rect();
    h.wheel(r.x + 40.0, r.y + r.h / 2.0, 1000.0);
    assert!(shows(&mut h, "message 0"), "the first one");
    // It stays there when more comes.
    h.state.receive_log(vec![LogEntry::info("newer")]);
    assert!(shows(&mut h, "message 0") && !shows(&mut h, "newer"));
    // Back at the end it follows again.
    h.wheel(r.x + 40.0, r.y + r.h / 2.0, -1000.0);
    h.state.receive_log(vec![LogEntry::info("newest")]);
    assert!(shows(&mut h, "newest"));
}

#[test]
fn the_console_keeps_a_thousand_messages() {
    let mut h = console("many");
    h.state.receive_log((0..5000).map(|n| LogEntry::info(format!("message {n}"))).collect());
    h.frame();
    assert_eq!(h.state.console_log().len(), 1000);
    assert!(shows(&mut h, "message 4999"));
}
