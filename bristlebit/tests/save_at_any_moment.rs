// tests/save_at_any_moment.rs — the proof of Phase 1: each demo, as it is today, goes on
// from a save as if it had never been saved, wherever the save is made.
//
// `save_and_continue.rs` does it with two games at a few moments, and compares now and
// then. Here all four are played with what was pressed in the recordings of
// `recordings.rs`: title screens, menus, battles, turns, waves and aiming, by keyboard
// and by mouse. Ten saves are made along the way. Each is loaded the way a game does it,
// by a script with `load_game`, and played on with the same keys. After every tick the
// two have to be the same, in everything that a save holds.
//
// A save does not hold what belongs to one screen, on purpose: in Ember Front the cursor,
// the open menu, the unit that is picked, and on the big map the view, which goes after
// the cursor. After Continue nothing is picked, and the next press of the recording would
// mean something else. So the loaded game is given the same screen (`OwnScreen`) as well,
// and what is compared is the game.

mod common;
mod recorded;

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use bristlebit::play::OwnScreen;
use bristlebit::prelude::*;
use recorded::{read_recording, Game, Pressed};

const DEMOS: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos");
/// How many saves are made in one game, and how long each is played on.
const SAVES: usize = 10;
const TICKS: usize = 500;

/// A game at one moment: the save, and the files that its scripts had written by then.
struct Moment {
    tick: usize,
    save: String,
    screen: OwnScreen,
    written: BTreeMap<PathBuf, Vec<u8>>,
}

/// Every `.sav` in the project's folder.
fn saves_in(folder: &Path) -> BTreeMap<PathBuf, Vec<u8>> {
    let files = std::fs::read_dir(folder).unwrap().flatten().map(|e| e.path());
    let saves = files.filter(|p| p.extension().is_some_and(|e| e == "sav"));
    saves.map(|p| (p.clone(), std::fs::read(&p).unwrap())).collect()
}

/// A level that does nothing but load `moment.sav`, as Continue on a title screen does.
fn add_continue_level(folder: &Path) {
    let script = "fn on_start(id, ctx) { ctx.load_game(\"moment.sav\"); }";
    std::fs::write(folder.join("scripts/moment.rhai"), script).unwrap();
    let mut level = LevelData::empty(4, 4);
    let mut object = ObjectRecord::new(1.0, 1.0, 0);
    object.script = Some("scripts/moment.rhai".into());
    level.objects.push(object);
    level.save(&folder.join("moment.level").to_string_lossy()).unwrap();
}

/// Where two games stop being the same, with what is around it.
fn first_difference(never_saved: &Game, loaded: &Game) -> String {
    let text = |g: &Game| {
        let name = g.folder.file_name().unwrap().to_string_lossy().into_owned();
        g.session.play().save().to_ron().unwrap().replace(&name, "it")
    };
    let (a, b) = (text(never_saved), text(loaded));
    let at = a.lines().zip(b.lines()).position(|(a, b)| a != b).unwrap_or(0);
    let near =
        |t: &str| t.lines().skip(at.saturating_sub(8)).take(12).collect::<Vec<_>>().join("\n");
    format!("Never saved:\n{}\nLoaded:\n{}", near(&a), near(&b))
}

/// Plays `demo` with the keys of its recording. `places` is on how many different levels
/// and floors a save has to be made, so that this proves something.
fn goes_on_from_any_moment(demo: &str, places: usize) {
    let (_, start, ticks) = read_recording(demo);
    let ticks: Vec<Pressed> = ticks.into_iter().map(|(pressed, _)| pressed).collect();
    let mut game = Game::start(Path::new(DEMOS), demo, &start, &format!("moments_{demo}"));
    let folder = game.folder.clone();
    let (mut prints, mut moments, mut seen) = (Vec::new(), Vec::new(), BTreeSet::new());
    let every = ticks.len() / SAVES;
    for (tick, pressed) in ticks.iter().enumerate() {
        prints.push(game.tick(pressed));
        let save = (tick % every == every / 2).then(|| game.session.play().save());
        if let Some(save) = save {
            // The roguelike has one level file for all its floors.
            let floor = save.state.persistent.get("depth").map(|d| d.to_string());
            let file = Path::new(&save.level_path).file_name().unwrap().to_owned();
            seen.insert((file, floor.unwrap_or_default()));
            let save = save.to_ron().unwrap();
            let screen = game.session.play().screen();
            moments.push(Moment { tick, save, screen, written: saves_in(&folder) });
        }
    }
    assert_eq!(game.problems(), Vec::<String>::new());
    assert_eq!(moments.len(), SAVES);
    assert!(seen.len() >= places, "{demo} was only saved in {seen:?}");
    eprintln!("{demo}: {} ticks, saved in {seen:?}", ticks.len());

    add_continue_level(&folder);
    for Moment { tick, save, screen, written } in moments {
        for path in saves_in(&folder).keys() {
            std::fs::remove_file(path).unwrap();
        }
        for (path, contents) in written {
            std::fs::write(path, contents).unwrap();
        }
        std::fs::write(folder.join("moment.sav"), save).unwrap();
        let mut again = Game::open(folder.clone(), "moment.level");
        // It is loaded with the keys held that were held when it was saved.
        assert_eq!(again.tick(&ticks[tick]), prints[tick], "{demo}, loaded at tick {tick}");
        again.session.set_screen(screen);
        for (n, pressed) in ticks.iter().enumerate().skip(tick + 1).take(TICKS) {
            let print = again.tick(pressed);
            if print != prints[n] {
                let mut never_saved =
                    Game::start(Path::new(DEMOS), demo, &start, &format!("again_{demo}"));
                for pressed in &ticks[..=n] {
                    never_saved.tick(pressed);
                }
                let differ = first_difference(&never_saved, &again);
                panic!("{demo}, saved at tick {tick}, differs at {n}. {differ}");
            }
        }
        assert_eq!(again.problems(), Vec::<String>::new());
    }
    let _ = std::fs::remove_dir_all(&folder);
}

#[test]
fn emberfall_goes_on_from_any_moment() {
    goes_on_from_any_moment("rpg", 3);
}

#[test]
fn depths_of_ember_goes_on_from_any_moment() {
    goes_on_from_any_moment("roguelike", 3);
}

#[test]
fn ember_assault_goes_on_from_any_moment() {
    goes_on_from_any_moment("shooter", 1);
}

#[test]
fn ember_front_goes_on_from_any_moment() {
    goes_on_from_any_moment("tactics", 2);
}
