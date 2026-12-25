// app.rs — Top-level application loop: manages Editor ↔ Play mode transitions.

use std::io;

use bristlebit::level_source::UnsavedFiles;
use bristlebit::prelude::*;
use bristlebit::project::PlaySettings;
use bristlebit_editor::prelude::EditorState;

/// Reads `<folder>/project.ron`, if there is one, and returns its play
/// settings and name. A folder with no
/// (or a broken) `project.ron` gets the defaults. Step 9-5
/// (docs/bristlebit-master-plan.md §5.8): one function for what all three
/// launch paths in main.rs used to repeat line for line, now that the
/// settings travel as one `PlaySettings` value instead of three loose
/// arguments.
pub fn load_project(folder: &str) -> (PlaySettings, Option<String>) {
    project_as_edited(folder, &UnsavedFiles::default())
}

/// The same, with the editor's unsaved settings in place of the file's. Every
/// F5 asks again, because the settings can change while the editor is open.
fn project_as_edited(folder: &str, unsaved: &UnsavedFiles) -> (PlaySettings, Option<String>) {
    let project = match unsaved.text(&ProjectData::path_in(folder)) {
        Some(text) => ProjectData::from_ron(text).ok(),
        None => ProjectData::load(folder).ok(),
    };
    match project {
        Some(project) => (project.play_settings(), Some(project.name)),
        None => (PlaySettings::default(), None),
    }
}

/// Ends a game that was started from the editor or the start screen: takes it off the
/// stack, leaving that, and hands over the scripts' log. 7C-7 (R18): that has to happen here. A
/// popped state is gone for good, so an error the player ran into would
/// otherwise vanish with it.
fn leave_game(engine: &mut Engine) {
    let mut script_log = Vec::new();
    while engine.state_stack_len() > 1 {
        if let Some(mut popped) = engine.pop_state() {
            script_log.extend(popped.take_script_log());
        }
    }
    if let Some(below) = engine.top_state_mut() {
        below.receive_script_log(script_log);
    }
}

/// Run the editor, switching into play mode and back as the user requests.
///
/// `settings` is the project's play settings, for a preview (`PlaySession`).
/// The editor itself uses none of them (D6).
pub fn run_editor_app(
    engine: &mut Engine,
    editor: EditorState,
    settings: PlaySettings,
) -> io::Result<bool> {
    engine.push_state(Box::new(editor));

    while let Some(transition) = engine.run()? {
        match transition {
            Transition::ToPlay(level) => {
                let unsaved = engine.top_state_mut().map(|e| e.unsaved_files()).unwrap_or_default();
                // A level with no `project.ron` keeps what launched it.
                let folder = ProjectData::folder_of(&level.path);
                let settings = match project_as_edited(&folder, &unsaved) {
                    (s, Some(_)) => s,
                    (_, None) => settings,
                };
                engine.push_state(Box::new(PlaySession::preview(level, settings, unsaved)));
                let ended = engine.run()?;
                leave_game(engine);
                // R124: the window's close button. (`quit_game()` comes back as
                // `ToEditor` in a preview.) The level being edited is still
                // there, so the editor may ask about unsaved work first.
                if matches!(ended, Some(Transition::Quit))
                    && engine.top_state_mut().is_none_or(|editor| editor.close_requested())
                {
                    return Ok(false);
                }
            }
            // R19: File > Close Project. The editor comes off the stack here,
            // so that `main.rs` puts the start screen on an empty one.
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

/// Plays a saved project from the start screen, which is on the stack and gets what
/// the scripts logged. The window keeps its size.
pub fn run_play_from_start(engine: &mut Engine, level: LevelData) -> io::Result<crate::AfterGame> {
    let (settings, _) = load_project(&ProjectData::folder_of(&level.path));
    engine.push_state(Box::new(PlaySession::new(level, settings, Launch::StartScreen)));
    let ended = engine.run()?;
    leave_game(engine);
    Ok(match ended {
        Some(Transition::Quit) => crate::AfterGame::Exit,
        _ => crate::AfterGame::StartScreen,
    })
}

/// Plays the game that begins with `level`, until the player leaves it.
/// `launch` says whether that is a level file or an exported game.
pub fn run_play_app(
    engine: &mut Engine,
    level: LevelData,
    settings: PlaySettings,
    launch: Launch,
) -> io::Result<()> {
    engine.push_state(Box::new(PlaySession::new(level, settings, launch)));
    engine.run()?;
    engine.pop_state();
    Ok(())
}
