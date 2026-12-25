// tests/editor_inspector.rs — the Inspector, by mouse and by keyboard, through
// the real editor. Everything is typed where it stands (step 1-11): there are
// no boxes over the map any more, and every change is one step to undo.

mod common;

use bristlebit::files::OnDisk;
use bristlebit::input::Key;
use bristlebit::renderer::color::Color;
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit_editor::editor::ui::{InspectorField, MenuKind, ToolKind, ToolbarAction};
use bristlebit_editor::editor::EditorState;
use bristlebit_sim::layers::CollisionMask;
use bristlebit_sim::level::{LevelData, ObjectRecord, TileRecord};
use common::{canvas_pixel_for_grid, click_field, click_menu_item, open_menu, EditorHarness};

fn select(h: &mut EditorHarness, x: i32, y: i32) {
    let (cx, cy) = canvas_pixel_for_grid(h, x, y);
    h.click(cx, cy);
    h.frame();
}

/// Painted tiles at (5, 5) and (7, 5). The first is selected.
fn selected_tile() -> EditorHarness {
    let mut h = EditorHarness::new();
    for x in [5, 7] {
        select(&mut h, x, 5);
    }
    open_menu(&mut h, MenuKind::Tools);
    click_menu_item(&mut h, MenuKind::Tools, |a| matches!(a, ToolbarAction::EnterInspect));
    select(&mut h, 5, 5);
    h
}

/// The same, with an object made of each.
fn selected_object() -> EditorHarness {
    let mut h = selected_tile();
    for x in [7, 5] {
        common::make_object(&mut h, x, 5);
    }
    h
}

fn tile_at(h: &EditorHarness, x: i32) -> TileRecord {
    h.state.grid().get(x, 5, 1).cloned().expect("a tile")
}
fn object_at(h: &EditorHarness, x: i32) -> ObjectRecord {
    let id = h.state.grid().object_at((x, 5), 1).expect("an object");
    h.state.grid().objects[&id].clone()
}

/// Clicks `field`, types over what is in it, and presses Enter.
fn set(h: &mut EditorHarness, field: InspectorField, text: &str) {
    click_field(h, field);
    assert!(h.state.kit().takes_text(), "{field:?} is open for typing");
    h.type_text(text);
    h.key(Key::Enter);
    h.frame();
}

#[test]
fn an_objects_turns_and_stats_are_set_in_the_inspector() {
    let mut h = selected_object();
    assert!(object_at(&h, 5).actor.is_none());
    click_field(&mut h, InspectorField::ActorToggle);
    assert!(object_at(&h, 5).actor.is_some(), "the tick makes the object an actor");
    h.frame();

    set(&mut h, InspectorField::ActorSpeed, "150");
    // The link opens a row to type in.
    click_field(&mut h, InspectorField::ActorStatAdd);
    h.frame();
    h.type_text("hp=6");
    h.key(Key::Enter);
    h.frame();
    h.frame();
    let a = object_at(&h, 5).actor.unwrap();
    assert_eq!((a.speed, a.stats.get("hp")), (150, Some(&6.0)));

    let undo_before = h.state.undo_len();
    set(&mut h, InspectorField::ActorStat(0), "7.5");
    assert_eq!(object_at(&h, 5).actor.unwrap().stats["hp"], 7.5);
    assert_eq!(h.state.undo_len(), undo_before + 1, "one change, one step to undo");
    set(&mut h, InspectorField::ActorStat(0), "lots");
    assert_eq!(object_at(&h, 5).actor.unwrap().stats["hp"], 7.5, "nonsense changes nothing");
    assert_eq!(h.state.undo_len(), undo_before + 1);
    assert!(h.state.console_log().iter().any(|l| l.text.contains("lots")), "and says so");
    click_field(&mut h, InspectorField::ActorStat(0));
    h.key(Key::Backspace);
    h.key(Key::Enter);
    h.frame();
    assert!(object_at(&h, 5).actor.unwrap().stats.is_empty(), "an empty value removes it");
}

#[test]
fn a_colour_change_is_one_undo_step() {
    let mut h = selected_tile();
    let before = tile_at(&h, 5).fg;
    let undo_before = h.state.undo_len();
    click_field(&mut h, InspectorField::Fg);
    h.frame();
    set(&mut h, InspectorField::ColourCode, "#ff8800");
    h.frame();
    assert_eq!(tile_at(&h, 5).fg, Color::Rgb(255, 136, 0));
    assert_eq!(h.state.undo_len(), undo_before + 1);
    click_field(&mut h, InspectorField::ColourDone);
    h.frame();
    assert!(h.state.inspector_place(InspectorField::ColourDone).is_none(), "the box is closed");
    h.ctrl(Key::Z);
    assert_eq!(tile_at(&h, 5).fg, before, "undo restores the colour");
    // Escape closes it at once, though the swatch still has the keyboard.
    click_field(&mut h, InspectorField::Fg);
    h.frame();
    assert!(h.state.inspector_place(InspectorField::ColourDone).is_some());
    h.key(Key::Escape);
    h.frame();
    assert!(h.state.inspector_place(InspectorField::ColourDone).is_none());
}

/// What only the player had, and what it had not: every object has both.
#[test]
fn a_player_and_any_other_object_have_the_same_fields() {
    let mut fields = Vec::new();
    for player in [false, true] {
        let mut h = selected_object();
        if player {
            click_field(&mut h, InspectorField::ActorToggle);
            click_field(&mut h, InspectorField::ActorController);
            h.key(Key::Down);
            h.key(Key::Enter);
            h.frame();
            assert_eq!(object_at(&h, 5).driven_by(), Some(0));
            click_field(&mut h, InspectorField::ActorToggle); // the same rows as the other
        }
        set(&mut h, InspectorField::Name, "Hero");
        set(&mut h, InspectorField::ColliderW, "0.7");
        set(&mut h, InspectorField::ColliderH, "0,6");
        set(&mut h, InspectorField::DrawOrder, "15");
        set(&mut h, InspectorField::Tag, "hero");
        let o = object_at(&h, 5);
        assert_eq!((o.name.as_str(), o.size, o.order()), ("Hero", (0.7, 0.6), 15));
        assert_eq!(o.tag, "hero");
        // The number of its layer is none of its own.
        set(&mut h, InspectorField::DrawOrder, "10");
        assert_eq!(object_at(&h, 5).draw_order, None);
        let there = |f: &InspectorField| h.state.inspector_place(*f).is_some();
        let all = ["Look", "Body", "Turns", "Tag", "Exit", "Script", "Graph"];
        let all: Vec<_> = all.map(InspectorField::Section).into_iter().filter(there).collect();
        fields.push(all);
    }
    assert_eq!(fields[0].len(), 7, "{:?}", fields[0]);
    assert_eq!(fields[0], fields[1]);
}

#[test]
fn an_object_keeps_its_name_when_nothing_is_typed() {
    let mut h = selected_object();
    let name = object_at(&h, 5).name;
    assert!(!name.is_empty());
    click_field(&mut h, InspectorField::Name);
    h.key(Key::Backspace);
    h.key(Key::Enter);
    h.frame();
    assert_eq!(object_at(&h, 5).name, name);
    assert!(h.state.console_log().iter().any(|l| l.text.contains("an object needs a name")));
}

/// The name stands above the parts, and its box is exactly above theirs.
#[test]
fn the_name_lines_up_with_the_rows_below_it() {
    let h = selected_object();
    let left = |field| h.state.inspector_place(field).unwrap().x;
    assert_eq!(left(InspectorField::Name), left(InspectorField::Glyph));
}

/// The ground has no script, exit or turns, and says how to get them.
#[test]
fn the_ground_has_only_a_look_a_body_and_a_tag() {
    let mut h = selected_tile();
    let there =
        |h: &EditorHarness, name| h.state.inspector_place(InspectorField::Section(name)).is_some();
    assert!(["Look", "Body", "Tag"].into_iter().all(|name| there(&h, name)));
    assert!(!["Turns", "Exit", "Script", "Graph"].into_iter().any(|name| there(&h, name)));
    set(&mut h, InspectorField::Tag, "moss");
    assert_eq!(tile_at(&h, 5).tag, "moss");
    // The keys for the others say it, too.
    let steps = h.state.undo_len();
    for key in [Key::T, Key::D] {
        let (x, y) = canvas_pixel_for_grid(&h, 5, 5);
        h.move_mouse(x, y);
        h.start_recording();
        h.key(key);
        h.frame();
        let says =
            |op: &DrawOp| matches!(op, DrawOp::Text { text, .. } if text.contains("Make Object"));
        assert!(h.draw_ops().iter().any(says), "{key:?}");
    }
    assert_eq!(h.state.undo_len(), steps);
}

/// Ticking Solid puts an object on the layer "solid", as a wall is. It can be
/// taken off again.
#[test]
fn a_solid_object_is_on_solid_until_somebody_says_otherwise() {
    let mut h = selected_object();
    let solid = object_at(&h, 5).solid;
    if solid {
        click_field(&mut h, InspectorField::Solid);
        h.frame();
    }
    click_field(&mut h, InspectorField::Solid);
    h.frame();
    assert_eq!((object_at(&h, 5).solid, object_at(&h, 5).collider_layer.as_str()), (true, "solid"));
    click_field(&mut h, InspectorField::Layer);
    h.key(Key::Up);
    h.key(Key::Enter);
    h.frame();
    assert_eq!((object_at(&h, 5).solid, object_at(&h, 5).collider_layer.as_str()), (true, ""));
}

/// Clicking another tile takes the field away while it is being typed in. The
/// text belongs to the tile it was typed for.
#[test]
fn text_typed_for_one_tile_never_ends_up_in_another() {
    let mut h = selected_tile();
    let other = tile_at(&h, 7).tag;
    click_field(&mut h, InspectorField::Tag);
    h.type_text("chest");
    select(&mut h, 7, 5);
    h.frame();
    assert_eq!((tile_at(&h, 5).tag.as_str(), tile_at(&h, 7).tag), ("chest", other));
    // The mouse passing over other tiles does not change what is typed for.
    select(&mut h, 5, 5);
    click_field(&mut h, InspectorField::Tag);
    let (x, y) = canvas_pixel_for_grid(&h, 7, 5);
    h.move_mouse(x, y);
    h.type_text("lid");
    h.key(Key::Enter);
    h.frame();
    assert_eq!(tile_at(&h, 5).tag, "lid");
    // Closing the window keeps it as well.
    click_field(&mut h, InspectorField::Tag);
    h.type_text("last");
    bristlebit::engine::GameState::close_requested(&mut h.state);
    assert_eq!(tile_at(&h, 5).tag, "last");
}

#[test]
fn letters_typed_in_a_field_are_not_shortcuts() {
    let mut h = selected_tile();
    let physics = h.state.show_physics();
    click_field(&mut h, InspectorField::Tag);
    h.type_text("g");
    h.key(Key::G);
    h.key(Key::Delete);
    assert_eq!(h.state.show_physics(), physics);
    h.key(Key::Enter);
    h.frame();
    assert!(!h.state.kit().takes_text());
    h.key(Key::G);
    assert_ne!(h.state.show_physics(), physics, "after Enter they are again");
}

#[test]
fn the_inspector_works_without_a_mouse() {
    let mut h = selected_tile();
    let before = tile_at(&h, 5);
    h.key(Key::F2);
    h.frame();
    assert!(h.state.kit().has_focus(), "F2 gives it the keyboard");
    // Look, glyph, and on to Solid, whatever stands between them.
    let at = |h: &EditorHarness, field| {
        let kit = h.state.kit();
        let place = h.state.inspector_place(field)?;
        let now = kit.rect_of(kit.focus()?)?;
        // At the usual scale, two of the kit's units make one of the editor's.
        Some((place.y * 2.0 - now.y).abs() < 1.0 && (place.x * 2.0 - now.x).abs() < 1.0)
    };
    let mut steps = 0;
    while at(&h, InspectorField::Solid) != Some(true) {
        h.key(Key::Tab);
        steps += 1;
        assert!(steps < 30, "Tab never came to Solid");
    }
    let grid = h.state.show_grid();
    h.key(Key::Space);
    h.frame();
    assert_eq!(tile_at(&h, 5).solid, !before.solid);
    h.key(Key::Right);
    h.key(Key::Space);
    h.frame();
    assert_eq!(tile_at(&h, 5).trigger, !before.trigger, "the arrows go beside it");
    assert_eq!(h.state.show_grid(), grid, "Tab did not also switch the grid");
    h.key(Key::Escape);
    h.frame();
    assert!(!h.state.kit().has_focus());
    h.key(Key::Tab);
    assert_ne!(h.state.show_grid(), grid, "now Tab is the map's again");
}

#[test]
fn layers_are_ticked_in_a_list_that_stays_open() {
    let mut h = selected_object();
    let layers = h.state.grid().collision_layers.clone();
    assert_eq!(object_at(&h, 5).collider_mask, CollisionMask::Everything);
    click_field(&mut h, InspectorField::Mask);
    assert!(h.state.kit().popup_is_open());
    h.key(Key::Enter);
    h.frame();
    assert!(h.state.kit().popup_is_open(), "for the next tick");
    // Without "Everything", each layer still has its tick.
    assert_eq!(object_at(&h, 5).collider_mask, CollisionMask::Only(layers));
    h.key(Key::Escape);
    h.frame();
    assert!(!h.state.kit().popup_is_open());
}

/// A drag that starts in the Inspector must not paint when it leaves it.
#[test]
fn dragging_out_of_the_inspector_paints_nothing() {
    let mut h = selected_tile();
    let r = h.state.inspector_place(InspectorField::Solid).unwrap();
    let tiles = h.state.grid().tiles.len();
    let to = canvas_pixel_for_grid(&h, 9, 9);
    h.drag((r.x + 2.0, r.y + 2.0), to);
    assert_eq!(h.state.grid().tiles.len(), tiles);
}

/// Nothing is drawn while nothing moves (engine/rest.rs asks this).
#[test]
fn an_idle_editor_is_still() {
    let mut h = EditorHarness::new();
    for _ in 0..200 {
        h.frame();
    }
    assert!(!h.state.is_moving());
    // A message in the title bar goes away by itself.
    h.key(Key::Key1);
    assert!(h.state.is_moving());
    for _ in 0..200 {
        h.frame();
    }
    assert!(!h.state.is_moving());
    // The town has a clip that plays: it moves when the next picture is due.
    let mut h = EditorHarness::with_state(
        EditorState::load("demos/rpg/town.level").expect("the demo's town"),
    );
    for _ in 0..200 {
        h.frame();
    }
    let moving = (0..60).filter(|_| {
        h.frame();
        h.state.is_moving()
    });
    assert!(moving.count() < 30, "not for every frame of a slow animation");
}

/// R209: painting took two tiles that differ only in colour for the same one,
/// and left the old colour. Filling had this right since R117.
#[test]
fn r209_painting_over_a_tile_of_another_colour_changes_it() {
    let mut h = selected_tile();
    let painted = tile_at(&h, 5);
    for (field, code) in [(InspectorField::Fg, "#ff8800"), (InspectorField::Bg, "#102030")] {
        click_field(&mut h, field);
        h.frame();
        set(&mut h, InspectorField::ColourCode, code);
        click_field(&mut h, InspectorField::ColourDone);
        h.frame();
        let tile = tile_at(&h, 5);
        assert_ne!((tile.fg, tile.bg), (painted.fg, painted.bg));
        let steps = h.state.undo_len();
        open_menu(&mut h, MenuKind::Tools);
        click_menu_item(&mut h, MenuKind::Tools, |a| {
            matches!(a, ToolbarAction::SetTool(ToolKind::Paint))
        });
        select(&mut h, 5, 5);
        let tile = tile_at(&h, 5);
        assert_eq!((tile.fg, tile.bg), (painted.fg, painted.bg), "{field:?}");
        assert_eq!(h.state.undo_len(), steps + 1);
        select(&mut h, 5, 5);
        assert_eq!(h.state.undo_len(), steps + 1, "the same tile again is no change");
        open_menu(&mut h, MenuKind::Tools);
        click_menu_item(&mut h, MenuKind::Tools, |a| matches!(a, ToolbarAction::EnterInspect));
        select(&mut h, 5, 5);
    }
}

/// R210: a list of layers with nothing left in it meant everything, so unticking
/// the last one ticked them all again.
#[test]
fn r210_unticking_the_last_layer_hits_nothing() {
    let only = |names: &[&str]| CollisionMask::Only(names.iter().map(|n| n.to_string()).collect());
    let layers = ["walls", "foes", "items"];
    // For any object and for a player, which was a thing of its own when this broke.
    for player in [false, true] {
        common::ensure_workspace_root_cwd();
        let mut data = EditorState::new("").grid().to_level_data();
        data.collision_layers = layers.map(String::from).to_vec();
        data.objects.push(match player {
            true => ObjectRecord::player(5.0, 5.0, 0),
            false => ObjectRecord::new(5.0, 5.0, 1),
        });
        let name = format!("bristlebit-r210-{}-{player}.level", std::process::id());
        let file = std::env::temp_dir().join(name).to_string_lossy().into_owned();
        data.save(&file).unwrap();
        let mut h = EditorHarness::with_state(EditorState::load(&file).unwrap());
        h.start_recording();
        open_menu(&mut h, MenuKind::Tools);
        click_menu_item(&mut h, MenuKind::Tools, |a| matches!(a, ToolbarAction::EnterInspect));
        select(&mut h, 5, 5);
        let mask = |h: &EditorHarness| object_at(h, 5).collider_mask;
        let steps = h.state.undo_len();
        let press = |h: &mut EditorHarness, key: Key| {
            h.key(key);
            h.frame();
        };
        let says = |h: &EditorHarness, what: &str| {
            let is = |op: &DrawOp| matches!(op, DrawOp::Text { text, .. } if text.contains(what));
            h.draw_ops().iter().any(is)
        };
        const NOTE: &str = "nothing hits this object either";

        // "Everything" is the row at the top, and the layers are below it.
        click_field(&mut h, InspectorField::Mask);
        assert_eq!(mask(&h), CollisionMask::Everything);
        for left in [&["foes", "items"][..], &["items"], &[]] {
            assert!(!says(&h, NOTE));
            press(&mut h, Key::Down);
            press(&mut h, Key::Enter);
            assert_eq!(mask(&h), only(left));
        }
        assert!(says(&h, NOTE));
        assert_eq!(h.state.undo_len(), steps + 3);
        // Ticking them all is a list of them all.
        for now in [&["items"][..], &["foes", "items"], &layers] {
            press(&mut h, Key::Enter);
            assert_eq!(mask(&h), only(now));
            press(&mut h, Key::Up);
        }
        assert!(!says(&h, NOTE));
        press(&mut h, Key::Enter);
        assert_eq!(mask(&h), CollisionMask::Everything);
        press(&mut h, Key::Enter);
        assert_eq!(mask(&h), only(&layers), "without it, the ticks below it stay");
        press(&mut h, Key::Escape);
        press(&mut h, Key::Escape);

        // Each press is a step to undo.
        for _ in 0..5 {
            h.ctrl(Key::Z);
        }
        assert_eq!(mask(&h), only(&[]));
        assert!(says(&h, "[") && says(&h, "nothing") && says(&h, NOTE));
        // And it is still so after saving the level and opening it again.
        h.ctrl(Key::S);
        let saved = LevelData::load(&file).unwrap();
        assert_eq!(saved.objects[0].collider_mask, only(&[]));
        for left in [&["items"][..], &["foes", "items"]] {
            h.ctrl(Key::Z);
            assert_eq!(mask(&h), only(left));
        }
        h.ctrl(Key::Z);
        assert_eq!(mask(&h), CollisionMask::Everything);
        h.ctrl(Key::Y);
        assert_eq!(mask(&h), only(&["foes", "items"]));
        let _ = std::fs::remove_file(&file);
    }
}
