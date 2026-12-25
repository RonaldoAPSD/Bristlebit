// Regression test for defect D4 (docs/bristlebit-refactor-plan.md §3):
// a trigger tile with no explicit collider_layer used to default to layer
// "solid", corrupting mask-based collision filtering against real obstacles.

use bristlebit::prelude::*;
use std::collections::BTreeMap;

#[test]
fn trigger_tile_without_collider_layer_stays_unlabeled() {
    let mut data = LevelData::with_player(10, 10);
    data.tiles.push(TileRecord::new(
        2,
        2,
        1,
        '*',
        Color::Yellow,
        Color::Reset,
        false,
        true,
        "item",
    ));

    let mut play = PlayState::from_level(data, BTreeMap::new());
    let mut events = EventBus::new();

    play.on_start(&mut events, 10, 10);

    let item_id = play.state().world.find_by_tag("item").expect("item entity should have spawned");
    let collider =
        play.state().world.colliders.get(&item_id).expect("item should have a trigger collider");
    assert!(!collider.solid, "item tile should be a non-solid trigger");
    assert_eq!(
        collider.layer(),
        "",
        "an unlabeled trigger must not default to the \"solid\" layer"
    );
}

#[test]
fn solid_tile_without_collider_layer_still_defaults_to_solid() {
    let mut data = LevelData::with_player(10, 10);
    data.tiles.push(TileRecord::new(3, 3, 1, '#', Color::Grey, Color::Reset, true, false, "wall"));
    // Step 8-1 (docs/bristlebit-master-plan.md §5.7): a plain wall is static,
    // so it's a `Tilemap` cell now, not an entity with a `Collider` — its
    // default layer is checked there. An actor wall (a solid tile that
    // stays an entity, like an enemy) still takes the entity path, and is
    // checked the way this test always checked a wall.
    let mut actor_wall = ObjectRecord::from(TileRecord::new(
        5,
        5,
        1,
        'B',
        Color::Grey,
        Color::Reset,
        true,
        false,
        "blocker",
    ));
    actor_wall.actor = Some(Default::default());
    data.objects.push(actor_wall);

    let mut play = PlayState::from_level(data, BTreeMap::new());
    let mut events = EventBus::new();

    play.on_start(&mut events, 10, 10);

    let map = play
        .state()
        .world
        .tilemaps
        .values()
        .next()
        .expect("the static wall should be a tilemap cell");
    let solid_bit =
        bristlebit_sim::layers::LayerRegistry::new(&["solid".to_string()]).bit_for("solid");
    assert_eq!(
        map.solid_bits_at(3, 3),
        Some(solid_bit),
        "an unlabeled solid cell should still default to the \"solid\" layer"
    );

    let wall_id =
        play.state().world.find_by_tag("blocker").expect("actor wall entity should have spawned");
    let collider =
        play.state().world.colliders.get(&wall_id).expect("wall should have a solid collider");
    assert!(collider.solid);
    assert_eq!(
        collider.layer(),
        "solid",
        "an unlabeled solid tile should still default to the \"solid\" layer"
    );
}
