// tests/editor_pages.rs — the rules every page of the editor keeps (step 1-17),
// tried on each page there is:
//
//   - no line of a menu and no key changes something the page does not show
//   - leaving never saves and never loses anything
//   - each page has its own panels and remembers its own layout
//
// A page added later belongs in `PAGES`, and gets all of this for nothing.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::{DockSide, PanelId};
use bristlebit_editor::editor::prefs::PrefsStore;
use bristlebit_editor::editor::project_settings::ProjectField;
use bristlebit_editor::editor::shortcuts::{Chord, SHORTCUTS};
use bristlebit_editor::editor::ui::{menu_entries, MenuKind, Page, ToolbarAction, WidgetId, MENUS};
use bristlebit_editor::editor::{EditorMode, EditorState, HierarchySelection, PaletteField};
use bristlebit_sim::graph::{NodeGraph, NodeKind};
use bristlebit_sim::level::old::TileRecord;
use common::{
    canvas_pixel_for_grid, click_menu_item, click_page, middle_of, open_menu, press, EditorHarness,
};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// Every page but the map.
const PAGES: [PageId; 7] = [
    PageId::Script,
    PageId::Graph,
    PageId::Tiles,
    PageId::Tilesets,
    PageId::Clips,
    PageId::ProjectSettings,
    PageId::EditorSettings,
];

/// A project with one of everything, and changes of all kinds waiting to be
/// undone, pasted, deleted or saved by mistake.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("pages_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("assets/tilesets")).unwrap();
    std::fs::create_dir_all(dir.join("assets/clips")).unwrap();
    let write = |name: &str, text: &str| std::fs::write(dir.join(name), text).unwrap();
    write("a.rhai", "let a = 1;\n");
    write("project.ron", r#"(name: "Pages", start_level: Some("m.level"))"#);
    image::RgbaImage::from_pixel(32, 16, image::Rgba([200, 30, 30, 255]))
        .save(dir.join("assets/tilesets/sheet.png"))
        .unwrap();
    image::RgbaImage::from_pixel(32, 16, image::Rgba([30, 30, 200, 255]))
        .save(dir.join("new.png"))
        .unwrap();
    write(
        "assets/tilesets/sheet.ron",
        r#"(name: "sheet", image: "sheet.png", cell_w: 16, cell_h: 16, columns: 2, rows: 1,
            regions: [(name: "red", col: 0, row: 0), (name: "too", col: 1, row: 0)])"#,
    );
    write(
        "assets/clips/blink.ron",
        r#"(name: "blink", tileset: "sheet", frames: ["red", "too"], fps: 4.0)"#,
    );
    let mut grid = LevelGrid::new(12, 8);
    let mut gem = TileRecord::new(5, 5, 1, 's', Color::White, Color::Reset, false, false, "gem");
    let mut graph = NodeGraph::default();
    graph.add_node(NodeKind::OnStart, 0, 0);
    gem.graph = Some(graph);
    grid.place(5, 5, 1, gem);
    grid.extra_spawns.push(("gate".into(), 9.0, 5.0));
    let path = dir.join("m.level").to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();

    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    // The project's clip is open, so that the page shows that and no new one.
    pick(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenClipEditor));
    press(&mut h, WidgetId::ClipListRow(0));
    h.key(Key::Escape);
    // An area to paste, a tile to undo, a spawn that is selected.
    h.key(Key::C);
    let (a, b) = (canvas_pixel_for_grid(&h, 5, 5), canvas_pixel_for_grid(&h, 6, 6));
    h.drag(a, b);
    h.key(Key::Escape);
    let (x, y) = canvas_pixel_for_grid(&h, 3, 3);
    h.click(x, y);
    press(&mut h, WidgetId::HierarchyRow(HierarchySelection::Spawn(0)));
    assert_eq!(h.state.undo_len(), 1);
    (h, dir)
}

fn pick(h: &mut EditorHarness, menu: MenuKind, pred: impl Fn(&ToolbarAction) -> bool) {
    open_menu(h, menu);
    click_menu_item(h, menu, pred);
}

fn go_to(h: &mut EditorHarness, dir: &Path, page: PageId) {
    if h.state.page() == page && PageId::of(h.state.mode()) == Some(page) {
        return;
    }
    if PageId::of(h.state.mode()) != Some(PageId::Map) {
        h.key(Key::Escape);
        h.frame();
    }
    if PageId::of(h.state.mode()) != Some(PageId::Map) {
        h.key(Key::Escape);
        h.frame();
    }
    match page {
        PageId::Script if h.state.script_buffer().concat().is_empty() => {
            let files = h.state.file_browser_files();
            let n = files.iter().position(|f| f.contains("a.rhai")).unwrap();
            press(h, WidgetId::FileBrowserRow(n));
        }
        PageId::Script => click_page(h, Page::Script),
        PageId::Tiles => press(h, WidgetId::PaletteEditBtn),
        // The picture is not asked for again when the import was not finished.
        PageId::Tilesets if h.state.tileset().is_some() => {
            pick(h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenTilesets))
        }
        PageId::Tilesets => h.state.begin_tileset_import(&dir.join("new.png")).unwrap(),
        PageId::Clips => pick(h, MenuKind::Edit, |a| matches!(a, ToolbarAction::OpenClipEditor)),
        PageId::ProjectSettings => {
            pick(h, MenuKind::File, |a| matches!(a, ToolbarAction::ProjectSettings))
        }
        PageId::EditorSettings => {
            pick(h, MenuKind::Edit, |a| matches!(a, ToolbarAction::EditorSettings))
        }
        PageId::Graph => {
            let gem = HierarchySelection::Tile { x: 5, y: 5, layer: 1 };
            press(h, WidgetId::HierarchyRow(gem));
            click_page(h, Page::Graph);
        }
        PageId::Map => unreachable!(),
    }
    h.frame();
    assert_eq!(h.state.page(), page);
}

/// Everything a menu or a key could have changed, by what it belongs to.
fn everything(h: &EditorHarness, dir: &Path) -> BTreeMap<String, String> {
    fn files(dir: &Path, all: &mut BTreeMap<String, String>) {
        for entry in std::fs::read_dir(dir).unwrap().flatten() {
            let path = entry.path();
            if path.is_dir() {
                files(&path, all);
            } else {
                let held = format!("{:?}", std::fs::read(&path).unwrap());
                let name = entry.file_name().to_string_lossy().into_owned();
                all.insert(format!("file {name}"), held);
            }
        }
    }
    let s = &h.state;
    let mut all = BTreeMap::new();
    files(dir, &mut all);
    // The graphs are a part of the level, but only their own page may change them.
    let mut level = s.grid().to_level_data();
    let graphs: Vec<_> = level.objects.iter_mut().map(|t| t.graph.take()).collect();
    let graphs = format!("{:?}", graphs.iter().flatten().collect::<Vec<_>>());
    let palette: Vec<_> = (0..s.palette_tile_count()).map(|n| s.palette_tile(n)).collect();
    let import = s.tileset().map(|t| format!("{:?}", t.content));
    for (name, value) in [
        ("level", level.to_ron().unwrap()),
        ("graph", graphs),
        ("script", format!("{:?}", s.script_buffer())),
        ("palette", format!("{palette:?}")),
        ("clip", format!("{:?}", s.clip().content)),
        ("tileset", import.unwrap_or_default()),
        ("settings", format!("{:?}", s.settings())),
        ("how the map is drawn", format!("{} {}", s.show_grid(), s.show_physics())),
        ("what the map draws with", format!("{} {}", s.active_layer(), s.palette_selected())),
    ] {
        all.insert(name.to_string(), value);
    }
    all
}

/// The parts of `everything` that a page shows, and may change.
fn own(page: PageId) -> &'static [&'static str] {
    match page {
        PageId::Script => &["script", "file a.rhai"],
        PageId::Tiles => &["palette", "file project.palette.ron"],
        PageId::Tilesets => &["tileset", "file new.ron", "file new.png"],
        PageId::Clips => &["clip", "file blink.ron"],
        PageId::ProjectSettings => &["settings", "file project.ron"],
        PageId::Graph => &["graph", "file m.level"],
        PageId::Map | PageId::EditorSettings => &[],
    }
}

fn assert_only_its_own(
    page: PageId,
    what: &str,
    before: &BTreeMap<String, String>,
    after: &BTreeMap<String, String>,
) {
    for name in before.keys().chain(after.keys()) {
        // Opening a page may make its document. That is not a change to another.
        let is_new = before.get(name).is_none_or(|b| b.is_empty() || b == "None");
        if before.get(name) != after.get(name) && !own(page).contains(&name.as_str()) && !is_new {
            panic!("{page:?}: {what} changed the {name}");
        }
    }
}

/// These ask the system for a file or open the browser, which a test cannot
/// answer, or are about more than one document by what they are.
fn cannot_be_tried(action: &ToolbarAction) -> bool {
    use ToolbarAction::*;
    matches!(action, Export | OpenDocs | SaveAll | ImportTileset)
}

/// Goes away from whatever a line or a key has opened, without answering it.
fn back_to(h: &mut EditorHarness, dir: &Path, page: PageId) {
    for _ in 0..3 {
        let in_window = PageId::of(h.state.mode()).is_none();
        if in_window || h.state.active_menu().is_some() {
            h.key(Key::Escape);
            h.frame();
        }
    }
    go_to(h, dir, page);
}

#[test]
fn no_line_of_a_menu_changes_what_the_page_does_not_show() {
    for page in PAGES {
        let (mut h, dir) = project(&format!("menus_{page:?}"));
        go_to(&mut h, &dir, page);
        if page == PageId::Tilesets {
            change(&mut h, page);
        }
        for (kind, menu) in MENUS {
            for (n, line) in menu_entries(kind).into_iter().enumerate() {
                if cannot_be_tried(&line.action) {
                    continue;
                }
                let before = everything(&h, &dir);
                open_menu(&mut h, kind);
                press(&mut h, WidgetId::MenuItem(kind, n));
                h.frame();
                back_to(&mut h, &dir, page);
                let after = everything(&h, &dir);
                assert_only_its_own(page, &format!("{menu} > {}", line.label), &before, &after);
            }
        }
    }
}

fn press_chord(h: &mut EditorHarness, chord: &Chord) {
    let held = [(chord.ctrl, Key::LeftCtrl), (chord.shift, Key::LeftShift)];
    for (_, key) in held.iter().filter(|(down, _)| *down) {
        h.press_key(*key);
    }
    h.key(chord.key);
    for (_, key) in held.iter().filter(|(down, _)| *down) {
        h.release_key(*key);
    }
    h.frame();
}

#[test]
fn no_key_changes_what_the_page_does_not_show() {
    for page in PAGES {
        let (mut h, dir) = project(&format!("keys_{page:?}"));
        go_to(&mut h, &dir, page);
        for shortcut in SHORTCUTS {
            if cannot_be_tried(&shortcut.action) {
                continue;
            }
            for chord in shortcut.keys {
                let before = everything(&h, &dir);
                press_chord(&mut h, chord);
                back_to(&mut h, &dir, page);
                let after = everything(&h, &dir);
                assert_only_its_own(page, &chord.label(), &before, &after);
            }
        }
    }
}

/// The lines about the map are grey, on every page: an action that does nothing
/// must not look as if it did.
#[test]
fn what_is_about_the_map_is_grey_on_every_other_page() {
    use ToolbarAction::*;
    for page in PAGES {
        let (mut h, dir) = project(&format!("grey_{page:?}"));
        go_to(&mut h, &dir, page);
        for kind in [MenuKind::Edit, MenuKind::Level, MenuKind::View, MenuKind::Tools] {
            for (n, line) in menu_entries(kind).into_iter().enumerate() {
                let about_a_page = matches!(
                    line.action,
                    Undo | Redo
                        | EditorSettings
                        | OpenTilesets
                        | OpenClipEditor
                        | ToggleConsole
                        | ToggleFileBrowser
                        | TogglePalette
                        | ToggleHierarchy
                        | ToggleInspector
                        | ResetLayout
                );
                if about_a_page {
                    continue;
                }
                open_menu(&mut h, kind);
                press(&mut h, WidgetId::MenuItem(kind, n));
                // A menu stays open when a grey line is clicked.
                assert!(h.state.active_menu().is_some(), "{page:?}: {} is not grey", line.label);
                h.key(Key::Escape);
                h.frame();
                assert_eq!(h.state.page(), page, "{}", line.label);
            }
        }
    }
}

/// Changes the document of a page the way a user does.
fn change(h: &mut EditorHarness, page: PageId) {
    match page {
        PageId::Script => h.type_text("x"),
        PageId::Tiles => press(h, WidgetId::TileField(PaletteField::Solid)),
        PageId::Tilesets => {
            let (x, y) = middle_of(h, WidgetId::TilesetSheet);
            h.click(x + 8.0, y);
            h.type_text("blue");
            h.key(Key::Enter);
        }
        PageId::Clips => press(h, WidgetId::ClipLoop),
        PageId::ProjectSettings => press(h, WidgetId::ProjectSettingsRow(ProjectField::TurnBased)),
        PageId::Graph => press(h, WidgetId::GraphKind(5)), // Branch
        PageId::Map | PageId::EditorSettings => unreachable!(),
    }
    h.frame();
}

#[test]
fn leaving_a_page_never_saves_and_never_loses_anything() {
    // Editor Settings is not here: those are saved as soon as they are changed.
    for page in PAGES.into_iter().filter(|p| *p != PageId::EditorSettings) {
        for way in ["Escape", "the Map tab", "the Script tab", "another page of the menus"] {
            if page == PageId::Script && way == "the Script tab" {
                continue;
            }
            let (mut h, dir) = project(&format!("leave_{page:?}_{}", way.len()));
            go_to(&mut h, &dir, PageId::Script);
            go_to(&mut h, &dir, page);
            let unsaved = h.state.unsaved_labels().len();
            let on_disk = |h: &EditorHarness| -> BTreeMap<String, String> {
                everything(h, &dir).into_iter().filter(|(n, _)| n.starts_with("file")).collect()
            };
            let files = on_disk(&h);
            let mine = own(page)[0];
            let before = everything(&h, &dir)[mine].clone();
            change(&mut h, page);
            let changed = everything(&h, &dir)[mine].clone();
            let case = format!("{page:?} by {way}");
            assert_ne!(changed, before, "{case}: nothing was changed");

            match way {
                "Escape" => {
                    // The first one may only give up the field that is typed in.
                    for _ in 0..2 {
                        if h.state.page() == page {
                            h.key(Key::Escape);
                        }
                    }
                }
                "the Map tab" => click_page(&mut h, Page::Map),
                "the Script tab" => click_page(&mut h, Page::Script),
                _ => {
                    pick(&mut h, MenuKind::Edit, |a| matches!(a, ToolbarAction::EditorSettings));
                }
            }
            h.frame();
            assert_ne!(h.state.page(), page, "{case}: still there");
            assert!(!matches!(h.state.mode(), EditorMode::Question(_)), "{case}: it asked");
            assert_eq!(on_disk(&h), files, "{case}: a file was written");
            // The level has changes from before, and the graph is a part of it.
            let more = usize::from(page != PageId::Graph);
            assert_eq!(h.state.unsaved_labels().len(), unsaved + more, "{case}: no unsaved mark");

            go_to(&mut h, &dir, page);
            assert_eq!(everything(&h, &dir)[mine], changed, "{case}: the change is gone");
            // And it is one step to undo, as before.
            h.ctrl(Key::Z);
            assert_eq!(everything(&h, &dir)[mine], before, "{case}: it cannot be undone");
        }
    }
}

/// Undo, Redo and Save on a page are for what it shows.
#[test]
fn save_in_the_menu_saves_what_the_page_shows() {
    for page in PAGES.into_iter().filter(|p| *p != PageId::EditorSettings) {
        let (mut h, dir) = project(&format!("save_{page:?}"));
        go_to(&mut h, &dir, page);
        change(&mut h, page);
        let before = everything(&h, &dir);
        pick(&mut h, MenuKind::File, |a| matches!(a, ToolbarAction::Save));
        let after = everything(&h, &dir);
        assert_ne!(after.get(own(page)[1]), before.get(own(page)[1]), "{page:?} is not saved");
        if page != PageId::Graph {
            assert_eq!(after["file m.level"], before["file m.level"], "{page:?} saved the level");
        }
        assert_eq!(h.state.page(), page);
    }
}

#[test]
fn each_page_has_its_own_panels_and_remembers_its_own_layout() {
    let (mut h, dir) = project("layouts");
    let map = h.state.panels().saved();
    go_to(&mut h, &dir, PageId::Script);
    assert!(h.state.panels().is_drawn(PanelId::Console));
    assert!(!h.state.panels().has(PanelId::Palette));
    let (x, y) = middle_of(&h, WidgetId::TitleBar(PanelId::Console));
    h.right_click(x, y);
    let lines = &h.state.context_menu().unwrap().items;
    let n = lines.iter().position(|(name, _)| *name == "Move Left").unwrap();
    press(&mut h, WidgetId::ContextMenuRow(n));
    h.frame();
    assert_eq!(h.state.panels().get(PanelId::Console).place.side(), DockSide::Left);
    let script = h.state.panels().saved();

    click_page(&mut h, Page::Map);
    assert_eq!(h.state.panels().saved(), map, "the map's layout is as it was");
    // Ctrl+0 on one page leaves the other alone.
    h.ctrl(Key::Key0);
    click_page(&mut h, Page::Script);
    assert_eq!(h.state.panels().saved(), script);

    // And both are there after a restart.
    let prefs = h.state.prefs().clone();
    let path = dir.join("m.level").to_string_lossy().into_owned();
    let state = EditorState::load(&path).unwrap().with_prefs(PrefsStore::InMemory(prefs));
    let mut h = EditorHarness::with_state(state);
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    h.frame();
    assert_eq!(h.state.panels().saved(), map);
    go_to(&mut h, &dir, PageId::Script);
    assert_eq!(h.state.panels().saved(), script);
}

/// The Console and the text of a script share the window: each gets the wheel
/// where it is, and typing goes on in the script.
#[test]
fn a_script_and_the_console_under_it_do_not_disturb_each_other() {
    let (mut h, dir) = project("script_console");
    let long: String = (0..200).map(|n| format!("// {n}\n")).collect();
    std::fs::write(dir.join("a.rhai"), long).unwrap();
    go_to(&mut h, &dir, PageId::Script);
    let k = h.state.ui_space().pt_to_logical();
    let middle =
        |r: bristlebit_editor::editor::ui::UiRect| ((r.x + r.w / 2.0) * k, (r.y + r.h / 2.0) * k);
    let console = middle(h.state.panels().get(PanelId::Console).content_rect());
    let text = middle(h.state.panels().viewport().content_rect());
    h.wheel(console.0, console.1, -1.0);
    assert_eq!(h.state.script_scroll(), 0, "the wheel was for the Console");
    h.wheel(text.0, text.1, -1.0);
    assert_eq!(h.state.script_scroll(), 2);
    let cursor = h.state.script_cursor();
    h.click(console.0, console.1);
    assert_eq!(h.state.script_cursor(), cursor, "the click was for the Console");
    h.type_text("x");
    assert!(h.state.script_unsaved());
}

/// The "?" page was opened behind another page, and only showed on the map.
#[test]
fn the_shortcuts_page_opens_and_closes_on_every_page() {
    for page in PAGES {
        let (mut h, dir) = project(&format!("help_{page:?}"));
        go_to(&mut h, &dir, page);
        pick(&mut h, MenuKind::Help, |a| matches!(a, ToolbarAction::ToggleHelp));
        h.start_recording();
        h.frame();
        let shows = |h: &EditorHarness| {
            h.draw_ops().iter().any(|op| {
                matches!(op, bristlebit::renderer::draw_log::DrawOp::Text { text, .. }
                    if text.contains("? or Esc: close"))
            })
        };
        assert!(shows(&h), "{page:?}: it is not there");
        h.key(Key::Escape);
        assert!(!shows(&h), "{page:?}: Escape did not close it");
        assert_eq!(h.state.page(), page, "Escape closed the page as well");
    }
}
