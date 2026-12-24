// tests/common/clips.rs — a project with clips and tilesets, and hands for the page of
// the clips. For `editor_clips.rs` and `editor_clip_names.rs`.

use super::{click_menu_item, ensure_workspace_root_cwd, open_menu, press, EditorHarness};
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::clip_editor::ClipField;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::ui::{menu_entries, MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::EditorState;
use bristlebit_sim::clip_asset::ClipData;
use bristlebit_sim::math::Rect;
use std::path::{Path, PathBuf};

/// A project with two tilesets of four cells in a row: `fx`, where `a`, `b` and `c`
/// have names and the last cell has none, and `town`, where a gate covers two cells
/// that are a post and a lamp as well.
pub fn project(tag: &str) -> PathBuf {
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
pub fn with_clip(tag: &str, name: &str, tileset: &str, frames: &str) -> PathBuf {
    let dir = project(tag);
    write_clip(&dir, name, tileset, frames);
    dir
}
pub fn write_clip(dir: &Path, name: &str, tileset: &str, frames: &str) {
    std::fs::create_dir_all(dir.join("assets/clips")).unwrap();
    let frames: Vec<&str> = frames.split_whitespace().collect();
    let text = format!(
        r#"(name: "{name}", tileset: "{tileset}", frames: {frames:?}, fps: 8.0, looping: true)"#
    );
    std::fs::write(dir.join(format!("assets/clips/{name}.ron")), text).unwrap();
}
pub fn on_disk(dir: &Path, name: &str) -> ClipData {
    let text = std::fs::read_to_string(dir.join(format!("assets/clips/{name}.ron"))).unwrap();
    ron::de::from_str(&text).unwrap()
}
pub fn clips_on_disk(dir: &Path) -> Vec<String> {
    let files = std::fs::read_dir(dir.join("assets/clips")).unwrap().flatten();
    let mut names: Vec<String> =
        files.map(|f| f.file_name().to_string_lossy().into_owned()).collect();
    names.sort();
    names
}

pub fn harness_in(dir: &Path) -> EditorHarness {
    ensure_workspace_root_cwd();
    let mut state = EditorState::new(dir.join("level.level").to_str().unwrap());
    state.open_project_folder(dir.to_string_lossy().into_owned());
    let mut h = EditorHarness::with_state(state);
    // As big as the pictures: with room for all of the page.
    h.resize(1440, 900);
    h.frame();
    h
}
pub fn pick(h: &mut EditorHarness, action: ToolbarAction) {
    let has_it = |menu: &MenuKind| menu_entries(*menu).iter().any(|line| line.action == action);
    let menu = [MenuKind::File, MenuKind::Edit].into_iter().find(has_it).unwrap();
    open_menu(h, menu);
    click_menu_item(h, menu, |a| *a == action);
    h.frame();
}
pub fn open_clips(dir: &Path) -> EditorHarness {
    let mut h = harness_in(dir);
    pick(&mut h, ToolbarAction::OpenClipEditor);
    assert_eq!(h.state.page(), PageId::Clips);
    h
}

/// The middle of a cell of the sheet, in logical pixels.
pub fn cell(h: &EditorHarness, col: u32) -> (f32, f32) {
    let r = h.state.ui_frame().rect_of(WidgetId::ClipSheet).expect("the sheet is drawn");
    h.state.ui_space().to_logical(r.x + r.w * (col as f32 + 0.5) / 4.0, r.y + r.h * 0.5)
}
pub fn click_cell(h: &mut EditorHarness, col: u32) {
    let (x, y) = cell(h, col);
    h.click(x, y);
    h.frame();
}
pub fn enter(h: &mut EditorHarness, field: ClipField, text: &str) {
    press(h, WidgetId::ClipField(field));
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}
pub fn frames(h: &EditorHarness) -> String {
    h.state.clip().content.frames.join(" ")
}
pub fn is_shown(h: &EditorHarness, id: WidgetId) -> bool {
    h.state.ui_frame().rect_of(id).is_some()
}
/// Everything that is written on the screen now, as it stands in its lines.
pub fn texts(h: &mut EditorHarness) -> String {
    h.start_recording();
    h.frame();
    let text = |op: &DrawOp| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    };
    h.draw_ops().iter().filter_map(text).collect::<Vec<_>>().join("\n")
}
/// The same as one text, for what goes on over several lines.
pub fn said(h: &mut EditorHarness) -> String {
    texts(h).replace('\n', " ")
}
pub fn pictures(h: &EditorHarness) -> Vec<(Rect, Option<Rect>)> {
    let picture = |op: &DrawOp| match op {
        DrawOp::Texture { dest, src, .. } => Some((*dest, *src)),
        _ => None,
    };
    h.draw_ops().iter().filter_map(picture).collect()
}
