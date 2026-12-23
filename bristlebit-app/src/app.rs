// app.rs — Top-level application loop: manages Editor ↔ Play mode transitions.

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
                // Step 9-6: File > Project Settings can change `project.ron`
                // while the editor is open, so it's re-read at every F5. A
                // level with no `project.ron` keeps what launched it.
                let folder = ProjectData::folder_of(&level.path);
                let settings = match load_project(&folder) {
                    (s, Some(_)) => s,
                    (_, None) => settings,
                };
                engine.push_state(Box::new(PlaySession::new(level, settings, Launch::Editor)));
                let ended = engine.run()?;
                leave_preview(engine);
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
