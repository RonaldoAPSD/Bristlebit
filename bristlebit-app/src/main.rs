// main.rs — Entry point for the bristlebit demo game and level editor.

use std::env;
use std::io;

mod app;
mod standalone;
use app::{load_project, run_editor_app, run_play_app, run_play_from_start};

use bristlebit::prelude::*;
use bristlebit_editor::prelude::{EditorState, PrefsStore, RecentStore, Setup, StartScreen};

/// The hedgehog at each size a title bar or taskbar asks for, built into the
/// program so it never depends on a file being nearby. The `.exe` file's own
/// icon is set separately, by build.rs.
const WINDOW_ICONS: [&[u8]; 5] = [
    include_bytes!("../../branding/icon/bristlebit-16.png"),
    include_bytes!("../../branding/icon/bristlebit-24.png"),
    include_bytes!("../../branding/icon/bristlebit-32.png"),
    include_bytes!("../../branding/icon/bristlebit-48.png"),
    include_bytes!("../../branding/icon/bristlebit-64.png"),
];

fn main() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut engine = Engine::new(80, 24, "Bristlebit")?;

    // An exported game is a copy of this program, but its window belongs to
    // the game, so it goes without the engine's logo.
    let exported_level = env::current_exe().ok().and_then(|exe| standalone::standalone_game(&exe));
    if exported_level.is_none() {
        if let Err(e) = engine.set_window_icon(&WINDOW_ICONS) {
            eprintln!("Couldn't set the window icon: {e}");
        }
    }

    if args.len() > 1 {
        let mut editor_mode = false;
        let mut path = String::new();
        for arg in &args[1..] {
            if arg == "--editor" {
                editor_mode = true;
            } else if !arg.starts_with("--") {
                path = arg.clone();
            }
        }

        if editor_mode {
            // `.with_prefs(PrefsStore::user())` (7D-3, docs/bristlebit-master-plan.md
            // §5.4): the ONE place any real (file-backed) preferences load
            // happens — every other `EditorState` construction (tests,
            // `EditorHarness`) stays on the in-memory default, which is
            // what keeps tests off the real per-user prefs file.
            let mut editor = if path.is_empty() {
                EditorState::new("")
            } else {
                match EditorState::load(&path) {
                    Ok(e) => e,
                    Err(e) => {
                        eprintln!("Error: {}", e);
                        std::process::exit(1);
                    }
                }
            }
            .with_prefs(PrefsStore::user());
            let project_dir = ProjectData::folder_of(&path);
            // The editor has no time model of its own (D6) — only the project's
            // name applies here. `settings` only takes effect in play mode.
            let (settings, name) = load_project(&project_dir);
            if name.is_some() {
                editor.project_name = name;
            }
            // R45 (7A-12, docs/bristlebit-master-plan.md §5.1): without this,
            // a level opened via `--editor path/to.level` rendered fine but
            // the Files panel showed "(empty folder)" and New Script did
            // nothing — see `open_project_folder`'s own doc comment.
            if !path.is_empty() {
                editor.open_project_folder(project_dir);
            }
            let back_to_start = run_editor_app(&mut engine, editor, settings)?;
            // R106 (§3 in the master plan): this return value used to be
            // dropped, so File > Close Project quit the whole app when the
            // editor had been launched as `--editor path/to.level` (it only
            // reached the start screen when launched with no arguments).
            if after_editor(back_to_start) == AfterEditor::StartScreen {
                run_start_screen(&mut engine, None)?;
            }
        } else if !path.is_empty() {
            play_level(&mut engine, &path, Launch::LevelFile)?;
        } else {
            print_usage();
        }
    } else if let Some(level) = exported_level {
        // R120: an exported game (Export Game's `.standalone` marker beside
        // the executable) plays instead of opening the editor. Its folder
        // becomes the working directory, so that it runs the same wherever it
        // was launched from.
        if let Some(dir) = level.parent() {
            let _ = env::set_current_dir(dir);
        }
        play_level(&mut engine, &level.to_string_lossy(), Launch::ExportedGame)?;
    } else {
        run_start_screen(&mut engine, None)?;
    }
    Ok(())
}

/// `bristlebit path/to.level`: play that level with its project's settings
/// (`ProjectData::folder_of`). Also how an exported game starts (R120).
fn play_level(engine: &mut Engine, path: &str, launch: Launch) -> io::Result<()> {
    let data = match LevelData::load(path) {
        Ok(d) => d,
        Err(e) => {
            eprintln!("Error: {}", e);
            std::process::exit(1);
        }
    };
    let (settings, _) = load_project(&ProjectData::folder_of(path));
    engine.fit_window_to(settings.view_size());
    run_play_app(engine, data, settings, launch)
}

/// The start screen, then whatever it opens, round and round until the user
/// quits. Its own function since R106 (master plan §3): both the no-argument
/// launch and an editor launched with `--editor path/to.level` end up here —
/// the latter once the user picks File > Close Project.
///
/// `problem` is something it has to say at once: why a project did not open (R155).
fn run_start_screen(engine: &mut Engine, mut problem: Option<String>) -> io::Result<()> {
    loop {
        // A new one each time, so that it has the settings and the projects as the
        // editor left them.
        let mut start = StartScreen::new(Setup::of_this_computer());
        if let Some(why) = problem.take() {
            start = start.saying(why);
        }
        engine.push_state(Box::new(start));
        let project = loop {
            match engine.run()? {
                // The start screen waits under the game, as it is.
                Some(Transition::ToPlay(level)) => {
                    if run_play_from_start(engine, level)? == AfterGame::Exit {
                        return Ok(());
                    }
                }
                Some(Transition::ToEditorWithResult(project)) => break project,
                Some(Transition::Quit) | None => return Ok(()),
                _ => {}
            }
        };
        engine.pop_state();
        let folder = project.project_folder.clone();
        match EditorState::new_from_result(project) {
            Ok(editor) => {
                let (settings, _) = load_project(&folder);
                let back_to_start = run_editor_app(engine, for_the_user(editor), settings)?;
                if after_editor(back_to_start) == AfterEditor::Exit {
                    return Ok(());
                }
            }
            Err(why) => problem = Some(format!("The project could not be opened. {why}")),
        }
    }
}

/// An editor with the user's own settings and list of projects. Only here do they
/// come in: an `EditorState` in a test has none (7D-3, master plan §5.4).
fn for_the_user(editor: EditorState) -> EditorState {
    editor.with_prefs(PrefsStore::user()).with_recent(RecentStore::user())
}

/// Where the program goes after a game that was started on the start screen.
#[derive(Debug, PartialEq)]
pub(crate) enum AfterGame {
    StartScreen,
    /// The window was closed.
    Exit,
}

/// What the app does once the editor returns.
#[derive(Debug, PartialEq)]
enum AfterEditor {
    /// File > Close Project: back to the start screen.
    StartScreen,
    /// Quit (window closed, or the editor's own Quit).
    Exit,
}

/// R106: `run_editor_app`'s `true` ("back to start", Close Project) means
/// the start screen however the editor was launched — the one rule both
/// call sites now share instead of each reading the bool its own way.
fn after_editor(back_to_start: bool) -> AfterEditor {
    if back_to_start {
        AfterEditor::StartScreen
    } else {
        AfterEditor::Exit
    }
}

fn print_usage() {
    println!("Bristlebit Engine v0.5");
    println!("Usage:");
    println!("  bristlebit --editor             (Launch the editor start screen)");
    println!("  bristlebit --editor file.level  (Open a specific level in the editor)");
    println!("  bristlebit file.level           (Play a level directly)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r106_close_project_goes_to_the_start_screen_and_quit_exits() {
        assert_eq!(after_editor(true), AfterEditor::StartScreen);
        assert_eq!(after_editor(false), AfterEditor::Exit);
    }
}
