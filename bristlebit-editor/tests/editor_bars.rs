// tests/editor_bars.rs — the title bar, the menus, the page tabs, the status bar
// and the keys of the map (step 1-16), through the real editor.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::ui::{
    InspectorField, MenuKind, Page, ToolKind, ToolbarAction, WidgetId,
};
use bristlebit_editor::editor::{EditorMode, EditorState};
use common::{canvas_pixel_for_grid, click_page, middle_of, open_menu, EditorHarness};

/// A project of its own with these levels, the first one open.
fn project(tag: &str, levels: &[&str]) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("bars_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = |name: &str| dir.join(format!("{name}.level")).to_string_lossy().into_owned();
    for name in levels {
        let mut grid = LevelGrid::new(20, 10);
        grid.name = name.to_string();
        grid.to_level_data().save(&path(name)).unwrap();
    }
    let mut h = EditorHarness::with_state(EditorState::load(&path(levels[0])).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    h
}

/// Everything written on the screen, in the order it was drawn.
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

#[test]
fn the_title_bar_says_what_is_open() {
    let mut h = project("title", &["Town"]);
    assert!(shows(&mut h, "Town  20x10  U:0 R:0"));
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(x, y);
    assert!(shows(&mut h, "*Town  20x10  U:1 R:0"), "changed, with one step to undo");
}

// ── The menus by keyboard ────────────────────────────────────────────────────

#[test]
fn alt_opens_the_menus_and_the_keys_work_in_them() {
    let mut h = EditorHarness::new();
    h.key(Key::LeftAlt);
    h.frame();
    assert_eq!(h.state.active_menu(), Some(MenuKind::File));
    h.key(Key::Right);
    assert_eq!(h.state.active_menu(), Some(MenuKind::Edit));
    h.key(Key::Left);
    h.key(Key::Left);
    assert_eq!(h.state.active_menu(), Some(MenuKind::Help), "round to the last one");
    h.key(Key::Escape);
    assert_eq!(h.state.active_menu(), None);

    // View, and down to Inspector: a letter jumps to it, Enter chooses.
    open_menu(&mut h, MenuKind::View);
    let before = h.state.inspector_place(InspectorField::Section("Look")).is_some();
    h.type_text("i");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.active_menu(), None);
    let id = bristlebit_editor::editor::panel::PanelId::Inspector;
    assert!(!h.state.panels().is_drawn(id), "{before}");
}

#[test]
fn alt_with_something_else_does_not_open_the_menus() {
    let mut h = EditorHarness::new();
    // Alt+drag scatters tiles.
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.press_key(Key::LeftAlt);
    h.click(x, y);
    h.release_key(Key::LeftAlt);
    h.frame();
    assert_eq!(h.state.active_menu(), None);
    // Alt+Tab.
    h.press_key(Key::LeftAlt);
    h.leave_window(Key::LeftAlt);
    h.frame();
    h.frame();
    assert_eq!(h.state.active_menu(), None);
}

// ── Keys ─────────────────────────────────────────────────────────────────────

/// Ctrl+C is not C. The table says what each does (`editor/shortcuts.rs`), and
/// this is the same through the whole editor.
#[test]
fn ctrl_and_a_letter_never_does_what_the_letter_does() {
    for key in [Key::C, Key::X, Key::V, Key::Q, Key::P, Key::N, Key::G, Key::H, Key::B, Key::F] {
        let mut h = EditorHarness::new();
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.move_mouse(x, y);
        let before = h.state.panels().saved();
        h.press_key(Key::LeftCtrl);
        h.key(key);
        h.release_key(Key::LeftCtrl);
        h.frame();
        assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)), "{key:?}");
        assert_eq!(h.state.panels().saved(), before, "{key:?}");
        assert!(!h.state.show_physics(), "{key:?}");
        assert_eq!(h.state.grid().tiles.len(), 0, "{key:?}");
    }
}

/// Escape drops a rectangle or an area while the button is still down. Moving
/// the mouse then went on to paint single tiles.
#[test]
fn r215_escape_in_the_middle_of_a_drag_does_not_go_on_painting() {
    for tool in [Some(Key::C), Some(Key::X), None] {
        let mut h = EditorHarness::new();
        match tool {
            Some(key) => h.key(key),
            None => {
                open_menu(&mut h, MenuKind::Tools);
                common::click_menu_item(&mut h, MenuKind::Tools, |a| {
                    matches!(
                        a,
                        bristlebit_editor::editor::ui::ToolbarAction::SetTool(ToolKind::Rect)
                    )
                });
            }
        }
        let at = |h: &EditorHarness, x, y| canvas_pixel_for_grid(h, x, y);
        let (from, to, on) = (at(&h, 3, 3), at(&h, 6, 6), at(&h, 9, 9));
        h.press_left_at(from.0, from.1);
        h.move_held(to.0, to.1);
        h.key(Key::Escape);
        assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)), "{tool:?}");
        h.move_held(on.0, on.1);
        h.move_held(on.0 + 8.0, on.1);
        h.release_left();
        h.frame();
        assert_eq!(h.state.grid().tiles.len(), 0, "{tool:?}");
    }
}

/// The page covers the map and the panels, so a click only closes it.
#[test]
fn a_click_on_the_shortcuts_page_only_closes_it() {
    let mut h = EditorHarness::new();
    h.press_key(Key::LeftShift);
    h.key(Key::Slash);
    h.release_key(Key::LeftShift);
    assert!(shows(&mut h, "Shortcuts"));
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.drag((x, y), (x + 40.0, y));
    assert!(!shows(&mut h, "Shortcuts"));
    assert_eq!(h.state.grid().tiles.len(), 0);
}

// ── Page tabs and Play ───────────────────────────────────────────────────────

#[test]
fn the_graph_tab_opens_the_graph_of_the_selected_object() {
    let mut h = EditorHarness::new();
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(x, y);
    h.frame();
    click_page(&mut h, Page::Graph);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)), "the ground has no graph");
    common::make_object(&mut h, 5, 5);
    click_page(&mut h, Page::Graph);
    assert!(matches!(h.state.mode(), EditorMode::Inspect), "nor has the object");
    common::click_field(&mut h, InspectorField::GraphBtn);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Graph), "made in the Inspector");
    h.key(Key::Escape);
    h.frame();
    h.move_mouse(x, y);
    h.frame();
    click_page(&mut h, Page::Graph);
    assert!(matches!(h.state.mode(), EditorMode::Graph));
}

#[test]
fn the_play_button_plays_the_level() {
    let mut h = EditorHarness::new();
    let (x, y) = middle_of(&h, WidgetId::PlayButton);
    h.click(x, y);
    assert!(h.state.is_moving(), "a frame has to come that starts it");
    // The harness takes the transition, as the engine would.
    let mut h = EditorHarness::new();
    let (x, y) = middle_of(&h, WidgetId::PlayButton);
    h.press_left_at(x, y);
    h.release_left();
    h.frame();
    assert!(matches!(h.state.take_transition(), Some(Transition::ToPlay(_))));
}

// ── Open Level ───────────────────────────────────────────────────────────────

fn open_box(h: &mut EditorHarness) {
    h.press_key(Key::LeftCtrl);
    h.key(Key::O);
    h.release_key(Key::LeftCtrl);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::OpenLevel));
}

#[test]
fn open_level_finds_a_level_by_its_name() {
    let mut h = project("open", &["Town", "Inn", "Wild Fields"]);
    open_box(&mut h);
    let shown = texts(&mut h);
    for name in ["Town.level", "Inn.level", "Wild Fields.level"] {
        assert!(shown.iter().any(|t| t == name), "{name}: {shown:?}");
    }
    h.type_text("wild");
    assert!(!shows(&mut h, "Inn.level"));
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().name, "Wild Fields");
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));

    open_box(&mut h);
    let r = h.state.ui_frame().rect_of(WidgetId::OpenLevelBox).unwrap();
    // The first of three rows, and then the button at the bottom left.
    h.click(r.x + 30.0, r.y + 52.0);
    h.click(r.x + 20.0, r.bottom() - 12.0);
    h.frame();
    assert_eq!(h.state.grid().name, "Inn", "they are in the order of the alphabet");

    open_box(&mut h);
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)), "left without opening one");
    assert_eq!(h.state.grid().name, "Inn");
}

/// Letters and Enter in the same step: Enter opened the first level of the list
/// as it was before the letters.
#[test]
fn open_level_opens_what_was_typed_however_fast() {
    let mut h = project("fast", &["Town", "Field", "Inn"]);
    open_box(&mut h);
    h.type_fast("inn", Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().name, "Inn");
}

// ── The status bar ───────────────────────────────────────────────────────────

#[test]
fn the_status_bar_shows_the_keys_for_what_is_being_done() {
    let mut h = EditorHarness::new();
    let (x, y) = canvas_pixel_for_grid(&h, 7, 4);
    h.move_mouse(x, y);
    let line = texts(&mut h).join(" ");
    for part in
        ["(7,4)", "[LAYER: Main]", "Click :paint", "Q :select", "1-3 :layer", "? :shortcuts"]
    {
        assert!(line.contains(part), "{part} is not in {line}");
    }
    h.key(Key::Q);
    assert!(texts(&mut h).join(" ").contains("Click :select"));
    h.key(Key::X);
    let line = texts(&mut h).join(" ");
    assert!(line.contains("Drag :cut an area") && line.contains("Esc :cancel"), "{line}");
}

/// R97: what closes the "?" page was written over one of its headings.
#[test]
fn r97_the_closing_hint_of_the_shortcuts_covers_nothing() {
    let mut h = EditorHarness::new();
    common::open_menu(&mut h, MenuKind::Help);
    common::click_menu_item(&mut h, MenuKind::Help, |a| matches!(a, ToolbarAction::ToggleHelp));
    h.start_recording();
    h.frame();
    let lines: Vec<(String, f32)> = h
        .draw_ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { text, origin, .. } => Some((text.clone(), origin.y)),
            _ => None,
        })
        .collect();
    let hint = lines.iter().position(|(t, _)| t.contains("? or Esc: close")).expect("it is there");
    // The page is drawn last: everything after the hint is on it, under its title.
    let below = &lines[hint + 1..];
    assert!(below.len() > 30, "the shortcuts");
    assert!(below.iter().all(|(_, y)| *y > lines[hint].1 + 8.0));
}
