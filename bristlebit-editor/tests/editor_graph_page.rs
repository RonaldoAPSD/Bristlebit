// tests/editor_graph_page.rs — the page of the node graph (step 1-17, part 7b): its
// size, its undo, what happens when its tile is gone, and that nothing half done is
// lost. That a graph built here works in the game is in `editor_graph.rs`.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::{Color, DisplayScale};
use bristlebit_editor::editor::graph_nodes::NODES;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::pages::PageId;
use bristlebit_editor::editor::panel::{PanelId, Place};
use bristlebit_editor::editor::prefs::{EditorPrefs, PrefsStore, UiScaleChoice};
use bristlebit_editor::editor::ui::{HierarchySelection, Page, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::graph::{ports_for, NodeGraph, NodeId, NodeKind, PortDir};
use bristlebit_sim::level::old::TileRecord;
use bristlebit_sim::level::LevelData;
use common::{click_page, press, EditorHarness};
use std::path::{Path, PathBuf};

fn text(value: &str) -> NodeKind {
    NodeKind::StringLit { value: value.into() }
}

/// A graph as the editor made them before this page: 20 cells wide each, side by
/// side and one right under the other, and one to the left of nothing.
fn old_graph() -> NodeGraph {
    let mut graph = NodeGraph::default();
    let start = graph.add_node(NodeKind::OnStart, 2, 2);
    let log = graph.add_node(NodeKind::Log, 22, 2);
    graph.add_node(text("under it"), 22, 6);
    let hello = graph.add_node(text("hello"), -24, 2);
    graph.add_node(NodeKind::GetVar { name: "hp".into() }, -24, 5);
    assert!(graph.add_edge(start, 0, log, 0) && graph.add_edge(hello, 0, log, 1));
    graph
}

fn tile(x: i32, tag: &str, graph: Option<NodeGraph>) -> TileRecord {
    let mut tile = TileRecord::new(x, 5, 1, 's', Color::White, Color::Reset, false, true, tag);
    tile.graph = graph;
    tile
}

fn write_level(path: &Path, tiles: Vec<TileRecord>) {
    let mut grid = LevelGrid::new(12, 8);
    for tile in tiles {
        grid.place(tile.x, tile.y, tile.layer, tile);
    }
    grid.to_level_data().save(path.to_str().unwrap()).unwrap();
}

/// A level with an elder that has an old graph, and a sign that has none.
fn level(tag: &str) -> PathBuf {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("graph_page_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("a.rhai"), "let a = 1;\n").unwrap();
    let path = dir.join("m.level");
    write_level(&path, vec![tile(5, "elder", Some(old_graph())), tile(8, "sign", None)]);
    path
}

const ELDER: HierarchySelection = HierarchySelection::Tile { x: 5, y: 5, layer: 1 };
const SIGN: HierarchySelection = HierarchySelection::Tile { x: 8, y: 5, layer: 1 };

fn open_with(path: &Path, prefs: EditorPrefs) -> EditorHarness {
    let state = EditorState::load(path.to_str().unwrap()).unwrap();
    let state = state.with_prefs(PrefsStore::InMemory(prefs));
    let display = DisplayScale { render_scale: 2, os_scale_factor: 1.0 };
    let mut h = EditorHarness::with_state_and_display(state, display);
    h.state.open_project_folder(path.parent().unwrap().to_string_lossy().into_owned());
    h.frame();
    press(&mut h, WidgetId::HierarchyRow(ELDER));
    click_page(&mut h, Page::Graph);
    assert_eq!(h.state.page(), PageId::Graph);
    h
}
fn open(tag: &str) -> (EditorHarness, PathBuf) {
    let path = level(tag);
    (open_with(&path, EditorPrefs::default()), path)
}

fn graph(h: &EditorHarness) -> &NodeGraph {
    h.state.grid().get(5, 5, 1).unwrap().graph.as_ref().unwrap()
}
fn all(h: &EditorHarness) -> String {
    format!("{:?}", graph(h))
}
fn is_there(h: &EditorHarness, id: NodeId) -> bool {
    graph(h).get(id).is_some()
}
fn value(h: &EditorHarness, id: NodeId) -> String {
    match &graph(h).get(id).unwrap().kind {
        NodeKind::StringLit { value } => value.clone(),
        other => panic!("{other:?}"),
    }
}
fn at(h: &EditorHarness, id: NodeId) -> (i32, i32) {
    graph(h).get(id).map(|n| (n.x, n.y)).unwrap()
}

fn texts(h: &mut EditorHarness) -> Vec<String> {
    h.start_recording();
    h.frame();
    let ops = h.draw_ops().iter();
    ops.filter_map(|op| match op {
        DrawOp::Text { text, .. } => Some(text.clone()),
        _ => None,
    })
    .collect()
}
fn shows(h: &mut EditorHarness, words: &str) -> bool {
    texts(h).iter().any(|t| t.contains(words))
}

fn click_node(h: &mut EditorHarness, id: NodeId) {
    let r = h.state.graph_node_place(id).unwrap();
    h.click(r.x + r.w / 2.0, r.y + 6.0);
    h.frame();
    assert_eq!(h.state.graph_selected(), Some(id));
}
fn port(h: &EditorHarness, id: NodeId, label: &str, dir: PortDir) -> (f32, f32) {
    let ports = ports_for(&graph(h).get(id).unwrap().kind);
    let n = ports.iter().position(|p| p.label == label && p.dir == dir).unwrap();
    h.state.graph_port_place(id, n).unwrap()
}
/// Takes hold of a node and moves it 5 cells to the right, without letting go.
fn drag_node(h: &mut EditorHarness, id: NodeId) {
    let (r, k) = (h.state.graph_node_place(id).unwrap(), h.state.kit_pixels());
    h.press_left_at(r.x + 30.0 * k, r.y + 10.0 * k);
    h.move_held(r.x + 80.0 * k, r.y + 10.0 * k);
}
/// Types in the value of the third node, `under it`, without Enter.
fn type_value(h: &mut EditorHarness, new: &str) {
    click_node(h, 2);
    press(h, WidgetId::GraphValue);
    h.type_text(new);
}

/// Every size of Edit > Editor Settings.
const SIZES: [UiScaleChoice; 5] = [
    UiScaleChoice::Fixed(1),
    UiScaleChoice::OnePointFive,
    UiScaleChoice::Fixed(2),
    UiScaleChoice::Fixed(3),
    UiScaleChoice::Fixed(4),
];

// ── Opening ──────────────────────────────────────────────────────────────────

#[test]
fn opening_a_graph_changes_nothing() {
    let (mut h, path) = open("opening");
    let file = std::fs::read(&path).unwrap();
    let before = format!("{:?}", old_graph());
    assert_eq!(all(&h), before, "no node moved");
    for id in 0..5 {
        click_node(&mut h, id);
    }
    h.key(Key::Escape);
    click_page(&mut h, Page::Graph);
    h.key(Key::Escape);
    assert_eq!(all(&h), before);
    assert!(!h.state.unsaved(), "the level is not marked as changed");
    assert_eq!(h.state.undo_len(), 0);
    assert_eq!(std::fs::read(&path).unwrap(), file);
}

/// Graphs made before this page have nodes side by side. All of them are on the
/// screen, and none lies on another.
#[test]
fn an_old_graph_can_be_read_at_every_size() {
    let path = level("old");
    for ui_scale in SIZES {
        let mut h = open_with(&path, EditorPrefs { ui_scale, ..EditorPrefs::default() });
        let places: Vec<_> = (0..5).map(|id| h.state.graph_node_place(id).unwrap()).collect();
        let area = h.state.panels().viewport().content_rect();
        let k = h.state.ui_space().pt_to_logical();
        for (n, a) in places.iter().enumerate() {
            assert!(a.x >= area.x * k && a.y >= area.y * k, "{ui_scale:?}: node {n} is cut off");
            for (m, b) in places.iter().enumerate().skip(n + 1) {
                let apart =
                    a.x + a.w <= b.x || b.x + b.w <= a.x || a.y + a.h <= b.y || b.y + b.h <= a.y;
                assert!(apart, "{ui_scale:?}: {n} and {m} lie on each other");
            }
        }
        let all = texts(&mut h);
        for words in ["On Start", "Log", "String Literal", "hello", "under it", "hp"] {
            assert!(all.iter().any(|t| t == words), "{ui_scale:?}: {words} is not in {all:?}");
        }
    }
}

/// R79: the graph was drawn in cells of 8 by 16, whatever size the interface had.
#[test]
fn r79_the_graph_has_the_size_of_the_interface() {
    let path = level("r79");
    let mut sizes = Vec::new();
    for ui_scale in SIZES {
        let mut h = open_with(&path, EditorPrefs { ui_scale, ..EditorPrefs::default() });
        let r = h.state.graph_node_place(0).unwrap();
        assert_eq!(r.w, 174.0 * h.state.kit_pixels(), "{ui_scale:?}");
        sizes.push((r.w, h.state.ui_space().ui_scale()));

        // Everything is where it is drawn: a node, a port, a drag and a value.
        click_node(&mut h, 1);
        let from = port(&h, 0, "Out", PortDir::Out);
        let to = port(&h, 1, "In", PortDir::In);
        h.drag(from, to);
        assert_eq!(graph(&h).edges.len(), 1, "{ui_scale:?}: the same wire took it away");
        h.drag(from, to);
        assert_eq!(graph(&h).edges.len(), 2, "{ui_scale:?}: and drew it again");
        drag_node(&mut h, 2);
        h.release_left();
        assert_eq!(at(&h, 2), (27, 6), "{ui_scale:?}");
        type_value(&mut h, "big");
        h.key(Key::Enter);
        h.frame();
        assert_eq!(value(&h, 2), "big", "{ui_scale:?}");
    }
    // Up to 2x the letters are as small as they can be read, as everywhere.
    assert_eq!((sizes[3].0, sizes[4].0), (sizes[2].0 * 1.5, sizes[2].0 * 2.0), "{sizes:?}");
}

#[test]
fn the_page_has_its_panels() {
    let (mut h, _) = open("panels");
    assert_eq!(h.state.panels().tabs(Place::LeftTop), [PanelId::Hierarchy]);
    assert_eq!(h.state.panels().tabs(Place::LeftBottom), [PanelId::Palette]);
    assert_eq!(h.state.panels().tabs(Place::Bottom), [PanelId::Console, PanelId::FileBrowser]);
    let all = texts(&mut h);
    for words in ["Graph: elder", "Nodes", "[-] Events", "[ Tidy ]", "5 nodes", ":tidy"] {
        assert!(all.iter().any(|t| t.contains(words)), "{words} is not in {all:?}");
    }
}

// ── Values ───────────────────────────────────────────────────────────────────

#[test]
fn a_click_only_selects_and_the_value_is_typed_in_the_inspector() {
    let (mut h, _) = open("values");
    let before = all(&h);
    let r = h.state.graph_node_place(2).unwrap();
    h.click(r.x + 20.0, r.y + r.h - 8.0); // on its value
    h.type_text("zz9");
    h.key(Key::Enter);
    assert_eq!(all(&h), before, "nothing is typed into a node that is only clicked");
    assert_eq!(h.state.graph_selected(), Some(2));
    let words = texts(&mut h);
    assert!(words.iter().filter(|t| *t == "under it").count() == 2, "it starts with that");
    // End, and not all of it again.
    press(&mut h, WidgetId::GraphValue);
    h.key(Key::End);
    h.type_text("!");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(value(&h, 2), "under it!");
    assert_eq!(h.state.undo_len(), 1);
    // One without a value says so.
    click_node(&mut h, 0);
    assert!(shows(&mut h, "Nothing is typed into this one."));
}

// ── Undo ─────────────────────────────────────────────────────────────────────

/// R177: Ctrl+Z and Ctrl+Y did nothing here.
#[test]
fn r177_undo_and_redo_work_on_the_graph_page() {
    let (mut h, _) = open("r177");
    let mut states = vec![all(&h)];
    drag_node(&mut h, 2);
    h.release_left();
    states.push(all(&h));
    type_value(&mut h, "new");
    h.key(Key::Enter);
    h.frame();
    states.push(all(&h));
    click_node(&mut h, 3);
    h.key(Key::Delete);
    states.push(all(&h));
    h.key(Key::T);
    states.push(all(&h));
    assert_eq!(h.state.undo_len(), 4);
    for want in states.iter().rev().skip(1) {
        h.ctrl(Key::Z);
        assert_eq!(&all(&h), want);
        assert_eq!(h.state.page(), PageId::Graph);
    }
    assert!(!h.state.unsaved(), "back at what is in the file");
    for want in &states[1..] {
        h.ctrl(Key::Y);
        assert_eq!(&all(&h), want);
    }
}

/// Undo here is only about this graph. Any other step changes nothing, and says so.
#[test]
fn undo_leaves_steps_alone_that_are_about_something_else() {
    let (mut h, _) = open("undo_other");
    let level = |h: &EditorHarness| h.state.grid().to_level_data().to_ron().unwrap();
    let refused = |h: &mut EditorHarness, key: Key, what: &str| {
        let (before, steps) = (level(h), (h.state.undo_len(), h.state.redo_len()));
        h.ctrl(key);
        assert_eq!(level(h), before, "{what}");
        assert_eq!((h.state.undo_len(), h.state.redo_len()), steps, "{what}");
        assert_eq!(h.state.page(), PageId::Graph, "{what}");
        assert!(shows(h, "is not about this graph"), "{what}");
    };
    // Another tile.
    h.key(Key::Escape);
    let (x, y) = common::canvas_pixel_for_grid(&h, 2, 2);
    h.key(Key::B);
    h.click(x, y);
    press(&mut h, WidgetId::HierarchyRow(ELDER));
    click_page(&mut h, Page::Graph);
    refused(&mut h, Key::Z, "a painted tile");
    // Taken back on the map, it is the next step to redo.
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    press(&mut h, WidgetId::HierarchyRow(ELDER));
    click_page(&mut h, Page::Graph);
    refused(&mut h, Key::Y, "redoing it");

    // The same tile, but its tag.
    h.key(Key::Escape);
    press(&mut h, WidgetId::HierarchyRow(ELDER));
    common::click_field(&mut h, bristlebit_editor::editor::ui::InspectorField::Tag);
    h.type_text("wise");
    h.key(Key::Enter);
    h.frame();
    click_page(&mut h, Page::Graph);
    refused(&mut h, Key::Z, "its tag");
    // A step of its own on top of that can be undone, and then it stops again.
    click_node(&mut h, 0);
    h.key(Key::Delete);
    h.ctrl(Key::Z);
    assert!(is_there(&h, 0));
    refused(&mut h, Key::Z, "the tag under it");
}

/// The step that made the graph is about more than the graph: without it there would
/// be nothing to show.
#[test]
fn undo_does_not_take_the_graph_itself_away() {
    let (mut h, _) = open("undo_added");
    h.key(Key::Escape);
    press(&mut h, WidgetId::HierarchyRow(SIGN));
    common::click_field(&mut h, bristlebit_editor::editor::ui::InspectorField::GraphBtn);
    h.frame();
    assert_eq!(h.state.page(), PageId::Graph);
    let count = |h: &EditorHarness| {
        h.state.grid().get(8, 5, 1).unwrap().graph.as_ref().map(|g| g.nodes.len())
    };
    press(&mut h, WidgetId::GraphKind(0));
    assert_eq!((count(&h), h.state.undo_len()), (Some(1), 2));
    h.ctrl(Key::Z);
    assert_eq!((count(&h), h.state.undo_len()), (Some(0), 1));
    h.ctrl(Key::Z);
    assert_eq!((count(&h), h.state.undo_len()), (Some(0), 1), "the graph is still there");
    assert!(shows(&mut h, "is not about this graph"));
    // On the map it can be undone.
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    assert_eq!(count(&h), None);
}

// ── Nothing is lost ──────────────────────────────────────────────────────────

fn saved(path: &Path) -> NodeGraph {
    let level = LevelData::load(path.to_str().unwrap()).unwrap();
    level.objects.iter().find(|t| t.x == 5.0).unwrap().graph.clone().unwrap()
}

#[test]
fn a_node_being_dragged_is_not_lost() {
    for way in ["save", "F5", "Escape", "another page", "closing"] {
        let (mut h, path) = open(&format!("drag_{}", way.len()));
        drag_node(&mut h, 2);
        assert_eq!(at(&h, 2), (27, 6), "{way}: it follows the mouse");
        match way {
            "save" => {
                h.ctrl(Key::S);
                assert_eq!(saved(&path).get(2).map(|n| n.x), Some(27), "it is in the file");
                assert!(!h.state.unsaved());
            }
            "F5" => {
                h.key(Key::F5);
                let Some(Transition::ToPlay(level)) = h.state.take_transition() else {
                    panic!("it plays")
                };
                let elder = level.objects.iter().find(|t| t.x == 5.0).unwrap();
                assert_eq!(elder.graph.as_ref().unwrap().get(2).map(|n| n.x), Some(27));
            }
            "Escape" => h.key(Key::Escape),
            "another page" => {
                h.key(Key::Escape);
                h.release_left();
                click_page(&mut h, Page::Script);
            }
            _ => assert!(!h.state.close_requested(), "it asks to save"),
        }
        h.release_left();
        h.frame();
        assert_eq!(at(&h, 2), (27, 6), "{way}");
        if way == "another page" {
            click_page(&mut h, Page::Graph); // the steps are those of the page
        }
        assert_eq!(h.state.undo_len(), 1, "{way}: one drag, one step");
    }
}

#[test]
fn a_value_being_typed_is_not_lost() {
    for way in ["save", "F5", "the Script tab", "a node", "closing", "Hierarchy"] {
        let (mut h, path) = open(&format!("typed_{}", way.len()));
        type_value(&mut h, "typed");
        assert_eq!(value(&h, 2), "under it", "not before it is entered");
        match way {
            "save" => {
                h.ctrl(Key::S);
                let Some(NodeKind::StringLit { value }) =
                    saved(&path).get(2).map(|n| n.kind.clone())
                else {
                    panic!("it is a text")
                };
                assert_eq!(value, "typed", "it is in the file");
            }
            "F5" => {
                h.key(Key::F5);
                assert!(matches!(h.state.take_transition(), Some(Transition::ToPlay(_))));
            }
            "the Script tab" => click_page(&mut h, Page::Script),
            "a node" => click_node(&mut h, 0),
            "closing" => assert!(!h.state.close_requested(), "it asks to save"),
            _ => press(&mut h, WidgetId::HierarchyRow(SIGN)),
        }
        h.frame();
        assert_eq!(value(&h, 2), "typed", "{way}");
        if way == "the Script tab" {
            click_page(&mut h, Page::Graph); // the steps are those of the page
        }
        assert_eq!(h.state.undo_len(), 1, "{way}");
    }
}

/// As in every other field of the editor: Escape gives up what was typed.
#[test]
fn escape_gives_up_a_value_and_the_node_keeps_the_old_one() {
    let (mut h, path) = open("typed_escape");
    let before = std::fs::read_to_string(&path).unwrap();
    type_value(&mut h, "typed");
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Graph, "it only left the field");
    assert_eq!(value(&h, 2), "under it");
    // Nothing of it is left to be entered later, by a save or on another page.
    h.ctrl(Key::S);
    click_page(&mut h, Page::Script);
    click_page(&mut h, Page::Graph);
    assert_eq!(value(&h, 2), "under it");
    assert_eq!(h.state.undo_len(), 0, "there is nothing to undo");
    let same = |text: &str| text.contains("under it") && !text.contains("typed");
    assert!(same(&before) && same(&std::fs::read_to_string(&path).unwrap()));
    // The next Escape leaves the page.
    h.key(Key::Escape);
    assert_eq!(h.state.page(), PageId::Map);
}

// ── A graph that is gone ─────────────────────────────────────────────────────

#[test]
fn a_graph_that_is_gone_leads_to_the_map_and_says_why() {
    let elder = || tile(5, "elder", Some(old_graph()));
    for (what, tiles) in [
        ("the tile", vec![tile(8, "sign", None)]),
        ("its graph", vec![tile(5, "elder", None)]),
        ("nothing", vec![elder()]),
    ] {
        for by in [Key::S, Key::F5] {
            let (mut h, path) = open(&format!("gone_{}_{by:?}", what.len()));
            click_node(&mut h, 1);
            // Another program writes the level. There are no changes here, so it is
            // read again when it is saved or played next.
            write_level(&path, tiles.clone());
            if by == Key::S {
                h.ctrl(by);
            } else {
                h.key(by);
            }
            h.frame();
            if what == "nothing" {
                assert_eq!(h.state.page(), PageId::Graph, "its graph is still there");
                continue;
            }
            assert_eq!(h.state.page(), PageId::Map, "{what} by {by:?}");
            assert!(matches!(h.state.mode(), EditorMode::Paint(_)));
            assert!(shows(&mut h, "The level was read again from its file"), "{what}");
            let news = &h.state.console_log().last().unwrap().text;
            assert!(news.contains("(5,5)"), "{news}");
            // And nothing of it is left behind.
            h.key(Key::Delete);
            h.ctrl(Key::Z);
            assert!(!h.state.unsaved());
        }
    }
}

#[test]
fn another_level_in_front_closes_the_page() {
    let (mut h, path) = open("other_level");
    let other = path.with_file_name("other.level");
    write_level(&other, vec![tile(5, "elder", Some(old_graph()))]);
    type_value(&mut h, "typed");
    h.key(Key::Enter);
    h.frame();
    press(&mut h, WidgetId::Tab(PanelId::FileBrowser));
    h.state.open_project_folder(path.parent().unwrap().to_string_lossy().into_owned());
    h.frame();
    let files = h.state.file_browser_files();
    let n = files.iter().position(|f| f.contains("other.level")).unwrap();
    press(&mut h, WidgetId::FileBrowserRow(n));
    assert_eq!(h.state.page(), PageId::Map);
    assert_eq!(value(&h, 2), "under it", "the other level is as it was");
    assert_eq!(h.state.unsaved_labels().len(), 1, "and the first keeps its change");
}

// ── Nodes and wires ──────────────────────────────────────────────────────────

#[test]
fn nodes_are_copied_pasted_and_deleted() {
    let (mut h, _) = open("copy");
    click_node(&mut h, 2);
    h.ctrl(Key::C);
    let (x, y) = h.state.graph_cell_place((50, 10));
    h.move_mouse(x, y);
    h.ctrl(Key::V);
    let id = h.state.graph_selected().unwrap();
    assert_eq!((value(&h, id), at(&h, id)), ("under it".to_string(), (50, 10)));
    h.key(Key::Delete);
    assert!(!is_there(&h, id) && is_there(&h, 2));
    // Its wires go with it.
    click_node(&mut h, 1);
    h.key(Key::Backspace);
    assert!(graph(&h).edges.is_empty());
    h.ctrl(Key::Z);
    assert_eq!(graph(&h).edges.len(), 2);
}

#[test]
fn a_node_is_added_from_the_list_from_the_menu_and_with_space() {
    let (mut h, _) = open("add");
    press(&mut h, WidgetId::GraphFind);
    h.type_text("branch");
    let n = NODES.iter().position(|(_, key, _)| *key == "Branch").unwrap();
    press(&mut h, WidgetId::GraphKind(n));
    let id = h.state.graph_selected().unwrap();
    assert!(matches!(graph(&h).get(id).unwrap().kind, NodeKind::Branch));
    let mine = h.state.graph_node_place(id).unwrap();
    for other in 0..5 {
        let r = h.state.graph_node_place(other).unwrap();
        let apart = r.x + r.w <= mine.x
            || mine.x + mine.w <= r.x
            || r.y + r.h <= mine.y
            || mine.y + mine.h <= r.y;
        assert!(apart, "it lies on {other}");
    }
    // The keyboard is the graph's again.
    h.key(Key::Delete);
    assert!(!is_there(&h, id));

    let (x, y) = h.state.graph_cell_place((40, 20));
    h.move_mouse(x, y);
    h.key(Key::Space);
    assert!(h.state.context_menu().is_some());
    h.key(Key::Escape);
    h.frame();
    assert_eq!(h.state.page(), PageId::Graph, "Escape only closed the menu");
    assert_eq!(graph(&h).nodes.len(), 5);
    h.key(Key::Space);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(at(&h, h.state.graph_selected().unwrap()), (40, 20));
}

#[test]
fn a_wire_is_dragged_and_one_let_go_on_nothing_is_dropped() {
    let (mut h, _) = open("wires");
    let out = port(&h, 4, "Value", PortDir::Out);
    let msg = port(&h, 1, "Msg", PortDir::In);
    h.drag(out, (msg.0, msg.1 + 200.0));
    assert_eq!(graph(&h).edges.len(), 2);
    assert!(!shows(&mut h, "Now an input"), "nothing is being drawn any more");
    // A value input holds one wire: the new one takes the place of the old.
    h.drag(out, msg);
    assert_eq!(graph(&h).edges.len(), 2);
    assert!(graph(&h).edges.iter().any(|e| e.from_node == 4 && e.to_node == 1));
    // One that does not fit changes nothing and says why.
    let steps = h.state.undo_len();
    let start = port(&h, 0, "Out", PortDir::Out);
    h.drag(start, msg);
    assert!(shows(&mut h, "These two do not fit"));
    assert_eq!(h.state.undo_len(), steps);
    // A click on an output waits for a click on an input, and Escape gives it up.
    h.click(start.0, start.1);
    assert!(shows(&mut h, "Now an input"));
    h.key(Key::Escape);
    assert_eq!(h.state.page(), PageId::Graph);
    assert!(!shows(&mut h, "Now an input"));
}

/// The Hierarchy leads from graph to graph, and makes none.
#[test]
fn the_hierarchy_shows_other_graphs_and_makes_none() {
    let (mut h, _) = open("hierarchy");
    press(&mut h, WidgetId::HierarchyRow(SIGN));
    assert!(shows(&mut h, "sign has no graph"));
    assert!(shows(&mut h, "Graph: elder"), "it is still the elder's");
    assert!(h.state.grid().get(8, 5, 1).unwrap().graph.is_none());
    assert!(!h.state.unsaved());
    press(&mut h, WidgetId::HierarchyRow(ELDER));
    assert_eq!(h.state.graph_at().map(|at| (at.x, at.y)), Some((5, 5)));
}
