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
use crate::level_source::{ProjectFiles, UnsavedFiles};
use crate::play::{PlayState, ScriptWatch};
use crate::project::{PlaySettings, ProjectData};
use bristlebit_sim::event::EventBus;
use bristlebit_sim::level::LevelData;
use bristlebit_sim::level_source::LevelSource;
use bristlebit_sim::scripting::LogEntry;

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
        self != Launch::ExportedGame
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
        PlaySession {
            play,
            launch,
            settings,
            files,
            watch: ScriptWatch::default(),
            earlier_log: Vec::new(),
            has_restarted: false,
        }
    }

    /// The level being played.
    pub fn play(&self) -> &PlayState {
        &self.play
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
        self.has_restarted = true;
    }
}

/// Plays the game that begins with `level` in a window of its own, until the player
/// leaves it. Its project's `project.ron` says how. For a level named on the command
/// line, and for an exported game.
pub fn run_game(engine: &mut Engine, level: LevelData, launch: Launch) -> io::Result<()> {
    let project = ProjectData::load(&ProjectData::folder_of(&level.path)).ok();
    let settings = project.map(|p| p.play_settings()).unwrap_or_default();
    engine.fit_window_to(settings.view_size());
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
}

impl GameState for PlaySession {
    fn on_start(&mut self, events: &mut EventBus, window_w: usize, window_h: usize) {
        self.play.on_start(events, window_w, window_h);
    }

    fn update(&mut self, ctx: UpdateContext) {
        if self.launch.watches_scripts() {
            self.watch.look(&mut self.play, &self.files);
        }
        self.play.update(ctx);
    }

    fn advance_frame(&mut self, frame_dt: f32, window_w: usize, window_h: usize) {
        self.play.advance_frame(frame_dt, window_w, window_h);
    }

    fn render(&mut self, ctx: RenderContext) {
        self.play.render(ctx);
    }

    fn view(&self) -> Option<(u32, u32)> {
        self.play.view()
    }

    fn is_leaving(&self) -> bool {
        self.play.is_leaving()
    }

    fn take_restart(&mut self) -> bool {
        std::mem::take(&mut self.has_restarted)
    }

    /// Another level or a saved game is dealt with here. Only the end of the
    /// run goes on to whoever started it.
    fn take_transition(&mut self) -> Option<Transition> {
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
