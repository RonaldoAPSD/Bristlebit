// main.rs — Entry point for the bristlebit demo game and level editor.

// The editor opens one window and no console beside it. While developing there is one
// (step 1-21). What is said there goes to a file as well: `log_file`.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use std::env;
use std::io;
use std::path::PathBuf;
use std::process::ExitCode;

mod app;
use app::{load_project, run_editor_app, run_play_from_start};

use bristlebit::engine::WindowPlace;
use bristlebit::message::show_error;
use bristlebit::prelude::*;
use bristlebit::report;
use bristlebit::session::run_game;
use bristlebit_editor::prelude::{
    user_prefs_path, EditorState, Places, PrefsStore, RecentStore, Setup, StartScreen,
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

/// What stands on the window. While a game is played it has the game's name.
pub(crate) const TITLE: &str = "Bristlebit";

/// The file for whatever nobody sees otherwise. It is beside the editor's settings and
/// begins anew in each run that has something to say:
/// `%APPDATA%\Bristlebit\editor.log`, or `~/.config/bristlebit/editor.log`.
fn log_file() -> Option<PathBuf> {
    user_prefs_path().map(|settings| settings.with_file_name("editor.log"))
}

fn main() -> ExitCode {
    report::keep_in(log_file().into_iter().collect());
    report::note_crashes();
    let ended = report::or_crash(run).unwrap_or_else(|why| Err(io::Error::other(why)));
    let Err(why) = ended else { return ExitCode::SUCCESS };
    let written = report::file();
    let written = written.map(|path| format!("\n\nIt is also written in {}", path.display()));
    let text = format!("Bristlebit had to stop.\n\n{why}{}", written.unwrap_or_default());
    show_error(TITLE, &text);
    ExitCode::FAILURE
}

fn run() -> io::Result<()> {
    let args: Vec<String> = env::args().collect();
    let mut engine = Engine::new(80, 24, TITLE)?;

    if let Err(e) = engine.set_window_icon(&WINDOW_ICONS) {
        bristlebit::report::note(&format!("Couldn't set the window icon: {e}"));
    }

    match asked_for(&args[1..]) {
        Asked::StartScreen => {
            let ended = at_its_place(&mut engine, |engine| run_start_screen(engine, None));
            ended?
        }
        Asked::Edit(path) => at_its_place(&mut engine, |engine| edit_level(engine, &path))?,
        Asked::Play(path) => play_level(&mut engine, &path)?,
        Asked::Usage => print_usage(),
    }
    Ok(())
}

/// Runs the editor's window where it was left last time, and remembers where it is
/// in the end (R252).
fn at_its_place(
    engine: &mut Engine,
    run: impl FnOnce(&mut Engine) -> io::Result<()>,
) -> io::Result<()> {
    // As it is by itself, for a window that is maximized the first time.
    let by_itself = engine.window_place(None);
    let store = PrefsStore::user();
    if let Some(place) = store.load().window {
        engine.put_window(place);
    }
    let ended = run(engine);
    // Read again: the editor has written its settings meanwhile, and maybe a second
    // one has.
    remember_place(store, |before| engine.window_place(before.or(by_itself)));
    ended
}

/// Notes where the window is, in settings that can be read. Those that cannot are left
/// alone: somebody may want to put them right.
fn remember_place(
    mut store: PrefsStore,
    now: impl FnOnce(Option<WindowPlace>) -> Option<WindowPlace>,
) {
    let Some(mut prefs) = store.load_if_readable() else { return };
    let place = now(prefs.window);
    if place.is_some() && place != prefs.window {
        prefs.window = place;
        store.save(&prefs);
    }
}

/// What the program was started for.
#[derive(Debug, PartialEq)]
enum Asked {
    StartScreen,
    /// `--editor path/to.level`
    Edit(String),
    /// `path/to.level`
    Play(String),
    /// Something it does not know.
    Usage,
}

/// Reads the command line, without the program's own name.
fn asked_for(args: &[String]) -> Asked {
    if args.is_empty() {
        return Asked::StartScreen;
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
        bristlebit::report::note(&format!("The list of recent projects could not be saved: {why}"));
    }
    let back_to_start = run_editor_app(engine, for_the_user(editor), settings)?;
    if after_editor(back_to_start) == AfterEditor::StartScreen {
        run_start_screen(engine, None)?;
    }
    Ok(())
}

/// `bristlebit path/to.level`: play that level with its project's settings
/// (`ProjectData::folder_of`). An exported game has a program of its own
/// (`bristlebit-player`).
fn play_level(engine: &mut Engine, path: &str) -> io::Result<()> {
    let data = LevelData::load(path).map_err(|why| io::Error::other(format!("{path}: {why}")))?;
    run_game(engine, data, Launch::LevelFile)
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
    let version = env!("CARGO_PKG_VERSION");
    report::note(&format!(
        "Bristlebit {version}\n\
         Usage:\n  \
         bristlebit                      (Open the start screen)\n  \
         bristlebit --editor             (The same)\n  \
         bristlebit --editor file.level  (Open a specific level in the editor)\n  \
         bristlebit file.level           (Play a level directly)"
    ));
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn r168_the_editor_without_a_file_opens_the_start_screen() {
        let ask =
            |args: &[&str]| asked_for(&args.iter().map(|a| a.to_string()).collect::<Vec<_>>());
        assert_eq!(ask(&["--editor"]), Asked::StartScreen);
        assert_eq!(ask(&["--editor", ""]), Asked::StartScreen);
        assert_eq!(ask(&[]), Asked::StartScreen);
        // The others are as they were.
        let level = "a.level".to_string();
        assert_eq!(ask(&["--editor", "a.level"]), Asked::Edit(level.clone()));
        assert_eq!(ask(&["a.level", "--editor"]), Asked::Edit(level.clone()));
        assert_eq!(ask(&["a.level"]), Asked::Play(level));
        assert_eq!(ask(&["--help"]), Asked::Usage);
    }

    /// R252: remembered beside the other settings, and never over a file that somebody
    /// has yet to put right.
    #[test]
    fn r252_the_place_of_the_window_is_remembered() {
        let name = format!("bristlebit-place-{}.ron", std::process::id());
        let path = std::env::temp_dir().join(name);
        let store = || PrefsStore::File(path.clone());
        let place = WindowPlace { maximized: true, x: 5, y: 6, w: 700, h: 500 };
        std::fs::write(&path, "(ui_scale: Fixed(3))").unwrap();
        assert_eq!(store().load().window, None, "settings from before");
        remember_place(store(), |before| {
            assert_eq!(before, None);
            Some(place)
        });
        let prefs = store().load();
        assert_eq!(prefs.window, Some(place));
        assert_eq!(prefs.ui_scale.label(), "3x", "and the rest stays");
        remember_place(store(), |_| None);
        assert_eq!(store().load().window, Some(place), "minimized: as it was");
        std::fs::write(&path, "(ui_scale: Fixed(3), oops").unwrap();
        remember_place(store(), |_| Some(place));
        assert!(std::fs::read_to_string(&path).unwrap().contains("oops"));
        let _ = std::fs::remove_file(&path);
    }

    #[test]
    fn r106_close_project_goes_to_the_start_screen_and_quit_exits() {
        assert_eq!(after_editor(true), AfterEditor::StartScreen);
        assert_eq!(after_editor(false), AfterEditor::Exit);
    }
}
