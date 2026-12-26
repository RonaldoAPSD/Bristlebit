// tests/recorded/mod.rs — playing a game back from a recording, and comparing
// the whole game after every tick.
//
// A recording is a text file: where the game starts, what was pressed in each
// tick, and a fingerprint of the game after each tick. What was pressed is
// written only when it changes:
//
//   start town.level
//   @ up space | 320 180 L        from here on: these keys, the mouse there, its left button
//   1a2b3c4d 5e6f7081 ...         one fingerprint for each tick
//
// The fingerprint is made of everything a save would hold (`SimState`): every
// object with its number, which is the order they were made in, and all its
// parts, the scripts' values, the turn order, the random numbers, menus, scenes
// and the camera. One of them that differs is a game that differs.

#![allow(dead_code)]

mod fingerprint;

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use bristlebit::audio::AudioEngine;
use bristlebit::mouse::MouseButton;
use bristlebit::prelude::*;
use bristlebit::sim::{step, Devices};
use bristlebit_sim::scripting::{LogEntry, LogLevel};
use bristlebit_sim::state::SimState;

pub use fingerprint::fingerprint;

const FROZEN: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/level_format_10");
/// The demos' view of 640 by 360 pixels, in text cells.
const VIEW: (usize, usize) = (80, 22);

/// What is pressed during one tick. The mouse is in pixels of the view.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Pressed {
    pub keys: BTreeSet<String>,
    pub mouse: Option<(f32, f32, bool, bool)>,
}

impl Pressed {
    pub fn keys(keys: &[&str]) -> Self {
        Pressed { keys: keys.iter().map(|k| k.to_string()).collect(), mouse: None }
    }

    fn write(&self) -> String {
        let keys: Vec<&str> = self.keys.iter().map(String::as_str).collect();
        let mouse = self.mouse.map_or(String::new(), |(x, y, l, r)| {
            let buttons = [(l, " L"), (r, " R")];
            let down: String =
                buttons.iter().filter(|(on, _)| *on).map(|(_, name)| *name).collect();
            format!(" | {x} {y}{down}")
        });
        format!("@ {}{mouse}", keys.join(" "))
    }

    fn read(line: &str) -> Self {
        let (keys, mouse) = line.trim_start_matches('@').split_once('|').map_or_else(
            || (line.trim_start_matches('@'), None),
            |(keys, mouse)| (keys, Some(mouse)),
        );
        let mouse = mouse.map(|m| {
            let words: Vec<&str> = m.split_whitespace().collect();
            let number = |n: usize| words[n].parse().expect("a place of the mouse");
            (number(0), number(1), words[2..].contains(&"L"), words[2..].contains(&"R"))
        });
        Pressed { keys: keys.split_whitespace().map(str::to_string).collect(), mouse }
    }
}

/// A game that is played by handing it what is pressed, tick by tick.
pub struct Game {
    pub session: PlaySession,
    /// The copy of the demo it plays in. Its saves end up there.
    pub folder: PathBuf,
    input: InputManager,
    mouse: MouseState,
    gamepad: GamepadState,
    audio: AudioEngine,
    before: Pressed,
    pub ended: bool,
}

impl Game {
    /// `demo` from its level `level`, in a fresh copy of its folder in `from`.
    pub fn start(from: &Path, demo: &str, level: &str, name: &str) -> Self {
        let folder = super::common::test_temp_dir().join(format!("recorded_{name}"));
        let _ = std::fs::remove_dir_all(&folder);
        copy_folder(&from.join(demo), &folder);
        let root = written(&folder);
        // A saved game names the files of its level in full.
        if let Ok(save) = std::fs::read_to_string(folder.join("saved_game.ron")) {
            let file = std::fs::read_to_string(folder.join("saved_game.name")).unwrap();
            std::fs::write(folder.join(file.trim()), save.replace("{folder}", &root)).unwrap();
        }
        Self::open(folder, level)
    }

    /// The game in `folder`, as it is there, from its level `level`.
    pub fn open(folder: PathBuf, level: &str) -> Self {
        let root = written(&folder);
        let settings = ProjectData::load(&root).expect("project.ron").play_settings();
        let level = LevelData::load(&format!("{root}/{level}")).expect("the first level");
        let mut session = PlaySession::new(level, settings, Launch::ExportedGame);
        session.on_start(&mut EventBus::new(), VIEW.0, VIEW.1);
        Game {
            session,
            folder,
            input: InputManager::new(),
            mouse: MouseState::new(),
            gamepad: GamepadState::unplugged(),
            audio: AudioEngine::silent(),
            before: Pressed::default(),
            ended: false,
        }
    }

    pub fn state(&self) -> &SimState {
        self.session.play().state()
    }

    pub fn fingerprint(&self) -> u32 {
        fingerprint(self.state(), &written(&self.folder))
    }

    /// One tick with `now` pressed, and going on to the next level if the game
    /// says so. Returns the fingerprint of the game after it.
    pub fn tick(&mut self, now: &Pressed) -> u32 {
        for name in now.keys.difference(&self.before.keys) {
            self.input.handle_pressed(key(name));
        }
        for name in self.before.keys.difference(&now.keys) {
            self.input.handle_released(key(name));
        }
        let buttons = |p: &Pressed| p.mouse.map_or((false, false), |(_, _, l, r)| (l, r));
        let (was, is) = (buttons(&self.before), buttons(now));
        for (was, is, button) in
            [(was.0, is.0, MouseButton::Left), (was.1, is.1, MouseButton::Right)]
        {
            match (was, is) {
                (false, true) => self.mouse.handle_pressed(button),
                (true, false) => self.mouse.handle_released(button),
                _ => {}
            }
        }
        if let Some((x, y, _, _)) = now.mouse {
            (self.mouse.pixel_x, self.mouse.pixel_y) = (x, y);
            (self.mouse.cell_x, self.mouse.cell_y) = (x as usize / 8, y as usize / 16);
            self.mouse.in_bounds = true;
        }
        self.before = now.clone();

        self.session.advance_frame(1.0 / 60.0, VIEW.0, VIEW.1);
        let mut devices = Devices {
            input: &mut self.input,
            mouse: &mut self.mouse,
            gamepad: &mut self.gamepad,
            audio: &mut self.audio,
        };
        step(&mut self.session, &mut devices, VIEW);
        if self.session.take_transition().is_some() {
            self.ended = true;
        }
        self.session.take_restart();
        self.fingerprint()
    }

    /// Everything that went wrong in the scripts so far.
    pub fn problems(&mut self) -> Vec<String> {
        let log: Vec<LogEntry> = self.session.take_script_log();
        log.into_iter().filter(|l| l.level != LogLevel::Info).map(|l| l.text).collect()
    }
}

fn written(folder: &Path) -> String {
    folder.to_string_lossy().replace('\\', "/")
}

pub fn copy_folder(from: &Path, to: &Path) {
    std::fs::create_dir_all(to).unwrap();
    for entry in std::fs::read_dir(from).unwrap().flatten() {
        let (path, to) = (entry.path(), to.join(entry.file_name()));
        if path.is_dir() {
            copy_folder(&path, &to);
        } else {
            std::fs::copy(&path, &to).unwrap();
        }
    }
}

fn key(name: &str) -> Key {
    match name {
        "a" => Key::A,
        "c" => Key::C,
        "d" => Key::D,
        "g" => Key::G,
        "i" => Key::I,
        "r" => Key::R,
        "s" => Key::S,
        "w" => Key::W,
        "x" => Key::X,
        "z" => Key::Z,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "enter" => Key::Enter,
        "space" => Key::Space,
        "escape" => Key::Escape,
        "backspace" => Key::Backspace,
        other => panic!("no such key in a recording: {other}"),
    }
}

/// A run being written down.
pub struct Recording {
    text: String,
    last: Option<Pressed>,
    in_line: usize,
    pub ticks: usize,
}

impl Recording {
    pub fn new(demo: &str, level: &str) -> Self {
        let text = format!("start {demo} {level}\n");
        Recording { text, last: None, in_line: 0, ticks: 0 }
    }

    pub fn add(&mut self, pressed: &Pressed, fingerprint: u32) {
        if self.last.as_ref() != Some(pressed) {
            if self.in_line > 0 {
                self.text.push('\n');
            }
            self.text.push_str(&pressed.write());
            self.text.push('\n');
            self.last = Some(pressed.clone());
            self.in_line = 0;
        }
        if self.in_line == 12 {
            self.text.push('\n');
            self.in_line = 0;
        }
        if self.in_line > 0 {
            self.text.push(' ');
        }
        self.text.push_str(&format!("{fingerprint:08x}"));
        self.in_line += 1;
        self.ticks += 1;
    }

    pub fn finish(mut self) -> String {
        self.text.push('\n');
        self.text
    }
}

/// The run called `name`: which demo and level it starts in, and its ticks.
pub fn read_recording(name: &str) -> (String, String, Vec<(Pressed, u32)>) {
    let text = std::fs::read_to_string(format!("{FROZEN}/runs/{name}.txt")).expect("the recording");
    let mut lines = text.lines();
    let mut start = lines.next().unwrap().split_whitespace().skip(1).map(str::to_string);
    let (demo, level) = (start.next().unwrap(), start.next().unwrap());
    let mut pressed = Pressed::default();
    let mut ticks = Vec::new();
    for line in lines {
        if line.starts_with('@') {
            pressed = Pressed::read(line);
        } else {
            let prints = line.split_whitespace().map(|w| u32::from_str_radix(w, 16).unwrap());
            ticks.extend(prints.map(|print| (pressed.clone(), print)));
        }
    }
    (demo, level, ticks)
}

/// Plays the run called `name` in the frozen demo it was recorded in. After
/// every tick the game has to be exactly what it was then.
pub fn play_back(name: &str) {
    let (demo, level, ticks) = read_recording(name);
    assert!(!ticks.is_empty(), "{name}: an empty recording proves nothing");
    let mut game = Game::start(Path::new(FROZEN), &demo, &level, name);
    // `BRISTLEBIT_WRITE_TICK=120` writes the game after that tick to a file, to be
    // compared with the same tick of another engine.
    let wanted = std::env::var("BRISTLEBIT_WRITE_TICK").ok().and_then(|n| n.parse().ok());
    for (n, (pressed, recorded)) in ticks.iter().enumerate() {
        let print = game.tick(pressed);
        if print == *recorded && wanted != Some(n) {
            continue;
        }
        let file = std::env::temp_dir().join(format!("bristlebit-{name}-{n}.ron"));
        let save = SaveState::new("", game.state().clone()).to_ron().unwrap();
        std::fs::write(&file, save).unwrap();
        assert_eq!(
            print,
            *recorded,
            "{name}: tick {n} ({}) no longer plays as it was recorded. The game after it is in \
             {}. fixtures/level_format_10/README.md says what to do.\n{:#?}",
            pressed.write(),
            file.display(),
            game.problems()
        );
    }
    assert_eq!(game.problems(), Vec::<String>::new(), "{name}");
}
