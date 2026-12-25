// tests/editor_view.rs — what is seen of a level and of the editor itself, as the
// playtest found it (step 1-20): the first view of a level and its edge, previews with
// their pictures, the sizes on offer, and files that another program made.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::{Color, DisplayScale};
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::prefs::{EditorPrefs, PrefsStore, UiScaleChoice};
use bristlebit_editor::editor::ui::{HierarchySelection, MenuKind, Page, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use bristlebit_sim::math::Rect;
use bristlebit_sim::tileset::SpriteRef;
use common::{click_menu_item, open_menu, press, select_dock_tab, EditorHarness};
use std::path::PathBuf;

/// The screen of the playtest: 1440 by 900 at 100%. Two pixels are one of the map's.
const LAPTOP: (usize, usize) = (720, 450);

/// A project with square cells and one level of this size, with a wall in a corner
/// and an object.
fn project(tag: &str, (w, h): (usize, usize)) -> (EditorState, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("view_{tag}"));
    // Several tests make one with the same name, side by side.
    static MADE: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
    let dir = dir.join(MADE.fetch_add(1, std::sync::atomic::Ordering::Relaxed).to_string());
    std::fs::create_dir_all(dir.join("assets/tilesets")).unwrap();
    let mut settings = ProjectData::new("View", GameplayLoop::RealTime);
    settings.world_cell = (16, 16);
    settings.save(&dir.to_string_lossy()).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([9, 200, 9, 255]))
        .save(dir.join("assets/tilesets/town.png"))
        .unwrap();
    std::fs::write(
        dir.join("assets/tilesets/town.ron"),
        r#"(name: "town", image: "town.png", cell_w: 16, cell_h: 16, columns: 2, rows: 1,
            regions: [(name: "grass", col: 0, row: 0)])"#,
    )
    .unwrap();
    std::fs::write(
        dir.join("project.palette.ron"),
        r#"(tiles: [(name: "Grass", glyph: 'g', fg: White, bg: Reset, solid: false,
            trigger: false, tag: "", sprite: Some((tileset: "town", region: "grass")))],
            selected: 0, collapsed: [])"#,
    )
    .unwrap();
    let mut grid = LevelGrid::new(w, h);
    let mut tile = TileRecord::new(1, 1, 1, 'g', Color::White, Color::Reset, false, false, "");
    tile.sprite = Some(SpriteRef::new("town", "grass"));
    grid.place(1, 1, 1, tile);
    let mut guard = ObjectRecord::new(2.0, 1.0, 1);
    (guard.name, guard.glyph) = ("Guard".into(), 'G');
    guard.sprite = Some(SpriteRef::new("town", "grass"));
    grid.add_object(guard);
    let path = dir.join("main.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut state = EditorState::load(&path).unwrap();
    state.open_project_folder(dir.to_string_lossy().into_owned());
    (state, dir)
}

fn on_laptop(state: EditorState) -> EditorHarness {
    let display = DisplayScale { render_scale: 2, os_scale_factor: 1.0 };
    let mut h = EditorHarness::with_state_and_display(state, display);
    h.resize(LAPTOP.0, LAPTOP.1);
    h.frame();
    h
}

/// The map in logical pixels, and the size of one cell there.
fn map(h: &EditorHarness) -> (Rect, (f32, f32)) {
    let at = h.state.panels().viewport().content_rect();
    let area = h.state.ui_space().rect_to_logical(at.into());
    (area, (16.0 * h.state.zoom(), 16.0 * h.state.zoom()))
}

// ── The first view of a level ────────────────────────────────────────────────

/// Each level opened at 25 of its 40 columns, and took 15 turns of the wheel.
#[test]
fn a_level_that_is_opened_the_first_time_is_seen_whole() {
    let (state, dir) = project("whole", (40, 25));
    let mut h = on_laptop(state);
    let (area, cell) = map(&h);
    assert!(40.0 * cell.0 <= area.w && 25.0 * cell.1 <= area.h, "{area:?} {cell:?}");
    assert_eq!(cell.0.fract(), 0.0, "each cell the same size");
    let larger = (cell.0 + 1.0, cell.1 + 1.0);
    assert!(40.0 * larger.0 > area.w || 25.0 * larger.1 > area.h, "{area:?} {cell:?}");
    // What the user does to it stays, also after another level was in front.
    let (x, y) = (area.x + 60.0, area.y + 60.0);
    h.wheel(x, y, 2.0);
    let zoom = h.state.zoom();
    open_menu(&mut h, MenuKind::File);
    click_menu_item(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewLevel));
    h.type_text("second");
    h.key(Key::Enter);
    h.frame();
    assert!(dir.join("second.level").exists());
    let (area, cell) = map(&h);
    let grid = h.state.grid();
    assert!(grid.width as f32 * cell.0 <= area.w && grid.height as f32 * cell.1 <= area.h);
    press(&mut h, WidgetId::LevelTab(1));
    assert_eq!((h.state.grid().width, h.state.zoom()), (40, zoom));
}

#[test]
fn a_small_level_is_not_blown_up_and_a_huge_one_stays_readable() {
    let (state, _) = project("small", (10, 8));
    assert_eq!(on_laptop(state).state.zoom(), 1.0);
    let (state, _) = project("huge", (400, 300));
    assert_eq!(on_laptop(state).state.zoom(), 1.0, "as before: a part of it");
}

/// An empty level was a black panel, and nothing said where it ended.
#[test]
fn the_edge_of_a_level_is_easy_to_see() {
    let (state, _) = project("edge", (10, 8));
    let mut h = on_laptop(state);
    let (area, cell) = map(&h);
    h.start_recording();
    h.frame();
    let level = Rect::new(area.x, area.y, 10.0 * cell.0, 8.0 * cell.1);
    let fills: Vec<Rect> = h
        .draw_ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Fill(r) => Some(*r),
            _ => None,
        })
        .collect();
    let right = level.x + level.w;
    let is_beside = |r: &&Rect| (r.x - right).abs() <= 1.0 && r.w > 40.0 && r.h > 40.0;
    assert!(fills.iter().any(|r| is_beside(&r)), "what is outside has a colour of its own");
    let is_line = |r: &&Rect| (r.x - right).abs() <= 2.0 && r.w <= 2.0 && r.h >= level.h - 1.0;
    assert!(fills.iter().any(|r| is_line(&r)), "and there is a line at the edge");
}

// ── R260: previews ───────────────────────────────────────────────────────────

fn cell_middle(h: &EditorHarness, x: i32, y: i32) -> (f32, f32) {
    let (area, cell) = map(h);
    (area.x + (x as f32 + 0.5) * cell.0, area.y + (y as f32 + 0.5) * cell.1)
}
/// How many pictures, and how many letters, are drawn in a cell.
fn drawn_in(h: &mut EditorHarness, x: i32, y: i32) -> (usize, usize) {
    let (mx, my) = cell_middle(h, x, y);
    let is_in = |x: f32, y: f32, w: f32, h: f32| mx > x && mx < x + w && my > y && my < y + h;
    let (_, cell) = map(h);
    h.start_recording();
    h.frame();
    let count = |is: &dyn Fn(&DrawOp) -> bool| h.draw_ops().iter().filter(|op| is(op)).count();
    let pictures = count(&|op| match op {
        DrawOp::Texture { dest, .. } => is_in(dest.x, dest.y, dest.w, dest.h) && dest.w < 40.0,
        _ => false,
    });
    let letters = count(&|op| match op {
        DrawOp::Char { pos, ch, .. } => *ch != ' ' && is_in(pos.x, pos.y, cell.0, cell.1),
        _ => false,
    });
    (pictures, letters)
}

#[test]
fn r260_what_is_pasted_is_shown_with_its_pictures() {
    let (state, _) = project("paste", (10, 8));
    let mut h = on_laptop(state);
    h.key(Key::C);
    let (from, to) = (cell_middle(&h, 1, 1), cell_middle(&h, 2, 1));
    h.drag(from, to);
    h.key(Key::V);
    let (x, y) = cell_middle(&h, 5, 4);
    h.move_mouse(x, y);
    assert_eq!(drawn_in(&mut h, 5, 4), (1, 0), "the tile");
    assert_eq!(drawn_in(&mut h, 6, 4), (1, 0), "the object");
    assert_eq!(drawn_in(&mut h, 5, 6), (0, 0));
}

#[test]
fn r260_a_line_and_a_rectangle_are_shown_with_the_picture_of_the_tile() {
    let (state, _) = project("line", (10, 8));
    let mut h = on_laptop(state);
    assert!(h.state.palette_tile(0).sprite.is_some());
    h.state.pick_tile(0);
    h.key(Key::L);
    let (a, b) = (cell_middle(&h, 4, 5), cell_middle(&h, 7, 5));
    h.click(a.0, a.1);
    h.move_mouse(b.0, b.1);
    assert_eq!(drawn_in(&mut h, 5, 5), (1, 0));
    h.key(Key::Escape);
    h.key(Key::R);
    h.press_left_at(a.0, a.1);
    h.move_held(b.0, b.1);
    assert_eq!(drawn_in(&mut h, 6, 5), (1, 0));
}

// ── R248: the sizes on offer ─────────────────────────────────────────────────

fn at_size(size: UiScaleChoice, (w, h): (usize, usize)) -> EditorHarness {
    let prefs = EditorPrefs { ui_scale: size, ..EditorPrefs::default() };
    let (state, _) = project("sizes", (10, 8));
    let mut harness = on_laptop(state.with_prefs(PrefsStore::InMemory(prefs)));
    harness.resize(w, h);
    harness.frame();
    harness
}

#[test]
fn r248_every_size_on_offer_is_another_one_and_leaves_everything_reachable() {
    for screen in [LAPTOP, (960, 540), (1280, 720), (1920, 1080)] {
        let mut h = at_size(UiScaleChoice::Auto, screen);
        open_menu(&mut h, MenuKind::Edit);
        click_menu_item(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::EditorSettings));
        h.frame();
        let mut heights = Vec::new();
        for (n, size) in UiScaleChoice::ALL.into_iter().enumerate() {
            let place = h.state.ui_frame().rect_of(WidgetId::SettingsSize(n));
            assert!(place.is_some(), "{size:?} is shown at {screen:?}");
            press(&mut h, WidgetId::SettingsSize(n));
            let is_taken = h.state.prefs().ui_scale == size;
            if !is_taken {
                continue; // it is grey: there is no room for it here
            }
            h.frame();
            h.frame();
            let k = h.state.kit_pixels();
            if size != UiScaleChoice::Auto {
                heights.push(k);
            }
            let (w, high) = (screen.0 as f32, screen.1 as f32);
            for id in [
                WidgetId::PageTab(Page::Map),
                WidgetId::PageTab(Page::Graph),
                WidgetId::PageTab(Page::Script),
                WidgetId::PlayButton,
                WidgetId::MenuLabel(MenuKind::Help),
                WidgetId::SettingsSize(0),
                WidgetId::SettingsSize(UiScaleChoice::ALL.len() - 1),
            ] {
                let r = h.state.ui_frame().rect_of(id);
                let r = r.unwrap_or_else(|| panic!("{id:?} is gone at {size:?} on {screen:?}"));
                let r = h.state.ui_space().rect_to_logical(r.into());
                assert!(r.x >= 0.0 && r.x + r.w <= w + 0.5 && r.y + r.h <= high, "{id:?} {size:?}");
            }
        }
        assert!(!heights.is_empty(), "{screen:?}");
        for (n, one) in heights.iter().enumerate() {
            assert!(!heights[..n].contains(one), "two sizes look the same: {heights:?}");
        }
    }
}

/// Settings from before, or a smaller screen than last time.
#[test]
fn r248_a_size_without_room_is_shown_as_the_largest_that_has() {
    let kit = |size, screen| at_size(size, screen).state.kit_pixels();
    assert_eq!(kit(UiScaleChoice::Fixed(4), LAPTOP), kit(UiScaleChoice::Fixed(3), LAPTOP));
    assert!(kit(UiScaleChoice::Fixed(4), (1280, 720)) > kit(UiScaleChoice::Fixed(3), (1280, 720)));
    for old in [UiScaleChoice::Fixed(1), UiScaleChoice::OnePointFive] {
        assert_eq!(kit(old, LAPTOP), kit(UiScaleChoice::Fixed(2), LAPTOP), "{old:?}");
    }
    let h = at_size(UiScaleChoice::Fixed(4), LAPTOP);
    assert!(h.state.ui_frame().rect_of(WidgetId::PageTab(Page::Script)).is_some());
}

// ── R261: what another program made ──────────────────────────────────────────

#[test]
fn r261_a_folder_made_outside_is_there_after_coming_back() {
    let (state, dir) = project("outside", (10, 8));
    let mut h = on_laptop(state);
    let id = *h.state.grid().objects.keys().next().unwrap();
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Object(id)));
    // The row says why there is nothing to choose.
    common::click_field(&mut h, bristlebit_editor::editor::ui::InspectorField::Script);
    h.start_recording();
    h.frame();
    let says = h
        .draw_ops()
        .iter()
        .any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains("none in this project")));
    assert!(says);

    h.leave_window(Key::LeftAlt);
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    std::fs::write(dir.join("scripts/a.rhai"), "let a = 1;\n").unwrap();
    h.come_back();
    h.frame();
    assert!(h.state.project_scripts().contains(&"scripts/a.rhai".to_string()));
    select_dock_tab(&mut h, PanelId::FileBrowser);
    assert!(h.state.file_browser_files().iter().any(|f| f.contains("scripts")));
    assert!(matches!(h.state.mode(), EditorMode::Inspect | EditorMode::Paint(_)));
}

// ── Small remarks of the report ──────────────────────────────────────────────

fn says(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}

/// A door on a painted wall stayed shut, and nothing showed that there were two things.
#[test]
fn an_object_in_a_wall_says_so() {
    let (state, _) = project("in_a_wall", (10, 8));
    let mut h = on_laptop(state);
    let id = *h.state.grid().objects.keys().next().unwrap();
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Object(id)));
    assert!(!says(&mut h, "Stands in a solid tile"));
    h.key(Key::B);
    let (x, y) = cell_middle(&h, 2, 1);
    h.click(x, y);
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Object(id)));
    assert!(!says(&mut h, "Stands in a solid tile"), "grass is not solid");
    h.key(Key::Q);
    h.click(x, y); // it is selected already, so this is the ground under it
    h.key(Key::Semicolon);
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Object(id)));
    assert!(says(&mut h, "Stands in a solid tile"));
}

/// R224: under a question no tool was lit.
#[test]
fn r224_the_tool_stays_lit_under_a_window() {
    let (state, _) = project("lit", (10, 8));
    let mut h = on_laptop(state);
    h.key(Key::F);
    h.frame();
    let lit = |h: &EditorHarness| h.state.lit_tool().map(|t| format!("{t:?}"));
    let before = lit(&h);
    assert!(before.as_deref().is_some_and(|t| t.contains("Fill")), "{before:?}");
    h.key(Key::N);
    h.frame();
    assert!(matches!(h.state.mode(), EditorMode::Prompt(_)));
    assert_eq!(lit(&h), before);
}

#[test]
fn a_key_with_nothing_to_act_on_and_a_copied_area_say_so() {
    let (state, _) = project("say_so", (10, 8));
    let mut h = on_laptop(state);
    let (x, y) = cell_middle(&h, 7, 6);
    h.move_mouse(x, y);
    h.key(Key::Semicolon);
    assert!(says(&mut h, "Nothing is selected, and nothing is under the mouse"));
    h.key(Key::C);
    let (from, to) = (cell_middle(&h, 1, 1), cell_middle(&h, 3, 2));
    h.drag(from, to);
    assert!(says(&mut h, "Copied: 3 x 2 cells"));
    h.key(Key::Key3);
    h.key(Key::C);
    h.drag(from, to);
    assert!(says(&mut h, "There is nothing to copy here on Foreground"));
}

#[test]
fn the_script_page_of_a_project_without_scripts_says_how_to_make_one() {
    let (state, _) = project("no_scripts", (10, 8));
    let mut h = on_laptop(state);
    common::click_page(&mut h, Page::Script);
    h.frame();
    assert!(says(&mut h, "There are no scripts yet"));
}

/// With all of a small level on the screen, the middle of the panel is beside it, or at
/// its edge, and that is where a new player came.
#[test]
fn a_new_player_comes_in_the_middle_of_the_part_of_the_level_that_is_seen() {
    let (state, _) = project("new_player", (24, 8));
    let mut h = on_laptop(state);
    let middle = |h: &EditorHarness| {
        let (area, cell) = map(h);
        let half = |room: f32, cell: f32, size: f32| ((room / cell).min(size) / 2.0) as i32;
        (half(area.w, cell.0, 24.0), half(area.h, cell.1, 8.0))
    };
    let expected = middle(&h);
    let menu = bristlebit_editor::editor::ui::menu_entries(MenuKind::Level);
    let line = menu.iter().position(|l| l.label == "Add Player").unwrap();
    open_menu(&mut h, MenuKind::Level);
    press(&mut h, WidgetId::MenuItem(MenuKind::Level, line));
    h.frame();
    h.frame();
    let player = h.state.grid().objects.values().find(|o| o.tag == "player").unwrap().cell();
    assert_eq!(player, expected);
}
