// session.rs — PlaySession: one run of a game, from its first level until the
// player leaves it.
//
// `PlayState` plays one level. A session owns the level being played, and
// moves on to the next one or to a saved game when a script or an exit says so.
//
// The editor's preview (F5), Play on the start screen, a level started by itself
// and an exported game are all this one object. There used to be two loops for it in
// `bristlebit-app`, and every fix was needed in both. What differs between the
// four is listed in `Launch`'s methods, and nowhere else.
//
// It needs no window, so `tests/play_session.rs` plays whole games through it.

use std::collections::BTreeMap;
use std::io;

use crate::engine::{Engine, GameState, RenderContext, Transition, UpdateContext};
use crate::input::Key;
use crate::level_source::{ProjectFiles, UnsavedFiles};
use crate::play::{OwnScreen, PlayState, ScriptWatch};
use crate::project::{PlaySettings, ProjectData};
use crate::renderer::View;
use bristlebit_sim::event::EventBus;
use bristlebit_sim::level::LevelData;
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::scripting::{LogEntry, LogLevel};

/// What a game was started from.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Launch {
    /// F5 or File > Play, with the editor waiting underneath.
    Editor,
    /// Play on the start screen, which waits underneath.
    StartScreen,
    /// A level named on the command line: `bristlebit my.level`.
    LevelFile,
    /// A game that was exported, on a player's computer.
    ExportedGame,
}

impl Launch {
    /// Whether the pause menu offers the way back to the editor.
    fn is_preview(self) -> bool {
        self == Launch::Editor
    }

    /// Whether whoever plays is making the game. Only then does the engine draw
    /// something on the screen that the game did not ask for: its own lines (R184) and
    /// the panel of F3 (step 1-21). The screen of a finished game belongs to the game.
    fn is_testing(self) -> bool {
        self != Launch::ExportedGame
    }

    /// Where Shift+F5 leads, whatever the game does, and what the screen says about it
    /// at the start (R249). Without it a project whose own pause menu is broken, or has
    /// no way back, could only be left by the X of the window. A game that was started
    /// by itself has nothing to go back to.
    fn way_back(self) -> Option<(Transition, &'static str)> {
        match self {
            Launch::Editor => Some((Transition::ToEditor, "Shift+F5: back to the editor")),
            Launch::StartScreen => {
                Some((Transition::ToStart, "Shift+F5: back to the start screen"))
            }
            Launch::LevelFile | Launch::ExportedGame => None,
        }
    }

    /// Whether somebody wants to know what scripts logged, after the game.
    fn keeps_log(self) -> bool {
        matches!(self, Launch::Editor | Launch::StartScreen)
    }

    /// What the end of the run means. A game that quits goes back to the start
    /// screen it was started from. The window's own button does not come this way:
    /// it closes the program.
    fn ends_with(self, end: Transition) -> Transition {
        match end {
            Transition::Quit if self == Launch::StartScreen => Transition::ToStart,
            end => end,
        }
    }

    /// Whether script files that change are put into the running game. Nobody
    /// edits the scripts of an exported game while playing it.
    fn watches_scripts(self) -> bool {
        self.is_testing()
    }
}

pub struct PlaySession {
    /// The level being played.
    play: PlayState,
    launch: Launch,
    settings: PlaySettings,
    files: ProjectFiles,
    watch: ScriptWatch,
    /// What scripts logged in the levels before this one, for the editor's
    /// Console (R188), or for the start screen. Nobody else asks for it.
    earlier_log: Vec<LogEntry>,
    /// Another level has begun and the engine has not been told yet.
    has_restarted: bool,
    /// How much of the log of this level was written to the program's output, for a game
    /// whose log nobody keeps.
    told: usize,
    /// Shift+F5 was pressed.
    leaves: Option<Transition>,
}

impl PlaySession {
    /// A new run that begins with `level`.
    pub fn new(level: LevelData, settings: PlaySettings, launch: Launch) -> Self {
        let files = if launch.is_preview() {
            ProjectFiles::with_edited(&level, UnsavedFiles::default())
        } else {
            ProjectFiles::of_level(&level.path)
        };
        Self::with_files(level, settings, launch, files)
    }

    /// An F5 preview. It plays what is in the editor: `unsaved` holds the open
    /// files that differ from the disk, beside `level` itself.
    pub fn preview(level: LevelData, settings: PlaySettings, unsaved: UnsavedFiles) -> Self {
        let files = ProjectFiles::with_edited(&level, unsaved);
        Self::with_files(level, settings, Launch::Editor, files)
    }

    fn with_files(
        level: LevelData,
        settings: PlaySettings,
        launch: Launch,
        files: ProjectFiles,
    ) -> Self {
        // Persistent values last for one run, so a new one has none (R96).
        let mut play = PlayState::from_level(level, BTreeMap::new());
        prepare(&mut play, &files, &settings, launch);
        if let Some((_, words)) = launch.way_back() {
            play.say(words);
        }
        PlaySession {
            play,
            launch,
            settings,
            files,
            watch: ScriptWatch::default(),
            earlier_log: Vec::new(),
            has_restarted: false,
            told: 0,
            leaves: None,
        }
    }

    /// The level being played.
    pub fn play(&self) -> &PlayState {
        &self.play
    }

    /// Gives the running game the screen of another, for a test that compares the two.
    pub fn set_screen(&mut self, screen: OwnScreen) {
        self.play.set_screen(screen);
    }

    /// Replaces the level being played. `next` has its level and is started
    /// here, before the old one is let go.
    fn go_on_with(&mut self, mut next: PlayState) {
        prepare(&mut next, &self.files, &self.settings, self.launch);
        next.on_start(&mut EventBus::new(), 0, 0);
        let mut old = std::mem::replace(&mut self.play, next);
        if self.launch.keeps_log() {
            self.earlier_log.extend(old.take_log());
        }
        // The new level has read its scripts just now.
        self.watch = ScriptWatch::default();
        self.told = 0;
        self.has_restarted = true;
    }
}

/// Plays the game that begins with `level` in a window of its own, until the player
/// leaves it. Its project's `project.ron` says how. For a level named on the command
/// line, and for an exported game.
pub fn run_game(engine: &mut Engine, level: LevelData, launch: Launch) -> io::Result<()> {
    let project = ProjectData::load(&ProjectData::folder_of(&level.path)).ok();
    let settings = project.as_ref().map(|p| p.play_settings()).unwrap_or_default();
    if let Some(project) = &project {
        engine.set_title(&project.name);
    }
    engine.fit_window_to(View { size: settings.view_size(), scaling: settings.scaling });
    engine.push_state(Box::new(PlaySession::new(level, settings, launch)));
    engine.run()?;
    engine.pop_state();
    Ok(())
}

/// Gives a level what it needs from outside before it starts.
fn prepare(play: &mut PlayState, files: &ProjectFiles, settings: &PlaySettings, launch: Launch) {
    play.set_files(files.clone());
    play.apply_play_settings(settings);
    play.set_editor_preview(launch.is_preview());
    play.set_testing(launch.is_testing());
}

impl GameState for PlaySession {
    fn on_start(&mut self, events: &mut EventBus, window_w: usize, window_h: usize) {
        self.play.on_start(events, window_w, window_h);
    }

    fn update(&mut self, ctx: UpdateContext) {
        let shift = ctx.input.is_held(Key::LeftShift) || ctx.input.is_held(Key::RightShift);
        if shift && ctx.input.just_pressed(Key::F5) {
            self.leaves = self.launch.way_back().map(|(back, _)| back);
        }
        if self.launch.watches_scripts() {
            self.watch.look(&mut self.play, &self.files);
        }
        self.play.update(ctx);
    }

    fn advance_frame(&mut self, frame_dt: f32, window_w: usize, window_h: usize) {
        self.play.advance_frame(frame_dt, window_w, window_h);
        if !self.launch.keeps_log() {
            // Whoever starts it from a terminal sees there what went wrong, in full, and
            // an exported game keeps it in a file (report.rs).
            for entry in self.play.log_so_far().iter().skip(self.told) {
                if entry.level != LogLevel::Info {
                    crate::report::note(&entry.text);
                }
            }
            self.told = self.play.log_so_far().len();
        }
    }

    fn render(&mut self, ctx: RenderContext) {
        self.play.render(ctx);
    }

    fn view(&self) -> Option<View> {
        self.play.view()
    }

    fn is_leaving(&self) -> bool {
        self.leaves.is_some() || self.play.is_leaving()
    }

    fn take_restart(&mut self) -> bool {
        std::mem::take(&mut self.has_restarted)
    }

    /// Another level or a saved game is dealt with here. Only the end of the
    /// run goes on to whoever started it.
    fn take_transition(&mut self) -> Option<Transition> {
        if self.leaves.is_some() {
            return self.leaves.take();
        }
        match self.play.take_transition()? {
            Transition::ToPlay(level) => {
                let persistent = self.play.take_persistent();
                self.go_on_with(PlayState::from_level(level, persistent));
                None
            }
            // R123: the save's level is read before the running game is let
            // go. The simulation has read it once already, so this fails only
            // if the file went away since. The game then simply goes on.
            Transition::LoadGame(save) => {
                match self.files.load_level(&save.level_path) {
                    Ok(level) => self.go_on_with(PlayState::from_save(level, save)),
                    Err(e) => self.play.log(LogEntry::error(format!(
                        "Can't load the save: its level '{}': {e}",
                        save.level_path
                    ))),
                }
                None
            }
            end => Some(self.launch.ends_with(end)),
        }
    }

    /// Everything scripts logged in this run, oldest first.
    fn take_script_log(&mut self) -> Vec<LogEntry> {
        let mut log = std::mem::take(&mut self.earlier_log);
        log.extend(self.play.take_log());
        log
    }
}
