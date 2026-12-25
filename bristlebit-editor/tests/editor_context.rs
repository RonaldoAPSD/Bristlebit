// tests/editor_context.rs — the right-click menus, the keys of picture 18, and
// Edit > Editor Settings (step 1-16), through the real editor.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::DisplayScale;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::prefs::{EditorPrefs, PrefsStore, UiScaleChoice};
use bristlebit_editor::editor::ui::{HierarchySelection, MenuKind, ToolKind, WidgetId, MENUS};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::ObjectRecord;
use common::{canvas_pixel_for_grid, open_menu, press, EditorHarness};

fn names(h: &EditorHarness) -> Vec<&'static str> {
    let menu = h.state.context_menu();
    menu.map(|m| m.items.iter().map(|(name, _)| *name).collect()).unwrap_or_default()
}
fn right_click_cell(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.right_click(px, py);
}
fn click_cell(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.click(px, py);
}
fn choose(h: &mut EditorHarness, name: &str) {
    let all = names(h);
    let n = all.iter().position(|n| *n == name).unwrap_or_else(|| panic!("{name}: {all:?}"));
    press(h, WidgetId::ContextMenuRow(n));
}
fn has_tile(h: &EditorHarness, x: i32, y: i32) -> bool {
    h.state.grid().get(x, y, 1).is_some()
}

// ── On the map ───────────────────────────────────────────────────────────────

#[test]
fn the_right_button_erases_with_a_drawing_tool_and_opens_a_menu_with_select() {
    let mut h = EditorHarness::new();
    click_cell(&mut h, 5, 5);
    h.key(Key::Q);
    right_click_cell(&mut h, 5, 5);
    let ground = [
        "Add Object",
        "Add Player",
        "Add Spawn...",
        "Make Object",
        "Duplicate",
        "Delete",
        "Play From Here",
    ];
    assert_eq!(names(&h), ground);
    assert!(has_tile(&h, 5, 5), "nothing was erased");
    h.key(Key::Escape);
    assert!(h.state.context_menu().is_none());
    assert!(matches!(h.state.mode(), EditorMode::Inspect), "the tool stays the same");
    h.key(Key::B);
    right_click_cell(&mut h, 5, 5);
    assert!(h.state.context_menu().is_none() && !has_tile(&h, 5, 5));
}

#[test]
fn a_tile_and_an_object_are_duplicated_and_deleted_from_their_menus() {
    let mut h = EditorHarness::new();
    for x in [5, 6] {
        click_cell(&mut h, x, 5);
    }
    h.key(Key::Q);
    right_click_cell(&mut h, 5, 5);
    choose(&mut h, "Duplicate");
    // The cell beside it is taken, so the nearest free one below.
    let copies: Vec<_> = h.state.grid().tiles.keys().copied().collect();
    assert_eq!(copies.len(), 3);
    let (x, y, _) = *copies.iter().find(|c| !matches!(**c, (5 | 6, 5, _))).unwrap();
    assert_eq!((x - 5).abs().max(y - 5), 1, "right beside it: {x},{y}");
    assert_eq!(h.state.grid().get(x, y, 1).map(|t| (t.x, t.y)), Some((x, y)));
    assert_eq!(h.state.undo_len(), 3);
    // The copy is selected now, and Del deletes what is selected.
    h.key(Key::Delete);
    assert!(!has_tile(&h, x, y) && has_tile(&h, 5, 5));
    h.ctrl(Key::Z);
    assert!(has_tile(&h, x, y));

    // An object has the same, and no ground goes with it.
    let id = common::make_object(&mut h, 6, 5);
    right_click_cell(&mut h, 6, 5);
    assert_eq!(names(&h), ["Edit Graph", "Focus Camera", "Duplicate", "Delete"]);
    choose(&mut h, "Duplicate");
    assert_eq!(h.state.grid().objects.len(), 2);
    let tiles = h.state.grid().tiles.len();
    right_click_cell(&mut h, 6, 5);
    choose(&mut h, "Delete");
    assert!(!h.state.grid().objects.contains_key(&id));
    assert_eq!((h.state.grid().objects.len(), h.state.grid().tiles.len()), (1, tiles));
}

#[test]
fn the_ground_has_a_menu_of_its_own() {
    let mut h = EditorHarness::new();
    h.key(Key::Q);
    right_click_cell(&mut h, 7, 6);
    assert_eq!(names(&h), ["Add Object", "Add Player", "Add Spawn...", "Play From Here"]);
    h.key(Key::Escape);

    right_click_cell(&mut h, 9, 6);
    choose(&mut h, "Add Spawn...");
    h.type_text("gate");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.grid().spawns, [("gate".to_string(), 9.0, 6.0)]);
    h.key(Key::Q);
    right_click_cell(&mut h, 9, 6);
    assert_eq!(names(&h), ["Focus Camera", "Duplicate", "Delete"]);
    choose(&mut h, "Delete");
    assert!(h.state.grid().spawns.is_empty());
}

/// Only a player can start somewhere else, so without one the line is grey, and
/// F5 plays the level as it is.
#[test]
fn play_from_here_needs_a_player() {
    let grid = |player: bool| {
        let mut grid = LevelGrid::new(12, 10);
        if player {
            grid.add_object(ObjectRecord::player(7.0, 6.0, 0));
        }
        grid
    };
    for player in [false, true] {
        let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join(format!("here_{player}.level")).to_string_lossy().into_owned();
        grid(player).to_level_data().save(&path).unwrap();
        let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
        h.frame();
        h.key(Key::Q);
        right_click_cell(&mut h, 3, 8);
        choose(&mut h, "Play From Here");
        let here = h.state.take_transition();
        if player {
            let Some(Transition::ToPlay(level)) = here else { panic!("it plays") };
            assert_eq!(level.player().map(|p| p.cell()), Some((3, 8)));
            let start = h.state.grid().objects.values().next().unwrap().cell();
            assert_eq!(start, (7, 6), "the level itself is not changed");
        } else {
            assert!(here.is_none() && h.state.context_menu().is_some(), "it is grey");
            h.key(Key::Escape);
            h.key(Key::F5);
            let Some(Transition::ToPlay(level)) = h.state.take_transition() else {
                panic!("F5 plays")
            };
            assert!(level.player().is_none());
            assert!(h.state.console_log().is_empty(), "without a warning");
        }
    }
}

/// Its own menu, wherever in the Hierarchy: what is picked there is what it is
/// about.
#[test]
fn a_line_of_the_hierarchy_has_the_same_menu() {
    let mut h = EditorHarness::new();
    click_cell(&mut h, 5, 5);
    let id = common::make_object(&mut h, 5, 5);
    let line = WidgetId::HierarchyRow(HierarchySelection::Object(id));
    let (x, y) = common::middle_of(&h, line);
    h.right_click(x, y);
    assert_eq!(names(&h), ["Edit Graph", "Focus Camera", "Duplicate", "Delete"]);
    choose(&mut h, "Edit Graph");
    assert!(matches!(h.state.mode(), EditorMode::Graph));
}

// ── Where menus open ─────────────────────────────────────────────────────────

fn at_scale(scale: UiScaleChoice, w: usize, h: usize) -> EditorHarness {
    common::ensure_workspace_root_cwd();
    let prefs = EditorPrefs { ui_scale: scale, ..EditorPrefs::default() };
    let state = EditorState::new("m.level").with_prefs(PrefsStore::InMemory(prefs));
    let display = DisplayScale { render_scale: 2, os_scale_factor: 1.0 };
    let mut harness = EditorHarness::with_state_and_display(state, display);
    harness.resize(w, h);
    harness.frame();
    harness
}

/// Menus could open partly off the screen.
#[test]
fn r81_no_menu_leaves_the_window() {
    for (scale, w, high) in [
        (UiScaleChoice::Fixed(2), 1280, 720),
        (UiScaleChoice::Fixed(4), 1280, 720),
        (UiScaleChoice::Fixed(3), 700, 420),
    ] {
        let mut h = at_scale(scale, w, high);
        let screen = h.state.ui_space().screen_pt();
        for (kind, name) in MENUS {
            open_menu(&mut h, kind);
            let last = bristlebit_editor::editor::ui::menu_entries(kind).len() - 1;
            // Its last line can be reached: the menu scrolls when it is too long.
            h.key(Key::End);
            h.frame();
            let r = h.state.ui_frame().rect_of(WidgetId::MenuItem(kind, last)).unwrap();
            assert!(r.right() <= screen.0 + 0.5, "{name} at {scale:?}: {r:?}");
            assert!(r.y >= 0.0 && r.bottom() <= screen.1 + 0.5, "{name} at {scale:?}: {r:?}");
            h.key(Key::Escape);
        }
        // The right-click menu of a panel, in the corner where it has no room.
        let files = h.state.panels().get(PanelId::FileBrowser).content_rect();
        let k = h.state.ui_space().pt_to_logical();
        h.right_click((files.right() - 2.0) * k, (files.bottom() - 2.0) * k);
        let lines = names(&h).len();
        assert!(lines > 0);
        for n in 0..lines {
            let r = h.state.ui_frame().rect_of(WidgetId::ContextMenuRow(n)).unwrap();
            assert!(r.right() <= screen.0 + 0.5 && r.bottom() <= screen.1 + 0.5, "{r:?}");
        }
        h.key(Key::Escape);
    }
}

/// The place of the right-click menu was kept in cells of 8 by 16.
#[test]
fn r83_the_menu_opens_exactly_where_the_button_was_pressed() {
    let mut h = EditorHarness::new();
    h.key(Key::Q);
    let (x, y) = canvas_pixel_for_grid(&h, 6, 4);
    for (dx, dy) in [(0.0, 0.0), (3.0, 5.0), (7.0, 11.0)] {
        h.right_click(x + dx, y + dy);
        let r = h.state.ui_frame().rect_of(WidgetId::ContextMenuRow(0)).unwrap();
        let k = h.state.ui_space().pt_to_logical();
        // The line around it, and the room above the first line.
        assert!((r.x * k - (x + dx)).abs() <= 1.5, "{} and {}", r.x * k, x + dx);
        assert!((r.y * k - (y + dy) - 3.5).abs() <= 1.5, "{} and {}", r.y * k, y + dy);
        h.key(Key::Escape);
    }
}

// ── The keys of picture 18 ───────────────────────────────────────────────────

#[test]
fn every_tool_has_its_key() {
    let mut h = EditorHarness::new();
    for (key, tool) in [
        (Key::R, ToolKind::Rect),
        (Key::L, ToolKind::Line),
        (Key::F, ToolKind::Fill),
        (Key::E, ToolKind::Erase),
        (Key::B, ToolKind::Paint),
    ] {
        h.key(key);
        assert!(matches!(h.state.mode(), EditorMode::Paint(t) if *t == tool), "{key:?}");
    }
    h.key(Key::Q);
    assert!(matches!(h.state.mode(), EditorMode::Inspect));
    assert!(h.state.grid().tiles.is_empty(), "picking a tool draws nothing");
}

#[test]
fn the_old_keys_do_nothing_any_more() {
    let mut h = EditorHarness::new();
    click_cell(&mut h, 5, 5);
    let before = h.state.panels().saved();
    for key in [Key::S, Key::U, Key::O, Key::F3] {
        h.key(key);
        assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)), "{key:?}");
        assert!(h.state.unsaved() && h.state.undo_len() == 1, "{key:?}");
        assert_eq!(h.state.panels().saved(), before, "{key:?}");
    }
}

// ── Editor Settings ──────────────────────────────────────────────────────────

#[test]
fn editor_settings_is_a_page_and_escape_leaves_it() {
    let mut h = EditorHarness::new();
    common::choose_look(&mut h, "3x");
    assert_eq!(h.state.prefs().ui_scale, UiScaleChoice::Fixed(3));
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)), "back on the map");
    // A click where the map was before does not paint.
    open_menu(&mut h, MenuKind::Edit);
    common::click_menu_item(&mut h, MenuKind::Edit, |a| {
        matches!(a, bristlebit_editor::editor::ui::ToolbarAction::EditorSettings)
    });
    h.click(640.0, 400.0);
    h.key(Key::Escape);
    assert!(h.state.grid().tiles.is_empty());
}
