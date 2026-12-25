// tests/editor_create.rs — Add Object and Add Player (step 1-19), from the Level
// menu and from a right-click on the map, through the real editor.

mod common;

use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::Color;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::ui::{menu_entries, HierarchySelection, MenuKind, WidgetId};
use bristlebit_editor::editor::{EditorMode, EditorState};
use bristlebit_sim::layers::{CollisionMask, MAX_LAYERS};
use bristlebit_sim::level::{LevelData, ObjectRecord, TileRecord};
use common::{canvas_pixel_for_grid, open_menu, press, EditorHarness};

/// A level of 20 by 12, with a floor of moss all over Main.
fn level(tag: &str, fill: impl FnOnce(&mut LevelGrid)) -> (EditorHarness, String) {
    common::ensure_workspace_root_cwd();
    let dir = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let mut grid = LevelGrid::new(20, 12);
    for (x, y) in (0..12).flat_map(|y| (0..20).map(move |x| (x, y))) {
        let moss = TileRecord::new(x, y, 1, ',', Color::Green, Color::Reset, false, false, "moss");
        grid.place(x, y, 1, moss);
    }
    fill(&mut grid);
    let path = dir.join(format!("create_{tag}.level")).to_string_lossy().into_owned();
    grid.to_level_data().save(&path).unwrap();
    let mut h = EditorHarness::with_state(EditorState::load(&path).unwrap());
    h.frame();
    (h, path)
}

fn from_menu(h: &mut EditorHarness, name: &str) {
    open_menu(h, MenuKind::Level);
    let lines = menu_entries(MenuKind::Level);
    let n = lines.iter().position(|l| l.label == name).expect(name);
    press(h, WidgetId::MenuItem(MenuKind::Level, n));
    h.frame();
    h.frame();
}
fn from_map(h: &mut EditorHarness, x: i32, y: i32, name: &str) {
    h.key(Key::Q);
    let (px, py) = canvas_pixel_for_grid(h, x, y);
    h.right_click(px, py);
    let lines = &h.state.context_menu().expect("a menu").items;
    let n = lines.iter().position(|(l, _)| *l == name).expect(name);
    press(h, WidgetId::ContextMenuRow(n));
    h.frame();
    h.frame();
}
/// Types over the name that is offered.
fn name_it(h: &mut EditorHarness, name: &str) {
    assert!(h.state.kit().takes_text(), "the name can be typed at once");
    h.type_text(name);
    h.key(Key::Enter);
    h.frame();
}
fn says(h: &mut EditorHarness, words: &str) -> bool {
    h.start_recording();
    h.frame();
    h.draw_ops().iter().any(|op| matches!(op, DrawOp::Text { text, .. } if text.contains(words)))
}
fn objects(h: &EditorHarness) -> Vec<ObjectRecord> {
    h.state.grid().objects.values().cloned().collect()
}
fn saved(h: &EditorHarness) -> String {
    h.state.grid().to_level_data().to_ron().unwrap()
}

/// The first line of "Done when": nothing at all is in a new level.
#[test]
fn a_new_level_has_nothing_in_it() {
    let mut h = EditorHarness::new();
    let grid = h.state.grid();
    assert!(grid.objects.is_empty() && grid.tiles.is_empty() && grid.spawns.is_empty());
    h.key(Key::F5);
    let Some(Transition::ToPlay(level)) = h.state.take_transition() else { panic!("F5 plays") };
    assert!(level.objects.is_empty(), "and none is made for playing it");
    assert!(h.state.console_log().is_empty());
}

#[test]
fn add_object_makes_an_empty_object_whose_name_is_typed_at_once() {
    let (mut h, path) = level("object", |_| {});
    let before = saved(&h);
    from_map(&mut h, 6, 4, "Add Object");
    assert!(matches!(h.state.mode(), EditorMode::Inspect));
    name_it(&mut h, "Old chest");
    let [chest] = &objects(&h)[..] else { panic!("one object") };
    assert_eq!((chest.name.as_str(), chest.cell(), chest.layer), ("Old chest", (6, 4), 1));
    assert!(!chest.can_be_seen() && !chest.solid && chest.actor.is_none());
    let id = h.state.grid().object_at((6, 4), 1).unwrap();
    let line = WidgetId::HierarchyRow(HierarchySelection::Object(id));
    assert!(h.state.ui_frame().rect_of(line).is_some(), "listed, though it does nothing yet");
    assert!(says(&mut h, "OLD CHEST"), "and selected");
    assert_eq!(h.state.grid().tiles.len(), 20 * 12, "the ground is as it was");

    // It is still there when the level is opened again.
    h.ctrl(Key::S);
    assert_eq!(LevelData::load(&path).unwrap().objects, objects(&h));
    // Naming it and making it are a step each.
    h.ctrl(Key::Z);
    assert_eq!(objects(&h)[0].name, "Object");
    h.ctrl(Key::Z);
    assert_eq!(saved(&h), before);
    h.ctrl(Key::Y);
    assert_eq!(objects(&h).len(), 1);
}

#[test]
fn add_player_is_a_green_at_that_player_1_drives() {
    let (mut h, _) = level("player", |_| {});
    let before = saved(&h);
    from_map(&mut h, 6, 4, "Add Player");
    let [player] = &objects(&h)[..] else { panic!("one object") };
    assert_eq!((player.name.as_str(), player.glyph, player.fg), ("Player", '@', Color::Green));
    assert_eq!((player.tag.as_str(), player.solid, player.camera_follow), ("player", true, true));
    assert_eq!((player.driven_by(), player.cell()), (Some(0), (6, 4)));
    assert_eq!((player.size, player.order()), ((0.75, 0.75), 15), "in front of other objects");
    // It is on the layer "player", which the level knows now. "solid" keeps its bit.
    assert_eq!(player.collider_layer, "player");
    assert_eq!(player.collider_mask, CollisionMask::Everything);
    assert_eq!(h.state.grid().collision_layers, ["solid", "player"]);
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    assert_eq!(saved(&h), before, "the object and the layer are one step");
}

/// The second is driven by the next player, and the camera stays with the first.
#[test]
fn more_players_are_the_next_ones_until_there_are_eight() {
    let (mut h, _) = level("players", |g| {
        g.collision_layers = vec!["player".into(), "solid".into()];
        // Player 2 is somebody already.
        let mut guard = ObjectRecord::player(0.0, 0.0, 1);
        (guard.name, guard.camera_follow) = ("Guard".into(), false);
        g.add_object(guard);
    });
    for _ in 0..7 {
        from_menu(&mut h, "Add Player");
        h.key(Key::Enter);
    }
    let all = objects(&h);
    let drivers: Vec<_> = all.iter().map(|o| o.driven_by().unwrap()).collect();
    assert_eq!(drivers, [1, 0, 2, 3, 4, 5, 6, 7]);
    let cameras: Vec<_> = all.iter().filter(|o| o.camera_follow).map(|o| &o.name).collect();
    assert_eq!(cameras, ["Player"]);
    assert_eq!(all[7].name, "Player 7");
    assert_eq!(h.state.grid().collision_layers, ["player", "solid"], "it was there already");
    let cells: std::collections::BTreeSet<_> = all.iter().map(|o| o.cell()).collect();
    assert_eq!(cells.len(), 8, "each in a cell of its own");
    let before = saved(&h);
    from_menu(&mut h, "Add Player");
    assert!(says(&mut h, "All 8 players have an object already."));
    assert_eq!(saved(&h), before);
}

/// R229: a new player had the camera too when another object had it already.
#[test]
fn r229_a_new_player_leaves_the_camera_to_an_object_that_has_it() {
    let (mut h, _) = level("camera", |g| {
        let mut drone = ObjectRecord { name: "Drone".into(), ..ObjectRecord::new(3.0, 3.0, 1) };
        drone.camera_follow = true;
        g.add_object(drone);
    });
    from_map(&mut h, 6, 4, "Add Player");
    let cameras =
        |h: &EditorHarness| -> Vec<bool> { objects(h).iter().map(|o| o.camera_follow).collect() };
    assert_eq!(objects(&h)[1].driven_by(), Some(0), "it is player 1");
    assert_eq!(cameras(&h), [true, false]);
    // From the Level menu too.
    h.key(Key::Escape);
    h.ctrl(Key::Z);
    from_menu(&mut h, "Add Player");
    assert_eq!(cameras(&h), [true, false]);
}

#[test]
fn without_room_for_a_collision_layer_the_player_is_on_none_and_it_says_so() {
    let (mut h, _) = level("layers_full", |g| {
        g.collision_layers = (0..MAX_LAYERS).map(|n| format!("l{n}")).collect();
    });
    from_menu(&mut h, "Add Player");
    assert!(says(&mut h, "31 collision layers"));
    let [player] = &objects(&h)[..] else { panic!("it is made all the same") };
    assert!(player.solid && player.collider_layer.is_empty());
    assert_eq!(h.state.grid().collision_layers.len(), MAX_LAYERS);
}

/// From the menu it goes beside what is selected. In a cell that was clicked it is
/// refused when an object is there on the same layer.
#[test]
fn a_new_object_never_takes_the_place_of_another() {
    let (mut h, _) = level("place", |g| {
        let chest = ObjectRecord { name: "Chest".into(), ..ObjectRecord::new(6.0, 4.0, 1) };
        g.add_object(ObjectRecord { glyph: 'c', ..chest });
    });
    h.key(Key::Q);
    let (x, y) = canvas_pixel_for_grid(&h, 6, 4);
    h.click(x, y);
    from_menu(&mut h, "Add Object");
    name_it(&mut h, "Lid");
    assert_eq!(objects(&h)[1].cell(), (7, 4));
    // On another layer the same cell is free.
    h.key(Key::Escape);
    h.key(Key::Key3);
    h.click(x, y);
    from_menu(&mut h, "Add Object");
    name_it(&mut h, "Bird");
    assert_eq!((objects(&h)[2].cell(), objects(&h)[2].layer), ((6, 4), 2));
    assert_eq!(objects(&h)[0].name, "Chest");
}

#[test]
fn nothing_is_added_to_a_locked_layer() {
    let (mut h, _) = level("locked", |_| {});
    press(&mut h, WidgetId::LayersButton);
    press(&mut h, WidgetId::LayerLocked(1));
    press(&mut h, WidgetId::LayersButton);
    for name in ["Add Object", "Add Player"] {
        from_menu(&mut h, name);
        assert!(says(&mut h, "Main is locked"), "{name}");
        from_map(&mut h, 6, 4, name);
    }
    assert!(objects(&h).is_empty() && !h.state.unsaved());
}
