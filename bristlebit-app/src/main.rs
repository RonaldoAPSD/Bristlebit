// main.rs — Entry point for the bristlebit demo game and level editor.

use std::env;
use std::io;
use std::path::PathBuf;

mod app;
mod standalone;
use app::{load_project, run_editor_app, run_play_app, run_play_from_start};

use bristlebit::prelude::*;
use bristlebit_editor::prelude::{
    EditorState, Places, PrefsStore, RecentStore, Setup, StartScreen,
};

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

    match asked_for(&args[1..], exported_level) {
        Asked::StartScreen => run_start_screen(&mut engine, None)?,
        Asked::Edit(path) => edit_level(&mut engine, &path)?,
        Asked::Play(path) => play_level(&mut engine, &path, Launch::LevelFile)?,
        Asked::PlayExported(level) => {
            // R120: an exported game (Export Game's `.standalone` marker beside
            // the executable) plays instead of opening the editor. Its folder
            // becomes the working directory, so that it runs the same wherever it
            // was launched from.
            if let Some(dir) = level.parent() {
                let _ = env::set_current_dir(dir);
            }
            play_level(&mut engine, &level.to_string_lossy(), Launch::ExportedGame)?;
        }
        Asked::Usage => print_usage(),
    }
    Ok(())
}

/// What the program was started for.
#[derive(Debug, PartialEq)]
enum Asked {
    StartScreen,
    /// `--editor path/to.level`
    Edit(String),
    /// `path/to.level`
    Play(String),
    PlayExported(PathBuf),
    /// Something it does not know.
    Usage,
}

/// Reads the command line, without the program's own name. `exported` is the first
/// level of an exported game, if the program is one. Whatever is typed wins from it.
fn asked_for(args: &[String], exported: Option<PathBuf>) -> Asked {
    if args.is_empty() {
        return exported.map_or(Asked::StartScreen, Asked::PlayExported);
    }
    let path = args.iter().rfind(|arg| !arg.starts_with("--")).filter(|path| !path.is_empty());
    let edit = args.iter().any(|arg| arg == "--editor");
    match (edit, path) {
        // R168: it used to open a level without a name, which would be saved as
        // `level.level` in whatever folder this is.
        (true, None) => Asked::StartScreen,
        (true, Some(path)) => Asked::Edit(path.clone()),
        (false, Some(path)) => Asked::Play(path.clone()),
        (false, None) => Asked::Usage,
    }
}

/// `bristlebit --editor path/to.level`. If that cannot be opened, the start screen says
/// why (R155). It also comes after File > Close Project (R106).
fn edit_level(engine: &mut Engine, path: &str) -> io::Result<()> {
    let mut editor = match EditorState::load(path) {
        Ok(editor) => editor,
        Err(why) => return run_start_screen(engine, Some(why)),
    };
    let folder = ProjectData::folder_of(path);
    // The editor has no time model of its own (D6) — only the project's
    // name applies here. `settings` only takes effect in play mode.
    let (settings, name) = load_project(&folder);
    if name.is_some() {
        editor.project_name = name;
    }
    // R45 (7A-12, docs/bristlebit-master-plan.md §5.1): without this,
    // a level opened via `--editor path/to.level` rendered fine but
    // the Files panel showed "(empty folder)" and New Script did
    // nothing — see `open_project_folder`'s own doc comment.
    editor.open_project_folder(folder.clone());
    let places = Places::of_this_computer();
    if let Err(why) = RecentStore::user().note_project(&folder, places.demos.as_deref()) {
        eprintln!("The list of recent projects could not be saved: {why}");
    }
    let back_to_start = run_editor_app(engine, for_the_user(editor), settings)?;
    if after_editor(back_to_start) == AfterEditor::StartScreen {
        run_start_screen(engine, None)?;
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
    println!("  bristlebit                      (Open the start screen)");
    println!("  bristlebit --editor             (The same)");
    println!("  bristlebit --editor file.level  (Open a specific level in the editor)");
    println!("  bristlebit file.level           (Play a level directly)");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r168_the_editor_without_a_file_opens_the_start_screen() {
        let ask = |args: &[&str]| {
            asked_for(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>(), None)
        };
        assert_eq!(ask(&["--editor"]), Asked::StartScreen);
        assert_eq!(ask(&["--editor", ""]), Asked::StartScreen);
        assert_eq!(ask(&[]), Asked::StartScreen);
        // The others are as they were.
        let level = "a.level".to_string();
        assert_eq!(ask(&["--editor", "a.level"]), Asked::Edit(level.clone()));
        assert_eq!(ask(&["a.level", "--editor"]), Asked::Edit(level.clone()));
        assert_eq!(ask(&["a.level"]), Asked::Play(level.clone()));
        assert_eq!(ask(&["--help"]), Asked::Usage);
        // An exported game plays, unless something else is asked of it.
        let game = Some(PathBuf::from("title.level"));
        assert_eq!(asked_for(&[], game.clone()), Asked::PlayExported("title.level".into()));
        assert_eq!(asked_for(&[level.clone()], game), Asked::Play(level));
    }

    #[test]
    fn r106_close_project_goes_to_the_start_screen_and_quit_exits() {
        assert_eq!(after_editor(true), AfterEditor::StartScreen);
        assert_eq!(after_editor(false), AfterEditor::Exit);
    }
}
