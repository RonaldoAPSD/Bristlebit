// tests/common/start.rs — hands for the start screen without a window. Everything
// it touches is in a folder of the test's own: Documents, the list of recent
// projects and the old Projects folder. Only the demos are the real ones, and they
// are only read.

use super::ensure_workspace_root_cwd;
use bristlebit::audio::AudioEngine;
use bristlebit::engine::{GameState, Transition};
use bristlebit::files::OnDisk;
use bristlebit::gamepad::GamepadState;
use bristlebit::input::{InputManager, Key};
use bristlebit::mouse::{MouseButton, MouseState};
use bristlebit::project::{GameplayLoop, ProjectData, StartResult};
use bristlebit::renderer::draw_log::DrawOp;
use bristlebit::renderer::{DisplayScale, NullRenderer, ScreenMapping, CELL_H, CELL_W};
use bristlebit::sim::{run_frame, Devices, StepClock};
use bristlebit_editor::editor::prefs::{EditorPrefs, UiScaleChoice};
use bristlebit_editor::editor::projects::places::Places;
use bristlebit_editor::editor::projects::recent::{RecentList, RecentStore};
use bristlebit_editor::editor::projects::slashes;
use bristlebit_editor::editor::projects::system::System;
use bristlebit_editor::editor::start_screen::{Setup, Spot, StartScreen};
use bristlebit_sim::level::LevelData;
use std::path::{Path, PathBuf};

const FRAME: f32 = 1.0 / 60.0;

pub struct StartHarness {
    pub screen: StartScreen,
    /// Everything of this test: `Documents`, `Projects`, `settings`.
    pub base: PathBuf,
    input: InputManager,
    mouse: MouseState,
    audio: AudioEngine,
    size: (usize, usize),
    pub ops: Vec<DrawOp>,
}

/// An empty folder for one test.
pub fn base(name: &str) -> PathBuf {
    ensure_workspace_root_cwd();
    let dir = std::env::temp_dir()
        .join(format!("bristlebit-{}", std::process::id()))
        .join(format!("start_{name}"));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("Documents")).unwrap();
    dir
}

/// A project with these levels, each with one wall in it.
pub fn project(folder: &Path, name: &str, levels: &[&str]) -> String {
    std::fs::create_dir_all(folder).unwrap();
    let folder = slashes(folder);
    let mut settings = ProjectData::new(name, GameplayLoop::RealTime);
    settings.start_level = levels.first().map(|l| l.to_string());
    settings.save(&folder).unwrap();
    for level in levels {
        let mut data = LevelData::empty(20, 10);
        data.name = level.to_string();
        data.save(&format!("{folder}/{level}")).unwrap();
    }
    folder
}

pub fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().to_path_buf()
}

/// Every file below `dir`, with what is in it.
pub fn files_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let path = entry.path();
            let name = slashes(path.strip_prefix(dir).unwrap());
            if path.is_dir() {
                folders.push(path);
                found.push((name + "/", Vec::new()));
            } else {
                found.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}

pub fn setup(base: &Path) -> Setup {
    Setup {
        places: Places {
            documents: Some(base.join("Documents")),
            demos: Some(repo().join("demos")),
            guides: Some(repo().join("docs/tutorials")),
            old_projects: vec![base.join("Projects")],
        },
        system: System::none(),
        recent: RecentStore::File(base.join("settings/recent_projects.ron")),
        prefs: EditorPrefs { ui_scale: UiScaleChoice::Fixed(2), ..EditorPrefs::default() },
    }
}

/// Puts these projects in the list of `base`, the first one on top.
pub fn list(base: &Path, projects: &[(&str, &str)]) {
    let mut store = setup(base).recent;
    for (n, (folder, name)) in projects.iter().rev().enumerate() {
        store
            .change(|l: &mut RecentList| l.opened(folder, name, 1_700_000_000 + n as u64))
            .unwrap();
    }
}

impl StartHarness {
    pub fn new(base: &Path) -> Self {
        Self::with(base, setup(base))
    }
    pub fn with(base: &Path, setup: Setup) -> Self {
        ensure_workspace_root_cwd();
        let mut h = StartHarness {
            screen: StartScreen::new(setup),
            base: base.to_path_buf(),
            input: InputManager::new(),
            mouse: MouseState::new(),
            audio: AudioEngine::new(),
            size: (1440, 900),
            ops: Vec::new(),
        };
        h.settle();
        h
    }

    /// Until everything about every project has been read and drawn.
    pub fn settle(&mut self) {
        for _ in 0..200 {
            self.frame();
            if self.screen.is_still() {
                return;
            }
        }
        panic!("the start screen never comes to rest");
    }
    pub fn resize(&mut self, w: usize, h: usize) {
        self.size = (w, h);
        self.settle();
    }

    fn begin(&mut self) {
        self.input.clear();
        self.mouse.clear();
    }
    fn end(&mut self, seconds: f32) {
        let mut devices = Devices {
            input: &mut self.input,
            mouse: &mut self.mouse,
            gamepad: &mut GamepadState::new(),
            audio: &mut self.audio,
        };
        run_frame(&mut self.screen, &mut devices, &mut StepClock::new(), seconds, (80, 24));
        let display = DisplayScale { render_scale: 1, os_scale_factor: 1.0 };
        let mut surface = NullRenderer::with_display(self.size.0, self.size.1, display);
        surface.start_recording();
        self.screen.draw(&mut surface);
        self.ops = surface.ops().to_vec();
    }
    pub fn frame(&mut self) {
        self.begin();
        self.end(FRAME);
    }
    pub fn move_mouse(&mut self, x: f32, y: f32) {
        let mapping =
            ScreenMapping { origin_px: (0.0, 0.0), cell_px: (CELL_W as f32, CELL_H as f32) };
        self.mouse.handle_move(x, y, mapping);
    }
    fn press(&mut self, x: f32, y: f32) {
        self.begin();
        self.move_mouse(x, y);
        self.mouse.handle_pressed(MouseButton::Left);
        self.end(FRAME);
        self.begin();
        self.mouse.handle_released(MouseButton::Left);
        self.end(FRAME);
    }
    pub fn middle(&self, spot: Spot) -> (f32, f32) {
        let r = self.screen.place_of(spot).unwrap_or_else(|| panic!("{spot:?} is not there"));
        (r.x + r.w / 2.0, r.y + r.h / 2.0)
    }
    /// One click, and the step that carries it out.
    pub fn click(&mut self, spot: Spot) {
        let (x, y) = self.middle(spot);
        self.press(x, y);
        self.frame();
        self.frame();
    }
    pub fn double_click(&mut self, spot: Spot) {
        let (x, y) = self.middle(spot);
        self.press(x, y);
        self.press(x, y);
        self.frame();
        self.frame();
    }
    pub fn key(&mut self, key: Key) {
        self.key_with(key, "", FRAME);
    }
    /// A key as the window sends it: with its letter, and in a frame that is as long
    /// as `seconds`.
    pub fn key_with(&mut self, key: Key, letter: &str, seconds: f32) {
        self.begin();
        self.input.handle_pressed(key);
        self.input.text_buffer.push_str(letter);
        self.end(seconds);
        self.begin();
        self.input.handle_released(key);
        self.end(FRAME);
        self.frame();
    }
    pub fn ctrl(&mut self, key: Key) {
        self.begin();
        self.input.handle_pressed(Key::LeftCtrl);
        self.end(FRAME);
        self.key(key);
        self.input.handle_released(Key::LeftCtrl);
        self.frame();
    }
    /// All of it before the next step, as someone who types fast does.
    pub fn type_text(&mut self, text: &str) {
        self.begin();
        self.input.text_buffer.push_str(text);
        self.end(FRAME);
        self.frame();
    }

    /// The project it wants opened in the editor.
    pub fn opened(&mut self) -> Option<StartResult> {
        match self.screen.take_transition() {
            Some(Transition::ToEditorWithResult(project)) => Some(project),
            Some(_) => panic!("it wants something else"),
            None => None,
        }
    }
    /// The level it wants played.
    pub fn played(&mut self) -> Option<LevelData> {
        match self.screen.take_transition() {
            Some(Transition::ToPlay(level)) => Some(level),
            Some(_) => panic!("it wants something else"),
            None => None,
        }
    }
    /// Everything that is written on the screen.
    pub fn said(&self) -> String {
        let text = |op: &DrawOp| match op {
            DrawOp::Text { text, .. } => Some(text.clone()),
            _ => None,
        };
        self.ops.iter().filter_map(text).collect::<Vec<_>>().join("\n")
    }
    pub fn names(&self) -> Vec<String> {
        self.screen.recent().projects.into_iter().map(|p| p.name).collect()
    }
}
