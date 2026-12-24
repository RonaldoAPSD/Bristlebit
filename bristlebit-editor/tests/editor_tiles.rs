// tests/editor_tiles.rs — the page of the tile and colour editor (step 1-17),
// through the real editor.

mod common;

use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::palette::TileDefinition;
use bristlebit_editor::editor::ui::{Page, WidgetId};
use bristlebit_editor::editor::{EditorState, PaletteField};
use common::{canvas_pixel_for_grid, click_page, middle_of, press, EditorHarness};
use std::path::PathBuf;

/// The built-in palette in a project of its own, with the page open on a tile.
fn page(tag: &str, tile: usize) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("tiles_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join("m.level").to_string_lossy().into_owned();
    let mut h = EditorHarness::with_state(EditorState::new(&path));
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    // As big as the pictures, so that all of the page is on the screen.
    h.resize(1440, 900);
    h.frame();
    press(&mut h, WidgetId::PaletteRow(tile));
    press(&mut h, WidgetId::PaletteEditBtn);
    assert_eq!(h.state.page(), PageId::Tiles);
    (h, dir)
}
fn tile(h: &EditorHarness) -> TileDefinition {
    h.state.palette_tile(h.state.palette_selected()).clone()
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}

#[test]
fn a_character_is_picked_or_typed() {
    let (mut h, _) = page("letters", 0);
    // The first one of all.
    let r = h.state.ui_frame().rect_of(WidgetId::TileLetters).unwrap();
    let k = h.state.ui_space().pt_to_logical();
    h.click((r.x + 5.0) * k, (r.y + 5.0) * k);
    h.frame();
    assert_eq!(tile(&h).glyph, '@');
    // One that no list has.
    h.type_text("é");
    h.frame();
    assert_eq!(tile(&h).glyph, 'é');
    assert_eq!(h.state.undo_len(), 2);
    h.ctrl(Key::Z);
    h.ctrl(Key::Z);
    assert_eq!(tile(&h).glyph, '#');
    // Letters typed in a field are not for the tile.
    press(&mut h, WidgetId::TileField(PaletteField::Name));
    h.type_text("Rock");
    h.key(Key::Enter);
    h.frame();
    assert_eq!((tile(&h).name.as_str(), tile(&h).glyph), ("Rock", '#'));
    // And back on the map they are shortcuts again.
    h.key(Key::Escape);
    if h.state.page() == PageId::Tiles {
        h.key(Key::Escape);
    }
    h.inject_raw_text("x");
    h.frame();
    assert_eq!(tile(&h).glyph, '#');
}

#[test]
fn colours_are_offered_mixed_and_typed_for_in_front_and_behind() {
    let (mut h, _) = page("colours", 0);
    press(&mut h, WidgetId::TileSwatch { front: true, n: 3 });
    assert_eq!(tile(&h).fg, Color::Rgb(0, 135, 81));
    press(&mut h, WidgetId::TileSwatch { front: false, n: 0 });
    assert_eq!(tile(&h).bg, Color::Rgb(0, 0, 0));
    // The last one takes the colour away.
    press(&mut h, WidgetId::TileSwatch { front: false, n: 16 });
    assert_eq!(tile(&h).bg, Color::Reset);

    // The own colour is for the one that was used last, or the one that is picked.
    press(&mut h, WidgetId::TileField(PaletteField::Code));
    h.type_text("#4FA85C");
    h.key(Key::Enter);
    h.frame();
    assert_eq!((tile(&h).fg, tile(&h).bg), (Color::Rgb(0, 135, 81), Color::Rgb(79, 168, 92)));
    press(&mut h, WidgetId::TileOwnColour { front: true });
    press(&mut h, WidgetId::TileField(PaletteField::Code));
    h.type_text("nonsense");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(tile(&h).fg, Color::Rgb(0, 135, 81), "that is no colour");
    // The one behind is no longer among those offered, so it is offered now.
    press(&mut h, WidgetId::TileUsed(0));
    assert_eq!(tile(&h).fg, Color::Rgb(79, 168, 92));
}

/// A drag across the picker is one change, and shows at once.
#[test]
fn a_drag_across_the_picker_is_one_step_to_undo() {
    let (mut h, _) = page("drag", 0);
    press(&mut h, WidgetId::TileSwatch { front: true, n: 8 });
    let (before, steps) = (tile(&h).fg, h.state.undo_len());
    let r = h.state.ui_frame().rect_of(WidgetId::TilePicker).unwrap();
    let k = h.state.ui_space().pt_to_logical();
    let at = |x: f32, y: f32| ((r.x + r.w * x) * k, (r.y + r.h * y) * k);
    let path = [at(0.9, 0.1), at(0.7, 0.3), at(0.5, 0.5), at(0.3, 0.6)];
    h.press_left_at(path[0].0, path[0].1);
    for (x, y) in &path[1..] {
        h.move_held(*x, *y);
    }
    assert_eq!(tile(&h).fg, before, "not before it is let go");
    h.release_left();
    h.frame();
    assert_ne!(tile(&h).fg, before);
    assert_eq!(h.state.undo_len(), steps + 1);
    h.ctrl(Key::Z);
    assert_eq!(tile(&h).fg, before);
}

#[test]
fn a_tile_is_copied_deleted_and_brought_back() {
    let (mut h, dir) = page("copy", 0);
    let count = h.state.palette_tile_count();
    let wall = tile(&h);
    press(&mut h, WidgetId::TileCopy);
    press(&mut h, WidgetId::TileCopy);
    assert_eq!(tile(&h).name, "Wall 3", "and not Wall 2 2");
    assert_eq!(h.state.palette_tile_count(), count + 2);
    assert_eq!(tile(&h).glyph, wall.glyph);

    // Deleting asks nothing, because it can be undone and nothing is saved.
    press(&mut h, WidgetId::TileDelete);
    press(&mut h, WidgetId::TileDelete);
    assert_eq!(h.state.palette_tile_count(), count);
    assert!(!dir.join("project.palette.ron").exists(), "nothing was saved");
    h.ctrl(Key::Z);
    assert_eq!(h.state.palette_tile_count(), count + 1);

    // The last one stays: a palette cannot be empty.
    for _ in 0..count + 5 {
        press(&mut h, WidgetId::TileDelete);
    }
    assert_eq!(h.state.palette_tile_count(), 1);
    press(&mut h, WidgetId::TileSave);
    assert!(dir.join("project.palette.ron").exists());
    assert!(h.state.unsaved_labels().is_empty());
}

#[test]
fn a_tile_goes_in_a_new_group_and_in_one_that_is_there() {
    let (mut h, _) = page("groups", 1);
    press(&mut h, WidgetId::PaletteGroupBtn);
    h.type_text("Ground");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(h.state.page(), PageId::Tiles, "back on the page");
    assert_eq!(tile(&h).group, "Ground");
    // Another tile, picked in the list at the left: its group is offered now.
    let floor = tile(&h).name;
    press(&mut h, WidgetId::PaletteRow(3));
    assert_ne!(tile(&h).name, floor);
    press(&mut h, WidgetId::TileField(PaletteField::Group));
    h.key(Key::Down);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(tile(&h).group, "Ground");
}

/// Text typed for one tile must not end up in the next, nor be lost.
#[test]
fn a_name_that_is_being_typed_stays_with_its_tile() {
    let (mut h, _) = page("typing", 0);
    press(&mut h, WidgetId::TileField(PaletteField::Name));
    h.type_text("Rock");
    press(&mut h, WidgetId::PaletteRow(1));
    assert_eq!(h.state.palette_selected(), 1);
    assert_eq!(h.state.palette_tile(0).name, "Rock");
    assert_eq!(tile(&h).name, "Floor");
    press(&mut h, WidgetId::TileField(PaletteField::Tag));
    h.type_text("ground");
    click_page(&mut h, Page::Map);
    assert_eq!(h.state.palette_tile(1).tag, "ground");
    // A name cannot be taken away.
    press(&mut h, WidgetId::PaletteEditBtn);
    press(&mut h, WidgetId::TileField(PaletteField::Name));
    h.key(Key::Backspace);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(tile(&h).name, "Floor");
}

/// Until step 3-2 a tile on a map does not know which entry it came from. So the
/// page says that it stays as it is, and it does.
#[test]
fn placed_tiles_keep_their_old_look_and_the_page_says_so() {
    let (mut h, _) = page("placed", 0);
    click_page(&mut h, Page::Map);
    h.resize(1440, 900);
    let (x, y) = canvas_pixel_for_grid(&h, 4, 4);
    h.click(x, y);
    let placed = h.state.grid().get(4, 4, 1).cloned().unwrap();
    press(&mut h, WidgetId::PaletteEditBtn);
    assert!(shows(&mut h, "Tiles already placed"));
    h.type_text("X");
    press(&mut h, WidgetId::TileField(PaletteField::Solid));
    assert_eq!(tile(&h).glyph, 'X');
    let now = h.state.grid().get(4, 4, 1).unwrap();
    assert_eq!((now.glyph, now.solid), (placed.glyph, placed.solid));
}

/// In a small window the page scrolls, and nothing of it can be pressed outside.
#[test]
fn every_part_can_be_reached_in_a_small_window() {
    let (mut h, _) = page("small", 0);
    h.resize(640, 384);
    h.frame();
    let work = h.state.panels().viewport().content_rect();
    let k = h.state.ui_space().pt_to_logical();
    let wanted = [
        WidgetId::TileSwatch { front: true, n: 0 },
        WidgetId::TileSwatch { front: false, n: 0 },
        WidgetId::TilePicker,
    ];
    let mut seen = Vec::new();
    for _ in 0..60 {
        for id in wanted {
            if let Some(r) = h.state.ui_frame().rect_of(id) {
                assert!(r.y + 0.5 >= work.y && r.bottom() <= work.bottom() + 0.5, "{id:?}");
                seen.push(id);
            }
        }
        h.wheel((work.x + work.w / 2.0) * k, (work.y + work.h / 2.0) * k, -1.0);
    }
    for id in wanted {
        assert!(seen.contains(&id), "{id:?} never came into view");
    }
    let _ = middle_of(&h, WidgetId::TileField(PaletteField::Name));
}
