// tests/tactics_demo.rs — Step 9.6-4 (docs/bristlebit-master-plan.md §5.8.6):
// Ember Front, the tactics demo (`demos/tactics/`), played headlessly by
// ORDERS — the commands a commander submits (`move`, `build`, `end`), fed in
// as external commands, exactly as `on_input` gives a player's.
// The rules are checked on small boards built here with the demo's own
// scripts and tileset; the shipped map is checked to load and play.

mod common;
mod tactics;

use bristlebit::prelude::*;
use bristlebit_sim::scripting::HudDraw;
use tactics::*;

#[test]
fn the_shipped_map_loads_and_blue_moves_first() {
    let dir = project("shipped", true);
    let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
    data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
    let h = H::load(data);
    assert_eq!(h.units(), 14, "seven units a side");
    assert_eq!(h.g("side"), "blue");
    assert_eq!(h.num("funds_blue"), 6000, "an HQ, two factories and three cities pay 1000 each");
    assert_eq!(h.num("funds_red"), 0, "red is paid at the start of its own turn");
    let fov = h.sim.state.world.fov.as_ref().expect("fog of war is on");
    assert!(fov.terrain_shown());
    assert!(!fov.is_visible(20, 4) && fov.is_visible(3, 4), "blue sees its side only");
    h.clean();
}

#[test]
fn a_move_walks_the_route_and_a_unit_moves_once_a_turn() {
    let dir = project("move", false);
    let mut h = H::load(board(&dir, &["H.%....K"], &[(1, 0, "blue_tank"), (6, 0, "red_infantry")]));
    // Treads pay 2 for the forest at x = 2: tank move 6 reaches x = 5.
    mv(&mut h, "blue", (1, 0), (5, 0), 0, None);
    let tank = h.unit_at(5, 0).expect("the tank arrived");
    assert_eq!(h.var(tank, "moved").to_string(), "true");
    // A second order for it this turn is refused.
    mv(&mut h, "blue", (5, 0), (4, 0), 0, None);
    assert!(h.unit_at(5, 0).is_some(), "still there");
    // Out of range or onto the enemy: refused too (orders are checked).
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (5, 0), (6, 0), 0, None);
    assert!(h.unit_at(5, 0).is_some(), "can't stop on an enemy");
    h.clean();
}

#[test]
fn an_attack_deals_the_formula_and_takes_a_counter() {
    let dir = project("attack", false);
    let mut h = H::load(board(&dir, &["H..%..K"], &[(1, 0, "blue_tank"), (3, 0, "red_infantry")]));
    let inf = h.unit_at(3, 0).unwrap();
    // Tank on infantry in a forest (2 stars): 75 x 10/10 x (100 - 2x10) / 100
    // = 60. The infantry (40 HP left, shows 4) hits back from the forest at
    // a tank on plains: 5 x 4/10 x (100 - 1x10)/100 = 1.8 -> 1.
    mv(&mut h, "blue", (1, 0), (2, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(inf), 40);
    let tank = h.unit_at(2, 0).unwrap();
    assert_eq!(h.hp(tank), 99);
    h.clean();
}

#[test]
fn artillery_fires_from_range_only_if_it_stayed_put() {
    let dir = project("artillery", false);
    let mut h =
        H::load(board(&dir, &["H......K"], &[(1, 0, "blue_artillery"), (3, 0, "red_tank")]));
    let tank = h.unit_at(3, 0).unwrap();
    // Moved first: refused.
    mv(&mut h, "blue", (1, 0), (0, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(tank), 100);
    assert!(h.unit_at(1, 0).is_some());
    // From where it stands, two cells away: 70 x (100 - 10) / 100 = 63, and
    // no counter at range.
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0)));
    assert_eq!(h.hp(tank), 37);
    assert_eq!(h.hp(h.unit_at(1, 0).unwrap()), 100);
    h.clean();
}

#[test]
fn a_city_is_captured_over_two_turns_and_then_pays() {
    let dir = project("capture", false);
    let mut h =
        H::load(board(&dir, &["Hn.....K"], &[(1, 0, "blue_infantry"), (6, 0, "red_infantry")]));
    assert_eq!(h.num("funds_blue"), 1000, "the HQ alone");
    mv(&mut h, "blue", (1, 0), (1, 0), 2, None);
    assert_eq!(h.num("cap_1_0"), 10, "20 points less the infantry's 10 HP");
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (1, 0), (1, 0), 2, None);
    assert_eq!(h.g("own_1_0"), "blue");
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    assert_eq!(h.num("funds_blue"), 1000 + 1000 + 2000, "two buildings now");
    h.clean();
}

#[test]
fn a_factory_builds_with_the_funds_there_are() {
    let dir = project("build", false);
    let mut h =
        H::load(board(&dir, &["HP....QK"], &[(0, 0, "blue_infantry"), (7, 0, "red_infantry")]));
    assert_eq!(h.num("funds_blue"), 2000);
    h.order("blue", "build", &[1.0, 0.0, 3.0]); // a tank: 7000, can't afford
    assert!(h.unit_at(1, 0).is_none());
    h.order("blue", "build", &[1.0, 0.0, 0.0]); // infantry: 1000
    let new = h.unit_at(1, 0).expect("built");
    assert_eq!(h.var(new, "moved").to_string(), "true", "a new unit waits a turn");
    assert_eq!(h.num("funds_blue"), 1000);
    h.order("blue", "build", &[1.0, 0.0, 0.0]); // occupied now
    assert_eq!(h.units(), 3);
    h.clean();
}

#[test]
fn taking_the_hq_or_the_last_unit_wins() {
    let dir = project("win", false);
    let mut h = H::load(board(&dir, &["H....K."], &[(4, 0, "blue_infantry"), (6, 0, "red_mech")]));
    // Two captures of the red HQ (20 points, 10 a time).
    mv(&mut h, "blue", (4, 0), (5, 0), 2, None);
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (5, 0), (5, 0), 2, None);
    assert_eq!(h.g("winner"), "blue");
    assert_eq!(h.g("how"), "HQ captured");

    let dir = project("rout", false);
    let mut h =
        H::load(board(&dir, &["H....K"], &[(1, 0, "blue_artillery"), (3, 0, "red_infantry")]));
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0))); // 90 x 0.9 = 81
    h.order("blue", "end", &[]);
    h.order("red", "end", &[]);
    mv(&mut h, "blue", (1, 0), (1, 0), 1, Some((3, 0)));
    assert_eq!(h.units(), 1, "the infantry is gone");
    assert_eq!(h.g("winner"), "blue", "red has nothing left");
    assert_eq!(h.g("how"), "Army routed");
    h.clean();
}

/// One R122 case: a tag, the board, its units, the winner, and why.
type LimitCase<'a> = (&'a str, &'a [&'a str], &'a [(i32, i32, &'a str)], &'a str, &'a str);

/// R122: two evenly matched armies could fight for ever (two computers on
/// Twin Bridges were still trading units at the river on day 199). After
/// the day limit the match is decided: more buildings, then the army worth
/// more (cost x health), else a draw.
#[test]
fn r122_a_match_ends_at_the_day_limit_on_buildings_then_army_value() {
    let cases: [LimitCase; 3] = [
        // Blue holds a city as well as its HQ: more buildings, though red's
        // tank is worth more.
        (
            "limit_held",
            &["Hb...K"],
            &[(1, 0, "blue_infantry"), (4, 0, "red_tank")],
            "blue",
            "Day limit: more buildings",
        ),
        // Even buildings: the tank (7000) beats the infantry (1000).
        (
            "limit_worth",
            &["H....K"],
            &[(1, 0, "blue_infantry"), (4, 0, "red_tank")],
            "red",
            "Day limit: a stronger army",
        ),
        (
            "limit_draw",
            &["H....K"],
            &[(1, 0, "blue_infantry"), (4, 0, "red_infantry")],
            "draw",
            "Day limit: even",
        ),
    ];
    for (tag, rows, units, winner, how) in cases {
        let dir = project(tag, false);
        let mut h = H::load_days(board(&dir, rows, units), "hotseat", Some(2));
        for day in 1..=2 {
            assert_eq!(h.g("winner"), "", "{tag}: still on, day {day}");
            h.order("blue", "end", &[]);
            h.order("red", "end", &[]);
        }
        assert_eq!(h.g("winner"), winner, "{tag}");
        assert_eq!(h.g("how"), how, "{tag}");
        assert_eq!(h.num("day"), 3, "{tag}: decided as day 3 began");
        // Over is over: no more orders are taken.
        h.order("blue", "end", &[]);
        assert_eq!(h.g("side"), "blue", "{tag}");
        h.clean();
    }
}

#[test]
fn the_same_orders_make_the_same_game() {
    let play = |tag: &str| {
        let dir = project(tag, true);
        let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
        data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
        let mut h = H::load(data);
        mv(&mut h, "blue", (3, 7), (7, 7), 0, None);
        mv(&mut h, "blue", (3, 4), (6, 4), 0, None);
        h.order("blue", "build", &[2.0, 6.0, 0.0]);
        h.order("blue", "end", &[]);
        mv(&mut h, "red", (20, 7), (16, 7), 0, None);
        h.order("red", "end", &[]);
        let mut state: Vec<String> = h
            .sim
            .state
            .world
            .tags
            .iter()
            .filter(|(_, t)| t.name == "unit")
            .map(|(&id, _)| {
                let p = h.sim.state.world.get_global_position(id);
                format!("{id} {} {} {}", p.x, p.y, h.hp(id))
            })
            .collect();
        state.sort();
        state.push(format!("{} {} {}", h.g("side"), h.num("funds_blue"), h.num("funds_red")));
        h.clean();
        state
    };
    let a = play("det_a");
    assert_eq!(a, play("det_b"));
    // Blue: 6000, less 1000 for the infantry, plus day 2's 6000. Red: 6000.
    assert!(a.iter().any(|s| s.ends_with("blue 11000 6000")), "{a:#?}");
}

/// Step 9.6-5: a map painted with imported tileset regions and no tags on
/// its units or buildings (as the tutorial paints one) plays the same — the
/// director reads cells by the region they show (`get_tile_sprite`).
#[test]
fn a_map_painted_with_regions_alone_plays() {
    let dir = project("regions", false);
    let mut data = board(&dir, &["Hn....QK"], &[(1, 0, "blue_infantry"), (6, 0, "red_tank")]);
    for t in data.tiles.iter_mut().filter(|t| t.layer > 0 && t.sprite.is_some()) {
        t.tag.clear();
    }
    let mut h = H::load(data);
    assert_eq!(h.units(), 2, "both units found by their regions");
    assert_eq!(h.g("own_0_0"), "blue", "the blue HQ, by its region");
    assert_eq!(h.g("own_1_0"), "neutral");
    assert_eq!(h.g("kind_6_0"), "factory");
    mv(&mut h, "blue", (1, 0), (1, 0), 2, None); // capture the city
    assert_eq!(h.num("cap_1_0"), 10);
    h.clean();
}

/// Seen in the exported game: the second line of the title ran through its frame, and
/// none of them stood in the middle.
#[test]
fn r265_the_lines_of_the_title_stand_in_the_middle_of_their_frame() {
    let dir = project("title", true);
    let mut data = LevelData::load(&format!("{DEMO}/title.level")).unwrap();
    data.path = dir.join("title.level").to_string_lossy().into_owned();
    let mut h = H::load(data);
    h.run(2);
    let draws = h.sim.pending_hud_draws();
    let frame = draws.iter().find_map(|d| match d {
        HudDraw::Box { x, w, .. } => Some((*x, x + w)),
        _ => None,
    });
    let (left, right) = frame.expect("the title has a frame");
    let mut lines = 0;
    for draw in draws {
        let HudDraw::Text { x, text, .. } = draw else { continue };
        let end = x + text.chars().count() as i64;
        let (before, after) = (x - left, right - end);
        assert!(
            (before - after).abs() <= 1,
            "{text:?} has {before} cells before it, {after} after"
        );
        lines += 1;
    }
    assert_eq!(lines, 3);
    h.clean();
}
