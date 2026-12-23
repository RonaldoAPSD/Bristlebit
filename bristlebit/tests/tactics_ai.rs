// tests/tactics_ai.rs — Step 9.6-5 (docs/bristlebit-master-plan.md §5.8.6):
// Ember Front's computer opponent, and the property online play is built on:
// a match is its orders. Two computers play the shipped map to the end
// (R122's day limit decides it if nothing else does); the same match comes
// out twice; and its order history (the director's "history" global —
// every order carried out, as the command that makes it), fed back as a
// hot-seat game's player orders, rebuilds the same board and the same
// result.

mod common;
mod tactics;

use bristlebit::prelude::*;
use tactics::*;

/// The day limit the computer match is played to (the shipped default is
/// 30; 8 keeps the test quick and still ends the match by the rules).
const DAYS: i64 = 8;

fn skirmish(tag: &str, fog: bool) -> LevelData {
    let dir = project(tag, fog);
    let mut data = LevelData::load(&format!("{DEMO}/skirmish.level")).unwrap();
    data.path = dir.join("skirmish.level").to_string_lossy().into_owned();
    data
}

/// The orders carried out so far, as `["move", u, x, y, act, target]`,
/// `["build", x, y, kind]` and `["end"]`.
fn history(h: &H) -> Vec<Vec<String>> {
    let Some(v) = h.sim.globals().get("history") else { return Vec::new() };
    v.clone()
        .into_array()
        .unwrap()
        .into_iter()
        .map(|c| c.into_array().unwrap().into_iter().map(|x| x.to_string()).collect())
        .collect()
}

fn ends(h: &H) -> usize {
    history(h).iter().filter(|c| c[0] == "end").count()
}

/// What decides who's winning: every unit, both treasuries, every owner,
/// and the result.
fn board_state(h: &H) -> Vec<String> {
    let mut out: Vec<String> = h
        .sim
        .state
        .world
        .tags
        .iter()
        .filter(|(_, t)| t.name == "unit")
        .map(|(&id, _)| {
            let p = h.sim.state.world.get_global_position(id);
            format!("unit {id} {} {} {} hp{}", h.var(id, "side"), p.x, p.y, h.hp(id))
        })
        .collect();
    out.sort();
    out.push(format!("funds {} {}", h.num("funds_blue"), h.num("funds_red")));
    let mut owners: Vec<String> = h
        .sim
        .globals()
        .iter()
        .filter(|(k, _)| k.starts_with("own_"))
        .map(|(k, v)| format!("{k}={v}"))
        .collect();
    owners.sort();
    out.extend(owners);
    out.push(format!("winner {} ({})", h.g("winner"), h.g("how")));
    out
}

#[test]
fn the_computer_takes_its_turn_and_hands_back() {
    let mut h = H::load_mode(skirmish("ai_turn", true), "cpu");
    let red_start = board_state(&h);
    h.order("blue", "end", &[]);
    for _ in 0..4000 {
        if h.g("side") == "blue" {
            break;
        }
        h.run(1);
    }
    assert_eq!(h.g("side"), "blue", "red's computer ended its turn");
    assert_eq!(h.num("day"), 2);
    let hist = history(&h);
    let red_moves = hist.iter().filter(|c| c[0] == "move").count();
    assert_eq!(red_moves, 7, "every red unit had an order: {hist:?}");
    assert!(hist.iter().any(|c| c[0] == "build"), "and it spent its funds: {hist:?}");
    assert_ne!(board_state(&h), red_start, "the board changed");
    h.clean();
}

/// Two computers on the shipped map, played until the match is over.
fn watch(tag: &str) -> (Vec<Vec<String>>, Vec<String>, H) {
    let mut h = H::load_days(skirmish(tag, false), "watch", Some(DAYS));
    for _ in 0..80_000 {
        if !h.g("winner").is_empty() {
            break;
        }
        h.run(1);
    }
    let state = board_state(&h);
    (history(&h), state, h)
}

#[test]
fn a_computer_match_is_the_same_twice_and_replays_from_its_orders() {
    let (hist, state, a) = watch("watch_a");
    assert!(!a.g("winner").is_empty(), "the match ended ({} turns)", ends(&a));
    assert!(ends(&a) <= DAYS as usize * 2, "within the day limit");
    assert!(hist.iter().filter(|c| c[0] == "move").count() > 30, "{} orders", hist.len());
    let fights = hist.iter().filter(|c| c[0] == "move" && c[4] == "1").count();
    let (hist_b, state_b, b) = watch("watch_b");
    assert_eq!(hist, hist_b, "the same orders");
    assert_eq!(state, state_b, "the same board");
    a.clean();
    b.clean();

    // The same orders, now as a hot-seat game's: the same board.
    let mut r = H::load_days(skirmish("watch_replay", false), "hotseat", Some(DAYS));
    let mut side = "blue";
    for cmd in &hist {
        let params: Vec<f64> = cmd[1..].iter().map(|p| p.parse::<f64>().unwrap()).collect();
        r.order(side, &cmd[0], &params);
        if cmd[0] == "end" {
            side = if side == "blue" { "red" } else { "blue" };
        }
    }
    assert_eq!(history(&r), hist, "every order was accepted again");
    assert_eq!(board_state(&r), state, "the replay ends on the same board, the same result");
    r.clean();
    eprintln!(
        "watched to the end: {} ({}), {} orders, {fights} attacks",
        a.g("winner"),
        a.g("how"),
        hist.len()
    );
}
