// tests/script_contract.rs — step 1-10: what a script author can count on.
//
//   - Calls are carried out in the order they were made (R149).
//   - A mistake stops one object, not all that share its script (R137).
//   - Scripts can share files.
//   - A value a saved game cannot hold is refused (R179), and nothing in a
//     script reads a clock or stops the program (R180).
//   - A scene has its own time (R181).
//
// Everything runs through `Simulation`, with its files in memory. Keys on two
// computers (R182) are in `player_slots.rs`, and R178 is a node graph's
// (`bristlebit-sim/src/graph/graph_run_tests.rs`).

use bristlebit::prelude::*;
use bristlebit_sim::command::{GamepadSnapshot, InputSnapshot, MouseSnapshot};
use bristlebit_sim::components::SpriteSource;
use bristlebit_sim::level::{ObjectRecord, TileRecord};
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::save::SaveState;
use bristlebit_sim::scripting::{LogEntry, LogLevel, TimerState};
use bristlebit_sim::simulation::{Simulation, TickInput};
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

/// A project in memory. Its files can be changed while the game runs.
#[derive(Clone, Default)]
struct Files(Rc<RefCell<BTreeMap<String, String>>>);

impl Files {
    fn put(&self, path: &str, text: &str) {
        self.0.borrow_mut().insert(format!("game/{path}"), text.to_string());
    }
}

/// `resolve_exit_path` joins folders with this system's own separator.
fn plain(path: &str) -> String {
    path.replace('\\', "/")
}

impl LevelSource for Files {
    fn exists(&self, path: &str) -> bool {
        self.0.borrow().contains_key(&plain(path))
    }
    fn read_to_string(&self, path: &str) -> Result<String, String> {
        self.0.borrow().get(&plain(path)).cloned().ok_or_else(|| format!("no file {path}"))
    }
}

const TILESET: &str = r#"(
    name: "hero", image: "hero.png", cell_w: 16, cell_h: 16, margin: 0, spacing: 0,
    columns: 1, rows: 1, regions: [(name: "stand", col: 0, row: 0, w: 1, h: 1)],
)"#;
const CLIP: &str = r#"(name: "walk", tileset: "hero", frames: ["stand"], fps: 4.0, looping: true)"#;

struct Game {
    files: Files,
    sim: Simulation,
    logs: Vec<LogEntry>,
}

/// A level of 20 by 10 whose player runs `player.rhai`. Every other file named
/// `<tag>.rhai` in `files` gets an object with that tag that runs it.
fn game(files: &[(&str, &str)]) -> Game {
    let store = Files::default();
    store.put("project.ron", "");
    store.put("assets/tilesets/hero.ron", TILESET);
    store.put("assets/clips/walk.ron", CLIP);
    let mut level = LevelData::with_player(20, 10);
    level.path = "game/level.level".into();
    level.player_mut().unwrap().script = Some("player.rhai".into());
    store.put("player.rhai", "");
    for (name, text) in files {
        store.put(name, text);
        let tag = name.trim_end_matches(".rhai");
        if tag != "player" && !tag.contains('/') {
            // The player is made last.
            let nth = level.objects.len() - 1;
            level.objects.insert(nth, object(tag, name, nth));
        }
    }
    start(level, store)
}

fn object(tag: &str, script: &str, nth: usize) -> ObjectRecord {
    let mut tile = ObjectRecord::from(TileRecord::new(
        3 + nth as i32,
        5,
        0,
        'o',
        Color::White,
        Color::Reset,
        false,
        true,
        tag,
    ));
    tile.script = Some(script.into());
    tile
}

fn start(level: LevelData, files: Files) -> Game {
    begin(Simulation::new(level), files)
}

fn begin(mut sim: Simulation, files: Files) -> Game {
    sim.set_level_source(Box::new(files.clone()));
    sim.set_gameplay_loop(GameplayLoop::RealTime);
    let logs = sim.on_start();
    Game { files, sim, logs }
}

impl Game {
    fn steps(&mut self, n: usize) -> &mut Self {
        for _ in 0..n {
            let out = self.sim.tick(TickInput {
                input: &InputSnapshot::default(),
                mouse: MouseSnapshot::default(),
                gamepad: &GamepadSnapshot::default(),
                external_commands: &[],
            });
            self.logs.extend(out.logs);
        }
        self
    }
    fn tagged(&self, tag: &str) -> EntityId {
        self.sim.state.world.find_by_tag(tag).unwrap_or_else(|| panic!("no {tag}"))
    }
    fn global(&self, key: &str) -> String {
        self.sim.globals().get(key).map(|v| v.to_string()).unwrap_or_else(|| "none".into())
    }
    fn said(&self, level: LogLevel, what: &str) -> usize {
        self.logs.iter().filter(|l| l.level == level && l.text.contains(what)).count()
    }
    fn errors(&self) -> Vec<&str> {
        let bad = self.logs.iter().filter(|l| l.level == LogLevel::Error);
        bad.map(|l| l.text.as_str()).collect()
    }
    /// The game after saving it and loading the save.
    fn reloaded(&self) -> Game {
        let text = self.sim.save().to_ron().unwrap();
        let sim =
            Simulation::from_save(self.sim.level().clone(), SaveState::from_ron(&text).unwrap());
        begin(sim, self.files.clone())
    }
    /// Changes a file and puts it into the running game.
    fn edit(&mut self, path: &str, text: &str) {
        self.files.put(path, text);
        let full = self.sim.script_files().into_iter().find(|p| plain(p) == format!("game/{path}"));
        let full = full.unwrap_or_else(|| panic!("{path} is not in use"));
        assert!(!self.sim.is_script_running(&full, text) || text.is_empty());
        self.logs.extend(self.sim.reload_script(&full, text));
    }
}

// ── The order of calls ──────────────────────────────────────────────────

/// Setting a clip or a sprite clears the tint. It was always carried out last,
/// so a tint given right after it was lost.
#[test]
fn r149_a_tint_after_a_clip_or_sprite_stays() {
    for call in [r#"ctx.play_project_clip(id, "walk");"#, r#"ctx.set_sprite(id, "hero", "stand");"#]
    {
        let tint = r#"ctx.set_tint(id, "Red", "Reset");"#;
        let after = game(&[("player.rhai", &format!("fn on_start(id, ctx) {{ {call} {tint} }}"))]);
        let sprite = &after.sim.state.world.sprites[&after.tagged("player")];
        assert_eq!(sprite.tint, Color::Red, "{call} then the tint: {:?}", after.logs);
        let before = game(&[("player.rhai", &format!("fn on_start(id, ctx) {{ {tint} {call} }}"))]);
        let sprite = &before.sim.state.world.sprites[&before.tagged("player")];
        assert_eq!(sprite.tint, Color::White, "the tint, then {call}");
    }
}

/// Nothing after a call that takes a file may be forgotten.
#[test]
fn r149_calls_after_one_that_takes_a_file_are_carried_out() {
    let g = game(&[(
        "player.rhai",
        r#"fn on_start(id, ctx) {
            ctx.set_sprite(id, "hero", "stand");
            ctx.set_size(id, 3, 2);
            ctx.set_sprite(id, "hero", "no such region");
            ctx.set_flip(id, true, false);
            ctx.set_y_sort(true);
            ctx.set_position(id, 7.0, 4.0);
            ctx.set_var(id, "last", 1);
        }"#,
    )]);
    let (world, player) = (&g.sim.state.world, g.tagged("player"));
    let sprite = &world.sprites[&player];
    assert_eq!(sprite.size, Some(Vec2::new(3.0, 2.0)));
    assert!(sprite.flip_x && world.y_sort);
    assert!(matches!(sprite.source, SpriteSource::Texture { .. }));
    assert_eq!(world.transforms[&player].position, Vec2::new(7.0, 4.0));
    assert!(world.vars[&player].values.contains_key("last"));
}

#[test]
fn r149_moving_and_attaching_happen_in_order() {
    // Attached first, it is then put 1 beside its parent. Moved first, it
    // keeps the place it was moved to.
    for (calls, x) in [
        ("ctx.set_parent_keep_world(a, id); ctx.set_position(a, 1.0, 0.0);", 1.0),
        ("ctx.set_position(a, 1.0, 0.0); ctx.set_parent_keep_world(a, id);", 1.0 - 9.0),
    ] {
        let script = format!(
            r#"fn on_start(id, ctx) {{
                ctx.set_position(id, 9.0, 0.0);
                let a = ctx.spawn_entity("a", 5.0, 0.0, "a");
                {calls}
            }}"#
        );
        let g = game(&[("player.rhai", &script)]);
        assert_eq!(g.sim.state.world.transforms[&g.tagged("a")].position.x, x, "{calls}");
    }
}

#[test]
fn r149_what_is_done_to_something_gone_does_nothing() {
    let g = game(&[(
        "player.rhai",
        r#"fn on_start(id, ctx) {
            let gone = ctx.spawn_entity("a", 5.0, 0.0, "gone");
            let child = ctx.spawn_entity("b", 6.0, 0.0, "child");
            ctx.make_actor(gone, 100);
            ctx.despawn(gone);
            ctx.set_parent(child, gone);
            ctx.set_tag(gone, "ghost");
            ctx.set_var(gone, "k", 1);
            ctx.make_actor(gone, 100);
            ctx.play_clip(gone, "walk");
            ctx.animate_flash(gone, "Red", 1.0);
        }"#,
    )]);
    let state = &g.sim.state;
    let child = &state.world.transforms[&g.tagged("child")];
    assert_eq!((child.parent, child.position.x), (None, 6.0), "not attached to nothing");
    assert!(state.world.find_by_tag("ghost").is_none() && state.animations.is_empty());
    assert_eq!(state.world.actors.len(), 1, "only the player");
    assert!(state.world.vars.is_empty() && state.world.animators.is_empty());
}

#[test]
fn r149_clearing_removes_only_what_came_before_it() {
    let mut g = game(&[(
        "player.rhai",
        r#"fn on_update(id, ctx) {
            ctx.set_persistent("before", 1);
            ctx.clear_all_persistent();
            ctx.set_persistent("after", 1);
            ctx.play_music("old.ogg");
            ctx.stop_music();
            ctx.draw_hud(0, 0, "before", "White", "Reset");
            ctx.clear_hud();
            ctx.draw_hud(0, 0, "after", "White", "Reset");
        }"#,
    )]);
    g.steps(1);
    assert_eq!(g.sim.state.persistent.keys().collect::<Vec<_>>(), ["after"]);
    assert_eq!(g.sim.pending_hud_draws().len(), 1);
    let audio = g.sim.take_audio_requests();
    assert!(audio.stop_music && audio.music.is_none(), "stopped after it was started");
}

#[test]
fn r149_a_view_is_computed_when_it_is_asked_for() {
    let start = r##"ctx.tile_def("wall", #{ glyph: "#", solid: true });"##;
    let (wall, look) = (r#"ctx.tile_set(5, 5, "wall");"#, "ctx.compute_fov(2, 5, 8);");
    for (calls, behind) in [([wall, look], "false"), ([look, wall], "true")] {
        let mut g = game(&[(
            "player.rhai",
            &format!(
                "fn on_start(id, ctx) {{ {start} {} {} }}
                 fn on_update(id, ctx) {{ ctx.set_global(\"behind\", ctx.is_in_fov(8, 5)); }}",
                calls[0], calls[1]
            ),
        )]);
        g.steps(1);
        assert_eq!(g.global("behind"), behind, "{calls:?}");
    }
}

/// Menus take the keyboard, so one that nobody can answer would lock the game.
#[test]
fn r149_a_scene_that_closes_itself_leaves_no_menu_behind() {
    for calls in
        [r#"ctx.menu_open(["a"]); ctx.pop_scene();"#, r#"ctx.pop_scene(); ctx.menu_open(["a"]);"#]
    {
        let mut g = game(&[
            ("player.rhai", r#"fn on_start(id, ctx) { ctx.push_scene("shop"); }"#),
            ("scenes/shop.rhai", &format!("fn on_update(id, ctx) {{ {calls} }}")),
        ]);
        g.steps(3);
        assert!(g.sim.scene_names().is_empty(), "{:?}", g.logs);
        assert_eq!(g.sim.ui().menus.len(), 0, "{calls}");
    }
}

// ── Errors ──────────────────────────────────────────────────────────────

/// Two objects with one script. The one tagged "bad" makes a mistake.
const ONE_FAILS: &str = r#"
fn on_update(id, ctx) {
    if ctx.has_tag(id, "bad") { ctx.no_such_call(); }
    let _n = ctx.add_global("ran", 1);
}"#;

fn one_fails() -> Game {
    let store = Files::default();
    store.put("project.ron", "");
    store.put("both.rhai", ONE_FAILS);
    let mut level = LevelData::with_player(20, 10);
    level.path = "game/level.level".into();
    level.objects.push(object("bad", "both.rhai", 0));
    level.objects.push(object("good", "both.rhai", 1));
    level.objects.push(object("bad", "both.rhai", 2));
    start(level, store)
}

#[test]
fn r137_an_error_stops_only_the_object_it_happened_to() {
    let mut g = one_fails();
    g.steps(5);
    assert_eq!(g.global("ran"), "5.0", "the good one went on");
    assert_eq!(g.sim.state.stopped_entities.len(), 2);
    assert_eq!(g.errors().len(), 1, "one line for one mistake: {:#?}", g.errors());

    // The same after a save, and nothing is said twice.
    let mut loaded = g.reloaded();
    loaded.steps(5);
    assert_eq!((loaded.global("ran").as_str(), loaded.errors().len()), ("10.0", 0));

    // Corrected, all three run.
    g.edit("both.rhai", &ONE_FAILS.replace("ctx.no_such_call();", ""));
    g.steps(1);
    assert_eq!(g.global("ran"), "8.0");
}

#[test]
fn r137_an_object_given_another_script_runs_again() {
    let fixer = r#"fn on_update(id, ctx) {
        if ctx.get_elapsed() > 0.05 { ctx.set_script(ctx.find_by_tag("bad"), "fine.rhai"); }
    }"#;
    let fine = r#"fn on_update(id, ctx) { let _n = ctx.add_global("fine", 1); }"#;
    let mut g = game(&[
        ("player.rhai", fixer),
        ("bad.rhai", "fn on_update(id, ctx) { ctx.no_such_call(); }"),
        ("fine.rhai", fine),
    ]);
    g.steps(10);
    assert!(g.sim.state.stopped_entities.is_empty());
    assert_eq!(g.errors().len(), 1);
}

/// A hundred objects in an endless loop, each stopped on its own, would freeze
/// the game a hundred times as long.
#[test]
fn r137_a_script_that_never_ends_stops_for_everyone() {
    let store = Files::default();
    store.put("loop.rhai", "fn on_update(id, ctx) { loop {} }");
    let mut level = LevelData::with_player(20, 10);
    level.path = "game/level.level".into();
    for n in 0..100 {
        level.objects.push(object("stuck", "loop.rhai", n % 15));
    }
    let mut g = start(level, store);
    g.steps(3);
    assert_eq!(g.sim.state.stopped_scripts.len(), 1);
    assert!(g.sim.state.stopped_entities.is_empty(), "the others were never called");
    assert_eq!(g.errors().len(), 1);
}

/// Before save format 3 a save named the script, and meant everyone with it.
#[test]
fn r137_an_older_save_with_a_stopped_script_still_opens() {
    let mut g = one_fails();
    g.steps(2);
    let text = g.sim.save().to_ron().unwrap();
    let mut save = SaveState::from_ron(&text).unwrap();
    let print = *save.state.stopped_entities.values().next().unwrap();
    let path = save.state.world.scripts.values().next().unwrap().path.clone();
    save.state.stopped_entities.clear();
    save.state.stopped_scripts.insert(path, print);
    save.version = 2;
    let old: String = save.to_ron().unwrap().replace("stopped_entities: {},", "");
    assert!(!old.contains("stopped_entities"));
    let sim = Simulation::from_save(g.sim.level().clone(), SaveState::from_ron(&old).unwrap());
    let mut old = begin(sim, g.files.clone());
    old.steps(3);
    assert_eq!(old.global("ran"), "2.0", "stopped for all three, as it was then");
}

// ── Shared files ────────────────────────────────────────────────────────

const RULES: &str = r#"
export const BONUS = 10;
fn damage(attack, defence) { twice(attack) - defence }
fn twice(n) { n * 2 }
fn note(ctx, n) { ctx.set_global("noted", n); }
"#;
const USES_RULES: &str = r#"
import "scripts/rules.rhai" as rules;
fn on_update(id, ctx) { rules::note(ctx, rules::damage(5, 1) + rules::BONUS); }
"#;

#[test]
fn a_script_uses_the_functions_of_a_file_it_imports() {
    let mut g = game(&[("player.rhai", USES_RULES), ("scripts/rules.rhai", RULES)]);
    g.steps(1);
    assert_eq!((g.global("noted").as_str(), g.errors().len()), ("19", 0), "{:?}", g.logs);
    let files: Vec<String> = g.sim.script_files().iter().map(|p| plain(p)).collect();
    assert_eq!(files, ["game/player.rhai", "game/scripts/rules.rhai"], "both are watched");
    let mut loaded = g.reloaded();
    loaded.sim.state.globals.clear();
    loaded.steps(1);
    assert_eq!(loaded.global("noted"), "19");
}

#[test]
fn a_shared_file_can_import_another() {
    let g = game(&[
        ("player.rhai", r#"import "a.rhai" as a; fn on_update(id, ctx) { a::fill(ctx); }"#),
        ("scripts/b.rhai", r#"fn value() { 7 }"#),
    ]);
    // Not an object of its own, so added here and not in the list above.
    g.files.put(
        "a.rhai",
        r#"import "scripts/b.rhai" as b; fn fill(ctx) { ctx.set_global("v", b::value()); }"#,
    );
    let mut g = start(g.sim.level().clone(), g.files.clone());
    g.steps(1);
    assert_eq!(g.global("v"), "7", "{:?}", g.logs);
    // A change two files away arrives as well.
    g.edit("scripts/b.rhai", "fn value() { 8 }");
    g.steps(1);
    assert_eq!(g.global("v"), "8", "{:?}", g.logs);
}

#[test]
fn mistakes_with_shared_files_are_reported_when_the_level_loads() {
    let imports = |what: &str| format!("import \"{what}\" as x; fn on_update(id, ctx) {{ }}");
    for (rules, expected) in [
        (None, "cannot open the imported file 'scripts/rules.rhai'"),
        (Some("fn broken( {"), "rules.rhai'"),
        (Some("loop {}"), "rules.rhai'"),
        (Some(r#"import "scripts/rules.rhai" as me;"#), "import each other"),
        (Some(r#"import "player.rhai" as p;"#), "import each other"),
    ] {
        let player = imports("scripts/rules.rhai");
        let mut files = vec![("player.rhai", player.as_str())];
        files.extend(rules.map(|text| ("scripts/rules.rhai", text)));
        let mut g = game(&files);
        g.steps(2);
        let errors = g.errors();
        assert_eq!(errors.len(), 1, "{rules:?}: {errors:#?}");
        assert!(errors[0].contains(expected), "{rules:?}: {}", errors[0]);
        assert!(errors[0].contains("player.rhai"), "names the script: {}", errors[0]);
    }
}

#[test]
fn an_error_inside_a_shared_file_names_that_file() {
    let mut g = game(&[
        ("player.rhai", USES_RULES),
        ("scripts/rules.rhai", &RULES.replace("n * 2", "n.nonsense()")),
    ]);
    g.steps(1);
    let errors = g.errors();
    assert_eq!(errors.len(), 1);
    assert!(errors[0].contains("rules.rhai") && errors[0].contains("player.rhai"), "{}", errors[0]);

    // Correcting the shared file is enough to start the script again, also
    // when that happened between a save and its loading.
    let save = g.sim.save().to_ron().unwrap();
    g.files.put("scripts/rules.rhai", RULES);
    let sim = Simulation::from_save(g.sim.level().clone(), SaveState::from_ron(&save).unwrap());
    let mut loaded = begin(sim, g.files.clone());
    loaded.steps(1);
    assert_eq!(loaded.global("noted"), "19", "{:?}", loaded.logs);
}

#[test]
fn a_changed_shared_file_reaches_every_script_that_uses_it() {
    let other = USES_RULES.replace("note(ctx,", "note_other(ctx,");
    let rules = format!("{RULES}\nfn note_other(ctx, n) {{ ctx.set_global(\"other\", n); }}");
    let mut g =
        game(&[("player.rhai", USES_RULES), ("npc.rhai", &other), ("scripts/rules.rhai", &rules)]);
    g.steps(1);
    g.edit("scripts/rules.rhai", &rules.replace("n * 2", "n * 3"));
    g.steps(1);
    assert_eq!((g.global("noted").as_str(), g.global("other").as_str()), ("24", "24"));

    // With a mistake in it, everything goes on as it was.
    g.edit("scripts/rules.rhai", "fn damage( {");
    g.steps(1);
    assert_eq!((g.global("noted").as_str(), g.errors().len()), ("24", 1), "{:?}", g.errors());
    g.edit("scripts/rules.rhai", &rules);
    g.steps(1);
    assert_eq!((g.global("noted").as_str(), g.global("other").as_str()), ("19", "19"));
}

// ── Values and clocks ───────────────────────────────────────────────────

#[test]
fn r179_a_value_a_save_cannot_hold_is_refused() {
    for (value, kind) in [
        ("blob(3, 1)", "a blob"),
        (r#"Fn("on_update")"#, "a function pointer"),
        ("[1, [blob(1)]]", "a blob"),
        (r#"#{ a: #{ b: Fn("x") } }"#, "a function pointer"),
        ("ctx", "ctx"),
        ("1..5", "ange"),
    ] {
        let script = format!(
            r#"fn on_update(id, ctx) {{
                ctx.set_global("g", {value});
                ctx.set_persistent("p", {value});
                ctx.set_var(id, "v", {value});
            }}"#
        );
        let mut g = game(&[("player.rhai", &script)]);
        g.steps(5);
        assert_eq!(g.global("g"), "none", "{value}");
        assert!(g.sim.state.persistent.is_empty() && g.sim.state.world.vars.is_empty());
        assert_eq!(g.said(LogLevel::Warning, kind), 3, "{value}, once each: {:#?}", g.logs);
        assert!(g.errors().is_empty(), "{:?}", g.errors());
    }
}

#[test]
fn r179_a_scene_opens_without_data_it_cannot_keep() {
    let mut g = game(&[
        ("player.rhai", r#"fn on_start(id, ctx) { ctx.push_scene("s", #{ data: blob(2) }); }"#),
        (
            "scenes/s.rhai",
            r#"fn on_update(id, ctx) { ctx.set_global("empty", ctx.scene_data() == ()); }"#,
        ),
    ]);
    g.steps(2);
    assert_eq!(g.global("empty"), "true", "{:?}", g.logs);
}

#[test]
fn r179_every_other_value_comes_back_from_a_save_as_it_was() {
    let mut g = game(&[(
        "player.rhai",
        r#"fn on_start(id, ctx) {
            ctx.set_global("all", [1, -2.5, true, 'c', "text", (), [1, [2]], #{ a: 1, b: #{ c: 'x' } }]);
        }"#,
    )]);
    g.steps(1);
    let kinds = |g: &Game| {
        let list = g.sim.globals()["all"].clone().into_array().unwrap();
        list.iter().map(|v| format!("{} {v:?}", v.type_name())).collect::<Vec<_>>()
    };
    assert_eq!(kinds(&g), kinds(&g.reloaded()));
    assert_eq!(kinds(&g).len(), 8);
}

#[test]
fn r179_a_list_without_end_is_refused() {
    let script = r#"fn on_update(id, ctx) {
        let list = [];
        for n in 0..200 { list = [list]; }
        ctx.set_global("deep", list);
    }"#;
    let mut g = game(&[("player.rhai", script)]);
    g.steps(2);
    assert_eq!(g.global("deep"), "none");
    assert_eq!(g.said(LogLevel::Warning, "deep"), 1, "{:?}", g.logs);
    assert!(g.sim.save().to_ron().is_ok_and(|text| SaveState::from_ron(&text).is_ok()));
}

#[test]
fn r180_scripts_cannot_read_a_clock_or_stop_the_program() {
    for (call, advice) in [
        ("sleep(30)", "start_timer"),
        ("sleep(30.0)", "start_timer"),
        ("timestamp()", "get_elapsed"),
    ] {
        let before = std::time::Instant::now();
        let mut g =
            game(&[("player.rhai", &format!("fn on_update(id, ctx) {{ let x = {call}; }}"))]);
        g.steps(1);
        assert!(before.elapsed().as_secs() < 20, "{call} waited");
        assert_eq!(g.said(LogLevel::Error, advice), 1, "{call}: {:?}", g.logs);
    }
}

// ── A scene's own time ──────────────────────────────────────────────────

#[test]
fn r181_a_scene_that_pauses_the_world_has_timers_of_its_own() {
    let timer = |name: &str| {
        format!(
            r#"fn on_start(id, ctx) {{ ctx.start_timer("t", 0.5); }}
            fn on_update(id, ctx) {{ if ctx.timer_done("t") {{ ctx.set_global("{name}", ctx.get_elapsed()); }} }}"#
        )
    };
    let level =
        timer("level").replace("ctx.start_timer", r#"ctx.push_scene("low"); ctx.start_timer"#);
    let low = timer("low").replace("ctx.start_timer", r#"ctx.push_scene("top"); ctx.start_timer"#);
    let mut g = game(&[
        ("player.rhai", &level),
        ("scenes/low.rhai", &low),
        ("scenes/top.rhai", &timer("top")),
    ]);
    g.steps(60);
    assert_ne!(g.global("top"), "none", "the scene on top has time: {:?}", g.logs);
    assert_eq!((g.global("low").as_str(), g.global("level").as_str()), ("none", "none"));
    // The others did not only keep quiet: their time stood still. The level's
    // timer ran for the tick or two before the scene opened.
    let timers: Vec<_> = g.sim.state.timers.values().flat_map(|t| t.values()).collect();
    let standing = |t: &&&TimerState| matches!(t, TimerState::Running(left) if *left > 0.4);
    assert_eq!(timers.iter().filter(standing).count(), 2, "{timers:?}");
}
