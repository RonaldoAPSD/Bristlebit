// tests/editor_clips.rs — the page of the animation clips (step 1-17), headless: a
// project in a temporary folder, with real sheets. A clip is made by clicking the
// sheet, named, timed and saved, the map plays it, and nothing that is wrong or
// missing goes by without a word.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::clip_editor::ClipField;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::ui::{menu_entries, MenuKind, Page, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::clip_asset::ClipData;
use bristlebit_sim::math::Rect;
use common::{canvas_pixel_for_grid, ensure_workspace_root_cwd, middle_of, press, EditorHarness};
use std::path::{Path, PathBuf};

/// A project with two tilesets of four cells in a row: `fx`, where `a`, `b` and `c`
/// have names and the last cell has none, and `town`, where a gate covers two cells
/// that are a post and a lamp as well.
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("clips_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    let sheets = dir.join("assets/tilesets");
    std::fs::create_dir_all(&sheets).unwrap();
    for (name, shade) in [("fx", 200), ("town", 90)] {
        let paint = |x: u32, _: u32| image::Rgba([(x / 16 * 60) as u8, 100, shade, 255]);
        image::RgbaImage::from_fn(64, 16, paint).save(sheets.join(format!("{name}.png"))).unwrap();
    }
    let tileset = |name: &str, pictures: &str| {
        let text = format!(
            r#"(name: "{name}", image: "{name}.png", cell_w: 16, cell_h: 16, columns: 4, rows: 1,
                regions: [{pictures}])"#
        );
        std::fs::write(sheets.join(format!("{name}.ron")), text).unwrap();
    };
    tileset(
        "fx",
        r#"(name: "a", col: 0, row: 0), (name: "b", col: 1, row: 0), (name: "c", col: 2, row: 0)"#,
    );
    tileset(
        "town",
        r#"(name: "gate", col: 0, row: 0, w: 2), (name: "post", col: 0, row: 0),
           (name: "lamp", col: 1, row: 0)"#,
    );
    dir
}
/// The same with a clip in it.
fn with_clip(tag: &str, name: &str, tileset: &str, frames: &str) -> PathBuf {
    let dir = project(tag);
    write_clip(&dir, name, tileset, frames);
    dir
}
fn write_clip(dir: &Path, name: &str, tileset: &str, frames: &str) {
    std::fs::create_dir_all(dir.join("assets/clips")).unwrap();
    let frames: Vec<&str> = frames.split_whitespace().collect();
    let text = format!(
        r#"(name: "{name}", tileset: "{tileset}", frames: {frames:?}, fps: 8.0, looping: true)"#
    );
    std::fs::write(dir.join(format!("assets/clips/{name}.ron")), text).unwrap();
}
fn on_disk(dir: &Path, name: &str) -> ClipData {
    let text = std::fs::read_to_string(dir.join(format!("assets/clips/{name}.ron"))).unwrap();
    ron::de::from_str(&text).unwrap()
}
fn clips_on_disk(dir: &Path) -> Vec<String> {
    let files = std::fs::read_dir(dir.join("assets/clips")).unwrap().flatten();
    let mut names: Vec<String> =
        files.map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

fn harness_in(dir: &Path) -> EditorHarness {
    ensure_workspace_root_cwd();
    let mut state = EditorState::new(dir.join("level.level").to_str().unwrap());
    state.open_project_folder(dir.to_string_lossy().into_owned());
    let mut h = EditorHarness::with_state(state);
    // As big as the pictures: with room for all of the page.
    h.resize(1440, 900);
    h.frame();
    h
}
fn pick(h: &mut EditorHarness, action: ToolbarAction) {
    let has_it = |menu: &MenuKind| menu_entries(*menu).iter().any(|line| line.action == action);
    let menu = [MenuKind::File, MenuKind::Edit].into_iter().find(has_it).unwrap();
    common::open_menu(h, menu);
    common::click_menu_item(h, menu, |a| *a == action);
    h.frame();
}
fn open_clips(dir: &Path) -> EditorHarness {
    let mut h = harness_in(dir);
    pick(&mut h, ToolbarAction::OpenClipEditor);
    assert_eq!(h.state.page(), PageId::Clips);
    h
}

/// The middle of a cell of the sheet, in logical pixels.
fn cell(h: &EditorHarness, col: u32) -> (f32, f32) {
    let r = h.state.ui_frame().rect_of(WidgetId::ClipSheet).expect("the sheet is drawn");
    h.state.ui_space().to_logical(r.x + r.w * (col as f32 + 0.5) / 4.0, r.y + r.h * 0.5)
}
fn click_cell(h: &mut EditorHarness, col: u32) {
    let (x, y) = cell(h, col);
    h.click(x, y);
    h.frame();
}
fn enter(h: &mut EditorHarness, field: ClipField, text: &str) {
    press(h, WidgetId::ClipField(field));
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}
fn frames(h: &EditorHarness) -> String {
    h.state.clip().content.frames.join(" ")
}
fn is_shown(h: &EditorHarness, id: WidgetId) -> bool {
    h.state.ui_frame().rect_of(id).is_some()
}
/// Everything that is written on the screen now, as it stands in its lines.
fn texts(h: &mut EditorHarness) -> String {
    h.start_recording();
    h.frame();
    let text = |op: &DrawOp| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    h.draw_ops().iter().filter_map(text).collect::<Vec<_>>().join("\n")
}
/// The same as one text, for what goes on over several lines.
fn said(h: &mut EditorHarness) -> String {
    texts(h).replace('\n', " ")
}
fn pictures(h: &EditorHarness) -> Vec<(Rect, Option<Rect>)> {
    let picture = |op: &DrawOp| match op {
        DrawOp::Texture { dest, src, .. } => Some((*dest, *src)),
        _ => None,
    };
    h.draw_ops().iter().filter_map(picture).collect()
}

// ── Making one ───────────────────────────────────────────────────────────────

#[test]
fn a_clip_is_clicked_together_saved_and_played_on_the_map() {
    let dir = project("e2e");
    let mut h = open_clips(&dir);
    for col in [0, 1, 2] {
        click_cell(&mut h, col);
    }
    assert_eq!(frames(&h), "a b c");
    enter(&mut h, ClipField::Name, "torch");
    enter(&mut h, ClipField::Speed, "10");
    assert_eq!(h.state.undo_len(), 5, "each is a step");
    press(&mut h, WidgetId::ClipSave);
    let saved = on_disk(&dir, "torch");
    assert_eq!(saved.frames, ["a", "b", "c"]);
    assert_eq!((saved.fps, saved.looping, saved.tileset.as_str()), (10.0, true, "fx"));
    assert_eq!(h.state.page(), PageId::Clips, "the page stays");

    // A click on the second frame stops the preview there, so that its picture is
    // drawn twice.
    press(&mut h, WidgetId::ClipFrame(1));
    h.start_recording();
    h.frame();
    let b = Some(Rect::new(16.0, 0.0, 16.0, 16.0));
    assert_eq!(pictures(&h).iter().filter(|(_, src)| *src == b).count(), 2);

    let before = h.state.palette_tile_count();
    press(&mut h, WidgetId::ClipAddToPalette);
    press(&mut h, WidgetId::ClipAddToPalette);
    assert_eq!(h.state.palette_tile_count(), before + 1, "only once");
    let entry = h.state.palette_tile(before).clone();
    assert_eq!(entry.clip.as_deref(), Some("torch"));
    assert_eq!(entry.sprite.unwrap().region, "a", "its still picture is the first frame");
    assert!(dir.join("project.palette.ron").exists());

    // The map plays what is painted with it.
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Map);
    press(&mut h, WidgetId::PaletteSearchBar);
    h.type_text("torch");
    h.key(Key::Enter);
    h.frame();
    press(&mut h, WidgetId::PaletteRow(0));
    let (px, py) = canvas_pixel_for_grid(&h, 4, 4);
    h.click(px, py);
    h.frame();
    let tile = h.state.grid().tiles.values().find(|t| t.clip.is_some()).cloned().expect("painted");
    assert_eq!(tile.clip.as_deref(), Some("torch"));
    let shown = |h: &EditorHarness| {
        let is_there = |r: &Rect| px >= r.x && px < r.x + r.w && py >= r.y && py < r.y + r.h;
        pictures(h).into_iter().find(|(r, _)| is_there(r)).and_then(|(_, src)| src)
    };
    h.start_recording();
    h.frame();
    let first = shown(&h).expect("it is drawn as a picture");
    let changes = (0..12).any(|_| {
        h.frame(); // at 10 fps the picture changes every 0.1 s
        shown(&h) != Some(first)
    });
    assert!(changes, "it moves");
    let data = h.state.grid().to_level_data();
    assert_eq!(data.version, bristlebit_sim::level::LEVEL_FORMAT_VERSION);
    assert!(data.tiles.iter().any(|t| t.clip.as_deref() == Some("torch")));
}

#[test]
fn a_clip_that_cannot_be_saved_says_why_and_writes_nothing() {
    let dir = project("bad");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipSave);
    assert!(!dir.join("assets/clips").exists());
    assert_eq!(h.state.page(), PageId::Clips);
    assert!(h.state.clip().error().unwrap().contains("no frames"));
    assert!(said(&mut h).contains("Not saved: it has no frames yet"));
    // An empty clip has nothing to play, and its keys and buttons are harmless.
    for key in [Key::Space, Key::Comma, Key::Period, Key::Delete] {
        h.key(key);
    }
    for id in [WidgetId::ClipPlay, WidgetId::ClipStep, WidgetId::ClipCopyFrame] {
        press(&mut h, id);
    }
    press(&mut h, WidgetId::ClipAddToPalette);
    assert!(!dir.join("assets/clips").exists());
    click_cell(&mut h, 0);
    assert!(h.state.clip().error().is_none(), "there is a frame now");
    for bad in ["two words", "a:b", ""] {
        enter(&mut h, ClipField::Name, bad);
        assert_eq!(h.state.clip().content.name, "new_clip", "{bad:?}");
    }
}

#[test]
fn a_project_without_a_tileset_says_what_to_do() {
    let dir = project("none");
    std::fs::remove_dir_all(dir.join("assets")).unwrap();
    let mut h = open_clips(&dir);
    assert!(said(&mut h).contains("This project has no tileset yet"));
    press(&mut h, WidgetId::ClipAddFrame);
    press(&mut h, WidgetId::ClipSave);
    assert!(h.state.clip().error().unwrap().contains("no tileset"));
}

/// R203: the list had room for six clips and did not scroll.
#[test]
fn r203_every_one_of_thirty_clips_can_be_opened() {
    let dir = project("r203");
    for n in 0..30 {
        write_clip(&dir, &format!("clip_{n:02}"), "fx", "a b");
    }
    let mut h = open_clips(&dir);
    // Also in a window that shows only some of them.
    h.resize(1440, 600);
    h.frame();
    let mut opened = Vec::new();
    for n in 0..30 {
        let row = WidgetId::ClipListRow(n);
        // In sight, with all of its line.
        for _ in 0..40 {
            if h.state.ui_frame().rect_of(row).is_some_and(|r| r.h >= 12.0) {
                break;
            }
            let shown = (0..30).find(|n| is_shown(&h, WidgetId::ClipListRow(*n))).unwrap();
            let (x, y) = middle_of(&h, WidgetId::ClipListRow(shown + 1));
            h.wheel(x, y, -1.0);
        }
        press(&mut h, row);
        opened.push(h.state.clip().content.name.clone());
        assert!(is_shown(&h, WidgetId::ClipNew), "a new one can be made from anywhere");
    }
    let all: Vec<String> = (0..30).map(|n| format!("clip_{n:02}")).collect();
    assert_eq!(opened, all);
    // Or by a part of its name.
    press(&mut h, WidgetId::ClipFind);
    h.type_text("_07");
    h.key(Key::Enter);
    h.frame();
    assert!(!is_shown(&h, WidgetId::ClipListRow(6)) && !is_shown(&h, WidgetId::ClipListRow(8)));
    press(&mut h, WidgetId::ClipListRow(7));
    assert_eq!(h.state.clip().content.name, "clip_07");
}

// ── Its name ─────────────────────────────────────────────────────────────────

/// Under a new name a saved clip became a second one, and what played the first
/// went on doing so.
#[test]
fn a_clip_that_has_a_file_keeps_its_name() {
    let dir = with_clip("name", "walk", "fx", "a b");
    let mut h = open_clips(&dir);
    let name = WidgetId::ClipField(ClipField::Name);
    assert_eq!(h.state.clip().content.name, "walk", "the first one is shown");
    assert!(!is_shown(&h, name), "its name is not typed");

    press(&mut h, WidgetId::ClipNew);
    assert!(is_shown(&h, name));
    click_cell(&mut h, 2);
    enter(&mut h, ClipField::Name, "spin");
    click_cell(&mut h, 0);
    press(&mut h, WidgetId::ClipSave);
    assert!(!is_shown(&h, name), "it has a file now");
    // Undo does not go back to the name it had before, either.
    for _ in 0..4 {
        h.ctrl(Key::Z);
    }
    assert_eq!((h.state.clip().content.name.as_str(), frames(&h).as_str()), ("spin", ""));
    h.ctrl(Key::Y);
    h.ctrl(Key::S);
    assert_eq!(clips_on_disk(&dir), ["spin.ron", "walk.ron"]);
    assert_eq!(on_disk(&dir, "spin").frames, ["c"]);
}

/// "That name is taken", answered with Rename: the next letters go in the name.
#[test]
fn a_taken_name_can_be_typed_again_at_once() {
    let dir = with_clip("taken", "walk", "fx", "a b");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipNew);
    click_cell(&mut h, 2);
    enter(&mut h, ClipField::Name, "walk");
    press(&mut h, WidgetId::ClipSave);
    assert!(matches!(h.state.mode(), EditorMode::Question(_)), "it asks");
    press(&mut h, WidgetId::WindowButton(1));
    h.frame(); // the window is gone, and the field opens
    h.type_text("run");
    h.key(Key::Enter);
    h.frame();
    press(&mut h, WidgetId::ClipSave);
    assert_eq!(clips_on_disk(&dir), ["run.ron", "walk.ron"]);
    assert_eq!(on_disk(&dir, "walk").frames, ["a", "b"], "the other one is untouched");
}

#[test]
fn new_clips_that_are_not_saved_do_not_share_a_name() {
    let dir = project("new");
    let mut h = open_clips(&dir);
    click_cell(&mut h, 0);
    press(&mut h, WidgetId::ClipNew);
    click_cell(&mut h, 1);
    assert_eq!(h.state.unsaved_labels(), ["new_clip clip", "new_clip_2 clip"]);
    // One that nobody touched is not kept.
    press(&mut h, WidgetId::ClipNew);
    assert!(is_shown(&h, WidgetId::ClipListRow(2)));
    press(&mut h, WidgetId::ClipListRow(0));
    assert_eq!(frames(&h), "a");
    assert!(!is_shown(&h, WidgetId::ClipListRow(2)));
}

// ── Its pictures ─────────────────────────────────────────────────────────────

#[test]
fn another_tilesets_tab_changes_nothing_while_there_are_frames_and_says_why() {
    let dir = project("one_tileset");
    let mut h = open_clips(&dir);
    let tileset = |h: &EditorHarness| h.state.clip().content.tileset.clone().unwrap();
    press(&mut h, WidgetId::ClipTileset(1));
    assert_eq!(tileset(&h), "town", "without frames it can be any");
    press(&mut h, WidgetId::ClipTileset(0));
    click_cell(&mut h, 1);
    let steps = h.state.undo_len();
    press(&mut h, WidgetId::ClipTileset(1));
    assert_eq!((tileset(&h).as_str(), frames(&h).as_str()), ("fx", "b"));
    assert_eq!(h.state.undo_len(), steps);
    assert!(texts(&mut h).contains("All frames of a clip are from one tileset."));
    click_cell(&mut h, 0);
    assert!(!texts(&mut h).contains("from one tileset"), "it is over with the next click");
    h.key(Key::Delete);
    h.key(Key::Delete);
    press(&mut h, WidgetId::ClipTileset(1));
    assert_eq!(tileset(&h), "town");
}

#[test]
fn a_cell_without_a_name_adds_nothing_and_says_why() {
    let dir = project("unnamed");
    let mut h = open_clips(&dir);
    click_cell(&mut h, 3);
    assert_eq!(frames(&h), "");
    assert!(texts(&mut h).contains("This has no name yet. Edit > Tilesets"));
}

/// The first in the list was always taken: the gate, wherever its post or its lamp
/// was clicked.
#[test]
fn of_pictures_that_overlap_a_click_takes_the_smallest_and_the_others_are_in_the_list() {
    let dir = project("overlap");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipTileset(1));
    click_cell(&mut h, 0);
    click_cell(&mut h, 1);
    click_cell(&mut h, 1);
    assert_eq!(frames(&h), "post lamp lamp", "a second click is a second frame");
    let said = texts(&mut h);
    assert!(said.contains("Click: lamp. [ + ] below also has gate."), "{said}");

    let choose = |h: &mut EditorHarness, n: usize| {
        press(h, WidgetId::ClipAddFrame);
        // It may open over the place that was clicked, which chooses nothing yet.
        assert_eq!(frames(h), "post lamp lamp");
        let r = h.state.kit().popup_rows()[n];
        let k = h.state.panels().unit() * h.state.ui_space().pt_to_logical();
        let (x, y) = ((r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k);
        h.click(x, y);
        h.frame();
    };
    choose(&mut h, 0);
    assert_eq!(frames(&h), "post lamp lamp gate");
    // With the keyboard: G goes to the gate.
    press(&mut h, WidgetId::ClipAddFrame);
    h.key(Key::End);
    h.type_text("g");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(frames(&h), "post lamp lamp gate gate");
}

/// A frame whose picture is gone was an empty box.
#[test]
fn a_frame_whose_picture_is_gone_stays_and_says_so() {
    let dir = with_clip("missing", "walk", "fx", "a long_gone_picture b");
    let mut h = open_clips(&dir);
    assert_eq!(frames(&h), "a long_gone_picture b");
    assert!(h.state.unsaved_labels().is_empty(), "looking at it changes nothing");
    assert!(texts(&mut h).lines().any(|l| l == "missing"), "in its place");
    assert!(said(&mut h).contains("Missing in fx: long_gone_picture. The game cannot play"));
    press(&mut h, WidgetId::ClipFrame(1));
    let said = texts(&mut h);
    assert!(said.contains("Frame 2 of 3: long_gone_picture is missing"), "{said}");
    let marks = |said: &str| said.lines().filter(|l| *l == "missing").count();
    assert_eq!(marks(&said), 2, "in the strip and in the preview");
    // Other changes do not take it along, and saving keeps it.
    press(&mut h, WidgetId::ClipLoop);
    press(&mut h, WidgetId::ClipSave);
    assert_eq!(on_disk(&dir, "walk").frames, ["a", "long_gone_picture", "b"]);
    press(&mut h, WidgetId::ClipDeleteFrame);
    assert_eq!(frames(&h), "a b");
    assert_eq!(marks(&texts(&mut h)), 0);
}

#[test]
fn a_clip_whose_tileset_is_gone_keeps_its_frames() {
    let dir = with_clip("no_tileset", "walk", "old", "a b");
    let mut h = open_clips(&dir);
    let text = said(&mut h);
    assert!(text.contains("This clip is made from old, and there is no such tileset."), "{text}");
    assert!(text.contains("Missing in old: a, b."), "{text}");
    press(&mut h, WidgetId::ClipTileset(0));
    assert_eq!(h.state.clip().content.tileset.as_deref(), Some("old"));
    assert_eq!(frames(&h), "a b");
}

#[test]
fn what_is_not_saved_in_a_tileset_cannot_be_a_frame_and_the_page_says_so() {
    let dir = project("unsaved");
    let mut h = harness_in(&dir);
    pick(&mut h, ToolbarAction::OpenTilesets);
    let r = h.state.ui_frame().rect_of(WidgetId::TilesetSheet).unwrap();
    let (x, y) = h.state.ui_space().to_logical(r.x + r.w * 0.9, r.y + r.h * 0.5);
    h.click(x, y);
    h.frame();
    h.type_text("d");
    h.key(Key::Enter);
    h.frame();
    pick(&mut h, ToolbarAction::OpenClipEditor);
    let text = said(&mut h);
    let news = "fx has changes that are not saved. Only saved pictures can be frames.";
    assert!(text.contains(news), "{text}");
    click_cell(&mut h, 3);
    assert_eq!(frames(&h), "");

    pick(&mut h, ToolbarAction::OpenTilesets);
    h.ctrl(Key::S);
    pick(&mut h, ToolbarAction::OpenClipEditor);
    assert!(!texts(&mut h).contains("not saved"));
    click_cell(&mut h, 3);
    assert_eq!(frames(&h), "d");
}

// ── The frames and the preview ───────────────────────────────────────────────

#[test]
fn the_buttons_move_copy_and_delete_the_marked_frame_and_undo_goes_back() {
    let dir = with_clip("buttons", "walk", "fx", "a b c");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipCopyFrame);
    assert_eq!(frames(&h), "a b c", "none is marked");
    press(&mut h, WidgetId::ClipFrame(0));
    let mut before = vec![frames(&h)];
    for (button, after) in [
        (WidgetId::ClipMoveRight, "b a c"),
        (WidgetId::ClipCopyFrame, "b a a c"),
        (WidgetId::ClipMoveRight, "b a c a"),
        (WidgetId::ClipDeleteFrame, "b a c"),
        (WidgetId::ClipMoveLeft, "b c a"),
    ] {
        press(&mut h, button);
        assert_eq!(frames(&h), after, "{button:?}");
        before.push(after.to_string());
    }
    assert_eq!(h.state.unsaved_labels(), ["walk clip"]);
    while let Some(then) = before.pop() {
        assert_eq!(frames(&h), then);
        h.ctrl(Key::Z);
    }
    assert!(h.state.unsaved_labels().is_empty(), "back to what is in the file");
    h.ctrl(Key::Y);
    assert_eq!(frames(&h), "b a c");
}

#[test]
fn more_frames_than_fit_in_a_row_go_on_under_it() {
    let dir = with_clip("rows", "walk", "fx", &"a b c ".repeat(10));
    let mut h = open_clips(&dir);
    let first = h.state.ui_frame().rect_of(WidgetId::ClipFrame(0)).unwrap();
    assert!(!is_shown(&h, WidgetId::ClipFrame(29)));
    let (x, y) = middle_of(&h, WidgetId::ClipFrame(0));
    for _ in 0..20 {
        h.wheel(x, y, -1.0);
    }
    let last = h.state.ui_frame().rect_of(WidgetId::ClipFrame(29)).expect("scrolled into sight");
    assert!(last.x < 1440.0 && first.w > 0.0);
    press(&mut h, WidgetId::ClipFrame(29));
    assert_eq!(h.state.clip().selected, Some(29));
    assert!(is_shown(&h, WidgetId::ClipAddFrame));
}

#[test]
fn space_plays_and_comma_and_full_stop_step() {
    let dir = with_clip("keys", "walk", "fx", "a b c");
    let mut h = open_clips(&dir);
    assert!(h.state.clip().is_playing() && h.state.is_moving());
    h.key(Key::Space);
    assert!(!h.state.clip().is_playing());
    assert!(!h.state.is_moving(), "and nothing is drawn while it stands still");
    press(&mut h, WidgetId::ClipFrame(0));
    h.key(Key::Period);
    assert_eq!(h.state.clip().selected, Some(1));
    h.key(Key::Comma);
    h.key(Key::Comma);
    assert_eq!(h.state.clip().selected, Some(2));
    press(&mut h, WidgetId::ClipStep);
    assert_eq!(h.state.clip().selected, Some(0));
    h.key(Key::Delete);
    assert_eq!(frames(&h), "b c");
    // After a click on a button, Space is still for the preview: it neither ticks
    // the box again nor presses the button.
    press(&mut h, WidgetId::ClipLoop);
    let looping = h.state.clip().content.looping;
    let playing = h.state.clip().is_playing();
    h.key(Key::Space);
    assert_eq!(h.state.clip().content.looping, looping);
    assert_ne!(h.state.clip().is_playing(), playing);
    // With Tab the keyboard goes there on purpose, and Space ticks it.
    h.key(Key::Tab);
    h.key(Key::Tab);
    let before = (h.state.clip().content.clone(), h.state.clip().is_playing());
    h.key(Key::Space);
    h.frame();
    assert_eq!(h.state.clip().is_playing(), before.1, "it was for the button");
}

/// While something is typed, the keys of the page are letters like any other.
#[test]
fn keys_that_are_typed_in_a_field_do_nothing_to_the_clip() {
    let dir = project("typing");
    let mut h = open_clips(&dir);
    for col in [0, 1, 2] {
        click_cell(&mut h, col);
    }
    press(&mut h, WidgetId::ClipFrame(1));
    for field in [
        WidgetId::ClipField(ClipField::Name),
        WidgetId::ClipField(ClipField::Speed),
        WidgetId::ClipFind,
    ] {
        press(&mut h, field);
        h.type_text("12");
        for key in [Key::Space, Key::Comma, Key::Period, Key::Delete, Key::Backspace] {
            h.key(key);
        }
        let clip = h.state.clip();
        assert_eq!(clip.content.frames.join(" "), "a b c", "{field:?}");
        assert_eq!((clip.selected, clip.is_playing()), (Some(1), false), "{field:?}");
        h.key(Key::Escape);
    }
    // The field is closed, so they are the page's again.
    press(&mut h, WidgetId::ClipFrame(1));
    h.key(Key::Delete);
    assert_eq!(frames(&h), "a c");
}

#[test]
fn the_speed_is_typed_or_changed_by_its_buttons_within_its_limits() {
    let dir = with_clip("speed", "walk", "fx", "a b c d");
    let mut h = open_clips(&dir);
    let fps = |h: &EditorHarness| h.state.clip().content.fps;
    press(&mut h, WidgetId::ClipFaster);
    assert_eq!(fps(&h), 9.0);
    press(&mut h, WidgetId::ClipSlower);
    press(&mut h, WidgetId::ClipSlower);
    assert_eq!(fps(&h), 7.0);
    for (typed, is) in [("8.3", 8.3), ("lots", 8.3), ("999", 60.0), ("0", 0.1), ("2,5", 2.5)] {
        enter(&mut h, ClipField::Speed, typed);
        assert_eq!(fps(&h), is, "{typed}");
    }
    press(&mut h, WidgetId::ClipSlower);
    press(&mut h, WidgetId::ClipSlower);
    press(&mut h, WidgetId::ClipSlower);
    assert_eq!(fps(&h), 1.0, "the button stops at 1");
    assert!(texts(&mut h).contains("4 seconds"));
    press(&mut h, WidgetId::ClipSave);
    assert_eq!(on_disk(&dir, "walk").fps, 1.0);
}

// ── Leaving, and playing ─────────────────────────────────────────────────────

/// Whatever is half done is still there afterwards, and nothing is saved by going.
/// `editor_pages.rs` tries the same on every page.
#[test]
fn leaving_the_page_keeps_the_clip_and_what_was_being_typed() {
    for way in ["Escape", "the Map tab", "another page"] {
        let dir = with_clip(&format!("leave_{}", way.len()), "walk", "fx", "a b");
        let mut h = open_clips(&dir);
        press(&mut h, WidgetId::ClipNew);
        click_cell(&mut h, 2);
        press(&mut h, WidgetId::ClipField(ClipField::Name));
        h.type_text("spin");
        match way {
            "Escape" => {
                h.key(Key::Enter);
                h.key(Key::Escape);
                h.key(Key::Escape);
            }
            "the Map tab" => common::click_page(&mut h, Page::Map),
            _ => pick(&mut h, ToolbarAction::OpenTilesets),
        }
        h.frame();
        assert_ne!(h.state.page(), PageId::Clips, "{way}");
        assert!(!matches!(h.state.mode(), EditorMode::Question(_)), "{way}: it asked");
        assert_eq!(h.state.unsaved_labels(), ["spin clip"], "{way}");
        assert_eq!(clips_on_disk(&dir), ["walk.ron"], "{way}: it was saved");
        pick(&mut h, ToolbarAction::OpenClipEditor);
        assert_eq!((frames(&h).as_str(), h.state.undo_len()), ("c", 2), "{way}");
        h.ctrl(Key::Z);
        assert_eq!(h.state.clip().content.name, "new_clip", "{way}");
    }
}

/// F5 plays clips as they are here: a changed one, a new one, and a number that is
/// still being typed. It saves none of them.
#[test]
fn f5_plays_unsaved_clips_and_does_not_save_them() {
    let dir = with_clip("f5", "walk", "fx", "a b");
    let mut h = open_clips(&dir);
    press(&mut h, WidgetId::ClipNew);
    click_cell(&mut h, 2);
    enter(&mut h, ClipField::Name, "spin");
    press(&mut h, WidgetId::ClipListRow(1));
    assert_eq!(h.state.clip().content.name, "walk");
    click_cell(&mut h, 2);
    press(&mut h, WidgetId::ClipField(ClipField::Speed));
    h.type_text("20");
    h.key(Key::F5);
    assert!(matches!(h.state.take_transition(), Some(Transition::ToPlay(_))));

    let unsaved = h.state.unsaved_files();
    let clip = |name: &str| -> ClipData {
        let path = dir.join(format!("assets/clips/{name}.ron"));
        ron::de::from_str(unsaved.text(&path.to_string_lossy()).expect(name)).unwrap()
    };
    assert_eq!((clip("walk").frames.join(" "), clip("walk").fps), ("a b c".to_string(), 20.0));
    assert_eq!(clip("spin").frames, ["c"]);
    assert_eq!(on_disk(&dir, "walk").frames, ["a", "b"]);
    assert_eq!(clips_on_disk(&dir), ["walk.ron"]);
    h.frame();
    assert_eq!((h.state.page(), frames(&h).as_str()), (PageId::Clips, "a b c"));
    assert_eq!(h.state.unsaved_labels(), ["walk clip", "spin clip"]);
}

/// A double click on its file, as with tilesets.
#[test]
fn a_clip_in_the_files_panel_opens_its_page() {
    let dir = with_clip("files", "jump", "fx", "a");
    write_clip(&dir, "walk", "fx", "b");
    let mut h = harness_in(&dir);
    let row = |h: &EditorHarness, name: &str| {
        let n = h.state.file_browser_files().iter().position(|f| f.contains(name));
        WidgetId::FileBrowserRow(n.unwrap())
    };
    for folder in ["assets", "clips"] {
        let id = row(&h, folder);
        press(&mut h, id);
    }
    let (x, y) = middle_of(&h, row(&h, "walk.ron"));
    h.click(x, y);
    h.click(x, y);
    h.frame();
    h.frame();
    assert_eq!(h.state.page(), PageId::Clips);
    assert_eq!(h.state.clip().content.name, "walk");
}
