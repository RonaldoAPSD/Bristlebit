// app.rs — Top-level application loop: manages Editor ↔ Play mode transitions.

use std::collections::BTreeMap;
use std::io;

use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit_editor::prelude::EditorState;

/// Reads `<folder>/project.ron`, if there is one, and returns its play
/// settings and name. A folder with no
/// (or a broken) `project.ron` gets the defaults. Step 9-5
/// (docs/bristlebit-master-plan.md §5.8): one function for what all three
/// launch paths in main.rs used to repeat line for line, now that the
/// settings travel as one `PlaySettings` value instead of three loose
/// arguments. Step 9-6: `run_editor_app` calls it again at every F5.
pub fn load_project(folder: &str) -> (PlaySettings, Option<String>) {
    match ProjectData::load(folder) {
        Ok(proj) => (proj.play_settings(), Some(proj.name)),
        Err(_) => (PlaySettings::default(), None),
    }
}

/// Why a running game stopped. One is made per level change, so its size
/// does not matter.
#[allow(clippy::large_enum_variant)]
enum Next {
    /// To carry on from a save, with the level it was made in.
    Load(SaveState, LevelData),
    /// Anything else, as `Engine::run` gave it.
    Other(Option<Transition>),
}

/// Runs the game on top of the stack until it has somewhere to go.
///
/// R123: a save's level is read here, before the running game is let go. The
/// simulation has already refused a save whose level is missing; if the file
/// disappears after that, the game simply keeps running.
fn run_until_leaving(engine: &mut Engine) -> io::Result<Next> {
    loop {
        match engine.run()? {
            Some(Transition::LoadGame(save)) => match LevelData::load(&save.level_path) {
                Ok(level) => return Ok(Next::Load(save, level)),
                Err(e) => eprintln!("Can't load the save: its level '{}': {e}", save.level_path),
            },
            other => return Ok(Next::Other(other)),
        }
    }
}

/// How the next stretch of play begins.
#[allow(clippy::large_enum_variant)]
enum Begin {
    /// A level from its start, with the persistent values the run has so far.
    Level(LevelData, BTreeMap<String, rhai::Dynamic>),
    /// A saved game, with its level.
    Save(SaveState, LevelData),
}

impl Begin {
    fn into_play(self, settings: &PlaySettings, editor_preview: bool) -> PlayState {
        let mut play = match self {
            Begin::Level(level, persistent) => PlayState::from_level(level, persistent),
            Begin::Save(save, level) => PlayState::from_save(level, save),
        };
        play.apply_play_settings(settings);
        // Step 9-1 (docs/bristlebit-master-plan.md §5.8): an F5 run offers the
        // pause scene's Back to Editor row.
        play.set_editor_preview(editor_preview);
        play
    }
}

/// Takes a finished level off the stack and returns the persistent values it
/// leaves for the next one (R96).
fn end_level(engine: &mut Engine) -> BTreeMap<String, rhai::Dynamic> {
    engine.pop_state().map(|mut play| play.take_persistent()).unwrap_or_default()
}

/// Ends an F5 preview: takes the game off the stack, leaving the editor, and
/// gives the editor the scripts' log. 7C-7 (R18): that has to happen here. A
/// popped state is gone for good, so an error the player ran into would
/// otherwise vanish with it.
fn leave_preview(engine: &mut Engine) {
    let mut script_log = Vec::new();
    while engine.state_stack_len() > 1 {
        if let Some(mut popped) = engine.pop_state() {
            script_log.extend(popped.take_script_log());
        }
    }
    if let Some(editor) = engine.top_state_mut() {
        editor.receive_script_log(script_log);
    }
}

/// Run the editor, switching into play mode and back as the user requests.
///
/// `settings.gameplay_loop` is the project's target loop model (RealTime
/// or TurnBased) for actual gameplay. The editor itself has no time model
/// of its own (D6 — it must not inherit the project's setting) and always
/// runs realtime; the loop only takes effect for the stretches where a
/// `PlayState` is on top of the stack. The rest of `settings` (pixels per
/// unit, turn model, world cell — Step 9-5 bundled them into one
/// `PlaySettings`) is handed to each `PlayState` as it's built, since
/// `PlayState::from_level` takes only a `LevelData`, not a `ProjectData`.
pub fn run_editor_app(
    engine: &mut Engine,
    editor: EditorState,
    settings: PlaySettings,
) -> io::Result<bool> {
    engine.gameplay_loop = GameplayLoop::RealTime;
    engine.push_state(Box::new(editor));

    while let Some(transition) = engine.run()? {
        match transition {
            Transition::ToPlay(level_data) => {
                // ── Switch to play mode ────────────────────────────────────
                // Step 9-6 (docs/bristlebit-master-plan.md §5.8): File >
                // Project Settings can change `project.ron` while the
                // editor is open, so it's re-read at every F5. A level
                // with no `project.ron` keeps what launched it.
                let folder = ProjectData::folder_of(&level_data.path);
                let settings = match load_project(&folder) {
                    (s, Some(_)) => s,
                    (_, None) => settings,
                };
                engine.gameplay_loop = settings.gameplay_loop;
                // R96: a FRESH run (F5 / File > Play from the editor), so it
                // starts with no persistent values. A level change within the
                // run, below, hands them on.
                let mut begin = Begin::Level(level_data, BTreeMap::new());
                loop {
                    engine.push_state(Box::new(begin.into_play(&settings, true)));
                    match run_until_leaving(engine)? {
                        Next::Load(save, level) => {
                            engine.pop_state();
                            begin = Begin::Save(save, level);
                        }
                        Next::Other(Some(Transition::ToEditor)) => {
                            leave_preview(engine);
                            break; // Back to editor loop
                        }
                        Next::Other(Some(Transition::ToPlay(next_level))) => {
                            begin = Begin::Level(next_level, end_level(engine));
                        }
                        Next::Other(Some(Transition::ToStart)) => {
                            // R19 (7A-2, docs/bristlebit-master-plan.md): this
                            // used to stop at len() > 1, leaving the
                            // EditorState (pushed once, at the top of this
                            // function) sitting on the stack under nothing.
                            // `main.rs`'s own loop then pushes a fresh
                            // StartScreen on top of that orphan instead of
                            // onto an empty stack — popping to 0 here is
                            // what `Engine::run`'s own "stack empty -> Ok(None)"
                            // contract expects the caller to leave behind
                            // before pushing a new top-level state.
                            while engine.state_stack_len() > 0 {
                                engine.pop_state();
                            }
                            return Ok(true);
                        }
                        // R124: the window's close button. (`quit_game()`
                        // comes back as `ToEditor` in a preview.) The level
                        // being edited is still underneath, so go back to it
                        // and let the editor ask about unsaved work.
                        Next::Other(Some(Transition::Quit)) => {
                            leave_preview(engine);
                            if engine.top_state_mut().is_none_or(|editor| editor.close_requested())
                            {
                                return Ok(false);
                            }
                            break;
                        }
                        _ => {
                            while engine.state_stack_len() > 1 {
                                engine.pop_state();
                            }
                            break;
                        }
                    }
                }
                // Back under editor control — restore realtime (D6).
                engine.gameplay_loop = GameplayLoop::RealTime;
            }
            // R19 (7A-2, docs/bristlebit-master-plan.md): same orphan as the
            // inner loop's `ToStart` arm above — this is the editor itself
            // (top of stack, no `PlayState` pushed over it) requesting the
            // start screen, e.g. via File > Start Screen. Popping it before
            // returning is what keeps `main.rs`'s next `push_state` landing
            // on an empty stack instead of stacking a second EditorState.
            Transition::ToStart => {
                engine.pop_state();
                return Ok(true);
            }
            Transition::Quit => break,
            _ => {}
        }
    }

    Ok(false)
}

/// Play `data` directly (`bristlebit level.level`), following level changes
/// and loaded saves until the game ends. `settings` as in `run_editor_app`.
pub fn run_play_app(
    engine: &mut Engine,
    data: LevelData,
    settings: PlaySettings,
) -> io::Result<()> {
    engine.gameplay_loop = settings.gameplay_loop;
    let mut begin = Begin::Level(data, BTreeMap::new());
    loop {
        engine.push_state(Box::new(begin.into_play(&settings, false)));
        match run_until_leaving(engine)? {
            Next::Other(Some(Transition::ToPlay(next))) => {
                begin = Begin::Level(next, end_level(engine));
            }
            Next::Load(save, level) => {
                engine.pop_state();
                begin = Begin::Save(save, level);
            }
            _ => {
                engine.pop_state();
                return Ok(());
            }
        }
    }
}
