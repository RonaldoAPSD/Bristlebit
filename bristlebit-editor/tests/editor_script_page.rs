// tests/editor_script_page.rs — the page of the scripts (step 1-17, part 7a): its
// tabs, the search, the list of functions, the files by folder, the help, and what
// is wrong. What is typed in the text is in `editor_script.rs`.

mod common;

use bristlebit::input::Key;
use bristlebit::kit::style::ROW;
use bristlebit::mouse::MouseButton;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::DisplayScale;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::{PanelId, Place, SavedLayout, SavedPanel};
use bristlebit_editor::editor::prefs::{EditorPrefs, PrefsStore};
use bristlebit_editor::editor::ui::{Page, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use common::{click_page, middle_of, press, select_dock_tab, EditorHarness};
use std::path::PathBuf;

/// Two functions of its own, with a call to the engine in the first.
const MONSTER: &str = "// Walks to the player.\nfn on_turn(id, ctx) {\n    \
    let p = ctx.get_path(0, 0, 5, 3, []);\n    attack(id, ctx);\n}\n\n\
    fn attack(id, ctx) {\n    ctx.log(\"hit\");\n}\n";

fn project(tag: &str) -> PathBuf {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("script_page_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["scripts", "scenes"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let long: String = (0..200).map(|n| format!("let line{n} = {n};\n")).collect();
    for (name, text) in [
        ("top.rhai", "let a = 1;\n"),
        ("scripts/monster.rhai", MONSTER),
        ("scripts/player.rhai", long.as_str()),
        ("scenes/pause.rhai", "fn on_start(id, ctx) {}\n"),
        ("scenes/player.rhai", "fn on_update(id, ctx) {}\n"),
    ] {
        std::fs::write(dir.join(name), text).unwrap();
    }
    dir
}

/// The project, on the page of its scripts, with none open yet.
fn on_page(tag: &str) -> (EditorHarness, PathBuf) {
    let dir = project(tag);
    let mut h = EditorHarness::new();
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    click_page(&mut h, Page::Script);
    assert_eq!(h.state.page(), PageId::Script);
    (h, dir)
}

fn texts(h: &mut EditorHarness) -> Vec<String> {
    h.start_recording();
    h.frame();
    let ops = h.draw_ops().iter();
    ops.filter_map(|op| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    })
    .collect()
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    texts(h).iter().any(|t| t.contains(words))
}

/// Opens one by its place in the list: the folders are sorted, and so is what is
/// in them.
fn open(h: &mut EditorHarness, name: &str) {
    let list = ["top", "scenes/pause", "scenes/player", "scripts/monster", "scripts/player"];
    let n = list.iter().position(|l| *l == name).unwrap();
    press(h, WidgetId::ScriptFile(n));
    assert!(matches!(h.state.mode(), EditorMode::Script), "{name}");
}

fn tab(h: &EditorHarness, name: &str) -> u32 {
    let tabs = h.state.script_tab_names();
    tabs.iter().find(|(_, n, _)| n == name).unwrap_or_else(|| panic!("no {name}: {tabs:?}")).0
}

/// Clicks a letter of the script. `row` counts the rows on the screen.
fn click_letter(h: &mut EditorHarness, col: usize, row: usize) {
    let layout = h.state.script_layout();
    let k = h.state.kit_pixels();
    let y = layout.text.y + ROW * row as f32 + ROW / 2.0;
    h.click((layout.x_of(col) + 1.0) * k, y * k);
}

fn cursor_is_seen(h: &mut EditorHarness) -> bool {
    let layout = h.state.script_layout();
    let (col, line) = h.state.script_cursor();
    layout.row_of(line).is_some_and(|row| row < layout.rows)
        && (h.state.script_hscroll()..h.state.script_hscroll() + layout.cols()).contains(&col)
}

#[test]
fn files_is_only_at_the_left_and_the_console_alone_at_the_bottom() {
    let (mut h, _) = on_page("panels");
    assert_eq!(h.state.panels().tabs(Place::LeftBottom), [PanelId::FileBrowser]);
    assert_eq!(h.state.panels().tabs(Place::Bottom), [PanelId::Console]);
    let all = texts(&mut h);
    for words in ["[-] project", "[-] scenes", "[-] scripts", "monster", "Click a script"] {
        assert!(all.iter().any(|t| t.contains(words)), "{words} is not in {all:?}");
    }
    // A folder folds, and what is looked for shows also in one that is folded.
    press(&mut h, WidgetId::ScriptFolder(2));
    assert!(!shows(&mut h, "monster"));
    press(&mut h, WidgetId::ScriptFilesFind);
    h.type_text("mons");
    assert!(shows(&mut h, "monster") && !shows(&mut h, "pause"));
    press(&mut h, WidgetId::ScriptFile(0));
    assert_eq!(h.state.script_buffer()[1], "fn on_turn(id, ctx) {");
    assert!(shows(&mut h, "Files: scripts") && shows(&mut h, "Hierarchy: monster"));
    // The keyboard is the text's after that.
    h.type_text("x");
    assert_eq!(h.state.script_buffer()[0], "x// Walks to the player.");
}

/// The page had other panels before, and the preferences may still hold those.
#[test]
fn a_layout_from_before_the_page_had_these_panels_is_not_used() {
    let dir = project("old_layout");
    let panel = |name: &str| SavedPanel {
        name: name.into(),
        place: "bottom".into(),
        open: true,
        ..SavedPanel::default()
    };
    let old = SavedLayout { panels: vec![panel("console"), panel("files")], ..Default::default() };
    let mut prefs = EditorPrefs::default();
    prefs.layouts.insert("script".into(), old);
    let state = EditorState::new("a.level").with_prefs(PrefsStore::InMemory(prefs));
    let mut h = EditorHarness::with_state(state);
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    click_page(&mut h, Page::Script);
    assert_eq!(h.state.panels().tabs(Place::Bottom), [PanelId::Console]);
    assert_eq!(h.state.panels().tabs(Place::LeftBottom), [PanelId::FileBrowser]);
}

#[test]
fn the_functions_and_their_lines_stay_while_there_is_a_mistake() {
    let (mut h, _) = on_page("functions");
    open(&mut h, "scripts/monster");
    let list = |h: &mut EditorHarness| -> Vec<String> {
        let all = texts(h);
        let line = all.iter().filter(|t| t.starts_with("line ") && t.len() < 9);
        line.cloned().collect()
    };
    assert_eq!(list(&mut h), ["line 2", "line 7", "line 1"], "the last is the status bar's");
    // A line that Rhai cannot read, above both.
    h.key(Key::Enter);
    h.key(Key::Up);
    h.type_text("let s = `(");
    for _ in 0..40 {
        h.frame();
    }
    assert!(h.state.script_error().is_some());
    assert_eq!(list(&mut h), ["line 3", "line 8", "line 1"]);
    assert!(shows(&mut h, "on_turn") && shows(&mut h, "attack"));
    press(&mut h, WidgetId::ScriptFunction(1));
    assert_eq!(h.state.script_cursor(), (0, 7));
    assert_eq!(h.state.script_buffer()[7], "fn attack(id, ctx) {");
    h.type_text("x");
    assert_eq!(h.state.script_buffer()[7], "xfn attack(id, ctx) {", "the text has the keyboard");
}

#[test]
fn a_mistake_is_under_its_line_and_in_the_console_until_it_is_put_right() {
    let (mut h, _) = on_page("mistake");
    open(&mut h, "top");
    h.type_text("(");
    for _ in 0..40 {
        h.frame();
    }
    let all = texts(&mut h);
    assert!(all.iter().any(|t| t.starts_with("^ ")), "under the line: {all:?}");
    assert!(all.iter().any(|t| t.starts_with("top, line 1: ")), "in the Console: {all:?}");
    assert!(!all.iter().any(|t| t.contains("position")), "the line is said once: {all:?}");
    assert!(shows(&mut h, "Problems 1"));
    assert!(h.state.console_log().iter().all(|e| !e.text.contains("top, line 1")));
    h.key(Key::Backspace);
    for _ in 0..40 {
        h.frame();
    }
    assert!(!shows(&mut h, "top, line 1: ") && shows(&mut h, "Problems 0"));
}

/// A mistake in the last line that shows would have its message out of sight.
#[test]
fn the_message_of_a_mistake_is_never_under_the_edge() {
    let (mut h, _) = on_page("mistake_edge");
    open(&mut h, "scripts/player");
    let last = h.state.script_layout().rows - 1;
    click_letter(&mut h, 4, last);
    h.type_text("(");
    for _ in 0..40 {
        h.frame();
    }
    assert_eq!(h.state.script_error().map(|(line, _)| line), Some(last));
    assert!(texts(&mut h).iter().any(|t| t.starts_with("^ ")));
    let layout = h.state.script_layout();
    assert!(layout.row_of(last).unwrap() + 1 < layout.rows);
}

#[test]
fn each_tab_keeps_its_own_cursor_place_and_undo() {
    let (mut h, _) = on_page("tabs");
    open(&mut h, "scripts/player");
    for _ in 0..30 {
        let (x, y) = middle_of(&h, WidgetId::StatusBar);
        let layout = h.state.script_layout();
        let k = h.state.kit_pixels();
        h.wheel(x, layout.text.y * k + 5.0, -1.0);
        assert!(y > layout.text.y * k);
    }
    click_letter(&mut h, 4, 3);
    h.type_text("zz");
    let (cursor, scroll) = (h.state.script_cursor(), h.state.script_scroll());
    assert_eq!((cursor, scroll), ((6, 63), 60));

    open(&mut h, "scripts/monster");
    assert_eq!((h.state.script_cursor(), h.state.script_scroll()), ((0, 0), 0));
    assert_eq!(h.state.script_undo_len(), 0);
    h.type_text("m");

    // Two with one name say which they are, and a changed one has its mark.
    open(&mut h, "scenes/player");
    let names: Vec<String> = h.state.script_tab_names().into_iter().map(|t| t.1).collect();
    assert_eq!(names, ["scripts/player *", "monster *", "scenes/player"]);

    let n = tab(&h, "scripts/player *");
    press(&mut h, WidgetId::ScriptTab(n));
    assert_eq!((h.state.script_cursor(), h.state.script_scroll()), (cursor, scroll));
    h.ctrl(Key::Z);
    assert_eq!(h.state.script_buffer()[63], "let line63 = 63;", "its own undo");
    let n = tab(&h, "monster *");
    press(&mut h, WidgetId::ScriptTab(n));
    assert_eq!(h.state.script_buffer()[0], "m// Walks to the player.", "and not the other's");
    // Back from the map it is the one that was in front.
    h.key(Key::Escape);
    click_page(&mut h, Page::Script);
    assert_eq!(h.state.script_buffer()[0], "m// Walks to the player.");
}

#[test]
fn closing_a_tab_asks_when_there_is_something_to_save() {
    let (mut h, dir) = on_page("close");
    open(&mut h, "top");
    open(&mut h, "scripts/monster");
    h.type_text("x");
    let middle = |h: &mut EditorHarness, name: &str| {
        let (x, y) = middle_of(h, WidgetId::ScriptTab(tab(h, name)));
        h.tap(MouseButton::Middle, x, y);
        h.frame();
    };
    middle(&mut h, "monster *");
    assert!(matches!(h.state.mode(), EditorMode::Question(_)), "it asks");
    h.key(Key::Escape);
    assert_eq!(h.state.script_tab_names().len(), 2, "Cancel closes nothing");
    assert_eq!(h.state.script_buffer()[0], "x// Walks to the player.");

    // By its menu, and without saving.
    let (x, y) = middle_of(&h, WidgetId::ScriptTab(tab(&h, "monster *")));
    h.right_click(x, y);
    press(&mut h, WidgetId::ContextMenuRow(0));
    press(&mut h, WidgetId::WindowButton(1)); // Do not save
    h.frame();
    assert_eq!(h.state.script_tab_names().len(), 1);
    assert_eq!(std::fs::read_to_string(dir.join("scripts/monster.rhai")).unwrap(), MONSTER);

    // One without changes just closes, and the page stays for the next one.
    middle(&mut h, "top");
    assert!(h.state.script_tab_names().is_empty());
    assert_eq!(h.state.page(), PageId::Script);
    assert!(shows(&mut h, "Click a script at the left"));
    h.type_text("x");
    h.key(Key::Enter);
    h.key(Key::Escape);
    assert_eq!(h.state.page(), PageId::Map, "Esc leaves the empty page too");
}

#[test]
fn the_search_counts_and_goes_on_and_esc_gives_the_text_back() {
    let (mut h, dir) = on_page("search");
    open(&mut h, "scripts/monster");
    h.ctrl(Key::F);
    h.type_text("CTX");
    assert_eq!(h.state.script_selection(), Some(((15, 1), (18, 1))));
    assert!(shows(&mut h, "1 of 5"));
    h.key(Key::Enter);
    h.key(Key::Enter);
    assert!(shows(&mut h, "3 of 5"));
    // Longer, it looks from where the search began, and not from the third.
    h.type_text(".");
    assert!(shows(&mut h, "1 of 2"));
    // Save works from here too.
    h.key(Key::Escape);
    assert!(!h.state.script_find_active());
    assert_eq!(h.state.page(), PageId::Script, "Esc only left the search");
    h.type_text("me.");
    assert_eq!(h.state.script_buffer()[2], "    let p = me.get_path(0, 0, 5, 3, []);");
    h.ctrl(Key::F);
    h.ctrl(Key::S);
    let file = std::fs::read_to_string(dir.join("scripts/monster.rhai")).unwrap();
    assert!(file.contains("me.get_path"));
    h.type_text("nowhere");
    assert!(shows(&mut h, "not found"));
}

/// R77: after Find, Select All, and undoing or pasting several lines the cursor
/// could be off the screen.
#[test]
fn r77_the_text_follows_the_cursor_wherever_it_goes() {
    let (mut h, _) = on_page("r77");
    open(&mut h, "scripts/player");
    h.ctrl(Key::F);
    h.type_text("line150");
    assert!(cursor_is_seen(&mut h), "Find");
    h.key(Key::Escape);
    h.ctrl(Key::A);
    assert!(cursor_is_seen(&mut h), "Select All");
    h.ctrl(Key::C);
    h.ctrl(Key::V);
    assert!(cursor_is_seen(&mut h), "Paste of 200 lines");
    h.key(Key::End);
    h.ctrl(Key::V);
    assert!(cursor_is_seen(&mut h));
    assert_eq!(h.state.script_cursor().1, 398);
    h.ctrl(Key::Z);
    assert!(cursor_is_seen(&mut h), "Undo");
    h.ctrl(Key::Y);
    assert!(cursor_is_seen(&mut h), "Redo");
}

/// The help says what the reference says, and of any other word only the name.
#[test]
fn the_help_is_about_the_function_the_cursor_is_on() {
    let (mut h, _) = on_page("help");
    open(&mut h, "scripts/monster");
    click_letter(&mut h, 18, 2); // get_path
    let all = texts(&mut h);
    for words in ["integer grid", "Give it", "x1, y1, x2, y2, mask", "You get", "[[x,y],…]"] {
        assert!(all.iter().any(|t| t.contains(words)), "{words} is not in {all:?}");
    }
    let only_the_name = |h: &mut EditorHarness, name: &str| {
        let all = texts(h);
        assert!(all.iter().filter(|t| *t == name).count() >= 1, "{name}: {all:?}");
        for words in ["Give it", "You get", "[ More ]", "Example"] {
            assert!(!all.iter().any(|t| t.contains(words)), "{name} has {words}");
        }
    };
    click_letter(&mut h, 6, 3); // attack, its own
    only_the_name(&mut h, "attack");
    // No such function of the engine.
    click_letter(&mut h, 20, 2);
    h.type_text("q");
    only_the_name(&mut h, "get_qpath");
    // A comment is no word of the script.
    click_letter(&mut h, 5, 0);
    assert!(shows(&mut h, "Click a word in the script."));
}

/// Every place a click can go to, at the sizes the interface can have.
#[test]
fn a_click_lands_on_its_letter_at_every_size() {
    for os_scale_factor in [1.0, 1.5, 2.0] {
        let dir = project(&format!("size_{os_scale_factor}"));
        let display = DisplayScale { render_scale: 2, os_scale_factor };
        let mut h = EditorHarness::with_display(display);
        h.resize(1280, 800);
        h.state.open_project_folder(dir.to_string_lossy().into_owned());
        click_page(&mut h, Page::Script);
        open(&mut h, "scripts/monster");
        for (col, row) in [(0, 0), (12, 2), (3, 1), (16, 3)] {
            click_letter(&mut h, col, row);
            assert_eq!(h.state.script_cursor(), (col, row), "at {os_scale_factor}");
        }
        press(&mut h, WidgetId::ScriptFunction(0));
        assert_eq!(h.state.script_cursor(), (0, 1), "at {os_scale_factor}");
    }
}

/// The Files panel of the map opens scripts as before, and `+` and the button ask for
/// a new one.
#[test]
fn a_script_is_opened_from_the_map_and_made_on_the_page() {
    let (mut h, dir) = on_page("new");
    press(&mut h, WidgetId::ScriptNew);
    h.type_text("scripts/ai");
    h.key(Key::Enter);
    h.frame();
    assert!(dir.join("scripts/ai.rhai").exists());
    assert!(h.state.script_tab_names().iter().any(|(_, name, front)| name == "ai" && *front));
    assert!(shows(&mut h, "[ + New script ]"));
    press(&mut h, WidgetId::ScriptNewTab);
    assert!(matches!(h.state.mode(), EditorMode::Prompt(_)));
    h.key(Key::Escape);
    // Deleting asks, from the list too.
    let (x, y) = middle_of(&h, WidgetId::ScriptFile(3));
    h.right_click(x, y);
    let lines = &h.state.context_menu().unwrap().items;
    let names: Vec<&str> = lines.iter().map(|(name, _)| *name).collect();
    assert_eq!(names, ["New Script", "Delete"]);
    press(&mut h, WidgetId::ContextMenuRow(1));
    assert!(matches!(h.state.mode(), EditorMode::Question(_)));
    h.key(Key::Escape);
    assert!(dir.join("scripts/ai.rhai").exists());

    click_page(&mut h, Page::Map);
    select_dock_tab(&mut h, PanelId::FileBrowser);
    let n = h.state.file_browser_files().iter().position(|f| f.contains("top.rhai")).unwrap();
    press(&mut h, WidgetId::FileBrowserRow(n));
    assert_eq!(h.state.page(), PageId::Script);
    assert_eq!(h.state.script_buffer()[0], "let a = 1;");
}
