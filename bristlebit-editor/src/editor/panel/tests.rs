// editor/panel/tests.rs — the panel system without a window: how it is arranged,
// where panels can be dropped, and saved layouts. What the mouse and keyboard do
// to it is tested in bristlebit-editor/tests/editor_panels.rs.

use super::arrange::between;
use super::*;
use crate::editor::ui::ChromeMetrics;

/// A window as big as the pictures: 1440 by 900 kit units, at the usual scale of
/// two of them to a point.
const PICTURE: (f32, f32) = (720.0, 450.0);
const UNIT: f32 = 0.5;

fn metrics() -> ChromeMetrics {
    ChromeMetrics { bar_h: 20.0, row_h: 20.0, border: 6.0, padding: 6.0 }
}
fn lay_out(pm: &mut PanelManager, (w, h): (f32, f32)) {
    pm.apply_layout(w, h, &metrics(), UNIT);
}
fn standard() -> PanelManager {
    let mut pm = PanelManager::new();
    lay_out(&mut pm, PICTURE);
    pm
}
/// A panel's rect in kit units, to compare with the pictures.
fn units(pm: &PanelManager, id: PanelId) -> (f32, f32, f32, f32) {
    let r = pm.get(id).rect;
    (r.x / UNIT, r.y / UNIT, r.w / UNIT, r.h / UNIT)
}
/// Drags a panel by its title and lets go at a point in kit units.
fn drag(pm: &mut PanelManager, id: PanelId, to: (f32, f32)) {
    start_drag(pm, id, to);
    pm.let_go();
    lay_out(pm, PICTURE);
}
fn start_drag(pm: &mut PanelManager, id: PanelId, to: (f32, f32)) {
    let r = pm.get(id).rect;
    pm.press_title(id, (r.x + 10.0, r.y + 5.0));
    pm.move_to((to.0 * UNIT, to.1 * UNIT));
}
fn middle(r: Rect) -> (f32, f32) {
    (r.x + r.w / 2.0, r.y + r.h / 2.0)
}
fn everyone() -> Vec<PanelId> {
    PanelManager::new().all().map(|p| p.id).collect()
}

/// No two areas on the screen may cover each other, and together with the gaps
/// they fill the space between the menu bar and the status bar.
fn assert_fills_the_window(pm: &PanelManager, case: &str) {
    let mut rects: Vec<(String, Rect)> = Vec::new();
    for id in
        pm.in_draw_order().into_iter().filter(|id| *id == PanelId::Viewport || !pm.get(*id).floats)
    {
        let (x, y, w, h) = units(pm, id);
        rects.push((format!("{id:?}"), Rect::new(x, y, w, h)));
    }
    rects.extend(pm.strips().iter().map(|(s, r)| (format!("strip {s:?}"), *r)));
    for (i, (a_name, a)) in rects.iter().enumerate() {
        assert!(a.w >= 0.0 && a.h >= 0.0, "{case}: {a_name} is inside out: {a:?}");
        for (b_name, b) in &rects[i + 1..] {
            let apart = a.x + a.w <= b.x + 0.01
                || b.x + b.w <= a.x + 0.01
                || a.y + a.h <= b.y + 0.01
                || b.y + b.h <= a.y + 0.01;
            assert!(apart || a.w * a.h * b.w * b.h == 0.0, "{case}: {a_name} covers {b_name}");
        }
    }
}

#[test]
fn the_standard_layout_is_the_one_in_the_pictures() {
    let pm = standard();
    // docs/ui/01-map.png, from the left edge of the window: 8, 272 wide, 8, the
    // map, 8, 344 wide, 8. The bars above are 20 units higher until 1-16.
    let (top, bottom) = (88.0, 852.0);
    let (x, y, w, _) = units(&pm, PanelId::Hierarchy);
    assert_eq!((x, y, w), (8.0, top, 272.0));
    let (x, y, w, h) = units(&pm, PanelId::Palette);
    assert_eq!((x, w, y + h), (8.0, 272.0, bottom));
    let (_, hy, _, hh) = units(&pm, PanelId::Hierarchy);
    assert_eq!(hy + hh + 8.0, y, "8 between the two");
    assert_eq!(units(&pm, PanelId::Inspector), (1088.0, top, 344.0, bottom - top));
    let (x, y, w, _) = units(&pm, PanelId::Viewport);
    assert_eq!((x, y, w), (288.0, top, 792.0));
    assert_eq!(pm.tabs(Place::Bottom), [PanelId::FileBrowser, PanelId::Console]);
    assert_eq!(pm.front(Place::Bottom), Some(PanelId::FileBrowser));
    assert_fills_the_window(&pm, "standard");
}

/// R98: the Stats panel counted wrong, and is gone.
#[test]
fn r98_there_is_no_stats_panel() {
    let names: Vec<&str> = PanelManager::new().all().map(|p| p.title).collect();
    assert_eq!(names, ["Hierarchy", "Palette", "Inspector", "Files", "Console"]);
}

/// R158, and what "done" means for step 1-13: wherever a panel comes from and
/// wherever it is dropped, the user sees it there.
#[test]
fn r158_a_dropped_panel_is_always_the_one_you_see() {
    let mut drops = 0;
    for id in everyone() {
        for from in ["docked", "floating", "alone"] {
            let start = || {
                let mut pm = standard();
                match from {
                    "floating" => pm.float(id),
                    "alone" => everyone().iter().filter(|o| **o != id).for_each(|o| pm.hide(*o)),
                    _ => pm.show(id),
                }
                lay_out(&mut pm, PICTURE);
                pm
            };
            let mut pm = start();
            start_drag(&mut pm, id, (700.0, 300.0));
            let boxes = pm.drop_boxes();
            for side in [DockSide::Left, DockSide::Right, DockSide::Bottom] {
                assert!(boxes.iter().any(|b| b.place.side() == side), "{id:?} {from}: {side:?}");
            }
            for to in boxes {
                let case = format!("{id:?}, {from}, to {:?} ({})", to.place, to.says.join(" "));
                let mut pm = start();
                drag(&mut pm, id, middle(to.area));
                let p = pm.get(id);
                assert_eq!((p.place, p.floats), (to.place, false), "{case}");
                assert!(pm.is_drawn(id), "{case}: hidden");
                let (x, y, w, h) = units(&pm, id);
                assert!(w >= 100.0 && h >= 80.0, "{case}: too small to use, {w} by {h}");
                assert_eq!(pm.panel_at((x + 5.0) * UNIT, (y + 5.0) * UNIT), Some(id), "{case}");
                assert_fills_the_window(&pm, &case);
                drops += 1;
            }
        }
    }
    assert!(drops >= 70, "only {drops} drops were tried");
}

#[test]
fn a_panel_dropped_above_or_under_another_ends_up_there() {
    for (says, above) in [("above the Inspector", true), ("under the Inspector", false)] {
        let mut pm = standard();
        start_drag(&mut pm, PanelId::Console, (700.0, 300.0));
        let boxes = pm.drop_boxes();
        let to = boxes.iter().find(|b| b.says.last().is_some_and(|s| s == says)).unwrap();
        drag(&mut pm, PanelId::Console, middle(to.area));
        let (console, inspector) = (units(&pm, PanelId::Console), units(&pm, PanelId::Inspector));
        assert_eq!(console.0, inspector.0, "in one column");
        assert_eq!(console.1 < inspector.1, above, "{says}");
    }
}

#[test]
fn a_panel_dropped_away_from_every_box_floats_there() {
    let mut pm = standard();
    // The middle of the map, between the boxes.
    drag(&mut pm, PanelId::Palette, (700.0, 250.0));
    assert!(pm.get(PanelId::Palette).floats);
    assert!(pm.is_drawn(PanelId::Palette));
    assert_eq!(pm.panel_at(700.0 * UNIT, 250.0 * UNIT), Some(PanelId::Palette));
    // The Hierarchy has its side to itself now.
    assert_eq!(units(&pm, PanelId::Hierarchy).3, 852.0 - 88.0);
}

#[test]
fn a_press_without_a_real_movement_is_not_a_drag() {
    let mut pm = standard();
    let r = pm.get(PanelId::Palette).rect;
    pm.press_title(PanelId::Palette, (r.x + 10.0, r.y + 5.0));
    pm.move_to((r.x + 11.0, r.y + 6.0));
    assert_eq!(pm.dragged(), None);
    let before = pm.saved();
    pm.let_go();
    assert_eq!(pm.saved(), before);
}

#[test]
fn escape_while_dragging_changes_nothing() {
    let mut pm = standard();
    let before = pm.saved();
    start_drag(&mut pm, PanelId::Palette, (1200.0, 700.0));
    assert!(pm.drop_box_here().is_some());
    pm.cancel_drag();
    pm.let_go();
    assert_eq!(pm.saved(), before);
}

#[test]
fn a_shrunk_panel_leaves_its_space_and_comes_back_in_front() {
    let mut pm = standard();
    pm.shrink(PanelId::Palette);
    lay_out(&mut pm, PICTURE);
    assert!(!pm.is_drawn(PanelId::Palette));
    assert_eq!(pm.shrunk_at(DockSide::Left), [PanelId::Palette]);
    // The strip is 34 wide, then 8, then the Hierarchy with all of the side.
    let (x, _, w, h) = units(&pm, PanelId::Hierarchy);
    assert_eq!((x, w, h), (50.0, 272.0, 764.0));
    assert_fills_the_window(&pm, "one shrunk");

    // Both, as in docs/ui/30-moving-panels.png: the map starts at 50.
    pm.shrink(PanelId::Hierarchy);
    lay_out(&mut pm, PICTURE);
    assert_eq!(units(&pm, PanelId::Viewport).0, 50.0);
    pm.show(PanelId::Palette);
    lay_out(&mut pm, PICTURE);
    assert!(pm.is_drawn(PanelId::Palette));

    // At the bottom, the strip lies along the bottom of the map.
    pm.shrink(PanelId::FileBrowser);
    pm.shrink(PanelId::Console);
    lay_out(&mut pm, PICTURE);
    assert_eq!(pm.strips().len(), 2);
    assert_fills_the_window(&pm, "bottom shrunk");
}

#[test]
fn a_key_brings_a_hidden_tab_forward_before_it_closes_it() {
    let mut pm = standard();
    assert!(!pm.is_drawn(PanelId::Console));
    pm.toggle(PanelId::Console);
    assert!(pm.is_drawn(PanelId::Console));
    pm.toggle(PanelId::Console);
    assert!(!pm.get(PanelId::Console).open);
    assert_eq!(pm.front(Place::Bottom), Some(PanelId::FileBrowser));
    pm.reopen_closed();
    assert!(pm.is_drawn(PanelId::Console));
}

/// Closing, shrinking and floating in every combination, in windows from tiny
/// to huge: nothing covers anything else, and nothing is outside the window.
#[test]
fn every_combination_fits_in_every_window() {
    let sizes = [PICTURE, (320.0, 200.0), (90.0, 60.0), (1.0, 1.0), (1920.0, 1080.0)];
    for state in 0..4_usize.pow(5) {
        let mut pm = PanelManager::new();
        for (n, id) in everyone().into_iter().enumerate() {
            match state / 4_usize.pow(n as u32) % 4 {
                1 => pm.hide(id),
                2 => pm.shrink(id),
                3 => pm.float(id),
                _ => {}
            }
        }
        for size in sizes {
            lay_out(&mut pm, size);
            assert_fills_the_window(&pm, &format!("{state} at {size:?}"));
            for p in pm.all().filter(|p| pm.is_drawn(p.id)) {
                let r = p.rect;
                assert!(r.x >= 0.0 && r.y >= 0.0, "{state} at {size:?}: {:?} {r:?}", p.id);
                assert!(r.w <= size.0.max(4.0) && r.h <= size.1.max(0.0), "{:?} {r:?}", p.id);
            }
        }
    }
}

#[test]
fn a_gap_follows_the_mouse_and_leaves_both_sides_usable() {
    let mut pm = standard();
    let mut pull = |gap: Gap, by: (f32, f32)| {
        pm.press_gap(gap, (100.0, 100.0));
        pm.move_to((100.0 + by.0 * UNIT, 100.0 + by.1 * UNIT));
        assert_eq!(pm.moving_gap(), Some(gap));
        pm.let_go();
        lay_out(&mut pm, PICTURE);
        (units(&pm, PanelId::Hierarchy), units(&pm, PanelId::Viewport))
    };
    assert_eq!(pull(Gap::Left, (40.0, 0.0)).0 .2, 312.0);
    assert_eq!(pull(Gap::Bottom, (0.0, -30.0)).1 .3, 764.0 - 240.0 - 30.0 - 8.0);
    let before = pull(Gap::LeftSplit, (0.0, 0.0)).0 .3;
    assert!((pull(Gap::LeftSplit, (0.0, 25.0)).0 .3 - before - 25.0).abs() <= 1.0);
    for far in [-9000.0, 9000.0] {
        for gap in [Gap::Left, Gap::Right, Gap::Bottom, Gap::LeftSplit, Gap::RightSplit] {
            let (hierarchy, map) = pull(gap, (far, far));
            assert!(hierarchy.2 >= 100.0 && hierarchy.3 >= 80.0, "{gap:?} {far}: {hierarchy:?}");
            assert!(map.2 >= 199.0 && map.3 >= 119.0, "{gap:?} {far}: {map:?}");
        }
    }
}

/// A window that is made smaller, or a bigger interface scale, must leave a
/// floating panel where its title can still be reached.
#[test]
fn a_floating_panel_is_never_left_outside_the_window() {
    let mut pm = standard();
    drag(&mut pm, PanelId::Hierarchy, (1000.0, 300.0));
    lay_out(&mut pm, (360.0, 225.0));
    let r = pm.get(PanelId::Hierarchy).rect;
    assert!(r.right() <= 360.0 && r.bottom() <= 225.0 - 20.0, "{r:?}");
    // And back where it was in a bigger one.
    let small = r.x;
    lay_out(&mut pm, PICTURE);
    assert!(pm.get(PanelId::Hierarchy).rect.x > small);
}

// ── Saved layouts ────────────────────────────────────────────────────────────

fn changed_layout() -> PanelManager {
    let mut pm = standard();
    drag(&mut pm, PanelId::Palette, (1260.0, 650.0)); // under the Inspector
    drag(&mut pm, PanelId::Hierarchy, (700.0, 250.0)); // floats
    pm.shrink(PanelId::Console);
    pm.press_gap(Gap::Right, (0.0, 0.0));
    pm.move_to((-30.0, 0.0));
    pm.let_go();
    pm.hide(PanelId::Inspector);
    pm.show(PanelId::Inspector);
    lay_out(&mut pm, PICTURE);
    pm
}

/// R159, the half that needs no files.
#[test]
fn a_saved_layout_comes_back_the_same() {
    let before = changed_layout();
    let text = ron::to_string(&before.saved()).unwrap();
    let mut after = PanelManager::new();
    after.restore(&ron::from_str(&text).unwrap());
    lay_out(&mut after, PICTURE);
    assert_eq!(after.saved(), before.saved());
    assert_eq!(after.in_draw_order(), before.in_draw_order());
    for id in everyone() {
        if before.is_drawn(id) {
            assert_eq!(after.get(id).rect, before.get(id).rect, "{id:?}");
        }
    }
    assert!(!after.take_changed(), "reading it is not a change to save");
}

#[test]
fn a_damaged_layout_gives_one_that_works() {
    // Nothing in it: everything is standard.
    let mut pm = PanelManager::new();
    pm.restore(&SavedLayout::default());
    assert_eq!(pm.saved(), PanelManager::new().saved());

    // Words from another version, one panel twice, and sizes that are none.
    let mut bad = changed_layout().saved();
    bad.left = f32::NAN;
    bad.right = -5.0;
    bad.bottom = f32::INFINITY;
    bad.left_split = 7.0;
    bad.panels[0].place = "ceiling".into();
    bad.panels[1].at = (f32::NAN, 1e30, 0.0, -1.0);
    bad.panels[1].floats = true;
    bad.panels.push(bad.panels[2].clone());
    bad.panels.push(SavedPanel { name: "watch".into(), open: true, ..Default::default() });
    let mut pm = PanelManager::new();
    pm.restore(&bad);
    lay_out(&mut pm, PICTURE);
    assert_eq!(pm.all().count(), 5);
    assert_fills_the_window(&pm, "damaged");
    assert!(pm.all().all(|p| p.rect.w.is_finite() && p.rect.x.is_finite()));
    let saved = pm.saved();
    assert_eq!((saved.left, saved.right, saved.left_split), (272.0, 344.0, 0.415));

    // A panel the file does not know keeps its standard place.
    let mut old = PanelManager::new().saved();
    old.panels.retain(|p| p.name != "palette");
    let mut pm = PanelManager::new();
    pm.restore(&old);
    assert_eq!(pm.get(PanelId::Palette).place, Place::LeftBottom);
    assert!(pm.is_drawn(PanelId::Palette));
}

#[test]
fn between_never_panics_when_there_is_no_room() {
    assert_eq!(between(5.0, 10.0, 3.0), 3.0);
    assert_eq!(between(5.0, 10.0, -3.0), 0.0);
}
