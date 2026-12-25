// tests/editor_tilesets.rs — the page of the tilesets (step 1-17), headless: real
// PNG sheets in a project of their own, opened after the OS file picker. Cells are
// named by clicking the sheet and typing, a tileset is saved with a copy of its
// sheet, and a picture that is used is not renamed or deleted without asking.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::mouse::MouseButton;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::tileset_doc::TilesetField;
use bristlebit_editor::editor::ui::{MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::level::old::TileRecord;
use bristlebit_sim::math::Rect;
use bristlebit_sim::tileset::{SpriteRef, TilesetData};
use common::{canvas_pixel_for_grid, ensure_workspace_root_cwd, press, EditorHarness};
use std::path::{Path, PathBuf};

fn picture(path: &Path, w: u32, h: u32, shade: u8) {
    let paint =
        |x: u32, y: u32| image::Rgba([(x / 16 * 40) as u8, (y / 16 * 40) as u8, shade, 255]);
    image::RgbaImage::from_fn(w, h, paint).save(path).unwrap();
}

/// A project with a loose 64×32 picture, `sheet.png`: 4 by 2 cells.
fn project(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("tilesets_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tilesets")).unwrap();
    std::fs::create_dir_all(dir.join("assets/clips")).unwrap();
    std::fs::create_dir_all(dir.join("scripts")).unwrap();
    picture(&dir.join("sheet.png"), 64, 32, 10);
    dir
}

/// The same with a tileset `town` that is used in every way there is.
fn town(tag: &str) -> PathBuf {
    let dir = project(tag);
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    picture(&dir.join("assets/tilesets/town.png"), 64, 32, 99);
    write(
        "assets/tilesets/town.ron",
        r#"(name: "town", image: "town.png", cell_w: 16, cell_h: 16, columns: 4, rows: 2,
            regions: [(name: "wall", col: 0, row: 0), (name: "door", col: 1, row: 0),
                      (name: "roof", col: 2, row: 0, w: 2, h: 2)])"#,
    );
    write(
        "assets/clips/open.ron",
        r#"(name: "open", tileset: "town", frames: ["wall", "door"], fps: 4.0)"#,
    );
    write(
        "scripts/a.rhai",
        "fn on_start(id, ctx) {\n    ctx.set_sprite(id, \"town\", \"wall\");\n}\n",
    );
    for (name, count) in [("main", 3), ("cellar", 1)] {
        let mut grid = LevelGrid::new(20, 12);
        grid.name = name.into();
        for x in 0..count {
            let mut tile =
                TileRecord::new(x + 2, 3, 1, 'w', Color::White, Color::Reset, false, false, "");
            tile.sprite = Some(SpriteRef::new("town", "wall"));
            grid.place(x + 2, 3, 1, tile);
        }
        let path = dir.join(format!("{name}.level")).to_string_lossy().into_owned();
        grid.to_level_data().save(&path).unwrap();
    }
    dir
}

fn harness_in(dir: &Path) -> EditorHarness {
    ensure_workspace_root_cwd();
    let level = dir.join("main.level");
    let path = level.to_str().unwrap();
    let mut state =
        if level.exists() { EditorState::load(path).unwrap() } else { EditorState::new(path) };
    state.open_project_folder(dir.to_string_lossy().into_owned());
    let mut h = EditorHarness::with_state(state);
    // As big as the pictures: with room for all of the page.
    h.resize(1440, 900);
    h.frame();
    h
}
fn open_town(dir: &Path) -> EditorHarness {
    let mut h = harness_in(dir);
    common::open_menu(&mut h, MenuKind::Edit);
    common::click_menu_item(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenTilesets));
    h.frame();
    assert_eq!(h.state.tileset().unwrap().content.name, "town");
    h
}

/// The middle of a cell, in logical pixels.
fn cell(h: &EditorHarness, col: u32, row: u32) -> (f32, f32) {
    let r = h.state.ui_frame().rect_of(WidgetId::TilesetSheet).expect("the sheet is drawn");
    let (across, down) = h.state.tileset().unwrap().grid();
    let x = r.x + r.w * (col as f32 + 0.5) / across as f32;
    let y = r.y + r.h * (row as f32 + 0.5) / down as f32;
    h.state.ui_space().to_logical(x, y)
}
fn click(h: &mut EditorHarness, col: u32, row: u32) {
    let (x, y) = cell(h, col, row);
    h.click(x, y);
    h.frame();
}
fn enter(h: &mut EditorHarness, field: TilesetField, text: &str) {
    press(h, WidgetId::TilesetField(field));
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}
fn name_cell(h: &mut EditorHarness, col: u32, row: u32, name: &str) {
    click(h, col, row);
    // The field has the keyboard already.
    h.type_text(name);
    h.key(Key::Enter);
    h.frame();
}
fn names(h: &EditorHarness) -> Vec<String> {
    let doc = h.state.tileset().unwrap();
    doc.content.pictures.iter().map(|p| p.name.clone()).collect()
}
fn picked(h: &EditorHarness) -> Option<String> {
    let doc = h.state.tileset().unwrap();
    doc.picked_at().map(|n| doc.content.pictures[n].name.clone())
}
fn on_disk(dir: &Path, name: &str) -> TilesetData {
    let text = std::fs::read_to_string(dir.join(format!("assets/tilesets/{name}.ron"))).unwrap();
    ron::de::from_str(&text).unwrap()
}
fn question(h: &EditorHarness) -> Option<(String, Vec<String>)> {
    match h.state.mode() {
        EditorMode::Question(q) => Some((q.title(), q.lines())),
        _ => None,
    }
}

// ── Importing ────────────────────────────────────────────────────────────────

#[test]
fn importing_copies_the_sheet_and_only_asks_the_palette_when_told_to() {
    let dir = project("import");
    let mut h = harness_in(&dir);
    let before = h.state.palette_tile_count();
    h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
    h.frame();
    assert_eq!(h.state.page(), PageId::Tilesets);
    name_cell(&mut h, 0, 0, "wall");
    name_cell(&mut h, 1, 0, "grass");
    // Several cells at once.
    let (a, b) = (cell(&h, 2, 0), cell(&h, 3, 1));
    h.drag(a, b);
    h.frame();
    h.type_text("tree");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(names(&h), ["wall", "grass", "tree"]);
    assert_eq!(h.state.undo_len(), 3, "each name is a step");
    assert!(!dir.join("assets/tilesets/sheet.ron").exists(), "nothing is saved yet");

    press(&mut h, WidgetId::TilesetSave);
    let data = on_disk(&dir, "sheet");
    assert_eq!((data.cell_w, data.cell_h, data.columns, data.rows), (16, 16, 4, 2));
    assert_eq!(data.region_rect("grass"), Some(Rect::new(16.0, 0.0, 16.0, 16.0)));
    assert_eq!(data.region_rect("tree"), Some(Rect::new(32.0, 0.0, 32.0, 32.0)));
    assert!(dir.join("assets/tilesets/sheet.png").exists(), "the sheet is in the project");
    assert_eq!(h.state.page(), PageId::Tilesets, "the page stays");
    assert_eq!(h.state.palette_tile_count(), before);

    // One, and then all of them, each only once.
    press(&mut h, WidgetId::PictureRow(1));
    assert_eq!(picked(&h).as_deref(), Some("grass"));
    press(&mut h, WidgetId::TilesetAdd);
    assert_eq!(h.state.palette_tile_count(), before + 1);
    assert_eq!(h.state.palette_tile(before).sprite, Some(SpriteRef::new("sheet", "grass")));
    press(&mut h, WidgetId::PicturesAddAll);
    press(&mut h, WidgetId::PicturesAddAll);
    assert_eq!(h.state.palette_tile_count(), before + 3);
}

#[test]
fn a_picture_of_the_palette_is_painted_and_saved_as_a_reference() {
    let dir = town("paint");
    let mut h = open_town(&dir);
    press(&mut h, WidgetId::PictureRow(2));
    press(&mut h, WidgetId::TilesetAdd);
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Map);
    press(&mut h, WidgetId::PaletteSearchBar);
    h.type_text("roof");
    h.key(Key::Enter);
    h.frame();
    press(&mut h, WidgetId::PaletteRow(0));
    let (x, y) = canvas_pixel_for_grid(&h, 9, 5);
    h.click(x, y);
    let placed = h.state.grid().get(9, 5, 1).cloned().expect("painted");
    assert_eq!(placed.sprite, Some(SpriteRef::new("town", "roof")));
    h.start_recording();
    h.frame();
    let roof = Some(Rect::new(32.0, 0.0, 32.0, 32.0));
    let drawn = |op: &DrawOp| matches!(op, DrawOp::Texture { src, .. } if *src == roof);
    assert!(h.draw_ops().iter().any(drawn), "the map draws the picture and not its character");
}

/// R196, for tilesets: names given to a sheet's pictures were lost by Escape.
#[test]
fn r196_an_import_with_names_asks_before_it_is_dropped() {
    let dir = project("r196");
    let ron = dir.join("assets/tilesets/sheet.ron");
    let mut h = harness_in(&dir);
    let begin = |h: &mut EditorHarness| {
        h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
        h.frame();
    };
    begin(&mut h);
    h.key(Key::Escape);
    assert!(question(&h).is_none(), "nothing was named, so nothing is lost");
    assert!(h.state.tileset().is_none(), "and nothing is kept");
    begin(&mut h);
    name_cell(&mut h, 0, 0, "rock");
    // Leaving the page drops nothing, and the menu leads back to it.
    h.key(Key::Escape);
    if h.state.page() == PageId::Tilesets {
        h.key(Key::Escape);
    }
    assert!(question(&h).is_none() && matches!(h.state.mode(), EditorMode::Paint(_)));
    assert_eq!(h.state.unsaved_labels(), ["sheet tileset"]);
    common::open_menu(&mut h, MenuKind::Edit);
    common::click_menu_item(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenTilesets));
    assert_eq!(names(&h), ["rock"]);

    // Closing its tab does ask.
    let close = |h: &mut EditorHarness| {
        let n = (0..9).find(|n| h.state.ui_frame().rect_of(WidgetId::TilesetTab(*n)).is_some());
        let (x, y) = common::middle_of(h, WidgetId::TilesetTab(n.unwrap()));
        h.tap(MouseButton::Middle, x, y);
    };
    close(&mut h);
    assert!(question(&h).is_some());
    h.key(Key::Escape);
    assert_eq!(names(&h), ["rock"]);
    close(&mut h);
    h.key(Key::Tab); // Do not save
    h.key(Key::Enter);
    assert!(h.state.tileset().is_none() && !ron.exists());

    begin(&mut h);
    name_cell(&mut h, 0, 0, "rock");
    assert!(!h.state.close_requested(), "closing the window asks too");
    h.frame();
    h.key(Key::Enter);
    assert!(matches!(h.state.take_transition(), Some(Transition::Quit)));
    assert!(std::fs::read_to_string(ron).unwrap().contains("rock"));
}

#[test]
fn what_is_wrong_is_said_and_nothing_is_written() {
    let dir = project("bad");
    let mut h = harness_in(&dir);
    h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
    h.frame();
    name_cell(&mut h, 0, 0, "wall");
    for bad in ["wall", "two words", "a:b"] {
        name_cell(&mut h, 1, 0, bad);
        assert_eq!(names(&h), ["wall"], "{bad}");
    }
    name_cell(&mut h, 3, 1, "chest");
    // With bigger cells the chest is off the grid. It is not left out silently.
    enter(&mut h, TilesetField::CellW, "32");
    press(&mut h, WidgetId::TilesetSave);
    assert!(!dir.join("assets/tilesets/sheet.ron").exists());
    let why = h.state.tileset().unwrap().error.clone().expect("it says why");
    assert!(why.contains("chest") && !why.contains("wall"), "{why}");
    enter(&mut h, TilesetField::CellW, "999");
    press(&mut h, WidgetId::TilesetSave);
    assert!(h.state.tileset().unwrap().error.as_ref().unwrap().contains("no whole"));
    assert!(!dir.join("assets/tilesets/sheet.ron").exists());
    // Undo goes back to numbers that work.
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    h.ctrl(Key::Z);
    assert_eq!(h.state.tileset().unwrap().content.cell, (16, 16));
    h.ctrl(Key::S);
    assert_eq!(on_disk(&dir, "sheet").regions.len(), 2);
}

/// R213: of two pictures that begin in the same cell only one was kept.
#[test]
fn r213_a_tree_and_its_trunk_are_both_kept() {
    let dir = town("r213");
    let mut h = open_town(&dir);
    click(&mut h, 2, 0);
    assert_eq!(picked(&h).as_deref(), Some("roof"));
    // Its first cell alone, by a size that is typed.
    let doc = h.state.tileset().unwrap();
    assert_eq!(doc.grid(), (4, 2));
    std::fs::copy(dir.join("assets/tilesets/town.png"), dir.join("town.png")).unwrap();
    let with_gable = std::fs::read_to_string(dir.join("assets/tilesets/town.ron"))
        .unwrap()
        .replace("(name: \"roof\"", "(name: \"gable\", col: 2, row: 0), (name: \"roof\"");
    std::fs::write(dir.join("assets/tilesets/town.ron"), with_gable).unwrap();
    let mut h = harness_in(&dir);
    h.state.begin_tileset_import(&dir.join("town.png")).unwrap();
    h.frame();
    assert_eq!(names(&h), ["wall", "door", "gable", "roof"]);
    name_cell(&mut h, 0, 1, "floor");
    press(&mut h, WidgetId::TilesetSave);
    let saved: Vec<String> = on_disk(&dir, "town").regions.into_iter().map(|r| r.name).collect();
    assert_eq!(saved, ["wall", "door", "gable", "roof", "floor"]);
    // And both can be picked on the sheet.
    click(&mut h, 2, 0);
    assert_eq!(picked(&h).as_deref(), Some("gable"));
    click(&mut h, 2, 0);
    assert_eq!(picked(&h).as_deref(), Some("roof"));
}

#[test]
fn several_tilesets_are_open_at_once_with_their_own_undo() {
    let dir = town("several");
    let mut h = open_town(&dir);
    name_cell(&mut h, 0, 1, "floor");
    h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
    h.frame();
    name_cell(&mut h, 0, 0, "gem");
    assert_eq!(h.state.unsaved_labels(), ["town tileset", "sheet tileset"]);
    // By the list: new ones stand first.
    press(&mut h, WidgetId::TilesetRow(1));
    assert_eq!(names(&h), ["wall", "door", "roof", "floor"]);
    h.ctrl(Key::Z);
    assert_eq!(names(&h).len(), 3);
    press(&mut h, WidgetId::TilesetRow(0));
    assert_eq!(names(&h), ["gem"]);
}

#[test]
fn a_file_in_the_files_panel_opens_its_page_with_a_double_click() {
    let dir = town("files");
    let mut h = harness_in(&dir);
    for folder in ["assets", "tilesets"] {
        let n = h.state.file_browser_files().iter().position(|f| f.contains(folder)).unwrap();
        press(&mut h, WidgetId::FileBrowserRow(n));
    }
    let n = h.state.file_browser_files().iter().position(|f| f.contains("town.ron")).unwrap();
    press(&mut h, WidgetId::FileBrowserRow(n));
    assert_eq!(h.state.page(), PageId::Map, "one click only marks it");
    for _ in 0..30 {
        h.frame();
    }
    let (x, y) = common::middle_of(&h, WidgetId::FileBrowserRow(n));
    h.click(x, y);
    h.click(x, y);
    h.frame();
    h.frame();
    assert_eq!(h.state.page(), PageId::Tilesets);
    assert_eq!(h.state.tileset().unwrap().content.name, "town");
}

// ── A picture that is used ───────────────────────────────────────────────────

/// Every way a picture can be used is named, saved or not.
#[test]
fn renaming_a_picture_that_is_used_asks_and_names_every_place() {
    let dir = town("rename");
    let mut h = open_town(&dir);
    press(&mut h, WidgetId::PictureRow(0));
    press(&mut h, WidgetId::TilesetAdd);
    enter(&mut h, TilesetField::Picture, "brick");
    let (title, lines) = question(&h).expect("it asks");
    assert_eq!(title, "Rename wall?");
    let all = lines.join("\n");
    for place in ["main: 3 tiles", "cellar: 1 tile", "Palette: wall", "open clip", "a.rhai, line 2"]
    {
        assert!(all.contains(place), "{place} is missing: {all}");
    }
    assert!(all.contains("5 places"), "{all}");
    assert!(all.contains("A script can put a name together itself"), "{all}");
    // All of it can be read: a long line goes on in the next.
    h.start_recording();
    h.frame();
    let texts: Vec<&str> = h
        .draw_ops()
        .iter()
        .filter_map(|op| match op {
            DrawOp::Text { text, .. } => Some(text.as_str()),
            _ => None,
        })
        .collect();
    assert!(texts.iter().any(|t| t.ends_with("picture.")), "{texts:?}");
    assert!(texts.iter().any(|t| t.ends_with("missing here.")));
    h.key(Key::Enter); // Keep wall
    assert_eq!(names(&h)[0], "wall");
    assert!(h.state.unsaved_labels().is_empty());

    enter(&mut h, TilesetField::Picture, "brick");
    press(&mut h, WidgetId::WindowButton(1));
    assert_eq!(names(&h)[0], "brick");
    assert_eq!(picked(&h).as_deref(), Some("brick"), "it is still the one that is picked");
    assert_eq!(on_disk(&dir, "town").regions[0].name, "wall", "not saved by that");
    h.key(Key::Escape);
    if h.state.page() != PageId::Tilesets {
        common::open_menu(&mut h, MenuKind::Edit);
        common::click_menu_item(&mut h, MenuKind::Edit, |a| {
            matches!(a, ToolbarAction::OpenTilesets)
        });
    }
    h.ctrl(Key::Z);
    assert_eq!(names(&h)[0], "wall");
}

/// What is open counts as it is on the screen: a tile that was just painted, a
/// line that was just typed, one that was just taken out.
#[test]
fn uses_in_open_files_count_as_they_are_on_the_screen() {
    let dir = town("open");
    let mut h = harness_in(&dir);
    // In front of the script's line: a comment does not use anything.
    let n = h.state.file_browser_files().iter().position(|f| f.contains("scripts")).unwrap();
    press(&mut h, WidgetId::FileBrowserRow(n));
    let n = h.state.file_browser_files().iter().position(|f| f.contains("a.rhai")).unwrap();
    press(&mut h, WidgetId::FileBrowserRow(n));
    h.key(Key::Down);
    h.type_text("//");
    h.key(Key::Escape);
    h.frame();
    // One of the three tiles goes away, and is not saved either.
    let (x, y) = canvas_pixel_for_grid(&h, 2, 3);
    h.right_click(x, y);
    common::open_menu(&mut h, MenuKind::Edit);
    common::click_menu_item(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenTilesets));
    press(&mut h, WidgetId::PictureRow(0));
    h.key(Key::Delete);
    h.frame();
    let (title, lines) = question(&h).expect("it asks");
    let all = lines.join("\n");
    assert_eq!(title, "Delete wall?");
    assert!(all.contains("main: 2 tiles"), "{all}");
    assert!(!all.contains("a.rhai"), "{all}");
    press(&mut h, WidgetId::WindowButton(1));
    assert_eq!(names(&h), ["door", "roof"]);
}

#[test]
fn a_picture_nobody_uses_is_renamed_and_deleted_without_a_question() {
    let dir = town("unused");
    let mut h = open_town(&dir);
    press(&mut h, WidgetId::PictureRow(2));
    enter(&mut h, TilesetField::Picture, "slates");
    assert!(question(&h).is_none());
    assert_eq!(names(&h), ["wall", "door", "slates"]);
    press(&mut h, WidgetId::TilesetRemove);
    assert!(question(&h).is_none());
    assert_eq!(names(&h), ["wall", "door"]);
    h.ctrl(Key::Z);
    assert_eq!(names(&h).len(), 3);
}

/// The name of a used picture is being typed, and the window is closed or another
/// cell clicked: the question comes first, and the name is not lost.
#[test]
fn a_name_that_is_still_typed_is_asked_about_before_anything_else() {
    for way in ["the window is closed", "another cell is clicked"] {
        let dir = town(&format!("typed_{}", way.len()));
        let mut h = open_town(&dir);
        press(&mut h, WidgetId::PictureRow(0));
        press(&mut h, WidgetId::TilesetField(TilesetField::Picture));
        h.type_text("brick");
        if way == "the window is closed" {
            assert!(!h.state.close_requested());
            h.frame();
        } else {
            click(&mut h, 1, 0);
        }
        assert_eq!(question(&h).expect(way).0, "Rename wall?");
        press(&mut h, WidgetId::WindowButton(1));
        assert_eq!(names(&h)[0], "brick", "{way}");
    }
}

/// A saved tileset is not renamed here: every tile painted from it would lose its
/// picture. Step 5-11 can update them all.
#[test]
fn only_a_new_tileset_can_be_given_a_name() {
    let dir = town("name");
    let mut h = open_town(&dir);
    let name = WidgetId::TilesetField(TilesetField::Name);
    assert!(h.state.ui_frame().rect_of(name).is_none());
    h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
    h.frame();
    enter(&mut h, TilesetField::Name, "things");
    press(&mut h, WidgetId::TilesetSave);
    assert!(dir.join("assets/tilesets/things.ron").exists());
    assert_eq!(on_disk(&dir, "things").image, "things.png");
    assert!(h.state.ui_frame().rect_of(name).is_none(), "it has a file now");
}

/// R223: undo after the first save brought back the name from before it, and the
/// next save made a second tileset under that one.
#[test]
fn r223_undo_does_not_bring_back_a_name_from_before_the_file() {
    let dir = project("r223");
    let mut h = harness_in(&dir);
    h.state.begin_tileset_import(&dir.join("sheet.png")).unwrap();
    h.frame();
    name_cell(&mut h, 0, 0, "wall");
    enter(&mut h, TilesetField::Name, "things");
    name_cell(&mut h, 1, 0, "door");
    press(&mut h, WidgetId::TilesetSave);
    assert!(h.state.unsaved_labels().is_empty());
    for left in [vec!["wall"], vec![]] {
        h.ctrl(Key::Z);
        assert_eq!(names(&h), left, "each press undoes something that can be seen");
        assert_eq!(h.state.tileset().unwrap().content.name, "things");
    }
    h.ctrl(Key::Y);
    h.ctrl(Key::S);
    assert_eq!(on_disk(&dir, "things").regions.len(), 1);
    assert!(!dir.join("assets/tilesets/sheet.ron").exists(), "there is only the one");
    h.ctrl(Key::Y);
    assert_eq!(names(&h), ["wall", "door"], "redo still works");
}

#[test]
fn an_old_palette_file_without_sprites_still_loads() {
    let dir = project("old_palette");
    std::fs::write(
        dir.join("project.palette.ron"),
        "(tiles: [(name: \"Wall\", glyph: '#', fg: Grey, bg: Reset, solid: true, trigger: false, tag: \"\")], selected: 0, collapsed: [])",
    )
    .unwrap();
    let h = harness_in(&dir);
    assert_eq!(h.state.palette_tile_count(), 1);
    assert_eq!(h.state.palette_tile(0).sprite, None);
}
