// main.rs — the program inside an exported game. It has no icon and no command
// line: whatever it is started with, it plays the game in its own folder.
//
// Finding the game, and what to say when there is none, is in lib.rs, where it
// can be tested without a window.

use std::process::ExitCode;

use bristlebit::engine::Engine;
use bristlebit::message::show_error;
use bristlebit::player_program::STAMP;
use bristlebit::session::{run_game, Launch};
use bristlebit_player::{find_game, game_name, Trouble};

/// What Export reads to know that this player fits the editor. It has to be in the
/// file, so `main` pretends to use it.
static STAMPED: [u8; STAMP.len()] = STAMP;

fn main() -> ExitCode {
    std::hint::black_box(&STAMPED);
    let exe = std::env::current_exe().unwrap_or_default();
    match play(&exe) {
        Ok(()) => ExitCode::SUCCESS,
        Err(trouble) => {
            show_error(&game_name(&exe), &trouble.for_the_player());
            ExitCode::FAILURE
        }
    }
}

/// Plays the game beside `exe`, until the player leaves it.
fn play(exe: &std::path::Path) -> Result<(), Trouble> {
    // First, so that no window opens for a game that is not there.
    let level = find_game(exe)?;
    // The game runs the same from wherever it was started.
    if let Some(folder) = exe.parent() {
        let _ = std::env::set_current_dir(folder);
    }
    let stopped = |e: std::io::Error| Trouble::Stopped(e.to_string());
    let mut engine = Engine::new(80, 24, &game_name(exe)).map_err(stopped)?;
    run_game(&mut engine, level, Launch::ExportedGame).map_err(stopped)
}
