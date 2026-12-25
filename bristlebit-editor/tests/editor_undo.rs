// bristlebit-editor/tests/editor_undo.rs — 7C-6 (docs/bristlebit-master-plan.md
// §5.3, D18): LevelGrid determinism and undo batching regression tests,
// driven through `EditorHarness` (tests/common/mod.rs). Split out of
// tests/editor_input.rs (7C-5's own suite) purely to keep both files under
// CLAUDE.md's 750-line hard limit — no behavioral change, and both share
// the same `common` module (menu/canvas helpers included).

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit_editor::editor::ui::{MenuKind, ToolKind, ToolbarAction, WidgetId};
use bristlebit_editor::editor::{EditorMode, PaletteField};
use common::{
    canvas_pixel_for_grid, click_menu_item, ensure_workspace_root_cwd, open_menu, select_dock_tab,
    EditorHarness,
};

// ── 7C-6: LevelGrid determinism and undo batching (D18) ─────────────────────

#[test]
fn a_50_cell_freehand_paint_stroke_batches_into_one_undo_step() {
    let mut h = EditorHarness::new();
    let mut path = Vec::new();
    for x in 1..26 {
        path.push(canvas_pixel_for_grid(&h, x, 5));
    }
    for x in 1..26 {
        path.push(canvas_pixel_for_grid(&h, x, 6));
    }
    assert_eq!(path.len(), 50);

    h.drag_through(&path);

    assert_eq!(h.state.grid().tiles.len(), 50, "the whole stroke must have painted all 50 cells");
    assert_eq!(h.state.undo_len(), 1, "a whole freehand stroke must be exactly one undo step");

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(h.state.grid().tiles.len(), 0, "one undo must restore all 50 cells to empty");
}

#[test]
fn drag_erase_batches_into_one_undo_step() {
    // 7C-6 (master plan §5.3, D18): a right-held drag-erase (brush size 1)
    // used to push one command per cell touched, same class of bug as
    // freehand paint above.
    let mut h = EditorHarness::new();
    let path: Vec<(f32, f32)> = (1..11).map(|x| canvas_pixel_for_grid(&h, x, 5)).collect();
    h.drag_through(&path);
    assert_eq!(h.state.grid().tiles.len(), 10);
    assert_eq!(h.state.undo_len(), 1, "the paint stroke that set this up must be one undo step");

    h.drag_button_through(bristlebit::mouse::MouseButton::Right, &path);

    assert_eq!(h.state.grid().tiles.len(), 0, "the drag-erase must have erased all 10 cells");
    assert_eq!(
        h.state.undo_len(),
        2,
        "the whole erase drag must be exactly one MORE undo step (paint + erase = 2 total)"
    );

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(h.state.grid().tiles.len(), 10, "one undo must restore all 10 erased cells at once");
}

#[test]
fn scatter_paint_batches_into_at_most_one_undo_step() {
    // 7C-6 (master plan §5.3, D18): scatter's per-cell coin flip (this
    // step's own replacement for the old, accidentally-undo-length-keyed
    // "randomness" — see canvas.rs's own comment) makes exactly how many
    // of these 30 cells get painted non-deterministic, but the whole
    // Alt+drag must still collapse into at most one undo step, never one
    // per painted cell.
    let mut h = EditorHarness::new();
    let path: Vec<(f32, f32)> = (1..31).map(|x| canvas_pixel_for_grid(&h, x, 5)).collect();

    h.press_key(Key::LeftAlt);
    h.drag_through(&path);
    h.release_key(Key::LeftAlt);

    assert!(
        h.state.undo_len() <= 1,
        "a whole scatter drag must be AT MOST one undo step, got {}",
        h.state.undo_len()
    );
}

#[test]
fn adding_a_graph_node_then_undoing_removes_it() {
    // 7C-6 (master plan §5.3, D18): graph edits had zero undo support at
    // all before this step.
    use bristlebit_editor::editor::ui::InspectorField;

    let mut h = EditorHarness::new();
    let (cx, cy) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(cx, cy); // paint a tile to attach a graph to
    assert_eq!(h.state.grid().tiles.len(), 1);

    open_menu(&mut h, MenuKind::Tools);
    click_menu_item(&mut h, MenuKind::Tools, |a| matches!(a, ToolbarAction::EnterInspect));
    let object = common::make_object(&mut h, 5, 5);
    assert!(matches!(h.state.mode(), EditorMode::Inspect));

    common::click_field(&mut h, InspectorField::GraphBtn);
    h.frame();
    assert!(
        matches!(h.state.mode(), EditorMode::Graph),
        "clicking GraphBtn must open the graph editor"
    );

    let node_count =
        |h: &EditorHarness| h.state.grid().objects[&object].graph.as_ref().map(|g| g.nodes.len());
    assert_eq!(node_count(&h), Some(0), "a freshly attached graph must start empty");

    let undo_before = h.state.undo_len();
    h.right_click(cx, cy); // open the node palette (cursor defaults to the first selectable entry, "OnStart")
    h.key(Key::Enter); // commit it
    h.frame();
    assert_eq!(node_count(&h), Some(1), "adding a node from the palette must add exactly one node");
    assert_eq!(h.state.undo_len(), undo_before + 1, "adding a node must be exactly one undo step");

    // On the map, where it is a step of the level like any other. On the page of the
    // graph: `r177_…` in `editor_graph_page.rs`.
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)));

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(node_count(&h), Some(0), "undoing the add must remove the node");
}

#[test]
fn deleting_a_named_spawn_via_the_context_menu_is_undoable() {
    // 7C-6 (master plan §5.3, D18): hierarchy Duplicate/Delete had no undo
    // support at all before this step.
    use bristlebit_editor::editor::ui::HierarchySelection;

    let mut h = EditorHarness::new();

    open_menu(&mut h, MenuKind::Level);
    click_menu_item(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::AddNamedSpawn));
    h.type_text("Enemy");
    h.key(Key::Enter);
    assert!(matches!(h.state.mode(), EditorMode::PlaceSpawn(_)));

    let (cx, cy) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(cx, cy);
    assert_eq!(h.state.grid().spawns.len(), 1, "clicking must have placed the named spawn");

    let row_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::HierarchyRow(HierarchySelection::Spawn(0)))
        .expect("the named spawn's Hierarchy row was not drawn");
    h.right_click(row_rect.x + 1.0, row_rect.y + 1.0);
    assert!(
        h.state.context_menu().is_some(),
        "right-clicking a hierarchy row must open its context menu"
    );

    // A Spawn selection's context menu is built (`context.rs`)
    // as ["Focus Camera", "Duplicate", "Delete"] — index 2 is "Delete".
    let delete_idx = 2;
    let item_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::ContextMenuRow(delete_idx))
        .expect("context menu row 2 (\"Delete\") was not drawn");
    h.click(item_rect.x + 1.0, item_rect.y + 1.0);
    h.frame();

    assert_eq!(h.state.grid().spawns.len(), 0, "Delete must remove the named spawn");

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(h.state.grid().spawns.len(), 1, "undo must restore the deleted spawn");
}

#[test]
fn r132_undoing_a_level_resize_restores_every_spawn() {
    let mut h = EditorHarness::new();
    let place = |h: &mut EditorHarness, name: &str, x: i32, y: i32| {
        open_menu(h, MenuKind::Level);
        click_menu_item(h, MenuKind::Level, |a| matches!(a, ToolbarAction::AddNamedSpawn));
        h.type_text(name);
        h.key(Key::Enter);
        let (cx, cy) = canvas_pixel_for_grid(h, x, y);
        h.click(cx, cy);
    };
    place(&mut h, "near", 2, 2);
    place(&mut h, "far", 15, 8);
    // An object is lost and brought back in the same way.
    let (cx, cy) = canvas_pixel_for_grid(&h, 12, 7);
    h.click(cx, cy);
    common::make_object(&mut h, 12, 7);
    let undo = |h: &mut EditorHarness, key: Key| {
        h.press_key(Key::LeftCtrl);
        h.press_key(key);
        h.release_key(key);
        h.release_key(Key::LeftCtrl);
    };
    let spawns =
        |h: &EditorHarness| (h.state.grid().objects.clone(), h.state.grid().spawns.clone());
    let before = spawns(&h);
    assert_eq!(before.1.len(), 2);

    open_menu(&mut h, MenuKind::Level);
    click_menu_item(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::ResizeLevel));
    h.type_text("5");
    h.key(Key::Tab);
    h.type_text("4");
    h.key(Key::Enter);
    let small = spawns(&h);
    assert_eq!(h.state.grid().width, 5);
    assert_eq!(small.1.len(), 1, "the far spawn is outside a 5x4 level");
    assert!(small.0.is_empty(), "and so is the object");

    undo(&mut h, Key::Z);
    assert_eq!(spawns(&h), before, "undo must bring both back");
    undo(&mut h, Key::Y);
    assert_eq!(spawns(&h), small, "redo resizes again");
}

/// R228: what was outside of a level, as in some old ones, was lost when the level
/// was made bigger, so that it was inside, and that was undone.
#[test]
fn r228_undoing_a_bigger_level_keeps_what_was_outside_before() {
    use bristlebit_editor::editor::{grid::LevelGrid, EditorState};
    use bristlebit_sim::level::ObjectRecord;
    ensure_workspace_root_cwd();
    let mut grid = LevelGrid::new(10, 8);
    for (name, x) in [("near", 3.0), ("outside", 14.0), ("far away", 90.0)] {
        grid.add_object(ObjectRecord { name: name.into(), ..ObjectRecord::new(x, 2.0, 1) });
        grid.spawns.push((name.into(), x, 2.0));
    }
    let path = std::env::temp_dir().join(format!("bristlebit-r228-{}.level", std::process::id()));
    let path = path.to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.frame();
    let level = |h: &EditorHarness| h.state.grid().to_level_data().to_ron().unwrap();
    let before = level(&h);

    open_menu(&mut h, MenuKind::Level);
    click_menu_item(&mut h, MenuKind::Level, |a| matches!(a, ToolbarAction::ResizeLevel));
    h.type_text("20");
    h.key(Key::Enter);
    let bigger = level(&h);
    assert_eq!((h.state.grid().width, h.state.grid().objects.len()), (20, 3));
    for _ in 0..2 {
        h.ctrl(Key::Z);
        assert_eq!(level(&h), before, "exactly what was there");
        h.ctrl(Key::Y);
        assert_eq!(level(&h), bigger, "and redo makes it bigger again");
    }
    let _ = std::fs::remove_file(&path);
}

#[test]
fn adding_a_palette_item_via_the_new_button_is_undoable() {
    // 7C-6 (master plan §5.3, D18): palette edits had no undo support at
    // all before this step.
    let mut h = EditorHarness::new();

    assert!(
        h.state.panels().is_drawn(bristlebit_editor::editor::panel::PanelId::Palette),
        "the Palette panel is open from the start"
    );

    let before_count = h.state.palette_tile_count();
    let new_btn_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::PaletteNewBtn)
        .expect("the Palette panel's [+ New] button was not drawn");
    h.click(new_btn_rect.x + 1.0, new_btn_rect.y + 1.0);

    assert_eq!(
        h.state.palette_tile_count(),
        before_count + 1,
        "clicking [+ New] must add exactly one palette item"
    );

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(
        h.state.palette_tile_count(),
        before_count,
        "undo must remove the new palette item again"
    );
}

#[test]
fn editing_a_palette_item_in_its_editor_is_undoable() {
    // The palette editor's own path, distinct from
    // the docked panel's standalone [+ New] button tested above. R65
    // (7D-3, master plan §5.4) gave every field/toggle/button its own
    // `WidgetId`, so this now clicks through `rect_of` like every other
    // migrated modal, instead of the raw cell position the old
    // `mx`/`my`/`cx` cell math (since removed) used to require.
    let mut h = EditorHarness::new();

    let edit_btn_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::PaletteEditBtn)
        .expect("the Palette panel's [Edit] button was not drawn");
    h.click(edit_btn_rect.x + 1.0, edit_btn_rect.y + 1.0);
    h.frame(); // chosen while drawing, done in the next step
    assert!(matches!(h.state.mode(), EditorMode::PaletteEditor));

    let undo_before = h.state.undo_len();

    // Toggle "solid".
    let solid_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::TileField(PaletteField::Solid))
        .expect("the palette editor's Solid toggle was not drawn");
    h.click(solid_rect.x + 1.0, solid_rect.y + 1.0);

    // Saved or not, leaving the page keeps the change.
    h.key(Key::Escape);
    assert!(matches!(h.state.mode(), EditorMode::Paint(ToolKind::Paint)));
    h.frame();
    assert_eq!(h.state.undo_len(), undo_before + 1, "one change, one step to undo");

    h.press_key(Key::LeftCtrl);
    h.press_key(Key::Z);
    h.release_key(Key::Z);
    h.release_key(Key::LeftCtrl);
    assert_eq!(h.state.undo_len(), undo_before, "undo must take that change back");
}

// ── 7C-6: confirm before destructive actions ─────────────────────────────────

/// Right-clicks `victim`'s File Browser row and clicks "Delete" — items =
/// `["New Level", "New Script", "New Folder", "Delete"]` for a file row
/// (`context.rs`), so "Delete" is index 3. Leaves the confirm
/// modal open; the caller decides Y or N.
fn open_delete_file_confirm(h: &mut EditorHarness) {
    let row_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::FileBrowserRow(0))
        .expect("the victim file's row was not drawn");
    h.right_click(row_rect.x + 1.0, row_rect.y + 1.0);
    assert!(h.state.context_menu().is_some());

    let delete_row = h
        .state
        .ui_frame()
        .rect_of(WidgetId::ContextMenuRow(3))
        .expect("context menu row 3 (\"Delete\") was not drawn");
    h.click(delete_row.x + 1.0, delete_row.y + 1.0);
    h.frame();
    assert!(
        matches!(h.state.mode(), EditorMode::Question(_)),
        "clicking Delete must ask first, not delete immediately"
    );
}

fn setup_delete_file_harness(label: &str) -> (EditorHarness, std::path::PathBuf) {
    // `label` keeps each caller's temp dir distinct — `cargo test` runs
    // tests concurrently in threads sharing one process, so two tests
    // both keyed only by `process::id()` would race on the same path.
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("editor_input_delete_file_repro_{label}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    let victim = dir.join("victim.rhai");
    std::fs::write(&victim, "fn on_update(id, ctx) {}\n").expect("victim file must be writable");

    let mut h = EditorHarness::new();
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    // The File Browser is visible by default (7D layout default), but
    // Console is the initially active bottom tab — select FileBrowser's
    // own tab so its rows actually render.
    select_dock_tab(&mut h, bristlebit_editor::editor::panel::PanelId::FileBrowser);
    (h, victim)
}

#[test]
fn deleting_a_file_from_the_browser_confirms_first_and_declining_keeps_it() {
    // Found live (7C-6, master plan §5.3): `ContextMenuAction::DeleteFile`
    // used to delete immediately, with no confirmation at all.
    let (mut h, victim) = setup_delete_file_harness("decline");
    open_delete_file_confirm(&mut h);
    assert!(victim.exists(), "the file must still exist until the modal is confirmed");

    h.key(Key::Enter); // the amber button is Keep
    assert!(victim.exists(), "Keep must leave the file alone");
    assert!(!matches!(h.state.mode(), EditorMode::Question(_)));
}

#[test]
fn confirming_a_file_delete_actually_deletes_it() {
    let (mut h, victim) = setup_delete_file_harness("confirm");
    open_delete_file_confirm(&mut h);
    h.key(Key::Tab);
    h.key(Key::Enter);
    assert!(!victim.exists(), "confirming must actually delete the file");
}

#[test]
fn switching_levels_with_nothing_unsaved_does_not_confirm() {
    // 7C-6 (master plan §5.3): used to always show the "Switch Level?"
    // modal, even with nothing to lose.
    ensure_workspace_root_cwd(); // before EditorState::new, below — see its own doc comment
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join("editor_input_switch_level_no_confirm_repro");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    let other_path = dir.join("other.level");
    bristlebit_editor::editor::grid::LevelGrid::new(4, 4)
        .to_level_data()
        .save(other_path.to_str().unwrap())
        .expect("seed level must save");

    let current_path = dir.join("current.level").to_string_lossy().into_owned();
    let mut h =
        EditorHarness::with_state(bristlebit_editor::editor::EditorState::new(&current_path));
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    assert!(!h.state.unsaved(), "a freshly opened level starts unmodified");

    // The File Browser is visible by default (7D layout default), but
    // Console is the initially active bottom tab — select FileBrowser's
    // own tab so its rows actually render.
    select_dock_tab(&mut h, bristlebit_editor::editor::panel::PanelId::FileBrowser);

    let row_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::FileBrowserRow(0))
        .expect("other.level's row was not drawn");
    h.click(row_rect.x + 1.0, row_rect.y + 1.0);

    assert!(
        !matches!(h.state.mode(), EditorMode::Question(_)),
        "switching with nothing unsaved must not ask anything"
    );
    assert_eq!(
        h.state.grid().width,
        4,
        "the switch must have happened directly, with no confirm step"
    );
}

/// Until step 1-15 this asked first, because the level that was left was gone.
/// Now it stays open, with its changes and its undo.
#[test]
fn switching_levels_with_unsaved_edits_keeps_them() {
    let (mut h, _dir) = two_levels("switch_level_keeps", 4, 4);
    let (cx, cy) = canvas_pixel_for_grid(&h, 5, 5);
    h.click(cx, cy);
    assert!(h.state.unsaved());

    click_first_file(&mut h);
    assert!(!matches!(h.state.mode(), EditorMode::Question(_)), "nothing is lost, so why ask");
    assert_eq!(h.state.grid().width, 4, "the other level");
    assert!(!h.state.unsaved(), "which has no changes");
    assert_eq!(h.state.undo_len(), 0);
}

/// A folder with `other.level`, open in the editor beside a level of its own
/// that has not been saved.
fn two_levels(tag: &str, w: usize, h: usize) -> (EditorHarness, std::path::PathBuf) {
    ensure_workspace_root_cwd(); // before EditorState::new, below — see its own doc comment
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("editor_undo_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    bristlebit_editor::editor::grid::LevelGrid::new(w, h)
        .to_level_data()
        .save(dir.join("other.level").to_str().unwrap())
        .expect("seed level must save");
    let current = dir.join("current.level").to_string_lossy().into_owned();
    let mut h = EditorHarness::with_state(bristlebit_editor::editor::EditorState::new(&current));
    h.state.open_project_folder(dir.to_string_lossy().into_owned());
    (h, dir)
}

/// Clicks the first file in the Files panel.
fn click_first_file(h: &mut EditorHarness) {
    select_dock_tab(h, bristlebit_editor::editor::panel::PanelId::FileBrowser);
    let row = h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(0)).expect("row drawn");
    h.click(row.x + 1.0, row.y + 1.0);
}

/// R104: the click that switches levels used to paint the selected tile onto the
/// NEW level while the button was still held. The freshly loaded level showed
/// as edited before anyone touched it.
#[test]
fn r104_the_click_that_switches_levels_does_not_paint_on_the_new_level() {
    let (mut h, _dir) = two_levels("r104", 60, 40);
    select_dock_tab(&mut h, bristlebit_editor::editor::panel::PanelId::FileBrowser);
    let row = h.state.ui_frame().rect_of(WidgetId::FileBrowserRow(0)).expect("row drawn");
    let (cx, cy) = canvas_pixel_for_grid(&h, 5, 5);
    h.press_left_at(row.x + 1.0, row.y + 1.0);
    h.move_held(cx, cy); // a real click is held for a few frames
    h.move_held(cx + 20.0, cy);
    h.release_left();
    h.frame();
    assert_eq!(h.state.grid().width, 60, "the switch happened");
    assert!(!h.state.unsaved(), "R104: the freshly loaded level is untouched");
    assert_eq!(h.state.undo_len(), 0);
}

// ── Repro: user report, 2026-09-12 — switching levels with an unsaved
// script edit (no grid edit at all) silently discarded it. Since step 1-15 the
// script simply stays open ─────────────────────────────────────────────────

#[test]
fn switching_levels_with_only_an_unsaved_script_edit_keeps_it() {
    ensure_workspace_root_cwd(); // before EditorState::new, below — see its own doc comment
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join("editor_input_switch_level_script_confirm_repro");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
    let other_path = dir.join("other.level");
    bristlebit_editor::editor::grid::LevelGrid::new(4, 4)
        .to_level_data()
        .save(other_path.to_str().unwrap())
        .expect("seed level must save");
    std::fs::write(dir.join("player.rhai"), "fn on_update(id, ctx) {}\n")
        .expect("test script file must be writable");

    let current_path = dir.join("current.level").to_string_lossy().into_owned();
    let mut h =
        EditorHarness::with_state(bristlebit_editor::editor::EditorState::new(&current_path));
    h.state.open_project_folder(dir.to_string_lossy().into_owned());

    // The File Browser is visible by default (7D layout default), but
    // Console is the initially active bottom tab — select FileBrowser's
    // own tab so its rows actually render.
    select_dock_tab(&mut h, bristlebit_editor::editor::panel::PanelId::FileBrowser);

    let script_row = h
        .state
        .file_browser_files()
        .iter()
        .position(|f| f.contains("player.rhai"))
        .expect("player.rhai must be listed");
    let script_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::FileBrowserRow(script_row))
        .expect("player.rhai's row was not drawn");
    h.click(script_rect.x + 1.0, script_rect.y + 1.0);
    assert!(
        matches!(h.state.mode(), EditorMode::Script),
        "clicking player.rhai must open the script editor"
    );

    h.type_text("// edited");
    assert!(h.state.script_unsaved(), "typing into the script buffer must mark it dirty");
    h.key(Key::Escape); // back to Paint — the level itself was never touched
    assert!(!h.state.unsaved(), "no grid edit was made");
    assert!(h.state.script_unsaved(), "the script edit is still unsaved after leaving fullscreen");

    // File Browser is already visible from the toggle above — leaving it
    // fullscreen (Escape) doesn't hide it again, unlike the toggle menu
    // item, which would close it if clicked a second time here.
    h.frame();

    let level_row = h
        .state
        .file_browser_files()
        .iter()
        .position(|f| f.contains("other.level"))
        .expect("other.level must be listed");
    let level_rect = h
        .state
        .ui_frame()
        .rect_of(WidgetId::FileBrowserRow(level_row))
        .expect("other.level's row was not drawn");
    h.click(level_rect.x + 1.0, level_rect.y + 1.0);

    assert_eq!(h.state.grid().width, 4, "the other level");
    assert!(h.state.script_unsaved(), "the script is still open");
    assert!(h.state.script_buffer().join("").contains("// edited"));
}

/// R206: a stroke whose release was not noticed stayed open, and whatever was
/// done next went into the undo list before it. Undo then took things back in
/// the wrong order, and a painted tile could not be taken away any more.
#[test]
fn r206_a_stroke_let_go_between_two_steps_is_a_step_of_its_own() {
    let mut h = EditorHarness::new();
    let is_there = |h: &EditorHarness| h.state.grid().get(5, 5, 1).is_some();
    let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
    h.press_left_at(x, y);
    h.release_left_between_steps();
    assert_eq!(h.state.undo_len(), 1, "the stroke ended when the button came up");
    h.key(Key::Delete); // erases the tile under the mouse
    assert!(!is_there(&h));
    assert_eq!(h.state.undo_len(), 2);
    h.ctrl(Key::Z);
    assert!(is_there(&h), "the erasing is undone first");
    h.ctrl(Key::Z);
    assert!(!is_there(&h), "and then the painting");
}
