// tests/recordings.rs — the four demos as they were before step 1-19, played
// back against recordings made with the engine of that day.
//
// `fixtures/level_format_10` holds the eleven levels in level format 10, with
// their scripts, a saved game of each demo, and `runs/`: what was pressed, and a
// fingerprint of the whole game after every single tick. A level in an older
// format has to play exactly as it did, so these files are never made again. How
// they were made, and what to do when one fails, is in the README beside them.

mod common;
mod recorded;

use recorded::play_back;

/// Title and menus, the elder's choice, shop, inn, exits both ways, four random
/// battles and the cyclops, the pause menu, saving and continuing.
#[test]
fn emberfall_plays_as_recorded() {
    play_back("rpg");
}
#[test]
fn a_saved_game_of_emberfall_goes_on_as_recorded() {
    play_back("rpg_save");
}

/// Several floors of turns: fights, items, scrolls that are aimed, stairs.
#[test]
fn depths_of_ember_plays_as_recorded() {
    play_back("roguelike");
}
#[test]
fn a_saved_game_of_depths_of_ember_goes_on_as_recorded() {
    play_back("roguelike_save");
}

/// Waves, shots, pickups, the pause menu, dying and starting again.
#[test]
fn ember_assault_plays_as_recorded() {
    play_back("shooter");
}
#[test]
fn a_saved_game_of_ember_assault_goes_on_as_recorded() {
    play_back("shooter_save");
}
#[test]
fn the_stress_level_plays_as_recorded() {
    play_back("shooter_stress");
}

/// Both armies by mouse and keyboard, then the big map against the computer.
#[test]
fn ember_front_plays_as_recorded() {
    play_back("tactics");
}
#[test]
fn a_saved_game_of_ember_front_goes_on_as_recorded() {
    play_back("tactics_save");
}
