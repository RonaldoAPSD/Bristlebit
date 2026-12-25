// level/old_tests.rs — reading levels from before objects.

use super::*;

/// A level file of `version`, with these tiles and more fields.
fn level(version: u32, tiles: &str, more: &str) -> LevelData {
    let text =
        format!("(version: {version}, name: \"x\", width: 9, height: 9, tiles: [{tiles}], {more})");
    LevelData::from_ron("x.level", &text).unwrap_or_else(|e| panic!("{e}\n{text}"))
}
fn tile(x: i32, glyph: char, more: &str) -> String {
    format!("(x: {x}, y: 3, glyph: '{glyph}', fg: White, bg: Reset, {more}),")
}
fn glyphs(level: &LevelData) -> String {
    level.objects.iter().map(|o| o.glyph).collect()
}
fn start(level: &LevelData) -> (f32, f32) {
    level.player().map(|p| (p.x, p.y)).expect("an old level has a player")
}

#[test]
fn tiles_that_do_something_become_objects_in_their_order_and_the_player_comes_last() {
    let tiles = [
        tile(5, 'c', "trigger: true"),
        tile(1, '#', "solid: true"),
        tile(4, 's', "script: Some(\"s.rhai\"), tag: \"sign\""),
        tile(3, 'w', "solid: true, collider_mask: [\"player\"]"),
        tile(2, '~', "clip: Some(\"waves\")"),
        tile(6, '>', "next_level: Some(\"b.level#door\"), camera_follow: true"),
        tile(7, 'g', "actor: Some((speed: 50, player: Some(1)))"),
    ];
    let level =
        level(10, &tiles.concat(), "spawns: { \"player\": (2.0, 6.0), \"door\": (1.0, 1.0) }");
    assert_eq!(glyphs(&level), "csw~>g@");
    assert_eq!(level.all_tiles().iter().map(|t| t.glyph).collect::<String>(), "#");
    assert!(level.tiles.is_empty());
    let [_, sign, water, _, exit, guard, player] = &level.objects[..] else { panic!() };
    assert_eq!((sign.script.as_deref(), sign.tag.as_str()), (Some("s.rhai"), "sign"));
    assert_eq!(water.collider_mask.names(), ["player"]);
    assert_eq!((exit.next_level.as_deref(), exit.camera_follow), (Some("b.level#door"), true));
    assert_eq!((guard.driven_by(), guard.actor.as_ref().unwrap().speed), (Some(1), 50));
    assert_eq!((player.x, player.y, player.order()), (2.0, 6.0, 15));
    assert_eq!(level.spawns.keys().collect::<Vec<_>>(), ["door"]);
    // Saved, it is a level of today and stays the same.
    let text = level.to_ron().unwrap();
    let again = LevelData::from_ron("x.level", &text).unwrap();
    assert_eq!((again.version, &again.objects), (LEVEL_FORMAT_VERSION, &level.objects));
    assert_eq!(again.to_ron().unwrap(), text);
}

#[test]
fn only_a_solid_tile_without_a_layer_gets_solid() {
    let tiles = tile(1, 'a', "solid: true, script: Some(\"a.rhai\")")
        + tile(2, 'b', "solid: true, script: Some(\"a.rhai\"), collider_layer: \"enemy\"").as_str()
        + tile(3, 'c', "trigger: true").as_str();
    let old = level(10, &tiles, "");
    let layers: Vec<&str> = old.objects.iter().map(|o| o.collider_layer.as_str()).collect();
    assert_eq!(layers, ["solid", "enemy", "", ""], "the player keeps having none");
    let player = level(10, "", "player: (solid: false, trigger: true, collider_layer: \"hero\")");
    let player = player.player().unwrap();
    assert!(player.solid && !player.trigger, "it always was, whatever the file said");
    assert_eq!(player.collider_layer, "hero");
}

#[test]
fn the_player_keeps_its_look_size_order_and_script() {
    let level = level(
        3,
        "",
        "spawn_point: (4.0, 4.0), player: (glyph: 'H', fg: Red, tag: \"hero\", camera_follow: false, \
         script: Some(\"h.rhai\"), collider_w: 0.5, collider_h: 2.0, layer: 33, texture: Some(\"h.png\"))",
    );
    let p = level.player().unwrap();
    assert_eq!((p.glyph, p.fg, p.tag.as_str(), p.camera_follow), ('H', Color::Red, "hero", false));
    assert_eq!((p.size, p.order(), p.script.as_deref()), ((0.5, 2.0), 33, Some("h.rhai")));
    assert_eq!((p.texture.as_deref(), p.driven_by()), (Some("h.png"), Some(0)));
}

#[test]
fn the_player_starts_where_it_did_also_outside_the_level_and_between_cells() {
    for at in [(4.0, 4.0), (100.0, -3.0), (2.5, 3.25)] {
        let of = |field: &str, version| {
            start(&level(version, "", &field.replace("AT", &format!("({:?}, {:?})", at.0, at.1))))
        };
        assert_eq!(of("spawn_point: AT", 6), at, "one field up to format 6");
        assert_eq!(of("spawns: { \"player\": AT }", 10), at, "and a named spawn after it");
    }
    assert_eq!(start(&level(10, "", "")), (1.0, 1.0), "a level that never said");
    assert_eq!(start(&level(10, "", "spawns: { \"door\": (5.0, 5.0) }")), (1.0, 1.0));
}

#[test]
fn a_pre_v7_level_keeps_every_named_spawn() {
    let level = level(
        6,
        "",
        "spawn_point: (2.0, 3.0), \
         extra_spawns: [(\"door\", 1.0, 1.0), (\"player\", 9.0, 9.0), (\"door\", 5.0, 5.0)]",
    );
    assert_eq!(start(&level), (2.0, 3.0));
    assert_eq!(level.spawns.get("door"), Some(&(1.0, 1.0)));
    assert_eq!(level.spawns.get("door_2"), Some(&(5.0, 5.0)), "a second one with that name");
    assert_eq!(level.spawns.get("player_2"), Some(&(9.0, 9.0)), "the name was the player's");
    assert_eq!(level.spawns.len(), 3);
}

/// The editor has one object in a cell of a layer. The game does not mind.
#[test]
fn a_player_on_top_of_an_object_goes_to_a_layer_that_is_free() {
    let at = "spawns: { \"player\": (4.0, 3.0) }";
    let exit = |layer: u8| tile(4, '>', &format!("trigger: true, layer: {layer}"));
    let layer = |tiles: String| {
        let level = level(10, &tiles, at);
        let p = level.player().unwrap();
        assert_eq!((p.order(), start(&level)), (15, (4.0, 3.0)), "drawn as before");
        p.layer
    };
    assert_eq!(layer(String::new()), 1);
    assert_eq!(layer(tile(4, '.', "")), 1, "ground is not in the way");
    assert_eq!(layer(exit(1)), 2);
    assert_eq!(layer(exit(1) + exit(2).as_str()), 0);
    assert_eq!(layer([exit(1), exit(2), exit(0)].concat()), 1, "and nothing is lost when none is");
}

/// The second of two tiles in one place was an entity, and stays one, in its turn.
#[test]
fn two_tiles_in_one_place_both_stay() {
    let tiles =
        tile(1, 'a', "") + tile(2, 't', "trigger: true").as_str() + tile(1, 'b', "").as_str();
    let level = level(3, &tiles, "");
    assert_eq!((glyphs(&level).as_str(), level.all_tiles().len()), ("tb@", 1));
}

#[test]
fn exits_of_very_old_saves_are_found_by_counting_tiles() {
    let exit = |x: i32, to: &str| tile(x, '>', &format!("next_level: Some(\"{to}\")"));
    let tiles = exit(8, "a.level") + tile(1, '#', "").as_str() + exit(2, "b.level").as_str();
    let old = level(3, &tiles, "");
    let expected = [(1, "a.level".to_string()), (3, "b.level".to_string())];
    assert_eq!(old.old_exits(), expected, "in the order of the file");
    // Saved since, they are counted by place, as it was before.
    let saved = LevelData::from_ron("x.level", &old.to_ron().unwrap()).unwrap();
    assert_eq!(saved.old_exits(), [(2, "b.level".to_string()), (3, "a.level".to_string())]);
}
