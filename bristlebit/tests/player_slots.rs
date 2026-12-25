// tests/player_slots.rs — step 1-7's promise: a match on two computers is one
// game. Each computer has its own player at the keyboard and is told only what
// the other player ordered (`orders.rs`), and after every tick both must hold
// exactly the same game.
//
// `Match` is that match without a network. It runs the two computers side by
// side and hands their orders across as text, the way a network would. Each
// has its own keys and mouse, so anything of those that leaks into the rules
// shows up as a difference. The size of the window cannot: since step 1-8 the
// simulation is never told it (`tests/camera_script.rs`).
//
// The camera is compared like everything else, although each player's screen
// follows their own cursor: that is `Simulation::screen_camera`, beside the game.

mod common;
mod tactics;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::components::Controller;
use bristlebit_sim::orders::Orders;
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::simulation::{Simulation, TickInput};
use bristlebit_sim::ui::Players;
use std::collections::BTreeSet;

/// One of the two computers.
struct Computer {
    sim: Simulation,
    logs: Vec<LogEntry>,
    keys: InputSnapshot,
    mouse: MouseSnapshot,
    /// The top-left corner of what is drawn here, to point the mouse with.
    drawn: Vec2,
    /// How many ticks this screen looked somewhere else than the game's camera.
    looked_away: usize,
}

impl Computer {
    fn new(mut sim: Simulation, player: u8) -> Self {
        sim.set_local_players([player]);
        let away = f32::from(player) * 7.0;
        Computer {
            sim,
            logs: Vec::new(),
            keys: InputSnapshot::default(),
            mouse: MouseSnapshot {
                cell: (3.0 + away, 2.0 + away),
                world: (3.0 + 2.0 * away, 2.0),
                ..Default::default()
            },
            drawn: Vec2::new(away, -away),
            looked_away: 0,
        }
    }

    fn press(&mut self, keys: &[&str]) {
        let keys: BTreeSet<String> = keys.iter().map(|k| k.to_string()).collect();
        self.keys = InputSnapshot { held: keys.clone(), pressed: keys };
    }

    fn with_input<R>(&mut self, f: impl FnOnce(&mut Simulation, TickInput<'_>) -> R) -> R {
        let gamepad = GamepadSnapshot::default();
        let input = TickInput {
            input: &self.keys,
            mouse: self.mouse,
            gamepad: &gamepad,
            external_commands: &[],
        };
        f(&mut self.sim, input)
    }

    /// The game as a save would hold it.
    fn game(&self) -> String {
        self.sim.save().to_ron().unwrap()
    }
}

struct Match {
    computers: [Computer; 2],
    ticks: usize,
    /// How many ticks each player ordered something in.
    ordered: [usize; 2],
}

impl Match {
    /// `start` makes the same game twice.
    fn new(mut start: impl FnMut() -> Simulation) -> Self {
        let computers = [Computer::new(start(), 0), Computer::new(start(), 1)];
        Match { computers, ticks: 0, ordered: [0, 0] }
    }

    /// One tick, with each player's keys pressed at their own computer.
    fn tick(&mut self, keys: [&[&str]; 2]) {
        let mut everyone = Orders::new();
        for (player, computer) in self.computers.iter_mut().enumerate() {
            computer.press(keys[player]);
            let before = computer.game();
            let orders = computer.with_input(|sim, input| sim.read_players(&input));
            assert_eq!(before, computer.game(), "reading a player changed the game");
            assert!(orders.keys().all(|&p| usize::from(p) == player), "only their own orders");
            self.ordered[player] += orders.values().filter(|o| !o.is_idle()).count();
            let sent = ron::to_string(&orders).unwrap();
            everyone.extend(ron::from_str::<Orders>(&sent).unwrap());
        }
        for computer in &mut self.computers {
            let out = computer.with_input(|sim, input| sim.tick_with(input, &everyone));
            computer.logs.extend(out.logs);
            let sim = &computer.sim;
            computer.looked_away += usize::from(sim.screen_camera() != sim.state.camera);
        }
        self.ticks += 1;
        self.compare();
    }

    /// Fails at the first line where the two games differ.
    fn compare(&self) {
        let [a, b] = [self.computers[0].game(), self.computers[1].game()];
        if a == b {
            return;
        }
        let at = a.lines().zip(b.lines()).position(|(x, y)| x != y).unwrap_or(0);
        let near =
            |s: &str| s.lines().skip(at.saturating_sub(6)).take(10).collect::<Vec<_>>().join("\n");
        panic!(
            "tick {}: the two computers no longer agree, line {at}.\n--- player 0's:\n{}\n\
             --- player 1's:\n{}",
            self.ticks,
            near(&a),
            near(&b)
        );
    }

    fn global(&self, key: &str) -> String {
        self.computers[0].sim.globals().get(key).map(|v| v.to_string()).unwrap_or_default()
    }

    fn clean(&self) {
        for computer in &self.computers {
            let bad: Vec<_> = computer.logs.iter().filter(|l| l.level != LogLevel::Info).collect();
            assert!(bad.is_empty(), "{bad:#?}");
        }
    }
}

/// A small level in a folder of its own, whose Player runs `script`.
fn level(tag: &str, script: &str) -> LevelData {
    let dir = common::test_temp_dir().join(format!("player_slots_{tag}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    std::fs::write(dir.join("commander.rhai"), script).unwrap();
    let mut data = LevelData::with_player(20, 10);
    data.tiles.clear();
    data.seed = 7;
    data.path = dir.join("level.level").to_string_lossy().into_owned();
    data.player_mut().unwrap().script = Some("commander.rhai".into());
    data
}

fn start(data: LevelData, gameplay_loop: GameplayLoop) -> Simulation {
    let mut sim = Simulation::new(data);
    sim.set_level_source(Box::new(FsLevelSource));
    sim.set_gameplay_loop(gameplay_loop);
    sim.set_ai_turns_per_step(256);
    let logs = sim.on_start();
    assert!(logs.iter().all(|l| l.level == LogLevel::Info), "{logs:#?}");
    sim
}

// ── The two whole games ─────────────────────────────────────────────────

/// Two commanders and a computer player that rolls dice. A commander walks,
/// shops from a menu, talks to someone, animates, and ends the turn. Each
/// computer keeps a cursor of its own in `set_local`.
const DUEL: &str = r#"
fn on_start(id, ctx) {
    if !ctx.has_tag(id, "player") { return; }
    let blue = ctx.spawn_entity("B", 9.0, 5.0, "blue");
    ctx.set_script(blue, "commander.rhai");
    ctx.make_actor(blue, 100);
    ctx.set_controller(blue, "player", 1);
    let rat = ctx.spawn_entity("r", 5.0, 5.0, "rat");
    ctx.set_script(rat, "commander.rhai");
    ctx.make_actor(rat, 100);
}
fn on_input(id, ctx) {
    ctx.set_local("cursor", ctx.get_mouse_x());
    if ctx.has_var(id, "shop") {
        let m = ctx.get_var(id, "shop");
        if ctx.menu_closed(m) { ctx.submit(id, "buy", [ctx.menu_selection(m)]); }
        return;
    }
    if ctx.just_pressed("right") { ctx.submit(id, "walk", [1, 0]); }
    if ctx.just_pressed("b") { ctx.submit(id, "shop", []); }
    if ctx.just_pressed("h") { ctx.menu_open(["Help", "More help"]); }
    if ctx.just_pressed("t") { ctx.draw_dialogue("I am player " + ctx.get_player_slot(id), "Me"); }
    if ctx.just_pressed("e") { ctx.submit(id, "end", []); }
}
fn on_turn(id, ctx) {
    if ctx.get_controller(id) == "ai" {
        ctx.set_position(id, ctx.random_int(1, 18), ctx.random_int(1, 8));
        ctx.add_global("rat", 1);
        return;
    }
    let slot = ctx.get_player_slot(id);
    switch ctx.command_action() {
        "walk" => {
            let x = ctx.get_x(id) + ctx.command_param(0);
            ctx.animate_move(id, x, ctx.get_y(id), 0.05);
            ctx.set_position(id, x, ctx.get_y(id));
            ctx.add_global("walked_" + slot, 1);
        }
        "shop" => { ctx.set_var(id, "shop", ctx.menu_open(["Sword", "Bow", "Boat"], #{ title: "Shop" })); }
        "buy" => {
            ctx.menu_close(ctx.get_var(id, "shop"));
            ctx.remove_var(id, "shop");
            ctx.set_global("bought_" + slot, ctx.command_param(0));
        }
        "end" => { ctx.act(100.0); ctx.add_global("ended_" + slot, 1); }
    }
}
fn on_update(id, ctx) { if ctx.has_local("cursor") { ctx.draw_hud(0, 0, "x", "White", "Reset"); } }
"#;

#[test]
fn r142_two_computers_with_a_player_each_play_the_same_game() {
    let data = level("duel", DUEL);
    let mut game = Match::new(|| start(data.clone(), GameplayLoop::TurnBased));
    let nothing: &[&str] = &[];
    game.tick([nothing, nothing]);
    for key in ["right", "right", "b", "down", "down", "enter", "right", "t", "enter", "e"] {
        // Player 1 leans on their keys through all of player 0's turn.
        let idle: &[&str] = if key == "e" { nothing } else { &["right", "e"] };
        for keys in [&[key][..], nothing, nothing, nothing] {
            game.tick([keys, idle]);
        }
        if key != "e" {
            assert_eq!(game.global("ended_1"), "", "it was player 0's turn, after {key}");
        }
    }
    // Now player 1's, and the other way round.
    for key in ["right", "h", "down", "enter", "b", "down", "enter", "e"] {
        for keys in [&[key][..], nothing, nothing, nothing] {
            game.tick([nothing, keys]);
        }
    }
    let counts = ["walked_0", "bought_0", "bought_1", "ended_0"].map(|k| game.global(k));
    assert_eq!(counts, ["3.0", "2.0", "1.0", "1.0"]);
    assert!(game.global("rat").starts_with(|c: char| c > '0'), "the computer had its turns");
    assert!(game.ordered.iter().all(|&n| n > 5), "{:?}", game.ordered);
    game.clean();
}

/// The next of a fixed, scattered series of numbers, below `n`.
fn next(random: &mut u32, n: usize) -> usize {
    *random = random.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
    (*random >> 16) as usize % n
}

/// Ember Front as it ships, on two computers.
/// The player whose turn it is points the mouse at a unit, sends it somewhere
/// and picks from its menu, while the other presses keys at random. Nothing in
/// the demo was written with two computers in mind, except that its cursor is
/// a `set_local`.
#[test]
fn r142_ember_front_is_the_same_match_on_both_computers() {
    let game = play_ember_front("skirmish", 8);
    let history = game.computers[0].sim.globals()["history"].clone().into_array().unwrap();
    let kinds: Vec<String> =
        history.iter().map(|o| o.clone().into_array().unwrap()[0].to_string()).collect();
    let count = |kind: &str| kinds.iter().filter(|k| *k == kind).count();
    assert_eq!(count("end"), 8, "{kinds:?}");
    assert!(count("move") >= 12, "{kinds:?}");
    assert!(game.ordered.iter().all(|&n| n >= 8), "{:?}", game.ordered);
}

/// A map that scrolls. Each player's screen follows their own cursor, and the
/// camera the game has is still the same one on both computers (step 1-8).
#[test]
fn on_a_map_that_scrolls_the_screens_differ_and_the_match_does_not() {
    let game = play_ember_front("great_war", 2);
    let [a, b] = &game.computers;
    assert!(a.looked_away > 20 && b.looked_away > 20, "{} {}", a.looked_away, b.looked_away);
    assert_eq!(a.sim.state.camera_position, b.sim.state.camera_position);
}

fn play_ember_front(map: &str, turns: usize) -> Match {
    use tactics::{project, DEMO, H};
    let dir = project(&format!("two_computers_{map}"), true);
    let mut data = LevelData::load(&format!("{DEMO}/{map}.level")).unwrap();
    data.path = dir.join(format!("{map}.level")).to_string_lossy().into_owned();
    let size = (data.width as i32, data.height as i32);
    let mut game = Match::new(|| H::load_days(data.clone(), "hotseat", None).sim);
    let mut random = 11_u32;

    // Where `me`'s units stand, and where anyone's do.
    let units = |game: &Match, side: Option<&str>| -> Vec<(i32, i32)> {
        let world = &game.computers[0].sim.state.world;
        let of = |id| world.vars.get(id).and_then(|v| v.values.get("side")).map(|s| s.to_string());
        world
            .tags
            .iter()
            .filter(|(id, t)| t.name == "unit" && (side.is_none() || of(id).as_deref() == side))
            .map(|(&id, _)| world.get_global_position(id))
            .map(|p| (p.x.round() as i32, p.y.round() as i32))
            .collect()
    };
    // `me` points at a cell (if given) and presses Enter. The other player
    // presses something too, which must come to nothing.
    let confirm = |game: &mut Match, me: usize, at: Option<(i32, i32)>, other: usize| {
        if let Some((x, y)) = at {
            let computer = &mut game.computers[me];
            let on_screen = Vec2::new(x as f32 + 0.5, y as f32 + 0.5) - computer.drawn;
            computer.mouse.cell = (on_screen.x, on_screen.y);
            computer.mouse.world = (x as f32 + 0.5, y as f32 + 0.5);
        }
        let idle: &[&str] = [&["enter"], &["up"], &["x"], &["right"]][other % 4];
        let keys =
            |mine: &'static [&'static str]| if me == 0 { [mine, idle] } else { [idle, mine] };
        game.tick(keys(&[]));
        game.tick(keys(&["enter"]));
    };

    for turn in 0..turns {
        let side = game.global("side");
        let me = usize::from(side == "red");
        assert_eq!(me, turn % 2, "the players take turns");
        confirm(&mut game, me, None, 1); // "Ready?"
        for _ in 0..4 {
            let mine = units(&game, Some(&side));
            let (x, y) = mine[next(&mut random, mine.len())];
            let to = [(1, 0), (0, 1), (-1, 0), (0, -1), (0, 0)][next(&mut random, 5)];
            confirm(&mut game, me, Some((x, y)), next(&mut random, 4));
            confirm(&mut game, me, Some((x + to.0, y + to.1)), next(&mut random, 4));
            confirm(&mut game, me, None, next(&mut random, 4));
            for _ in 0..30 {
                game.tick([&[], &[]]);
            }
            // Whatever is still open: a menu, a unit with nowhere to go.
            for _ in 0..3 {
                game.tick([&["backspace"], &["backspace"]]);
            }
        }
        // Nobody on it and nothing built there: that opens "End turn".
        let taken = units(&game, None);
        let free = (0..size.1)
            .flat_map(|y| (0..size.0).map(move |x| (x, y)))
            .find(|c| !taken.contains(c) && game.global(&format!("own_{}_{}", c.0, c.1)).is_empty())
            .unwrap();
        confirm(&mut game, me, Some(free), 1);
        confirm(&mut game, me, None, 1);
        for _ in 0..5 {
            game.tick([&[], &[]]);
        }
    }
    game.clean();
    game
}

// ── Menus ───────────────────────────────────────────────────────────────

/// A shopkeeper, who is nobody's actor, gives each player a menu and says
/// something to player 1.
const KEEPER: &str = r#"
fn on_update(id, ctx) {
    if !ctx.has_global("m0") {
        ctx.set_global("m0", ctx.menu_open(["a", "b", "c"]));
        ctx.set_global("m1", ctx.menu_open(["x", "y", "z"], #{ player: 1 }));
        return;
    }
    for p in 0..2 {
        let m = ctx.get_global("m" + p);
        ctx.set_global("row" + p, ctx.menu_selection(m));
        ctx.set_global("closed" + p, ctx.menu_closed(m));
    }
    if ctx.menu_closed(ctx.get_global("m1")) && !ctx.has_global("said") {
        ctx.set_global("said", ctx.draw_dialogue("Thank you.", "Keeper", 1));
    }
    ctx.set_global("talking", "" + ctx.dialogue_open() + ctx.dialogue_open(0) + ctx.dialogue_open(1));
}
"#;

#[test]
fn r147_each_player_has_their_own_menus_and_dialogue() {
    // In real time too: menus do not wait for turns.
    for gameplay_loop in [GameplayLoop::TurnBased, GameplayLoop::RealTime] {
        let data = level("menus", KEEPER);
        let mut game = Match::new(|| start(data.clone(), gameplay_loop));
        let nothing: &[&str] = &[];
        game.tick([nothing, nothing]);
        // Both press Down in the same tick, then only player 1 again.
        game.tick([&["down"], &["down"]]);
        game.tick([nothing, &["down"]]);
        assert_eq!((game.global("row0"), game.global("row1")), ("1".into(), "2".into()));
        // Player 1 chooses. Player 0's menu stays open.
        game.tick([nothing, &["enter"]]);
        assert_eq!(
            (game.global("closed0"), game.global("closed1")),
            ("false".into(), "true".into())
        );
        game.tick([nothing, nothing]);
        assert_eq!(game.global("talking"), "truefalsetrue");
        // Each screen shows its own player's, and only that.
        let ui = game.computers[0].sim.ui();
        let (zero, one) = (Players::from([0]), Players::from([1]));
        assert!(ui.active_menu(&zero).is_some() && ui.open_dialogue(&zero).is_none());
        assert!(ui.active_menu(&one).is_none() && ui.open_dialogue(&one).is_some());
        // Enter reads player 1's box to the end, and takes "a" to "c" for player 0.
        game.tick([&["enter"], &["enter"]]);
        game.tick([nothing, nothing]);
        assert_eq!(game.global("talking"), "falsefalsefalse");
        assert_eq!(game.global("row0"), "1");
        game.clean();
    }
}

// ── What `on_input` may do ──────────────────────────────────────────────

fn one_player(tag: &str, script: &str, gameplay_loop: GameplayLoop) -> Computer {
    Computer::new(start(level(tag, script), gameplay_loop), 0)
}

fn step(computer: &mut Computer, keys: &[&str]) {
    computer.press(keys);
    let out = computer.with_input(|sim, input| sim.tick(input));
    computer.logs.extend(out.logs);
}

#[test]
fn on_input_changes_nothing_in_the_game_and_says_so_once() {
    let script = r#"
    fn on_start(id, ctx) { ctx.start_timer("t", 0.0); }
    fn on_input(id, ctx) {
        ctx.set_var(id, "k", 1);
        let _n = ctx.add_global("g", 1);
        ctx.set_persistent("p", 1);
        ctx.set_velocity(id, 5.0, 0.0);
        ctx.set_position(id, 3.0, 3.0);
        let e = ctx.spawn_entity("x", 1.0, 1.0, "made");
        ctx.despawn(id);
        let _r = ctx.random_int(1, 6);
        ctx.start_timer("late", 1.0);
        ctx.animate_flash(id, "Red", 1.0);
        ctx.tile_fill(0, 0, 3, 3, "wall");
        ctx.push_scene("pause");
        ctx.load_level("other.level");
        ctx.act(100.0);
        ctx.draw_hud(0, 0, "drawn", "White", "Reset");
        ctx.set_local("mine", 1);
        ctx.log("still logged");
    }
    "#;
    let mut c = one_player("refused", script, GameplayLoop::TurnBased);
    for _ in 0..5 {
        let before = c.game();
        c.with_input(|sim, input| sim.read_players(&input));
        assert_eq!(before, c.game());
        step(&mut c, &[]);
    }
    let warned = |what: &str| {
        c.logs.iter().filter(|l| l.level == LogLevel::Warning && l.text.contains(what)).count()
    };
    let calls = [
        "set_var()",
        "set_global()",
        "set_persistent()",
        "set_velocity()",
        "set_position()",
        "spawn_entity()",
        "despawn()",
        "random_",
        "a timer call",
        "animate_",
        "push_scene()",
        "load_level()",
        "act()",
    ];
    for call in calls {
        assert_eq!(warned(call), 1, "{call}: {:#?}", c.logs);
    }
    assert!(c.logs.iter().all(|l| l.level != LogLevel::Error), "{:#?}", c.logs);
    assert!(c.logs.iter().any(|l| l.text.contains("still logged")));
    let hud: Vec<_> = c.sim.pending_hud_draws().iter().collect();
    assert_eq!(hud.len(), 1, "what it draws is kept, once per tick");
}

/// The tick goes on with the world `on_input` read, but its clips have moved on.
#[test]
fn on_update_sees_the_clips_of_its_own_tick_after_on_input() {
    let script = r#"
    fn on_start(id, ctx) {
        ctx.register_clip("walk", "abc", 20.0, false);
        ctx.play_clip_once(id, "walk");
    }
    fn on_input(id, ctx) { ctx.submit(id, "go", []); }
    fn on_update(id, ctx) {
        ctx.set_global("frame", ctx.get_frame(id));
        if ctx.clip_finished(id) { let _n = ctx.add_global("finished", 1); }
    }
    "#;
    let mut c = one_player("clips", script, GameplayLoop::RealTime);
    let player = c.sim.state.world.find_by_tag("player").unwrap();
    let mut frames = BTreeSet::new();
    for tick in 0..30 {
        step(&mut c, &[]);
        let frame = c.sim.state.world.animators[&player].frame;
        assert_eq!(c.sim.globals()["frame"].to_string(), frame.to_string(), "tick {tick}");
        frames.insert(frame);
    }
    assert!(frames.len() > 1, "the clip played");
    assert_eq!(c.sim.globals()["finished"].to_string(), "1.0");
}

/// A mistake in `on_input` happens at one computer only. If only that one
/// stopped the script, the two would part ways.
#[test]
fn an_error_in_on_input_stops_the_script_on_every_computer() {
    let script = r#"
    fn on_input(id, ctx) { if ctx.just_pressed("x") { ctx.no_such_function(); } }
    fn on_update(id, ctx) { let _n = ctx.add_global("updates", 1); }
    "#;
    let data = level("failed", script);
    let mut game = Match::new(|| start(data.clone(), GameplayLoop::TurnBased));
    game.tick([&[], &[]]);
    game.tick([&["x"], &[]]);
    game.tick([&[], &[]]);
    for computer in &game.computers {
        assert_eq!(computer.sim.state.stopped_entities.len(), 1);
    }
    assert_eq!(game.global("updates"), "1.0", "it runs no more, on either");
}

/// What I press while the other player's piece slides is not for my turn.
/// Waiting for the computer's pieces, or my own, it is (D19).
#[test]
fn keys_pressed_during_another_players_animation_are_not_kept() {
    let script = r#"
    fn on_start(id, ctx) {
        let other = ctx.spawn_entity("o", 5.0, 5.0, "other");
        ctx.make_actor(other, 100);
        if ctx.has_persistent("rival") { ctx.set_controller(other, "player", 1); }
    }
    fn on_input(id, ctx) { if ctx.just_pressed("e") { ctx.submit(id, "end", []); } }
    fn on_turn(id, ctx) {
        if ctx.command_action() == "end" { ctx.act(100.0); let _n = ctx.add_global("ended", 1); }
    }
    "#;
    for (rival, ended) in [(true, 1), (false, 2)] {
        let mut sim = Simulation::new(level("other_slides", script));
        sim.set_level_source(Box::new(FsLevelSource));
        sim.set_gameplay_loop(GameplayLoop::TurnBased);
        if rival {
            sim.state.persistent.insert("rival".into(), true.into());
        }
        sim.on_start();
        let mut c = Computer::new(sim, 0);
        let other = c.sim.state.world.find_by_tag("other").unwrap();
        c.sim.state.animations.insert(other, 8);
        step(&mut c, &["e"]); // ends player 0's turn; the other one is sliding
        step(&mut c, &["e"]);
        for _ in 0..10 {
            step(&mut c, &[]);
        }
        if rival {
            // Nobody plays the rival here, so their turn is ended for them.
            c.sim.state.scheduler.advance(other, Controller::Player(1), 100);
        }
        for _ in 0..3 {
            step(&mut c, &[]);
        }
        assert_eq!(c.sim.globals()["ended"].to_string(), format!("{ended}.0"), "rival: {rival}");
    }
}

/// An order can arrive while its actor is still sliding into place.
#[test]
fn an_order_given_during_an_animation_is_carried_out_after_it() {
    let script = r#"
    fn on_input(id, ctx) { }
    fn on_turn(id, ctx) { let _n = ctx.add_global("done", 1); }
    "#;
    let mut c = one_player("late_order", script, GameplayLoop::TurnBased);
    let player = c.sim.state.world.find_by_tag("player").unwrap();
    c.sim.state.animations.insert(player, 6);
    let mut orders = Orders::new();
    orders.entry(0).or_default().commands.push(bristlebit_sim::command::Command {
        actor: player,
        action: "go".into(),
        params: vec![],
        cost: None,
    });
    c.with_input(|sim, input| sim.tick_with(input, &orders));
    assert!(!c.sim.globals().contains_key("done"), "it waits");
    for _ in 0..10 {
        step(&mut c, &[]);
    }
    assert_eq!(c.sim.globals()["done"].to_string(), "1.0", "once");
}

// ── Older saves ─────────────────────────────────────────────────────────

/// `save.ron` was written by the engine of step 1-6, in save format 1: one set
/// of menus for everybody, and players called `Local`.
#[test]
fn a_save_in_format_1_opens_and_its_menus_are_player_0s() {
    const DIR: &str = "tests/fixtures/save_format_1";
    let save = SaveState::load(&format!("{DIR}/save.ron")).unwrap();
    assert_eq!(save.version, 1, "this test is about an older save");
    let level = LevelData::load(&format!("{DIR}/small.level")).unwrap();
    let mut sim = Simulation::from_save(level, save);
    sim.set_level_source(Box::new(FsLevelSource));
    sim.set_gameplay_loop(GameplayLoop::TurnBased);
    let logs = sim.on_start();
    assert!(logs.iter().all(|l| l.level != LogLevel::Error), "{logs:#?}");
    let controllers: Vec<_> = sim.state.world.actors.values().map(|a| a.controller).collect();
    assert_eq!(controllers, [Controller::Player(0), Controller::Player(1)]);

    let mut c = Computer::new(sim, 0);
    step(&mut c, &["enter"]); // the dialogue box was on top
    step(&mut c, &["down"]);
    step(&mut c, &["enter"]);
    let global = |k: &str| c.sim.globals()[k].to_string();
    assert_eq!([global("read"), global("closed"), global("chosen")], ["true", "true", "1"]);
    // Saved again, it is a save of today's.
    let again = SaveState::from_ron(&c.sim.save().to_ron().unwrap()).unwrap();
    assert_eq!(again.version, bristlebit_sim::save::SAVE_FORMAT_VERSION);
}

// ── Keys outside `on_input` (step 1-10) ─────────────────────────────────

/// Scripts may read keys and the mouse anywhere, and get the same answer at
/// both computers. An object a player controls sees only that player's.
#[test]
fn r182_keys_read_outside_on_input_are_the_same_on_every_computer() {
    let script = r#"
    fn on_start(id, ctx) {
        let other = ctx.spawn_entity("o", 5.0, 5.0, "other");
        ctx.make_actor(other, 100);
        ctx.set_controller(other, "player", 1);
        ctx.set_script(other, "reader.rhai");
        let rock = ctx.spawn_entity("r", 6.0, 5.0, "rock");
        ctx.set_script(rock, "reader.rhai");
    }
    "#;
    let reader = r#"
    fn on_update(id, ctx) {
        let seen = "";
        for key in ["a", "b"] { if ctx.just_pressed(key) { seen += key; } }
        if ctx.is_held("a") { seen += "+"; }
        ctx.set_global(ctx.get_tag(id), seen);
        ctx.set_global(ctx.get_tag(id) + "_mouse", ctx.get_mouse_x());
    }
    "#;
    for gameplay_loop in [GameplayLoop::TurnBased, GameplayLoop::RealTime] {
        let data = level("shared_keys", script);
        let folder = std::path::Path::new(&data.path).parent().unwrap().to_path_buf();
        std::fs::write(folder.join("reader.rhai"), reader).unwrap();
        let mut game = Match::new(|| start(data.clone(), gameplay_loop));
        for (keys, other, rock) in [
            ([&["a"][..], &["b"][..]], "b", "ab+"),
            ([&[][..], &["a"][..]], "a+", "a+"),
            ([&["b"][..], &[][..]], "", "b"),
        ] {
            game.tick([&[], &[]]); // the scripts are attached one tick later
            game.tick(keys);
            assert_eq!(
                (game.global("other").as_str(), game.global("rock").as_str()),
                (other, rock)
            );
        }
        // Player 1's object follows player 1's mouse, which is at 10.
        assert_eq!(game.global("other_mouse"), "10.0");
        assert_eq!(game.global("rock_mouse"), "3.0", "the first player's, for everyone else");
        game.clean();
    }
}

/// A scene belongs to the whole game, so anyone's key works in it.
#[test]
fn r182_a_scene_answers_to_either_players_keys() {
    let script = r#"fn on_start(id, ctx) { ctx.push_scene("ask"); }"#;
    let data = level("scene_keys", script);
    let folder = std::path::Path::new(&data.path).parent().unwrap().join("scenes");
    std::fs::create_dir_all(&folder).unwrap();
    let ask = r#"fn on_input(id, ctx) { if ctx.just_pressed("y") { ctx.pop_scene(); } }"#;
    std::fs::write(folder.join("ask.rhai"), ask).unwrap();
    let mut game = Match::new(|| start(data.clone(), GameplayLoop::TurnBased));
    game.tick([&[], &[]]);
    game.tick([&[], &[]]);
    assert_eq!(game.computers[0].sim.scene_names(), ["ask"]);
    game.tick([&[], &["y"]]);
    assert!(game.computers.iter().all(|c| c.sim.scene_names().is_empty()));
}
