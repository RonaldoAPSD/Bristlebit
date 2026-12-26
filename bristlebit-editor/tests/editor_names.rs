// tests/editor_names.rs — names of levels and files that are used, or that lead
// somewhere else (step 1-20, docs/roadmap.md): found by making a whole game with
// the editor. Each test carries its R-number and works as a person would.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::panel::PanelId;
use bristlebit_editor::editor::ui::{MenuKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::graph::{NodeGraph, NodeKind};
use bristlebit_sim::level::{LevelData, ObjectRecord};
use common::{canvas_pixel_for_grid, click_menu_item, open_menu, select_dock_tab, EditorHarness};
use std::path::{Path, PathBuf};

fn object(name: &str, x: f32) -> ObjectRecord {
    let mut object = ObjectRecord::new(x, 3.0, 1);
    (object.name, object.glyph) = (name.into(), 'o');
    object
}

fn level(name: &str, objects: Vec<ObjectRecord>) -> LevelData {
    let mut grid = LevelGrid::new(20, 12);
    grid.name = name.into();
    for object in objects {
        grid.add_object(object);
    }
    grid.to_level_data()
}

/// `town.level` is used in every way there is: the game starts there, a door and a
/// graph lead there, and a script. `route` is in front.
fn project(tag: &str) -> (EditorHarness, PathBuf) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("names_{tag}"))
        .join("proj");
    let _ = std::fs::remove_dir_all(&dir);
    for folder in ["scripts", "scenes", "caves"] {
        std::fs::create_dir_all(dir.join(folder)).unwrap();
    }
    let mut settings = ProjectData::new("Proj", GameplayLoop::RealTime);
    settings.start_level = Some("town.level".into());
    settings.save(&dir.to_string_lossy()).unwrap();

    let mut gate = object("Gate", 2.0);
    gate.next_level = Some("town.level#north".into());
    let mut sign = object("Sign", 4.0);
    let mut graph = NodeGraph::default();
    graph.add_node(NodeKind::LoadLevel { path: "town.level".into() }, 0, 0);
    sign.graph = Some(graph);
    let mut guard = object("Guard", 6.0);
    guard.script = Some("scripts/guard.rhai".into());
    let mut way_up = object("Ladder", 2.0);
    way_up.next_level = Some("town.level".into());
    let save = |file: &str, level: LevelData| {
        level.save(&dir.join(file).to_string_lossy()).unwrap();
    };
    save("town.level", level("town", vec![object("Well", 2.0)]));
    save("route.level", level("route", vec![gate, sign, guard]));
    save("caves/deep.level", level("deep", vec![way_up]));
    let write = |file: &str, text: &str| std::fs::write(dir.join(file), text).unwrap();
    write("scripts/guard.rhai", "fn on_start(id, ctx) {}\n");
    write("scripts/lost.rhai", "// nobody uses it\n");
    write(
        "scripts/warp.rhai",
        "import \"scripts/guard.rhai\" as guard;\nfn go(ctx) {\n    ctx.load_level(\"town.level\", \"north\");\n}\n",
    );
    (open(&dir, "route"), dir)
}

fn open(dir: &Path, name: &str) -> EditorHarness {
    let path = dir.join(format!("{name}.level")).to_string_lossy().into_owned();
    let mut state = EditorState::load(&path).unwrap();
    state.open_project_folder(dir.to_string_lossy().into_owned());
    let mut h = EditorHarness::with_state(state);
    h.resize(1440, 900);
    h.frame();
    h
}

fn pick(h: &mut EditorHarness, menu: MenuKind, action: ToolbarAction) {
    open_menu(h, menu);
    click_menu_item(h, menu, |a| *a == action);
    h.frame();
}

/// Clears what a window was filled with, types, and presses Enter.
fn answer(h: &mut EditorHarness, text: &str) {
    for _ in 0..200 {
        h.key(Key::Backspace);
    }
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}

fn question(h: &EditorHarness) -> Option<(String, String)> {
    match h.state.mode() {
        EditorMode::Question(q) => Some((q.title(), q.lines().join("\n"))),
        _ => None,
    }
}
fn problem(h: &EditorHarness) -> Option<String> {
    match h.state.mode() {
        EditorMode::Prompt(p) => p.problem.clone(),
        _ => None,
    }
}
fn button(h: &mut EditorHarness, n: usize) {
    common::press(h, WidgetId::WindowButton(n));
    h.frame();
}
/// Right-clicks a file in the Files panel and chooses Delete.
fn delete(h: &mut EditorHarness, folder: &str, name: &str) {
    select_dock_tab(h, PanelId::FileBrowser);
    let row = |h: &EditorHarness, name: &str| {
        h.state.file_browser_files().iter().position(|f| f.contains(name)).expect("listed")
    };
    if !folder.is_empty() {
        let n = row(h, folder);
        common::press(h, WidgetId::FileBrowserRow(n));
        h.frame();
    }
    let n = row(h, name);
    let r = h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(n)).expect("drawn");
    h.right_click(r.x + 4.0, r.y + 4.0);
    h.frame();
    let menu = h.state.context_menu().expect("a menu");
    let at = menu.items.iter().position(|(name, _)| *name == "Delete").expect("it is in it");
    common::press(h, WidgetId::ContextMenuRow(at));
    h.frame();
}
fn files_in(dir: &Path) -> Vec<String> {
    let mut names: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
        .collect();
    names.sort();
    names
}

// ── R235: renaming a level that exits lead to ────────────────────────────────

#[test]
fn r235_renaming_a_used_level_asks_first_and_names_every_use() {
    let (_, dir) = project("r235");
    let mut h = open(&dir, "town");
    pick(&mut h, MenuKind::Level, ToolbarAction::RenameLevel);
    answer(&mut h, "city");
    let (title, lines) = question(&h).expect("it asks");
    assert_eq!(title, "Rename town?");
    for place in [
        "It is used in 5 places:",
        "Project Settings: the game starts here",
        "route: the exit of Gate",
        "route: the graph of Sign",
        "caves/deep: the exit of Ladder",
        "scripts/warp.rhai, line 3",
    ] {
        assert!(lines.contains(place), "{place} is not in:\n{lines}");
    }
    assert!(dir.join("town.level").exists(), "nothing has happened yet");
    button(&mut h, 0); // Keep town
    assert!(dir.join("town.level").exists());
    assert_eq!(h.state.grid().name, "town");

    pick(&mut h, MenuKind::Level, ToolbarAction::RenameLevel);
    answer(&mut h, "city");
    button(&mut h, 1); // Rename
    assert!(question(&h).is_none());
    assert!(dir.join("city.level").exists() && !dir.join("town.level").exists());
    assert_eq!(h.state.grid().name, "city");
}

/// What is on the screen counts, saved or not.
#[test]
fn r235_an_exit_in_an_open_level_that_is_not_saved_counts() {
    let (mut h, _) = project("r235_unsaved");
    // The door goes away here, and stays in the file.
    let (x, y) = canvas_pixel_for_grid(&h, 2, 3);
    h.key(Key::Q);
    h.click(x, y);
    pick(&mut h, MenuKind::Edit, ToolbarAction::Delete);
    assert!(h.state.unsaved());
    select_dock_tab(&mut h, PanelId::FileBrowser);
    let n = h.state.file_browser_files().iter().position(|f| f.contains("town.level")).unwrap();
    common::press(&mut h, WidgetId::FileBrowserRow(n));
    h.frame();
    pick(&mut h, MenuKind::Level, ToolbarAction::RenameLevel);
    answer(&mut h, "city");
    let (_, lines) = question(&h).expect("it asks");
    assert!(!lines.contains("the exit of Gate"), "{lines}");
    assert!(lines.contains("the graph of Sign"), "{lines}");
}

#[test]
fn r235_a_level_nobody_uses_is_renamed_without_a_question() {
    let (_, dir) = project("r235_free");
    let mut h = open(&dir, "route");
    pick(&mut h, MenuKind::Level, ToolbarAction::RenameLevel);
    answer(&mut h, "road");
    assert!(question(&h).is_none());
    assert!(dir.join("road.level").exists() && !dir.join("route.level").exists());
}

/// Taking another level's name leads to both questions, and Keep still changes
/// nothing at all.
#[test]
fn r235_a_used_level_that_replaces_another_is_asked_about_as_well() {
    let (_, dir) = project("r235_replace");
    let mut h = open(&dir, "town");
    let before = std::fs::read(dir.join("route.level")).unwrap();
    pick(&mut h, MenuKind::Level, ToolbarAction::RenameLevel);
    answer(&mut h, "route");
    assert_eq!(question(&h).unwrap().0, "That name is taken");
    button(&mut h, 2); // Replace
    assert_eq!(question(&h).unwrap().0, "Rename town?");
    button(&mut h, 0);
    assert_eq!(std::fs::read(dir.join("route.level")).unwrap(), before);
    assert!(dir.join("town.level").exists());
}

// ── R245: deleting a file that is used ───────────────────────────────────────

#[test]
fn r245_deleting_a_used_script_names_every_use() {
    let (mut h, dir) = project("r245");
    delete(&mut h, "scripts", "guard.rhai");
    let (title, lines) = question(&h).expect("it asks");
    assert_eq!(title, "Delete guard.rhai?");
    for place in ["It is used in 2 places:", "route: Guard", "scripts/warp.rhai, line 1"] {
        assert!(lines.contains(place), "{place} is not in:\n{lines}");
    }
    assert!(lines.contains("This cannot be undone."), "{lines}");
    button(&mut h, 0);
    assert!(dir.join("scripts/guard.rhai").exists());
    delete(&mut h, "", "lost.rhai");
    let (_, lines) = question(&h).expect("it asks, as before");
    assert!(!lines.contains("It is used"), "{lines}");
}

#[test]
fn r245_deleting_a_used_level_names_every_use() {
    let (mut h, _) = project("r245_level");
    delete(&mut h, "", "town.level");
    let (_, lines) = question(&h).expect("it asks");
    assert!(lines.contains("It is used in 5 places:"), "{lines}");
    assert!(lines.contains("Project Settings: the game starts here"), "{lines}");
}

/// The Inspector went on showing a script that is gone, as if it were there.
#[test]
fn r245_the_inspector_says_that_a_file_is_gone() {
    let (mut h, dir) = project("r245_gone");
    let (x, y) = canvas_pixel_for_grid(&h, 6, 3);
    h.key(Key::Q);
    h.click(x, y);
    let says = |h: &mut EditorHarness| {
        h.start_recording();
        h.frame();
        h.draw_ops().iter().any(|op| {
            matches!(op, bristlebit::renderer::draw_log::DrawOp::Text { text, .. }
                if text.contains("guard: gone"))
        })
    };
    assert!(!says(&mut h));
    delete(&mut h, "scripts", "guard.rhai");
    button(&mut h, 1);
    assert!(!dir.join("scripts/guard.rhai").exists());
    assert!(says(&mut h));
}

// ── R236: Save As ────────────────────────────────────────────────────────────

/// A plain name was taken for a path, from wherever the program was started.
#[test]
fn r236_save_as_with_a_plain_name_stays_in_the_project() {
    let (mut h, dir) = project("r236");
    let started_in = files_in(Path::new("."));
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAs);
    let EditorMode::Prompt(p) = h.state.mode() else { panic!("no window") };
    assert_eq!(p.text, "route", "it starts with the name, and not with a path");
    answer(&mut h, "tres");
    assert!(dir.join("tres.level").exists());
    assert_eq!(files_in(Path::new(".")), started_in);
    assert!(LevelData::load(&dir.join("tres.level").to_string_lossy()).is_ok());
}

/// Beside the level it came from, and a folder in front counts from the project's.
#[test]
fn r236_save_as_keeps_to_the_folder_or_takes_another_of_the_project() {
    let (_, dir) = project("r236_folder");
    let mut h = open(&dir, "caves/deep");
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAs);
    answer(&mut h, "deeper.level");
    assert!(dir.join("caves/deeper.level").exists(), "with .level typed as well");
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAs);
    answer(&mut h, "mines/shaft");
    assert!(dir.join("mines/shaft.level").exists());
    assert_eq!(h.state.grid().name, "shaft");
}

#[test]
fn r236_no_name_of_a_level_leads_out_of_the_project() {
    let (mut h, dir) = project("r236_out");
    let all = |dir: &Path| (files_in(dir.parent().unwrap()), files_in(dir));
    let before = all(&dir);
    let outside = dir.parent().unwrap().join("evil").to_string_lossy().into_owned();
    let bad = ["../evil", "caves/../../evil", "..\\evil", &outside, "/evil", "a:b", "con", "x."];
    for (menu, action) in [
        (MenuKind::File, ToolbarAction::SaveAs),
        (MenuKind::File, ToolbarAction::NewLevel),
        (MenuKind::Level, ToolbarAction::RenameLevel),
        (MenuKind::File, ToolbarAction::NewScript),
    ] {
        for name in bad {
            pick(&mut h, menu, action.clone());
            answer(&mut h, name);
            assert!(problem(&h).is_some(), "{action:?} took {name}");
            h.key(Key::Escape);
        }
    }
    assert_eq!(all(&dir), before);
}

// ── R253: two tabs with one name ─────────────────────────────────────────────

#[test]
fn r253_save_as_gives_the_level_its_new_name() {
    let (mut h, dir) = project("r253");
    pick(&mut h, MenuKind::File, ToolbarAction::SaveAs);
    answer(&mut h, "route2");
    assert_eq!(h.state.grid().name, "route2");
    assert!(!h.state.unsaved());
    let name = |file: &str| LevelData::load(&dir.join(file).to_string_lossy()).unwrap().name;
    assert_eq!((name("route2.level"), name("route.level")), ("route2".into(), "route".into()));
}

// ── R240: the letter that opens Rename ───────────────────────────────────────

/// An editor that rests looks at the keys every 50 ms, which is three steps in one
/// frame. The second one found the N of the first and took it for a name.
#[test]
fn r240_the_n_that_opens_rename_is_not_typed_in_it() {
    let (mut h, _) = project("r240");
    for steps in 1..=4 {
        h.key_in_one_frame(Key::N, "n", steps);
        h.frame();
        h.frame();
        let EditorMode::Prompt(p) = h.state.mode() else { panic!("no window") };
        assert_eq!(p.text, "route", "after {steps} steps");
        h.type_text("X");
        h.frame();
        let EditorMode::Prompt(p) = h.state.mode() else { panic!("no window") };
        assert!(p.text.contains('X'), "what is typed after it arrives: {}", p.text);
        h.key(Key::Escape);
    }
}
