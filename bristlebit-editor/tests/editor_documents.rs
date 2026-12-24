// bristlebit-editor/tests/editor_documents.rs — step 1-15 (docs/roadmap.md):
// every open file is a document with its own undo, save and unsaved mark, and
// one place decides what happens on close, rename, replace and delete.
//
// Driven the way a person would, through `EditorHarness`. The questions from
// step 1-2 have their own tests, in editor_lost_work.rs.

mod common;

use std::path::{Path, PathBuf};

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit_editor::editor::clip_editor::ClipField;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::project_settings::ProjectField;
use bristlebit_editor::editor::ui::{MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::clip_asset::ClipData;
use bristlebit_sim::level::LevelData;
use bristlebit_sim::tileset::{TilesetData, TilesetRegion};
use common::{click_menu_item, open_menu, select_dock_tab, EditorHarness};

/// A project with two levels, two scripts, a tileset `fx` (pictures a, b, c),
/// a clip `torch` and a loose picture. `main.level` is open.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir().join(format!("bristlebit-docs-{}", std::process::id()));
    let dir = dir.join(tag);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tilesets")).unwrap();
    std::fs::create_dir_all(dir.join("assets/clips")).unwrap();
    ProjectData::new("Proj", GameplayLoop::RealTime).save(&dir.to_string_lossy()).unwrap();
    for name in ["main", "cave"] {
        let mut data = EditorState::new("").grid().to_level_data();
        data.name = name.to_string();
        data.save(&dir.join(format!("{name}.level")).to_string_lossy()).unwrap();
    }
    std::fs::write(dir.join("a.rhai"), "// script a\n").unwrap();
    std::fs::write(dir.join("b.rhai"), "// script b\n").unwrap();
    let picture = image::RgbaImage::from_pixel(64, 16, image::Rgba([90, 100, 200, 255]));
    picture.save(dir.join("assets/tilesets/fx.png")).unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([9, 9, 9, 255]))
        .save(dir.join("loose.png"))
        .unwrap();
    let named = |(col, name): (usize, &str)| TilesetRegion {
        name: name.to_string(),
        col: col as u32,
        row: 0,
        w: 1,
        h: 1,
    };
    let fx = TilesetData {
        name: "fx".into(),
        image: "fx.png".into(),
        cell_w: 16,
        cell_h: 16,
        margin: 0,
        spacing: 0,
        columns: 4,
        rows: 1,
        regions: ["a", "b", "c"].into_iter().enumerate().map(named).collect(),
    };
    std::fs::write(dir.join("assets/tilesets/fx.ron"), ron::to_string(&fx).unwrap()).unwrap();
    let torch = ClipData {
        name: "torch".into(),
        tileset: "fx".into(),
        frames: vec!["a".into(), "b".into()],
        fps: 8.0,
        looping: true,
    };
    std::fs::write(dir.join("assets/clips/torch.ron"), ron::to_string(&torch).unwrap()).unwrap();

    let state = EditorState::load(&dir.join("main.level").to_string_lossy()).unwrap();
    let mut h = EditorHarness::with_state(state);
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    (h, dir)
}

fn read(path: impl AsRef<Path>) -> String {
    std::fs::read_to_string(path).unwrap()
}

fn pick(h: &mut EditorHarness, menu: MenuKind, pred: impl Fn(&ToolbarAction) -> bool) {
    open_menu(h, menu);
    click_menu_item(h, menu, pred);
    h.frame();
}

fn click_widget(h: &mut EditorHarness, id: WidgetId) {
    let r = h.state.ui_frame().rect_of(id).unwrap_or_else(|| panic!("{id:?} was not drawn"));
    let (x, y) = h.state.ui_space().to_logical(r.x + r.w * 0.5, r.y + r.h * 0.5);
    h.click(x, y);
    h.frame();
}

/// The row of `name` in the Files panel, scrolled into view.
fn file_row(h: &mut EditorHarness, name: &str) -> WidgetId {
    // Two quick clicks on a tab would shrink its panel to the edge.
    if !h.state.panels().is_drawn(PanelId::FileBrowser) {
        select_dock_tab(h, PanelId::FileBrowser);
    }
    let row = h.state.file_browser_files().iter().position(|f| f.contains(name)).expect("listed");
    let panel = h.state.panels().get(PanelId::FileBrowser).rect;
    let (x, y) = (panel.x + 60.0, panel.y + panel.h / 2.0);
    for direction in [1.0, -1.0] {
        for _ in 0..20 {
            if h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(row)).is_some() {
                return WidgetId::FileBrowserRow(row);
            }
            h.wheel(x, y, direction);
        }
    }
    panic!("{name} never came into view");
}

fn click_file(h: &mut EditorHarness, name: &str) {
    let row = file_row(h, name);
    click_widget(h, row);
}

fn answer(h: &mut EditorHarness, text: &str) {
    for _ in 0..200 {
        h.key(Key::Backspace);
    }
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}

fn paint(h: &mut EditorHarness, x: i32, y: i32) {
    let (px, py) = common::canvas_pixel_for_grid(h, x, y);
    h.click(px, py);
}

fn tiles(h: &EditorHarness) -> usize {
    h.state.grid().tiles.len()
}

fn question(h: &EditorHarness) -> Option<(String, Vec<String>)> {
    match h.state.mode() {
        EditorMode::Question(q) => Some((q.title(), q.lines())),
        _ => None,
    }
}

fn close_window(h: &mut EditorHarness) -> bool {
    let closes = h.state.close_requested();
    h.frame();
    closes
}

/// File > Animation Clips..., with the project's `torch` in front.
fn open_torch(h: &mut EditorHarness) {
    pick(h, MenuKind::File, |a| matches!(a, ToolbarAction::OpenClipEditor));
    let torch = (0..6).find(|&i| h.state.ui_frame().rect_of(WidgetId::ClipListRow(i)).is_some());
    click_widget(h, WidgetId::ClipListRow(torch.expect("the list has a clip")));
}

fn click_sheet(h: &mut EditorHarness, sheet: WidgetId, column: f32, of: f32) {
    let r = h.state.ui_frame().rect_of(sheet).expect("the sheet is drawn");
    let at = h.state.ui_space().to_logical(r.x + r.w * (column + 0.5) / of, r.y + r.h * 0.5);
    h.click(at.0, at.1);
    h.frame();
}

fn click_setting(h: &mut EditorHarness, field: ProjectField) {
    click_widget(h, WidgetId::ProjectSettingsRow(field));
}

// ── Each kind ────────────────────────────────────────────────────────────────

/// One change to every kind of document. Each has its own mark, and undoing the
/// change takes the mark away again.
#[test]
fn every_kind_of_document_has_its_own_mark_and_its_own_undo() {
    let (mut h, _dir) = project("each");
    assert!(h.state.unsaved_labels().is_empty());

    paint(&mut h, 5, 5);
    assert_eq!(h.state.unsaved_labels(), ["main"]);

    click_file(&mut h, "a.rhai");
    h.type_text("x");
    assert_eq!(h.state.unsaved_labels(), ["main", "a.rhai"]);
    h.ctrl(Key::Z);
    assert_eq!(h.state.unsaved_labels(), ["main"], "undone, so there is nothing to save");
    h.ctrl(Key::Y);
    h.key(Key::Escape);

    open_torch(&mut h);
    click_widget(&mut h, WidgetId::ClipLoop);
    assert_eq!(h.state.unsaved_labels(), ["main", "a.rhai", "torch clip"]);
    h.ctrl(Key::Z);
    assert_eq!(h.state.unsaved_labels(), ["main", "a.rhai"]);
    h.ctrl(Key::Y);
    h.key(Key::Escape);

    click_widget(&mut h, WidgetId::PaletteNewBtn);
    assert!(h.state.unsaved_labels().contains(&"tile palette".to_string()));
    h.ctrl(Key::Z);
    assert!(!h.state.unsaved_labels().contains(&"tile palette".to_string()));
    h.ctrl(Key::Y);

    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::ProjectSettings));
    click_setting(&mut h, ProjectField::GameplayLoop);
    let all = ["main", "a.rhai", "torch clip", "tile palette", "project settings"];
    assert_eq!(h.state.unsaved_labels(), all);
    h.ctrl(Key::Z);
    assert_eq!(h.state.unsaved_labels(), all[..4]);
    h.key(Key::Escape);

    // None of it touched the map's own undo: one step, the painted tile.
    let (x, y) = common::canvas_pixel_for_grid(&h, 8, 8);
    h.click(x, y);
    assert_eq!(h.state.undo_len(), 2);
}

#[test]
fn save_saves_the_screen_one_is_on_and_save_all_the_rest() {
    let (mut h, dir) = project("save_all");
    paint(&mut h, 5, 5);
    click_file(&mut h, "a.rhai");
    h.type_text("// new ");
    h.key(Key::Escape);
    click_file(&mut h, "cave.level");
    paint(&mut h, 6, 6);
    open_torch(&mut h);
    click_widget(&mut h, WidgetId::ClipLoop);
    h.ctrl(Key::S);
    assert_eq!(h.state.unsaved_labels(), ["main", "cave", "a.rhai"], "only the clip was saved");
    let clip: ClipData = ron::from_str(&read(dir.join("assets/clips/torch.ron"))).unwrap();
    assert!(!clip.looping);
    h.key(Key::Escape);
    h.ctrl(Key::S);
    assert_eq!(h.state.unsaved_labels(), ["main", "a.rhai"], "only the level in front");

    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::SaveAll));
    assert!(h.state.unsaved_labels().is_empty());
    assert!(read(dir.join("a.rhai")).contains("// new"));
    let main = LevelData::load(&dir.join("main.level").to_string_lossy()).unwrap();
    assert_eq!(main.all_tiles().len(), 1, "also the level that is not in front");
}

#[test]
fn levels_stay_open_with_their_changes_their_undo_and_their_view() {
    let (mut h, _dir) = project("levels");
    paint(&mut h, 5, 5);
    paint(&mut h, 6, 5);
    click_file(&mut h, "cave.level");
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("cave", 0));
    paint(&mut h, 7, 7);
    assert_eq!(h.state.undo_len(), 1, "the cave's own");

    click_file(&mut h, "main.level");
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("main", 2));
    h.ctrl(Key::Z);
    h.ctrl(Key::Z);
    assert_eq!(tiles(&h), 0);
    assert_eq!(h.state.unsaved_labels(), ["cave"], "main is as its file has it again");
    click_file(&mut h, "cave.level");
    assert_eq!(tiles(&h), 1);
}

#[test]
fn undoing_past_a_save_is_a_change_again() {
    let (mut h, _dir) = project("past_save");
    paint(&mut h, 5, 5);
    h.ctrl(Key::S);
    assert!(!h.state.unsaved());
    h.ctrl(Key::Z);
    assert!(h.state.unsaved(), "the file has a tile that the map has not");
    h.ctrl(Key::Y);
    assert!(!h.state.unsaved());
}

#[test]
fn files_with_changes_have_a_star_in_the_files_panel() {
    let (mut h, _dir) = project("stars");
    assert!(h.state.starred_files().is_empty());
    paint(&mut h, 5, 5);
    click_file(&mut h, "b.rhai");
    h.type_text("x");
    h.key(Key::Escape);
    assert_eq!(h.state.starred_files(), ["main.level", "b.rhai"]);
    h.ctrl(Key::S);
    assert_eq!(h.state.starred_files(), ["b.rhai"]);
}

// ── Found while planning this step ───────────────────────────────────────────

/// R196: closing the clip editor, or the window with it open, threw the clip's
/// changes away without a word.
#[test]
fn r196_a_clip_with_changes_is_kept_and_asked_about() {
    let (mut h, dir) = project("r196_clip");
    open_torch(&mut h);
    click_sheet(&mut h, WidgetId::ClipSheet, 2.0, 4.0);
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    assert!(!close_window(&mut h), "the clip has changes");
    assert_eq!(question(&h).unwrap().0, "Save before closing?");
    h.key(Key::Escape);

    // It is still there, also after looking at a new one.
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::OpenClipEditor));
    assert!(h.state.ui_frame().rect_of(WidgetId::ClipFrame(2)).is_some(), "with its new frame");
    click_widget(&mut h, WidgetId::ClipNew);
    assert!(h.state.ui_frame().rect_of(WidgetId::ClipFrame(0)).is_none(), "an empty clip");
    click_widget(&mut h, WidgetId::ClipListRow(0));
    assert!(h.state.ui_frame().rect_of(WidgetId::ClipFrame(2)).is_some());

    close_window(&mut h);
    h.key(Key::Enter);
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    let clip: ClipData = ron::from_str(&read(dir.join("assets/clips/torch.ron"))).unwrap();
    assert_eq!(clip.frames, ["a", "b", "c"]);
}

/// R196, the other half: names given to a sheet's pictures were lost by Escape.
#[test]
fn r196_an_import_with_names_asks_before_it_is_dropped() {
    let (mut h, dir) = project("r196_import");
    let ron = dir.join("assets/tilesets/loose.ron");
    let begin = |h: &mut EditorHarness| {
        h.state.begin_tileset_import(&dir.join("loose.png")).unwrap();
        h.frame();
    };
    begin(&mut h);
    h.key(Key::Escape);
    assert!(question(&h).is_none(), "nothing was named, so nothing is lost");
    begin(&mut h);
    click_sheet(&mut h, WidgetId::ImporterSheet, 0.0, 2.0);
    h.type_text("rock");
    // Leaving the page drops nothing, and the menu leads back to it.
    h.key(Key::Escape);
    assert!(question(&h).is_none() && matches!(h.state.mode(), EditorMode::Paint(_)));
    assert_eq!(h.state.unsaved_labels(), ["loose tileset"]);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::ImportTileset));
    assert!(matches!(h.state.mode(), EditorMode::TilesetImport));

    click_widget(&mut h, WidgetId::ImporterCancel);
    assert!(question(&h).is_some());
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::TilesetImport), "Cancel goes back to it");
    assert_eq!(h.state.unsaved_labels(), ["loose tileset"]);

    click_widget(&mut h, WidgetId::ImporterCancel);
    h.key(Key::Tab); // Do not save
    h.key(Key::Enter);
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
    assert!(!ron.exists());

    begin(&mut h);
    click_sheet(&mut h, WidgetId::ImporterSheet, 0.0, 2.0);
    h.type_text("rock");
    assert!(!close_window(&mut h), "closing the window asks too");
    h.key(Key::Enter);
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    assert!(read(ron).contains("rock"));
}

/// R197: a change to the palette marked the level as changed, and went in the
/// level's undo.
#[test]
fn r197_the_palette_and_the_map_do_not_share_undo_or_mark() {
    let (mut h, _dir) = project("r197");
    paint(&mut h, 5, 5);
    h.ctrl(Key::S);
    let count = h.state.palette_tile_count();
    click_widget(&mut h, WidgetId::PaletteNewBtn);
    assert!(!h.state.unsaved(), "the level has not changed");
    assert_eq!(h.state.unsaved_labels(), ["tile palette"]);

    // Used last: the palette. Then nothing is left there, so the map.
    h.ctrl(Key::Z);
    assert_eq!((h.state.palette_tile_count(), tiles(&h)), (count, 1));
    h.ctrl(Key::Z);
    assert_eq!((h.state.palette_tile_count(), tiles(&h)), (count, 0));

    // Used last: the map.
    click_widget(&mut h, WidgetId::PaletteNewBtn);
    paint(&mut h, 9, 9);
    h.ctrl(Key::Z);
    assert_eq!((h.state.palette_tile_count(), tiles(&h)), (count + 1, 0));
}

/// R198: the collision layers could not be undone.
#[test]
fn r198_changing_the_collision_layers_can_be_undone() {
    let (mut h, _dir) = project("r198");
    let before = h.state.grid().collision_layers.clone();
    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::CollisionLayers));
    answer(&mut h, "solid, enemy");
    assert_eq!(h.state.grid().collision_layers, ["solid", "enemy"]);
    assert!(h.state.unsaved());
    h.ctrl(Key::Z);
    assert_eq!(h.state.grid().collision_layers, before);
    assert!(!h.state.unsaved());
}

/// Right-click > Delete on a file, up to the question.
fn ask_to_delete(h: &mut EditorHarness, name: &str) {
    let row = file_row(h, name);
    let r = h.state.ui_frame().rect_of(row).unwrap();
    h.right_click(r.x + 2.0, r.y + 2.0);
    let items = h.state.context_menu().expect("a menu").items.len();
    click_widget(h, WidgetId::ContextMenuRow(items - 1));
    h.frame();
}

/// R199: deleting an open file said nothing of its changes, and a delete that
/// failed said nothing at all.
#[test]
fn r199_deleting_an_open_file_says_so_and_loses_no_changes() {
    let (mut h, dir) = project("r199");
    click_file(&mut h, "a.rhai");
    h.type_text("// mine ");
    h.key(Key::Escape);
    ask_to_delete(&mut h, "a.rhai");
    let (title, lines) = question(&h).expect("it asks");
    assert_eq!(title, "Delete a.rhai?");
    assert!(lines.iter().any(|l| l.contains("not saved")), "{lines:?}");
    h.key(Key::Enter); // Keep
    assert!(dir.join("a.rhai").exists());

    ask_to_delete(&mut h, "a.rhai");
    h.key(Key::Tab);
    h.key(Key::Enter);
    assert!(!dir.join("a.rhai").exists());
    assert_eq!(h.state.unsaved_labels(), ["a.rhai"], "the changes are still open");
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::SaveAll));
    assert!(read(dir.join("a.rhai")).contains("// mine"), "and saving brings the file back");

    // One without changes goes with its file.
    click_file(&mut h, "b.rhai");
    h.key(Key::Escape);
    ask_to_delete(&mut h, "b.rhai");
    assert!(!question(&h).unwrap().1.iter().any(|l| l.contains("not saved")));
    h.key(Key::Tab);
    h.key(Key::Enter);
    assert!(h.state.unsaved_labels().is_empty());

    // The level on the screen cannot go: it is only not saved any more.
    ask_to_delete(&mut h, "main.level");
    h.key(Key::Tab);
    h.key(Key::Enter);
    assert_eq!(h.state.grid().name, "main");
    assert_eq!(h.state.unsaved_labels(), ["main"]);
}

#[test]
fn r199_a_delete_that_fails_says_why() {
    let (mut h, dir) = project("r199_fails");
    ask_to_delete(&mut h, "b.rhai");
    std::fs::remove_file(dir.join("b.rhai")).unwrap(); // gone before the answer
    h.key(Key::Tab);
    h.key(Key::Enter);
    let said = h.state.console_log().iter().any(|l| l.text.contains("Could not delete b.rhai"));
    assert!(said, "{:?}", h.state.console_log());
}

/// R200: a clip saved under the name of another one replaced it without asking.
#[test]
fn r200_a_clip_never_takes_another_ones_name_without_asking() {
    let (mut h, dir) = project("r200_clip");
    let torch = dir.join("assets/clips/torch.ron");
    let before = read(&torch);
    let new_torch = |h: &mut EditorHarness| {
        pick(h, MenuKind::File, |a| matches!(a, ToolbarAction::OpenClipEditor));
        click_widget(h, WidgetId::ClipNew);
        click_sheet(h, WidgetId::ClipSheet, 2.0, 4.0);
        click_widget(h, WidgetId::ClipField(ClipField::Name));
        answer(h, "torch");
        click_widget(h, WidgetId::ClipSave);
    };
    new_torch(&mut h);
    assert_eq!(question(&h).expect("it asks").0, "That name is taken");
    assert_eq!(read(&torch), before);
    h.key(Key::Enter); // Use torch_2
    assert!(dir.join("assets/clips/torch_2.ron").exists());
    assert_eq!(read(&torch), before);
    assert!(h.state.unsaved_labels().is_empty());

    h.key(Key::Escape);
    new_torch(&mut h);
    click_widget(&mut h, WidgetId::QuestionButton(2)); // Replace
    let clip: ClipData = ron::from_str(&read(&torch)).unwrap();
    assert_eq!(clip.frames, ["c"]);
}

/// R200, the same for an import.
#[test]
fn r200_an_import_never_takes_another_tilesets_name_without_asking() {
    use bristlebit_editor::editor::importer::ImportField;
    let (mut h, dir) = project("r200_tileset");
    let (ron, sheet) = (dir.join("assets/tilesets/fx.ron"), dir.join("assets/tilesets/fx.png"));
    let before = (read(&ron), std::fs::read(&sheet).unwrap());
    h.state.begin_tileset_import(&dir.join("loose.png")).unwrap();
    h.frame();
    click_widget(&mut h, WidgetId::ImporterField(ImportField::Name));
    for _ in 0..8 {
        h.key(Key::Backspace);
    }
    h.type_text("fx");
    click_widget(&mut h, WidgetId::ImporterImport);
    assert_eq!(question(&h).expect("it asks").0, "That name is taken");
    assert_eq!((read(&ron), std::fs::read(&sheet).unwrap()), before);
    h.key(Key::Enter);
    assert!(dir.join("assets/tilesets/fx_2.ron").exists());
    assert_eq!((read(&ron), std::fs::read(&sheet).unwrap()), before);
}

// ── Files another program changed ────────────────────────────────────────────

#[test]
fn a_file_changed_outside_is_read_again_when_nothing_here_is_lost() {
    let (mut h, dir) = project("outside_clean");
    click_file(&mut h, "a.rhai");
    h.key(Key::Escape);
    std::fs::write(dir.join("a.rhai"), "// from elsewhere\n").unwrap();
    click_file(&mut h, "a.rhai");
    assert_eq!(h.state.script_buffer(), ["// from elsewhere"]);
    // Saving something untouched must not put the old text back either.
    std::fs::write(dir.join("a.rhai"), "// once more\n").unwrap();
    h.ctrl(Key::S);
    assert_eq!(read(dir.join("a.rhai")), "// once more\n");
    assert_eq!(h.state.script_buffer(), ["// once more"]);
}

#[test]
fn a_file_changed_outside_is_never_written_over_without_asking() {
    let (mut h, dir) = project("outside_asks");
    let file = dir.join("a.rhai");
    let edit = |h: &mut EditorHarness| {
        click_file(h, "a.rhai");
        h.type_text("// mine ");
        std::fs::write(&file, "// theirs\n").unwrap();
        h.ctrl(Key::S);
        assert_eq!(question(h).expect("it asks").0, "Changed by another program");
        assert_eq!(read(&file), "// theirs\n");
    };
    edit(&mut h);
    h.key(Key::Enter); // Cancel
    assert_eq!(read(&file), "// theirs\n");
    assert!(h.state.script_unsaved());

    h.ctrl(Key::S);
    click_widget(&mut h, WidgetId::QuestionButton(1)); // Keep mine
    assert!(read(&file).contains("// mine"));
    assert!(!h.state.script_unsaved());
    h.key(Key::Escape);

    edit(&mut h);
    click_widget(&mut h, WidgetId::QuestionButton(2)); // Take theirs
    assert_eq!(h.state.script_buffer(), ["// theirs"]);
    assert!(!h.state.script_unsaved());
}

/// The question comes in the middle of saving everything to close the window.
/// The window closes only when every file has been dealt with.
#[test]
fn closing_goes_on_after_the_question_in_between() {
    let (mut h, dir) = project("outside_closing");
    paint(&mut h, 5, 5);
    click_file(&mut h, "a.rhai");
    h.type_text("// mine ");
    std::fs::write(dir.join("a.rhai"), "// theirs\n").unwrap();
    let close_and_save = |h: &mut EditorHarness| {
        close_window(h);
        h.key(Key::Enter);
        assert_eq!(question(h).expect("asks about the script").0, "Changed by another program");
        assert!(h.state.take_transition().is_none(), "not closed yet");
    };
    close_and_save(&mut h);
    h.key(Key::Escape);
    assert!(h.state.take_transition().is_none(), "cancelled, so it stays open");
    assert_eq!(h.state.unsaved_labels(), ["a.rhai"], "the level was saved before the question");

    close_and_save(&mut h);
    click_widget(&mut h, WidgetId::QuestionButton(1));
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    assert!(read(dir.join("a.rhai")).contains("// mine"));
}

/// A level that was never saved has no right to a file that has turned up.
#[test]
fn a_new_level_does_not_write_over_a_file_that_was_already_there() {
    let (_, dir) = project("already_there");
    let path = dir.join("cave.level");
    let before = read(&path);
    let mut h = EditorHarness::with_state(EditorState::new(&path.to_string_lossy()));
    paint(&mut h, 5, 5);
    h.ctrl(Key::S);
    assert_eq!(question(&h).expect("it asks").0, "That name is taken");
    h.key(Key::Enter);
    assert_eq!(read(&path), before);
}

// ── Rename, replace, export, play ────────────────────────────────────────────

#[test]
fn replacing_a_level_that_is_open_says_so_and_closes_it() {
    let (mut h, dir) = project("replace_open");
    click_file(&mut h, "cave.level");
    paint(&mut h, 5, 5);
    click_file(&mut h, "main.level");
    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::RenameLevel));
    answer(&mut h, "cave");
    let (_, lines) = question(&h).expect("the name is taken");
    assert!(lines.iter().any(|l| l.contains("not saved")), "{lines:?}");
    h.key(Key::Escape);
    assert_eq!(h.state.unsaved_labels(), ["cave"], "cancelling changes nothing");

    pick(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::RenameLevel));
    answer(&mut h, "cave");
    click_widget(&mut h, WidgetId::QuestionButton(2)); // Replace
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("cave", 0), "main, renamed");
    h.ctrl(Key::S);
    assert!(h.state.unsaved_labels().is_empty(), "the old cave is not open any more");
    assert!(!dir.join("main.level").exists());
}

#[test]
fn a_new_level_leaves_the_open_one_as_it_is() {
    let (mut h, dir) = project("new_level");
    let before = read(dir.join("main.level"));
    paint(&mut h, 5, 5);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::NewLevel));
    answer(&mut h, "grotto");
    assert_eq!((h.state.grid().name.as_str(), tiles(&h)), ("grotto", 0));
    assert_eq!(h.state.unsaved_labels(), ["main"]);
    assert_eq!(read(dir.join("main.level")), before, "it used to be saved without asking");
}

/// The game is copied from the files.
#[test]
fn exporting_asks_about_unsaved_files_first() {
    let (mut h, _dir) = project("export");
    click_file(&mut h, "a.rhai");
    h.type_text("x");
    h.key(Key::Escape);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::Export));
    assert_eq!(question(&h).expect("it asks").0, "Save before exporting?");
    h.key(Key::Escape);
}

/// F5 plays what is open as it is here, and saves none of it.
#[test]
fn f5_takes_every_unsaved_file_along() {
    let (mut h, dir) = project("f5");
    let path = |name: &str| dir.join(name).to_string_lossy().into_owned();
    click_file(&mut h, "a.rhai");
    h.type_text("// mine ");
    h.key(Key::Escape);
    click_file(&mut h, "b.rhai");
    h.key(Key::Escape);
    std::fs::write(dir.join("b.rhai"), "// from elsewhere\n").unwrap();
    click_file(&mut h, "cave.level");
    paint(&mut h, 5, 5);
    click_file(&mut h, "main.level");
    paint(&mut h, 6, 6);
    open_torch(&mut h);
    click_widget(&mut h, WidgetId::ClipLoop);
    h.key(Key::Escape);
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::ProjectSettings));
    click_setting(&mut h, ProjectField::GameplayLoop);
    h.key(Key::Escape);

    h.key(Key::F5);
    let Some(Transition::ToPlay(level)) = h.state.take_transition() else { panic!("no game") };
    assert_eq!((level.name.as_str(), level.all_tiles().len()), ("main", 1));
    let unsaved = h.state.unsaved_files();
    assert!(unsaved.text(&path("a.rhai")).unwrap().contains("// mine"));
    assert!(unsaved.text(&path("b.rhai")).is_none(), "read from the disk, where it is newer");
    let cave = LevelData::from_ron("", unsaved.text(&path("cave.level")).unwrap()).unwrap();
    assert_eq!(cave.all_tiles().len(), 1);
    assert!(unsaved.text(&path("main.level")).is_none(), "that one went with the transition");
    let settings = ProjectData::from_ron(unsaved.text(&path("project.ron")).unwrap()).unwrap();
    assert_eq!(settings.gameplay_loop, GameplayLoop::TurnBased);
    let clip = unsaved.text(&path("assets/clips/torch.ron")).unwrap();
    assert!(!ron::from_str::<ClipData>(clip).unwrap().looping);

    assert_eq!(h.state.unsaved_labels().len(), 5, "and all of it is still not saved");
    assert!(!read(dir.join("a.rhai")).contains("mine"));
}

/// Without changes here, F5 plays the level as its file has it now.
#[test]
fn f5_plays_a_level_that_another_program_changed() {
    let (mut h, dir) = project("f5_outside");
    let path = dir.join("main.level").to_string_lossy().into_owned();
    let mut theirs = LevelData::load(&path).unwrap();
    theirs.name = "theirs".into();
    theirs.save(&path).unwrap();
    h.key(Key::F5);
    let Some(Transition::ToPlay(level)) = h.state.take_transition() else { panic!("no game") };
    assert_eq!(level.name, "theirs");
    assert_eq!(h.state.grid().name, "theirs", "and it is what the editor shows");
}

// ── Found in the close-out ───────────────────────────────────────────────────

/// R204: Save As with the level's own name wrote over what another program had
/// put in the file.
#[test]
fn r204_save_as_with_its_own_name_asks_like_save_does() {
    let (mut h, dir) = project("r204");
    let path = dir.join("main.level");
    paint(&mut h, 5, 5);
    let theirs = read(&path).replace("main", "theirs");
    std::fs::write(&path, &theirs).unwrap();
    pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::SaveAs));
    answer(&mut h, &path.to_string_lossy());
    assert_eq!(question(&h).expect("it asks").0, "Changed by another program");
    assert_eq!(read(&path), theirs);
    click_widget(&mut h, WidgetId::QuestionButton(1)); // Keep mine
    assert!(!h.state.unsaved());
    assert_ne!(read(&path), theirs);
}

/// R205: a picture from elsewhere that has the name of a tileset took the place
/// of that tileset's own picture.
#[test]
fn r205_another_picture_never_replaces_a_tilesets_own_without_asking() {
    let (mut h, dir) = project("r205");
    let sheet = dir.join("assets/tilesets/fx.png");
    let before = std::fs::read(&sheet).unwrap();
    std::fs::copy(dir.join("loose.png"), dir.join("fx.png")).unwrap();
    h.state.begin_tileset_import(&dir.join("fx.png")).unwrap();
    h.frame();
    click_widget(&mut h, WidgetId::ImporterImport);
    assert_eq!(question(&h).expect("it asks").0, "That name is taken");
    assert_eq!(std::fs::read(&sheet).unwrap(), before);
    h.key(Key::Escape);
    h.key(Key::Escape);

    // The same picture again is only cut up anew.
    std::fs::copy(&sheet, dir.join("fx.png")).unwrap();
    h.state.begin_tileset_import(&dir.join("fx.png")).unwrap();
    h.frame();
    click_widget(&mut h, WidgetId::ImporterImport);
    assert!(question(&h).is_none());
    assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
}
