// bristlebit-editor/tests/editor_panels.rs — the panels as the user handles them
// (step 1-13): by mouse, by key and from the menus, in the whole editor. The
// rules of the layout itself are tested in src/editor/panel/tests.rs.

mod common;

use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::panel::{DockSide, Gap, PanelId, Place};
use bristlebit_editor::editor::prefs::{EditorPrefs, PrefsStore, UiScaleChoice};
use bristlebit_editor::editor::ui::{
    ContextMenuAction, InspectorField, MenuKind, ToolbarAction, WidgetId,
};
use bristlebit_editor::editor::{EditorMode, EditorState};
use common::{canvas_pixel_for_grid, click_menu_item, open_menu, EditorHarness};
use std::path::PathBuf;

const PANELS: [PanelId; 5] = [
    PanelId::Hierarchy,
    PanelId::Palette,
    PanelId::Inspector,
    PanelId::FileBrowser,
    PanelId::Console,
];

fn temp(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("panels_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}
fn drawn(h: &EditorHarness, id: PanelId) -> bool {
    h.state.panels().is_drawn(id)
}
/// Where a panel is held: its title, or its tab when it shares its place.
fn handle(h: &EditorHarness, id: PanelId) -> (f32, f32) {
    let frame = h.state.ui_frame();
    let r = frame.rect_of(WidgetId::Tab(id)).or(frame.rect_of(WidgetId::TitleBar(id)));
    let r = r.unwrap_or_else(|| panic!("{id:?} has no title or tab on the screen"));
    (r.x + 6.0, r.y + 5.0)
}
fn middle_of(h: &EditorHarness, id: WidgetId) -> (f32, f32) {
    let r = h.state.ui_frame().rect_of(id).unwrap_or_else(|| panic!("{id:?} was not drawn"));
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}
/// Presses a panel's title and moves it to the middle of the window, so that the
/// boxes show.
fn pick_up(h: &mut EditorHarness, id: PanelId) {
    let (x, y) = handle(h, id);
    h.press_left_at(x, y);
    h.move_held(600.0, 250.0);
    assert_eq!(h.state.panels().dragged(), Some(id));
}
/// Moves what is held to the box whose text ends in `says`, and lets go.
fn drop_on(h: &mut EditorHarness, says: &str) {
    let boxes = h.state.panels().drop_boxes();
    let to = boxes
        .iter()
        .find(|b| b.says.join(" ").ends_with(says))
        .unwrap_or_else(|| panic!("no box says {says:?}: {boxes:?}"));
    let k = h.state.panels().unit();
    let (x, y) = ((to.area.x + to.area.w / 2.0) * k, (to.area.y + to.area.h / 2.0) * k);
    h.move_held(x, y);
    h.release_left();
    h.frame();
}

// ── Moving ───────────────────────────────────────────────────────────────────

/// R158: a panel dropped on a side that was in use became a hidden tab.
#[test]
fn r158_a_panel_dropped_on_a_side_in_use_is_the_one_in_front() {
    for id in PANELS {
        for says in ["left side", "right side", "bottom"] {
            let mut h = EditorHarness::new();
            pick_up(&mut h, id);
            // Any box on that side.
            let boxes = h.state.panels().drop_boxes();
            let to = boxes.iter().rfind(|b| b.says[1].starts_with(says)).unwrap().says.join(" ");
            drop_on(&mut h, &to);
            assert!(drawn(&h, id), "{id:?} dropped on {to:?} is hidden");
            let on = handle(&h, id);
            assert_eq!(h.state.panels().panel_at(on.0, on.1), Some(id));
        }
    }
}

#[test]
fn a_panel_follows_the_mouse_and_escape_puts_it_back() {
    let mut h = EditorHarness::new();
    let before = h.state.panels().saved();
    let tiles = h.state.grid().tiles.len();
    pick_up(&mut h, PanelId::Palette);
    h.press_key(Key::Escape);
    h.release_key(Key::Escape);
    assert_eq!(h.state.panels().dragged(), None);
    // The button is still down, over the map. That must not paint.
    h.move_held(650.0, 260.0);
    h.release_left();
    h.frame();
    assert_eq!(h.state.panels().saved(), before);
    assert_eq!(h.state.grid().tiles.len(), tiles, "dragging a panel painted on the map");
}

#[test]
fn letting_go_away_from_the_boxes_makes_a_panel_float() {
    let mut h = EditorHarness::new();
    pick_up(&mut h, PanelId::Hierarchy);
    h.move_held(640.0, 200.0);
    assert!(h.state.panels().drop_box_here().is_none());
    h.release_left();
    h.frame();
    assert!(h.state.panels().get(PanelId::Hierarchy).floats);
    assert!(drawn(&h, PanelId::Hierarchy));

    // Its corner makes it bigger.
    let before = h.state.panels().get(PanelId::Hierarchy).rect;
    let (x, y) = middle_of(&h, WidgetId::ResizeHandle(PanelId::Hierarchy));
    h.drag((x, y), (x + 30.0, y + 20.0));
    h.frame();
    let after = h.state.panels().get(PanelId::Hierarchy).rect;
    assert!((after.w - before.w - 30.0).abs() < 0.6 && (after.h - before.h - 20.0).abs() < 0.6);
}

/// Found by hand in step 1-13: on a 74 Hz screen, some drops did nothing. The
/// button was let go in a frame without a step, and nobody was told.
#[test]
fn a_drop_between_two_steps_is_not_lost() {
    let mut h = EditorHarness::new();
    pick_up(&mut h, PanelId::Palette);
    h.move_held(640.0, 200.0);
    h.release_left_between_steps();
    assert_eq!(h.state.panels().dragged(), None);
    assert!(h.state.panels().get(PanelId::Palette).floats, "it was put back instead");
}

/// Shortcuts must not open anything under a panel that is being dragged.
#[test]
fn keys_do_nothing_else_while_a_panel_is_dragged() {
    let mut h = EditorHarness::new();
    pick_up(&mut h, PanelId::Palette);
    h.key(Key::N); // rename the level
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    h.key(Key::H);
    assert!(drawn(&h, PanelId::Hierarchy));
    h.release_left();
}

#[test]
fn a_click_on_a_tab_brings_it_forward_and_does_not_move_it() {
    let mut h = EditorHarness::new();
    assert!(drawn(&h, PanelId::FileBrowser) && !drawn(&h, PanelId::Console));
    let (x, y) = handle(&h, PanelId::Console);
    h.click(x, y);
    h.frame();
    assert!(drawn(&h, PanelId::Console) && !drawn(&h, PanelId::FileBrowser));
    assert_eq!(h.state.panels().tabs(Place::Bottom), [PanelId::FileBrowser, PanelId::Console]);
}

#[test]
fn a_gap_can_be_dragged() {
    let mut h = EditorHarness::new();
    let before = h.state.panels().viewport().rect;
    let (x, y) = middle_of(&h, WidgetId::Gap(Gap::Left));
    h.drag((x, y), (x + 50.0, y));
    h.frame();
    let after = h.state.panels().viewport().rect;
    assert!((after.x - before.x - 50.0).abs() < 0.6, "{before:?} {after:?}");
    assert_eq!(after.right(), before.right());
}

// ── Shrinking ────────────────────────────────────────────────────────────────

#[test]
fn a_double_click_on_a_title_shrinks_it_and_a_click_brings_it_back() {
    let mut h = EditorHarness::new();
    let (x, y) = handle(&h, PanelId::Inspector);
    h.click(x, y);
    h.click(x, y);
    h.frame();
    assert!(h.state.panels().get(PanelId::Inspector).shrunk);
    let (x, y) = middle_of(&h, WidgetId::EdgeTab(PanelId::Inspector));
    h.click(x, y);
    h.frame();
    assert!(drawn(&h, PanelId::Inspector));
}

#[test]
fn two_slow_clicks_are_not_a_double_click() {
    let mut h = EditorHarness::new();
    let (x, y) = handle(&h, PanelId::Inspector);
    h.click(x, y);
    for _ in 0..40 {
        h.frame();
    }
    h.click(x, y);
    assert!(drawn(&h, PanelId::Inspector));
}

// ── Keys and menus ───────────────────────────────────────────────────────────

#[test]
fn every_panel_key_shows_and_hides_its_panel() {
    let mut h = EditorHarness::new();
    for (key, id) in [
        (Key::H, PanelId::Hierarchy),
        (Key::F4, PanelId::Palette),
        (Key::B, PanelId::Palette),
        (Key::F1, PanelId::Console),
    ] {
        let first = drawn(&h, id);
        h.key(key);
        assert_eq!(drawn(&h, id), !first, "{key:?}");
        h.key(key);
        assert_eq!(drawn(&h, id), first && id != PanelId::Console, "{key:?} again");
    }
}

#[test]
fn ctrl_0_and_the_view_menu_reset_the_layout() {
    for by_key in [true, false] {
        let mut h = EditorHarness::new();
        let standard = h.state.panels().saved();
        pick_up(&mut h, PanelId::Inspector);
        drop_on(&mut h, "bottom, as a tab");
        h.key(Key::H);
        assert_ne!(h.state.panels().saved(), standard);
        let palette_before = h.state.palette_selected();
        if by_key {
            h.press_key(Key::LeftCtrl);
            h.key(Key::Key0);
            h.release_key(Key::LeftCtrl);
        } else {
            open_menu(&mut h, MenuKind::View);
            click_menu_item(&mut h, MenuKind::View, |a| matches!(a, ToolbarAction::ResetLayout));
        }
        h.frame();
        assert_eq!(h.state.panels().saved(), standard);
        assert_eq!(h.state.palette_selected(), palette_before, "Ctrl+0 is not the key 0");
    }
}

/// Every line of a panel's right-click menu does what it says.
#[test]
fn the_right_click_menu_of_a_tab_works() {
    fn choose(h: &mut EditorHarness, id: PanelId, name: &str) {
        let (x, y) = handle(h, id);
        h.right_click(x, y);
        let EditorMode::ContextMenu(menu) = h.state.mode() else { panic!("no menu") };
        let names: Vec<&str> = menu.items.iter().map(|(n, _)| *n).collect();
        let n = names.iter().position(|n| *n == name).unwrap_or_else(|| panic!("{names:?}"));
        let (x, y) = middle_of(h, WidgetId::ContextMenuRow(n));
        h.click(x, y);
        h.frame();
    }
    let console = PanelId::Console;
    for (name, side) in [("Move Left", DockSide::Left), ("Move Right", DockSide::Right)] {
        let mut h = EditorHarness::new();
        choose(&mut h, console, name);
        assert_eq!(h.state.panels().get(console).place.side(), side);
        assert!(drawn(&h, console));
        choose(&mut h, console, "Move To Bottom");
        assert_eq!(h.state.panels().get(console).place, Place::Bottom);
        assert!(drawn(&h, console));
    }
    let mut h = EditorHarness::new();
    choose(&mut h, console, "Float Panel");
    assert!(h.state.panels().get(console).floats && drawn(&h, console));
    choose(&mut h, console, "Shrink To Edge");
    assert!(h.state.panels().get(console).shrunk);

    let mut h = EditorHarness::new();
    choose(&mut h, console, "Close Others");
    assert!(!h.state.panels().get(PanelId::FileBrowser).open);
    choose(&mut h, console, "Reopen Closed");
    assert!(drawn(&h, PanelId::FileBrowser));
    choose(&mut h, console, "Close Tab");
    assert!(!h.state.panels().get(console).open);
}

#[test]
fn a_menu_line_that_would_do_nothing_is_left_out() {
    let mut h = EditorHarness::new();
    let (x, y) = handle(&h, PanelId::Inspector);
    h.right_click(x, y);
    let EditorMode::ContextMenu(menu) = h.state.mode() else { panic!("no menu") };
    let has = |f: fn(&ContextMenuAction) -> bool| menu.items.iter().any(|(_, a)| f(a));
    assert!(!has(|a| matches!(a, ContextMenuAction::MoveTo(_, DockSide::Right))));
    assert!(!has(|a| matches!(a, ContextMenuAction::CloseOthers(_))));
    assert!(!has(|a| matches!(a, ContextMenuAction::ReopenClosed)));
}

// ── What a panel covers ──────────────────────────────────────────────────────

/// Found by hand in step 1-13: pressed on an empty part of a panel and moved
/// over the map, the mouse painted.
#[test]
fn a_press_that_starts_on_a_panel_never_paints() {
    let mut h = EditorHarness::new();
    let on = |h: &EditorHarness, id| h.state.panels().get(id).rect;
    let (files, hierarchy) = (on(&h, PanelId::FileBrowser), on(&h, PanelId::Hierarchy));
    for from in [
        (files.right() - 5.0, files.y + 5.0),          // beside the tabs
        (files.right() - 5.0, files.bottom() - 5.0),   // under the files
        (hierarchy.x + 5.0, hierarchy.bottom() - 5.0), // under the objects
        (hierarchy.x + 5.0, hierarchy.y - 2.0),        // the edge above it
    ] {
        let (a, b) = (canvas_pixel_for_grid(&h, 3, 3), canvas_pixel_for_grid(&h, 8, 3));
        h.drag_through(&[from, a, b]);
        assert_eq!(h.state.grid().tiles.len(), 0, "a press at {from:?} painted");
    }
}

/// A floating panel keeps clicks from the map and from the panel under it, also
/// where it is empty.
#[test]
fn a_click_on_a_floating_panel_reaches_nothing_under_it() {
    let mut h = EditorHarness::new();
    pick_up(&mut h, PanelId::Console);
    h.move_held(640.0, 200.0);
    h.release_left();
    h.frame();
    let r = h.state.panels().get(PanelId::Console).rect;
    let tiles = h.state.grid().tiles.len();
    h.click(r.x + r.w / 2.0, r.y + r.h / 2.0);
    assert_eq!(h.state.grid().tiles.len(), tiles, "the map was painted through a panel");

    // Let go exactly between the two boxes on the left, it lies over the list of
    // the Palette.
    pick_up(&mut h, PanelId::Console);
    let k = h.state.panels().unit();
    let boxes = h.state.panels().drop_boxes();
    let (upper, lower) = (boxes[0].area, boxes[1].area);
    let between = (upper.y + upper.h + lower.y) / 2.0;
    h.move_held((upper.x + 60.0) * k, between * k);
    assert!(h.state.panels().drop_box_here().is_none());
    h.release_left();
    h.frame();
    let r = h.state.panels().get(PanelId::Console).content_rect();
    let covered = (0..h.state.palette_layout_len())
        .filter_map(|n| h.state.ui_frame().rect_of(WidgetId::PaletteRow(n)))
        .map(|row| (row.x + row.w / 2.0, row.y + row.h / 2.0))
        .find(|(x, y)| r.contains(*x, *y))
        .expect("a row of the Palette is under it");
    let before = h.state.palette_selected();
    let rows = h.state.palette_layout_len();
    h.click(covered.0, covered.1);
    assert_eq!((h.state.palette_selected(), h.state.palette_layout_len()), (before, rows));
    assert_eq!(
        h.state.ui_frame().hit(covered.0, covered.1),
        Some(WidgetId::PanelBody(PanelId::Console))
    );
}

/// R162: text ran out of its panel, and so did the places that can be clicked.
#[test]
fn r162_nothing_is_drawn_or_clicked_outside_its_panel() {
    let mut h = EditorHarness::new();
    // The narrowest left side there is.
    let (x, y) = middle_of(&h, WidgetId::Gap(Gap::Left));
    h.drag((x, y), (0.0, y));
    h.start_recording();
    h.frame();
    for id in [PanelId::Hierarchy, PanelId::Palette, PanelId::FileBrowser] {
        let panel = h.state.panels().get(id).content_rect();
        assert!(
            h.draw_ops().iter().any(|op| matches!(op, DrawOp::Scissor(Some(r))
                if (r.x - panel.x).abs() < 1.0 && (r.w - panel.w).abs() < 1.5
                    && (r.y - panel.y).abs() < 1.0 && (r.h - panel.h).abs() < 1.5)),
            "{id:?} is not cut off at its edge"
        );
    }
    let palette = h.state.panels().get(PanelId::Palette).content_rect();
    assert!(palette.w < 70.0, "narrow enough to matter: {palette:?}");
    for id in [WidgetId::PaletteSearchBar, WidgetId::PaletteNewBtn, WidgetId::PaletteEditBtn] {
        if let Some(r) = h.state.ui_frame().rect_of(id) {
            assert!(r.x >= palette.x - 0.01 && r.right() <= palette.right() + 0.01, "{id:?} {r:?}");
        }
    }
    // So the map right beside it is the map's.
    let (gx, gy) = canvas_pixel_for_grid(&h, 0, 10);
    assert_eq!(h.state.panels().panel_at(gx, gy), Some(PanelId::Viewport));
    assert_eq!(h.state.ui_frame().hit(gx, gy), None);
}

/// At a scale of 1.5 the old painter rounded a pixel too far.
#[test]
fn r162_the_edges_are_exact_at_every_scale() {
    for scale in [UiScaleChoice::Fixed(1), UiScaleChoice::OnePointFive, UiScaleChoice::Fixed(3)] {
        let prefs = EditorPrefs { ui_scale: scale, ..EditorPrefs::default() };
        let state = EditorState::new("x.level").with_prefs(PrefsStore::InMemory(prefs));
        let mut h = EditorHarness::with_state(state);
        h.start_recording();
        h.frame();
        let k = h.state.ui_space().pt_to_logical();
        for id in [PanelId::Viewport, PanelId::Hierarchy, PanelId::FileBrowser] {
            let r = h.state.panels().get(id).content_rect();
            let exact = |op: &DrawOp| {
                matches!(op, DrawOp::Scissor(Some(s))
                if (s.x - r.x * k).abs() < 0.01 && (s.x + s.w - r.right() * k).abs() < 0.01)
            };
            assert!(h.draw_ops().iter().any(exact), "{scale:?}: {id:?} is cut somewhere else");
        }
    }
}

/// R162's other half: Palette and Stats opened in the same spot.
#[test]
fn r162_every_panel_opens_where_no_other_is() {
    let h = EditorHarness::new();
    let on_screen = h.state.panels().in_draw_order();
    for (n, a) in on_screen.iter().enumerate() {
        for b in &on_screen[n + 1..] {
            let (a, b) = (h.state.panels().get(*a).rect, h.state.panels().get(*b).rect);
            let apart =
                a.right() <= b.x || b.right() <= a.x || a.bottom() <= b.y || b.bottom() <= a.y;
            assert!(apart, "{a:?} {b:?}");
        }
    }
}

/// R98: the Stats panel is gone, and so are its key and its menu line.
#[test]
fn r98_nothing_opens_a_stats_panel() {
    let lines = bristlebit_editor::editor::ui::menu_entries(MenuKind::View);
    let stats = lines.iter().any(|e| {
        matches!(e, bristlebit_editor::editor::ui::MenuEntry::Item { label, .. } if *label == "Stats")
    });
    assert!(!stats);
    let mut h = EditorHarness::new();
    let before = h.state.panels().saved();
    h.key(Key::Backquote);
    assert_eq!(h.state.panels().saved(), before);
}

// ── Remembering ──────────────────────────────────────────────────────────────

/// R159: the layout was lost whenever the editor closed.
#[test]
fn r159_the_layout_is_the_same_after_closing_and_reopening() {
    let dir = temp("r159");
    let file = dir.join("editor_prefs.ron");
    let open = || {
        common::ensure_workspace_root_cwd();
        let state = EditorState::new("x.level").with_prefs(PrefsStore::File(file.clone()));
        EditorHarness::with_state(state)
    };
    let mut h = open();
    assert!(!file.exists(), "nothing was changed yet");
    pick_up(&mut h, PanelId::Palette);
    drop_on(&mut h, "under the Inspector");
    pick_up(&mut h, PanelId::Hierarchy);
    h.move_held(640.0, 200.0);
    h.release_left();
    let (x, y) = middle_of(&h, WidgetId::Gap(Gap::Bottom));
    h.drag((x, y), (x, y - 40.0));
    let (x, y) = handle(&h, PanelId::Console);
    h.click(x, y);
    h.frame();
    let before = h.state.panels().clone();
    drop(h);

    let h = open();
    let after = h.state.panels();
    assert_eq!(after.saved(), before.saved());
    for id in PANELS {
        assert_eq!(after.is_drawn(id), before.is_drawn(id), "{id:?}");
        if before.is_drawn(id) {
            assert_eq!(after.get(id).rect, before.get(id).rect, "{id:?}");
        }
    }
}

#[test]
fn a_panel_is_saved_when_it_is_let_go_and_not_on_the_way() {
    let mut h = EditorHarness::new();
    assert!(h.state.prefs().layouts.is_empty());
    let (x, y) = middle_of(&h, WidgetId::Gap(Gap::Left));
    h.press_left_at(x, y);
    h.move_held(x + 20.0, y);
    assert!(h.state.prefs().layouts.is_empty());
    h.release_left();
    assert_eq!(h.state.prefs().layouts["map"], h.state.panels().saved());
}

#[test]
fn preferences_from_before_there_were_layouts_still_load() {
    let old: EditorPrefs = ron::from_str("(ui_scale: Fixed(3), theme: \"bristle-clean\")").unwrap();
    assert!(old.layouts.is_empty());
    let mut h = EditorHarness::with_state(
        EditorState::new("x.level").with_prefs(PrefsStore::InMemory(old)),
    );
    h.frame();
    assert_eq!(h.state.panels().saved(), EditorHarness::new().state.panels().saved());
}

#[test]
fn an_idle_editor_is_still_after_a_panel_was_moved() {
    let mut h = EditorHarness::new();
    pick_up(&mut h, PanelId::Palette);
    drop_on(&mut h, "bottom, as a tab");
    for _ in 0..200 {
        h.frame();
    }
    assert!(!h.state.is_moving(), "it would keep drawing frames for nothing");
}

/// "Clicks on menus and panels must never reach the canvas", for every panel
/// and bar there is, also when the button stays down and the mouse goes on to
/// the map.
#[test]
fn a_press_on_a_panel_or_bar_never_paints() {
    let mut h = EditorHarness::new();
    let to = canvas_pixel_for_grid(&h, 5, 5);
    let k = h.state.ui_space().pt_to_logical();
    let mut from = vec![(600.0, 5.0), (600.0, 25.0), (600.0, 715.0)];
    for panel in h.state.panels().all().filter(|p| p.id != PanelId::Viewport) {
        let r = panel.content_rect();
        for part in [0.1, 0.5, 0.9] {
            from.push(((r.x + r.w * 0.5) * k, (r.y + r.h * part) * k));
        }
    }
    for at in from {
        h.press_left_at(at.0, at.1);
        h.move_held(to.0, to.1);
        h.move_held(to.0 + 20.0, to.1);
        h.release_left();
        h.frame();
        assert_eq!(h.state.grid().tiles.len(), 0, "pressed at {at:?}");
        // Whatever it opened: a menu, a file, a box to type in.
        h.key(Key::Escape);
    }
}

/// The press that closes an open list does nothing else, however long the
/// button stays down after it.
#[test]
fn r218_closing_a_list_over_the_map_does_not_paint() {
    let mut h = EditorHarness::new();
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(x, y);
    h.frame();
    common::click_field(&mut h, InspectorField::Layer);
    assert!(h.state.kit().popup_is_open());
    let (x, y) = canvas_pixel_for_grid(&h, 9, 9);
    h.press_left_at(x, y);
    h.move_held(x + 20.0, y);
    h.move_held(x + 40.0, y);
    h.release_left();
    assert!(!h.state.kit().popup_is_open());
    assert_eq!(h.state.grid().tiles.len(), 1, "only the tile from before");
}
