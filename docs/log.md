# Bristlebit work log

What each chat did, newest first. It is for whoever picks up next, so keep an
entry under about 15 lines. Plans go in [roadmap.md](roadmap.md) and bugs in
[defects.md](defects.md), not here.

When this file passes 20 entries, move the oldest into
`docs/archive/log-<version>.md`. The first ones are in [log-0.5.12.md](archive/log-0.5.12.md).

## Template

```
## 1-2 Lost work and crashes, 2026-12-23, done (or: stopped partway)

- **Changed:** what works now that did not before.
- **Decided:** any choice made, and why.
- **Checked:** what was run, and the result.
- **Try by hand:** what Pichu should test when the phase ends.
- **Not done:** what is left, and exactly where it stopped. "Nothing" is fine.
- **Next chat should know:** surprises, traps, half-true comments.
```

## Entries

### Closing Phase 1, 2026-12-25, waiting for Pichu

- **Linux,** tested with `8261971` (Rust 1.97, a graphics driver in software): 1400 tests passed, 3 failed, and one test program crashed. All 9 recordings pass there one at a time, as do `check.sh`, three replays and `build.sh`. The release editor and an exported Emberfall start.
  Sound, F11 and a gamepad were not tried on Linux.
- **Fixed, R264:** a path written with `\` in a file of a project was not found on Linux. It was the start level (`acts\one.level`), and also exits, scripts, sounds, `import`, scenes, `set_texture`, the picture of a tileset, and the names of saves. All of them are read with `/` now (`with_slashes`, `level_source.rs`).
- **Fixed in the tests:** they opened gamepad support, and most also the sound card, anew for every tick, which is what crashed on Linux. They use `GamepadState::unplugged()` and `AudioEngine::silent()` now, which open nothing, and a recorded game keeps one of each. `r236_no_name_of_a_level_leads_out_of_the_project` has a folder of its own.
  `a_folder_that_is_no_project_is_only_written_in_after_a_yes` no longer minds where a line ends; with a path as short as on Linux it failed on Windows too. **These fixes were not run on Linux yet:** there is none on this computer.
- **The phase's proof,** save and continue, is a test now: `tests/save_at_any_moment.rs` plays the four demos of today with the recorded keys, saves each at ten moments, loads by a script, and compares the game after every one of the next 500 ticks. All 40 are the same.
  In Ember Front the cursor, the open menu and the view belong to one screen and are in no save, on purpose. After Continue nothing is picked. The test gives the loaded game the same screen (`OwnScreen`).
- **The screens:** 01, 03 to 07, 09 to 14, 18, 19 and 30, all that exist, were laid beside their pictures again at 1440 by 900. Nothing differs but what this log lists and Pichu accepted.
- **Played with the release programs,** exported first with File > Export Game to a drive letter, in a folder called `Games & café`:
  - Emberfall: New Game, sign, elder, shop, inn, five fights, title and Continue, the cyclops, THE END. The cyclops stays gone.
  - Depths of Ember: won. All 20 floors, 457 monsters, back up with the amulet; 14,053 keys, worked out before by the engine without a window. The numbers on the screen were as planned on every floor. Three times it was saved, left to the title and continued on the way.
  - Ember Front: one match against the computer, by mouse, with fog and 20 days. Red won: a stronger army at the day limit. R started the next one.
  - Ember Assault: won, by a small program that looked at the picture of the window and pressed keys. All twelve waves with the boss, `ARENA CLEARED`, 10,605 points; R starts again. Runs before it died in waves 6 to 11: the death screen, R and the best score work too
- **Numbers of the list below that were done:** 8, 10, 20, 25, 33 to 35, 37, 40 and 50 to 52, on copies of projects.
- **Found and fixed:** R265, the title of Ember Front and the victory of Depths of Ember ran through their frames, and what the hero wears into the messages. R266, the start screen did not look at the projects again when its window got the keyboard back, so a folder that was put back stayed "not found". R267, its question cut a long path at the end, where the name of the folder is. R269, the best score of Ember Assault was without the 300 points of the last wave.
- **Found, not fixed:** R268 (2-2), "Game saved" in Emberfall is part of the save.
- **How it was tested:** the first exports and the first floor in windows in front, with real keys. Then Pichu was using the computer, so the rest ran on a desktop that nobody sees, without sound: the same release programs, but the keys and clicks were handed to the window. So a real mouse, a touchpad and sound are not in it.
- **The gate, line by line:** 1 builds and tests: passed, 1425 tests, 0 failed, 1 ignored; `build.ps1` makes both programs. 2 clippy: 68 warnings, 183 at v0.5.12, none new. 3 `check.ps1` passes; Linux passed at `8261971` but for the four faults above, and was not tested since. 4 replay three times: passed. 5 the checklist: only partly, see "Not done".
  6 the demos: three were won, and one match of Ember Front was played to its end. 7 the proof: passed.
- **For Pichu,** what only a person can judge. Release programs, copies of projects:
  1. Emberfall in a maximised window, then the same with **Whole numbers only** in Project Settings: which is better? Nothing should shimmer.
  2. Sound: music and effects in Depths of Ember and Ember Assault, exported and with F5. Not too loud, no crackling, the music goes on in a loop.
  3. A gamepad: `cargo run --example ui_kit`, F3, and go through the page with it. No demo reads one yet (2-2).
  4. A real mouse and a touchpad: short taps on lists, buttons and the map; the wheel one notch at a time.
  5. Dictation (Windows+H) into a name and into a script.
  6. A larger screen: F11 in a game, 4x in Editor Settings, and another screen scaling than 100%.
  7. A game of your own with coloured ground: the characters, on the map and in play.
  8. An old project of yours and a game exported before 1-12: they open, look and play as before.
  9. Ember Front with two people at one keyboard: is it clear whose turn it is?
  10. Ember Assault and Depths of Ember for ten minutes each: are they fun, too hard, too easy?
  11. The first tutorial from start to end, as somebody who has never seen the editor.
  12. Panels: drag, fold and float them until they suit you, close and open the editor.
  13. An exported game with its levels taken out, and one with a level cut short: would a player understand the message?
  14. An exported game on a computer that never had Bristlebit. Does Windows warn?
  15. Linux again: the tests, then sound, F11 and a gamepad there.
- **Decided without asking:** `OwnScreen`, `PlayState::save` and `Simulation::locals` are new, for the test. The roguelike's messages begin one column further right. The new clippy warnings since v0.5.12 were fixed, 20 or so.
- **Not done:** the version, the tag and `main` are as they were; that waits for Pichu. Of the 237 open lines of the checklist, 17 are ticked, those that were done in full here. Many of the others were tried by hand in their own step or have a test, but were not gone through again.

### 1-21 How a game looks on the screen, 2026-12-25, done

- **The parts,** one commit each: 1 scaling; 2 testing tools; 3 starting the programs; 4 characters without a background, and closing the step.
- **Part 1, done:** a game fills the screen (`Scaling::Fill`), also one whose `project.ron` says nothing about it. **scaling** in Project Settings > Screen has "Whole numbers only" as the other choice. When no whole number fits, the world is drawn at the next
  one up in a picture of its own and shrunk from there (`renderer/backend/shrink.rs`), and what is to be read is drawn on the window itself (`Renderer::begin_text`). The letters of menus and dialogue are made as big as the window shows them; before, they were made
  13 pixels high and blown up. The bars have the background colour.
- **Part 1, the other way that was tried:** drawing straight at 2.25 times. Then some lines of the art are two pixels wide and others three, and which ones changes as the camera moves.
- **Part 1, seen without a window:** `Renderer::for_picture` draws into a picture. `tests/screen_fill.rs` looks at the pixels of 13 sizes up to 5120x1440: the same squares everywhere, the mouse on the one it points at, every pixel of the art equally strong.
  `cargo run --example picture -- <level> out.png 1366x768 30 Enter` makes a screenshot of a level at any size.
- **Part 1, speed** (drawing Emberfall's town, the card included, a debug build, median of 300 frames, three rounds with a game running beside it): the same where a whole number fits. About 0.2 ms more at 1366x768, 1440x900 and 1920x1009, and 1 ms more at 3840x2050 (0.9 to 1.9 ms).
- **Part 2, done:** in an exported game F3 does nothing for the engine, and its scripts hear of it as of any key (`Launch::is_testing`). `EMBER_UI_FONT`, a switch for developers that changed the letters of a game, works in development builds only.
  What a player can still reach is a table in design.md, "Exported games": F11, the built-in PAUSED menu of a game without a pause scene, the look of menus and dialogue, a magenta square for a missing picture, a box for a missing letter, and a window when the game can't run.
- **Part 3, done:** a release of the editor and of a game opens no console window. What was printed goes in `editor.log` beside the editor's settings, and for a game in `problems.log` beside it, only when something goes wrong (`bristlebit/src/report.rs`). Started from a terminal, the editor still
  writes there as well. A crash says so in a window. The standard theme is in the program, a theme that can't be read is said once in the Console, and nothing looks for `__no_theme_chrome__.png` any more.
- **Part 4, done:** a character without a background has the colour of the ground under it and hides the sign there, in games and on the editor's map (`renderer/behind.rs`). Between two cells each part has the colour of its own cell. On a picture it stands right on the picture, over a highlight it is
  highlighted, and a background that was chosen stays. The same goes for tiles over other tiles, glyph clips and particles. What lies outside a level has the colour of the bars. A game's window opens as big as fits when twice its size does not (1229x691 on a 1366x768 screen, where it was 640x360).
- **Part 4, for later:** a better game font is in 2-1, and joined lines and one font for menus and HUD in 2-6.
- **Decided without asking:**
  - The bars have the engine's dark grey `#111111`, because a game has no setting for its background. It is also what lies outside a level.
  - A picture that would leave one or two pixels free stays at the whole number. On 1366x768 it fills both directions, and a third of a pixel is cut off.
  - The letters of the HUD have edges that are soft by up to one pixel when no whole number fits. With hard edges some of their lines would be thicker than others.
  - The built-in PAUSED menu and the magenta square for a missing picture stay in exported games.
  - An editor started from a terminal joins it only for the time of a line. Otherwise Ctrl+C there would end it, with unsaved work.
  - A crash shows a window in the editor and in games. It was not asked for, but without a console nobody would know why the game is gone.
  - Tiles over other tiles, glyph clips and particles follow the same rule as objects.
  - The rule about `eprintln!` in CLAUDE.md is now `report::note`, which also writes the log file.
- **Checked:** 1412 passed, 0 failed, 1 ignored (1389 before the step); `check.ps1`; replay three times; the recorded games play as before. Clippy was not run. By hand on Windows, in real windows on a desktop that nobody sees: a development build at 1100x700, 500x500, maximised, with F11, F3 and the menu, and F5 from the editor;
  the release editor without `themes` beside it, with a level that is not there, and with `--help` in a terminal; and Ember Assault with the release player, as it is, with a mistake in a script, and with a damaged level. For those games the player was copied by hand and not by Export. Sizes above 1440x900 were only drawn into pictures, and nobody has watched a game move on a real screen yet.
- **Try by hand:** 50 to 52 of the list for Phase 1, under 1-17.
- **Not done:** Linux was not tested. Nothing else is left.
- **Next chat should know:** closing Phase 1 is next. `tests/screen_fill.rs`, `tests/characters.rs` and one test of the map look at real pixels. On a computer without a graphics driver they say so and pass, so read their output on Linux. A second copy of the repository must not share a `CARGO_TARGET_DIR` with this one: cargo took the one's tests for the other's.

### 1-20 accepted, and step 1-21 planned, 2026-12-25, done

- **Changed:** only documents. Step 1-21, "How a game looks on the screen", is in the roadmap after 1-20, and is the next step. `scaling` moved there from 2-1, and "no console window" from 7-2. Closing Phase 1 comes after it.
- **Decided (Pichu):** 1-20 is accepted, with everything that was decided without asking, except one thing: **F3 must not open the engine's panel in an exported game.** It still does; that is fixed in 1-21. In F5 it stays.
- **Decided (Pichu):** Linux is tested after 1-21, not before.
- **Try by hand:** the notes of 1-20 were only in its own entry. They are 43 to 49 of the one list for the end of Phase 1 now, under 1-17. In that list, 35 says 2x in place of 1x, which 1-20 took away, and 19 says that F3 is for F5.
- **Checked:** `check.ps1`. No code changed, so the tests were not run again.
- **Not done:** 1-21 is not started.
- **Next chat should know:** the row of 1-21 ends with three questions for Pichu. The causes named in it were read in the code, not tried. Filling the screen changes a rule in design.md, "a whole number of times bigger", so change that with it.

### 1-20 What the playtest found, 2026-12-25, done

- **The parts,** one commit each: 1 files and names; 2 mouse, keys and typing; 3 scripts; 4 games; 5 the editor; then a place for every other remark of the report.
- **Part 1, done:** R235, R236, R240, R245, R253. Renaming a level that something leads to asks first and names every place: exits, graphs, scripts and the start level, in open files as they are on the screen. Deleting a level, script, clip,
  tileset or picture names them too (`uses.rs`). Save As, New Level and Rename take a name such as `town`, or `caves/town` with a folder of the project in front, and refuse everything that leads outside. The Inspector says `gone` behind a level or script that is not there.
- **Part 1, the causes:** R240 was not in the windows. An editor that rests looks at the keys every 50 ms, which is three steps in one frame, and typed text was cleared once a frame. It is cleared after each step now (`sim::step`).
- **Part 2, done:** R78, R237, R238, R241 to R243, R246, R254 to R257. What the user does waits in one line for each device now, and each step takes from it what it can tell apart (`press_buffer.rs`, `mouse.rs`, `input.rs`; for the parts of
  the UI kit `kit/input.rs`). A click is down for at least one step and one drawn frame, a turn of the wheel counts once and by how far it was turned, and letters stay in order with Tab and Enter. Tested at 20, 30, 60, 74 and 144 Hz through the engine's own loop (`editor_quick_input.rs`).
  The recorded games play exactly as before.
- **Part 2, the keys:** Solid, Trigger, Tag, Script, Exit and Play From Here are about what is selected, and about what is under the mouse only without that. All other keys of the table were looked through: Delete and Duplicate did it already, and the rest are about no object.
- **Part 2, R246 was small:** Windows sends such text as a press of no key at all with the letter beside it, and the engine only looked at the key.
- **Part 3, done:** R239, R251. Every script function takes `1` and `1.0` alike, also mixed. There is one way to register one (`scripting/numbers.rs`), so the 50 doubled entries are gone: 222 instead of 272. The test takes its list from
  there and calls each function with every kind of number (`numbers_tests.rs`). The reference begins with a short "What to know first" now, and says what the functions return.
- **Part 3, decided:** `draw_hud` and the others about cells go on taking 2.5 and mean the cell it is in, because scripts halve widths. Only a layer with decimals, which was cut before, is an error now. `API_VERSION` stays 11.
- **Part 4, done:** R184, R234, R244, R247, R249, R250, R252, R262. The engine's own lines (`play/notices.rs`) are short, begin with what went wrong, lie over the game's HUD, and go away after 5 seconds, errors after 12. An exported game has none.
  Shift+F5 leads back to the editor, or to the start screen, whatever the game does, and the first line on the screen says so. Export compiles every script and looks for every exit, spawn and script (`simulation/check.rs`); the four demos have no problem.
  The game's font has the seven signs of the tile page now, and dashes, an ellipsis and quotes. A window is never larger than the screen and in its middle, has the game's name, also in F5, and the editor's comes back where it was, maximised too.
- **Part 4, decided:** `ctx.log` counts as a line for whoever makes the game, so an exported game does not show it either; no demo used it for players. A game started from a terminal, exported or not, writes errors and warnings there in full. F3 still shows its panel in an exported game, because it only comes when somebody presses it (Pichu decided against that afterwards: 1-21).
  Export says `Exported, but the game has 2 problem(s)` when all files are there and something in them is wrong. A graph or an object with an exit counts; what a script loads by a name it puts together cannot be found.
- **Part 5, done:** R170, R248, R260, R261. Themes are found beside the program or in the repository (`with_the_program`), and a font that is missing is the built-in one, never the blocky one. The sizes on offer are Auto, 2x, 3x and 4x; one without room is grey, and a line says how
  large a window it needs. A level is shown whole, in cells of whole pixels, until the user moves the map or its size, if a cell stays at least 8 by 12 pixels. Outside the level it is grey, with a line around it. What is pasted or drawn is shown with its pictures. Coming back to the window looks at the files again.
- **Part 5, decided:** 1x and 1.5x are gone from the page. They did nothing, and settings that have one mean 2x. At other zooms dark lines ran between the cells; each cell is drawn up to the next one now.
- **Then a place for everything else:** the last section of [playtest-phase-1.md](playtest-phase-1.md) is a table of every remark, with the notes of the evidence folder. Small ones were fixed at once: an object that stands in a solid tile says so, the Script page without
  scripts says how to make one, Copy Area says what it copied, letters in a list of files go by the file's name, and the tool stays lit under a window (R224). No old row of the register is left in 5-6: R191 and R192 went to 5-12, R75 to 2-3 with the other font work, and R194 to 2-2, where the demo scripts are changed.
- **Tried by hand** in the release editor, set up like a download and started from another folder: every fix, in a new project. That found one fault of part 5, fixed: with a whole small level on the screen, Add Player put the player at the level's edge instead of the middle of what is seen. And R263: the system's folder window has no owner.
  Glyphlings (a copy) opens whole, exports with SUCCESS, and was played as an exported game: new game, the save of the playtest, two towns, a battle, saved, closed and continued.
- **Checked:** 1389 passed, 0 failed, 1 ignored; `check.ps1`; replay three times. The recorded games play as before. Scripts are as fast as before (`bench_sim`, three runs each). The player has 16.0 MB now, 5.7 MB zipped. Not on Linux.
- **Try by hand** (43 to 49 of the list for Phase 1, under 1-17): a real mouse and a touchpad: short taps (R241) and the wheel (R242); typing by dictation (R246). Sound, which nobody has heard yet, and a gamepad. A larger screen, with 4x and F11. Old projects and saves. The demos to their ends, Ember Front with two people. The tutorials from start to end; their pictures of the map still show it at its own size.
- **Not done:** R258 (3-2), R259 (5-4) and R263 (5-6), and what the table in the report gives to later steps.
- **Next chat should know:** a save holds the level as it was, so an exit that was made later is not in it. That is how it should be, and looks like a broken exit. A window that another program puts back without giving it the keyboard is not "coming back" (R261). Once, in about 40 starts, the first click of a test was not taken; it could not be repeated, also not in nine tries with the same steps.

### Playtest of Phase 1, 2026-12-25, done

- **What:** a whole game made with the release editor of `89bbe30` as a new developer would, played as an exported game from New Game to the credits. The report is [playtest-phase-1.md](playtest-phase-1.md). Only documents changed.
- **Result:** no crash, no lost work, six saves went on as they should. 28 new defects, R235 to R262: six S2, eleven S3, eleven S4. The S2 ones: renaming a level breaks its exits (R235), Save As with a plain name leaves the project
  (R236), five keys change the object under the mouse (R237), no pasting into scripts (R238), functions that refuse whole numbers (R239), Rename opening with an n (R240).
- **Decided without asking:** the steps the new rows are given to. R236, R237 and R240 are small and stand under 5-6, but would be better before Phase 1 is closed. R184 should perhaps be S2: it is the first thing a player of an exported game sees.
- **Checked:** nothing in the code changed, so no tests were run. `scripts/doc-check.ps1` passed.
- **Try by hand:** what is left for a person is a short list in the report: sound, a gamepad, a real mouse and touchpad, other screens, old projects, the demos to their ends, and Linux.
- **Not done:** no defect was fixed. The causes in the register were read, not tried.
- **Next chat should know:** closing Phase 1 is still next. The game, its notes, 50 screenshots and the exported games are outside the repository, in `Bristlebit Playtest` in Pichu's Documents. Screen control clicks faster than a hand, which is how R241 was found.

### 1-12 A separate game player, 2026-12-24, done

- **The parts,** one commit each: 1 what both programs use, in the `bristlebit` crate; 2 the player and how it is built; 3 Export; 4 the four demos exported and played, and the documents.
- **Part 1, done:** which level a game starts on is in `bristlebit/src/start_level.rs`, for the start screen, the editor and the player. `run_game` (`session.rs`) plays one in a window of its own.
  The kinds of picture are one list, `IMAGE_EXTENSIONS` (`renderer/texture.rs`): PNG, JPEG, BMP and GIF. The `image` crate is built with those four only, and a test compares the two.
- **Stopped working, on purpose:** pictures of other kinds (WebP, TGA, TIFF, QOI, ICO, HDR, EXR, DDS, PNM, farbfeld). The Files panel and Import Tileset never offered them, but a script or a tileset written by hand could
  name one, and it was drawn. It is magenta now, and the message says which kinds can be read.
- **Part 2, done:** `bristlebit-player`, with its messages for people who only play (`lib.rs`), `scripts/build.ps1` and `build.sh`, and two checks in `check.ps1` and `check.sh`: what the player depends on, and that a
  build of the workspace leaves it out. It is 15.4 MB against 23.7 MB, and as fast or a little faster; the numbers are in design.md. The editor is built in the same way, so a release takes minutes now.
- **Kept, although it costs space:** catching a crash. Rhai's `sort` needs it for a comparison that contradicts itself, or a mistake in a script would close the game.
- **Part 3, done:** Export looks for the player first, before it asks or writes anything (`find_player.rs`), and refuses one that is missing, is no player, or has another version, level format, save format or script API. In
  `target` it also says when the player is older than the editor. Files in the export folder that are not the project's are named and kept. The editor's program no longer plays an exported game: `standalone.rs` is gone.
- **Fixed on the way:** a project called `game 1.5` was exported as `game 1.exe`. And Export said SUCCESS for a game without a level, or with a damaged start level or `project.ron`. It says now that the game can't start.
- **Part 4, done:** all four demos were exported with the release editor, through the menu and the folder window, to a drive letter with nothing of Bristlebit on it, in a folder called `Games & café`. Each was started from `C:\`. Depths of Ember was
  played, saved, closed, started again and continued, and went on from the same place. Exported once more over that folder, it named the save and a file that was no longer in the project. Whole games are 8.3 MB smaller; Depths of Ember
  is 7.4 MB zipped and was 10.4. A game exported with the program from before this step still runs.
- **Decided without asking:**
  - The player ignores what is typed after its name. Before, `game.exe other.level` played that level.
  - A damaged `project.ron` stops an exported game, because it would start on another level with other rules. Play on the start screen still plays it, which is R234 now. A start level that is not there at all is still replaced by the first by name, in both.
  - The editor's program no longer looks for the marker, so a new `bristlebit.exe` put into an old exported game opens the editor.
  - The player is not started to ask its version. It has a stamp in its file, so a wrong program is never run.
  - A player that is older than the editor, or a debug one, is used, with a warning. One that does not fit is refused.
  - Saved games in the export folder are named with the other files that do not belong. Export says NOT complete when the game could not start.
  - `scripts/build.ps1` sets the time of the player to now, because Cargo leaves it alone when only the editor changed.
- **Checked:** 1321 tests passed, 0 failed, 1 ignored (1306 before the step), `check.ps1`, `check.sh` and three replays, on Windows. `cargo run` starts the editor with the same arguments as before. **Linux was not tested**, also not `build.sh`; that waits for the end of Phase 1.
- **Try by hand:** 38 to 42 of the list for Phase 1, under 1-17. The checklist has more, by "Step 1-12".
- **Next chat should know:** the next one closes Phase 1. A release takes about 10 minutes from nothing. After a change in the engine, build the player again (`-Dev` for `target/debug`), or Export warns. A download needs `themes` and
  `bristlebit/assets/fonts/CascadiaMono.ttf` beside the editor too (R170), which is in 7-5. In a folder window of Windows, Enter only goes into the folder: a script has to click Select Folder.

### 1-18 The start screen and New Project, 2026-12-24, done

- **The parts,** one commit each: 1 the files behind the screens; 2 the start screen and New Project; 3 the start of the program; 4 tutorials,
  pictures and documents.
- **Part 1, done:** `bristlebit-editor/src/editor/projects/`: the list of recent projects, the Documents folder, folder names, making and copying
  a project, which level opens, dates, and the picture of a project. The old start screen uses making and opening already. Basic Room is gone,
  and so is the page that asked for a level. Two new crates: `dirs` asks the system for Documents, and `chrono` knows the time zone.
- **Part 1, decided without asking:** the list is in its own file, `recent_projects.ron`, beside the editor's settings, because an open editor
  writes its settings back and would lose what another one added. A damaged list is put aside, not written over. Folders keep letters
  such as é. An empty folder counts as free.
- **Fixed:** R230, found here: a save that is not in the project's folder is looked for where the program was started, so two copies of a demo would
  go on with the same old game. Now a save there only counts if its level is in this project, or if it is newer than the project.

- **Part 2, done:** both pages (`bristlebit-editor/src/editor/start_screen/`), made of the kit. The old start screen, its drawing code, `helpers.rs` and `ui/widgets.rs`
  are deleted, and `check.ps1` checks the start screen like the rest of the editor. Play runs the saved game and comes back (`Launch::StartScreen`); the window's own
  button closes the program. The editor notes which level is open. Learn writes the tutorials as pages, as Script Functions does (`guides.rs`). Fixed: R80, R105, R154,
  R155, R156. Tests: `editor_start.rs`, `editor_new_project.rs`, and `common/start.rs` with a Documents folder of its own.
- **Part 2, in the kit:** `list_of`, a list whose rows the host draws. An area that scrolls followed a part of another area with the keyboard, or one that was
  only there in the frame before. Both have a test or are covered by one.
- **Part 2, decided without asking:**
  - A click marks a project, and a double click, Enter or Open opens it. After typing in Find, Enter goes to the list, and once more opens.
  - `Remove from list` is a button too, for people who only use the mouse. It is there for every project.
  - The date in the list is when a project was opened last, because the list is in that order. `saved` at the right is when a file in it changed.
  - The picture of a project shows where the player stands, or the middle of the level. If there is nothing to see on the start level, it is the first level with something.
  - The demos have a `preview.png`, taken in the running game: the floors of Depths of Ember only exist while it runs. It is not copied into a project. If a demo
    changes, take a new one: 640 by 360, without anything around it. In that of Ember Front the line of R184 is painted over.
  - Picking a folder inside `demos` does not open it, and says to use a copy.
  - Play never starts on another level than the one the game starts on. Opening does go on to the next level that can be read, and the editor says so.
  - One Enter in the name goes to Create and the next one creates, so that nobody makes a project by accident. Ctrl+Enter creates at once.
  - Between showing a folder and Create, another program may use it. Then Create shows the new name first and has to be pressed again.
  - What is typed on New Project stays when the page is left with Escape.
  - A tile of 16 x 16 also sets `one unit` to 16 pixels of art, so a picture as big as a tile covers one cell.
  - `made with` in picture 05 waits for 5-9, because projects do not record their version yet.

- **Part 3, done:** what the program does with its command line is one function (`asked_for` in `main.rs`). `--editor` without a file opens the start screen (R168), and
  `--editor` with a path that cannot be opened shows it too, with the reason (R155). A project opened by a path is put in the list of recent projects.
- **Part 3, decided without asking:** a demo that is opened by its path, as developers do, is not listed, because the start screen would refuse to open it.
  The first level of a project is called what the project is called, as before.

- **Part 4, done:** the first tutorial starts from an empty level and paints its floor and walls with Fill and Rect before Add Player. Its steps were done in the
  running editor. The other four, the checklist, design.md, docs/ui/README.md, CLAUDE.md and the roadmap say how it is now. The roadmap says under 1-12 and 7-5
  that `demos` and `docs/tutorials/img` have to be shipped beside the editor.
- **Different from the pictures in docs/ui:**
  - 05: no look, unsaved work, `made with`, updates and "Events in 10 minutes" (2-1, 5-9, 7-6, 3-7). `Remove from list` is a button. Four samples, because there are
    four demos. The hedgehog is a little bigger, so that each of its pixels is a whole number of the screen's.
  - 06: no "How it looks" (2-1), so "Name and place" is 2 and the preview is as high as the page. Copies of the demos in place of the templates (5-3). The preview of a
    demo is all of its game's screen. `View` in place of `Window`, as in Project Settings.
  - Both: messages stand above the bottom line. In a narrow window there are fewer columns.
- **Not done, on purpose:** most of the older tutorial pictures stay. In some the folder's name at the right of Files still has capitals, as in `CoinGrab`.
- **Checked:** 1297 tests passed, 0 failed, 1 ignored, and `check.ps1`, on Windows, in a build without debug information; three replays the same. Both screens were used in the
  running program at 1440 by 900, at 1280 by 768, at 3x and in a window of 760 by 520. **Linux was not tested**; that waits for the end of Phase 1.
- **Try by hand:** 29 to 37 of the list for Phase 1, under 1-17. The checklist has more, by "Step 1-18".
- **Next chat should know:** 1-12 is next, and its notes are under the table of Phase 1 in the roadmap. The editor needs `demos` and `docs/tutorials/img` beside it, and a game must not get them. `BRISTLEBIT_DOCUMENTS` names another
  Documents folder in a build for developers, to try New Project without filling your own. The two saves in the root of the repository name the folder
  as it was called before 1-0, so they cannot be continued any more (R185).

- **Accepted by Pichu on 2026-12-24,** with everything decided without asking. Three bugs were fixed after that, each with a test that failed first:
  - R231, from 1-19: an object without a picture was a black square in a running game, because a character is drawn with the black of an empty cell behind it and a space is
    only that. It is left out of the drawing now (`Sprite::is_blank`), until a script gives it a character, a picture, a clip or a colour behind it. Seen in the running game:
    beside the well on Emberfall's title, and in two corners of Twin Bridges, where the two commanders are; the director hides itself. With fog on, the fog hid them. On the Great War map
    one was under the cursor at the lower left, and the panel always covers the upper right. The nine recordings are unchanged.
  - R232: a folder inside a project leads to that project, and there is no "Make a project here" for it any more. New Project refuses a place in a project or in `demos`, when it is picked, when
    the page opens and at Create, and everything typed stays. A folder with projects in it cannot become one either, because that would put all of them inside it. Projects that
    are nested already still open (`projects/nesting.rs`).
  - R233: Learn and Script Functions open their page without `cmd`, as Show folder does. That one stopped at a comma in the path, which is fixed with it.
- **Decided without asking, in these fixes:** only a `project.ron` makes a folder count as a project here. One stray level in Documents must not block everything in it. A folder with levels in a
  project, such as `levels`, belongs to that project too, although by itself it could be opened.
- **Checked after the fixes:** 1306 tests passed, 0 failed, 1 ignored, and `check.ps1`, on Windows, in a build without debug information; three replays the same. **Linux was not tested**, as for all of 1-18.

### 1-19 Objects, and the player is one of them, 2026-12-24, done

- **The plan** was agreed with Pichu, in 8 parts with one commit each: 1 recordings; 2 level format 11, old levels, the game; 3 levels
  without a player; 4 objects in the editor; 5 Add Object and Add Player; 6 dragging; 7 the demos; 8 tutorials and documents.
- **Decided (Pichu):**
  - Triggers and animated tiles from the Palette are ground when the brush paints them. In old levels they become objects. `Make Object` in the
    right-click menu of a ground tile makes it an object with the same look and settings.
  - Add Player uses the collision layer `player` and adds that name to the level when it is missing. The engine never treats it in a special way.
    Converted players keep exactly what they had.
  - Names of objects are only for the editor for now.
  - A copy of a player loses the camera only if another object still has it. Cutting and pasting one changes nothing about it. If all 8
    players are taken, nobody drives the copy.
  - If a demo relies on old behaviour that is worse for the engine, the demo is fixed.
- **Part 1, done:** `bristlebit/tests/recordings.rs` plays the four demos back, about 26,000 ticks with fights, shots, turns, exits, menus,
  dialogue, saving and continuing, and compares the whole game after every tick (`tests/recorded/`). The levels, scripts and one saved
  game of each demo are frozen in `tests/fixtures/level_format_10`, whose README says how it was made and what to do when one fails.
- **Part 2, done:** level format 11 (design.md, "Levels"): ground, a list of objects in the order they are made, and spawns. No level holds a player of
  its own any more. `level/old.rs` reads formats 0 to 10 and is the only place that knows them. All nine recordings play the same, and so do
  fifteen other old levels, compared with the engine of before for 400 ticks each. Fixed: R190. Tests make a level with
  `LevelData::with_player`, because `empty` is empty now. The editor reads and writes the new file but still looks and works as before
  (`grid.rs` turns objects into its old tiles and back); part 4 replaces that.
- **Part 2, decided without asking:** `get_spawn_point("player")` is where the player's object stands, also in an old level that had no such spawn,
  where it was `[]`. At equal draw order the ground is drawn before objects; it went by the names of the picture files. Triggers and
  animated tiles that the brush painted are drawn one below the objects of their layer.
- **Part 3, done:** `bristlebit/tests/no_player.rs` plays levels without a player as F5 does, in real time and in turns: keys and mouse in
  `on_update`, menus, dialogue, the pause menu, a camera moved by a script, saving and loading, and going to a level with a player and back.
  Nothing had to change for it after part 2, and nothing is logged as a problem.
- **Part 4, done:** the editor has ground and objects apart (`grid.rs`: `tiles` and `objects`, by a number that lasts as long as the level is
  open; `commands.rs`: `Batch`, `Objects`, and `Steps` for both at once). The Hierarchy lists every object by its own name, and the
  Inspector shows the same fields for all of them, with name, size and draw order; the ground has a look, a body and a tag. The graph page
  belongs to an object. Copying, cutting and pasting take both along (`impl_state/area.rs`). `Make Object` is there. Gone: `Set Player
  Start`, P, `Player Starts Here`, and every line of code about the one player. Objects of an old level get the names the Hierarchy showed.
- **Part 4, decided without asking:** a click takes what is in front in the cell, whatever layer is in use, then spawns, then the ground of
  the layer in use. After Del nothing is selected, so that a second Del does not take the ground. Ticking Solid on an object without a
  collision layer puts it on "solid", as a wall is. An object that takes turns and looks like no palette entry stands under People.
  A right-click on the ground offers both what can be put there and what can be done with the tile. `played by` lists all 8 players.
- **Part 5, done:** Add Object and Add Player, in the Level menu and in the right-click menu of the ground (`impl_state/create.rs`,
  `tests/editor_create.rs`). The new object is selected and the keyboard is in its name. Fixed: R226, 32 collision layers could be typed and
  the engine knows 31.
- **Part 5, decided without asking:** a new object goes on the layer in use, like everything else that is put on the map. From the Level menu
  it goes in the selected cell, or in the middle of the view, or in the nearest free cell beside it. A plain new object has no picture.
  With all 8 players taken, Add Player makes nothing and says so.
- **Part 6, done:** with Select, an object or a spawn that is pressed and pulled goes along (`impl_state/map_drag.rs`). It is shown in the cell
  where it would land, in a red frame where it cannot. Pictures, clips and scripts from Files, and tiles from the Palette, are dropped on the
  map (`impl_state/asset_drop.rs`): `plan_drop` says what would happen, for the words beside the mouse and for the drop itself. Another
  script for an object that has one is a question. Tests: `tests/editor_dragging.rs`.
- **Part 6, decided without asking:** a file dropped on an object is for the object the user sees there, on whatever layer; a new one goes on the
  layer in use. A Palette tile is not dropped on an object, since that could mean its look or its settings. A picture replaces a clip, and
  the character stays for when the picture is missing. A script in Files still opens with one click, now when the button comes up. A
  second click on what is selected goes on to what is behind it when the button comes up, because the press may begin a drag.
- **Part 7, done:** all 11 demo levels are saved in format 11 by the editor, with names. The recorded input was then played in the frozen
  demos and in today's side by side. After every tick only what is listed here differs, also in the saved games from before:
  - The three title screens have no player. Their script is on an object called Title, and the lines that hid the player are gone.
  - Emberfall: the hero has the clip `hero_walk` and the draw order of Main as an object, where its script had to set both, so the map
    shows the hero. It is on the layer "player", which its three levels know now. Depths of Ember: the same layer.
  - Ember Front: the two commanders are called that. The blue one was a solid body in the corner of the board, only because the player
    always was one, and has none now. Neither has to hide itself, because an object without a picture is not drawn.
  - Ember Assault only has the new format.
- **Part 7, found on the way:** the game tints a picture with the object's colour, and the map in the editor did not show it. It does now, and
  the first picture an object gets makes its colour white, so a green @ does not become a green hero.
- **Part 8, done:** the tutorials add the player and their other objects by hand, with 11 new pictures from the running editor. The checklist,
  design.md, docs/ui/README.md and CLAUDE.md say how it is now. The shortcut list in the editor lost P in part 4, and no document has one. Found while taking the pictures and fixed: the
  name in the Inspector stood further left than the rows below it, and the window for collision layers still said "32 at most".
- **Different from the pictures in docs/ui** (its README has the same): the `name` row and `draw order` in the Inspector, the short Inspector of the
  ground, `Add Object` and `Add Player` in the Level menu, and the right-click menus.
- **Not done, on purpose:** the Inspector cannot move an object to another map layer; cutting and pasting it does. Scripts cannot ask for an
  object's name (Pichu's decision). The Hierarchy sorts by place, so an object can change its line when it is dragged.
- **Checked:** 1237 tests passed, 0 failed, 1 ignored, and `check.ps1`, on Windows, in a build without debug information; three replays the same. The levels
  of four tutorials were played in the program. **Linux was not tested** in any part of 1-19, nor for the fixes below; that waits for the end of Phase 1.
- **Try by hand:** 23 to 28 of the list for Phase 1, under 1-17. The checklist has more, by "Step 1-19".
- **Accepted by Pichu on 2026-12-24,** with everything decided without asking. Three bugs from a review of it were fixed after that:
  - R227: Del on a selected spawn left its cell selected, so a second Del erased the ground there. Nothing is selected now, as after an object.
  - R228: tiles and objects outside the level were lost when it was made bigger, so that they were inside, and that was undone. The undo cut the level to its old
    size; now it only puts back the size and what the change took away.
  - R229: Add Player gave the new player the camera when another object had it.
- **Tests that lost their name in 1-19,** fourteen, and what has the same in it now:
  - Same checks, about objects: `a_loose_image_dropped_on_a_tile_…` is `…_on_the_map_…_and_an_object`; `a_multi_region_tileset_…_paints_nothing` is `…_makes_no_object`;
    `dropping_a_clip_on_a_tile_…` is `…_on_the_map_…`; `a_tiles_turns_and_stats_…` is `an_objects_turns_and_stats_…`; `the_graph_tab_…_selected_tile` is `…_selected_object`;
    `an_object_is_duplicated_and_deleted_from_its_menu` is `a_tile_and_an_object_are_…_from_their_menus`; `layer_names_are_taken_apart_…` is `r226_layer_names_…`.
  - `the_entry_point_follows_entry_spawn_and_falls_back_to_player`: `a_level_is_entered_at_the_named_spawn_or_where_the_player_stands`.
  - `a_pre_v7_level_migrates_its_spawn_point_…`: `a_pre_v7_level_keeps_every_named_spawn`. `spawns_convert_to_the_v7_map_…`: `spawns_go_into_the_file_and_back_…`, and
    `player_is_the_name_of_where_the_player_starts` for a spawn that is called "player".
  - `r160_every_object_is_listed_in_its_group`: `r160_…_and_no_wall`, and `objects_of_an_old_level_get_the_names_the_hierarchy_showed` for the names.
  - `r210_a_tile_that_hits_nothing_…`: `r210_an_old_tile_that_hits_nothing_is_an_object_…`, and the tests in `hits_nothing.rs` for the running game.
  - `the_player_has_a_size_and_no_exit`: `a_player_and_any_other_object_have_the_same_fields`. That a player has no exit is not true any more, on purpose.
  - `a_v7_level_writes_spawns_and_no_legacy_fields`: nothing checked the second half. New: `a_level_is_written_without_the_fields_of_older_formats`.
- **Checked after the fixes:** 1242 tests passed, 0 failed, 1 ignored, and `check.ps1`, on Windows; three replays the same. The nine recordings pass and
  nothing in them has changed since part 1.
- **Next chat should know:** 1-18 is next, with its own notes under the table of Phase 1 in the roadmap. `LevelData::empty` really is empty; a test that needs a player uses `with_player`. A recording that fails means the
  engine changed: find out why before touching anything in `tests/fixtures/level_format_10`.

### 1-17 Every other screen, 2026-12-24, done

- **The parts,** one commit each: 1 pages with their own panels; 2 questions and text boxes; 3 Project Settings; 4 the tile and colour editor;
  5 tilesets; 6 clips; 7a Script; 7b Graph; 8 the old code deleted, tutorials and their pictures, checklist.
- **Decided (Pichu):**
  - No grid "what bumps into what" and no project-wide layers here: 3-2 gets them, before 0.8. Layers stay in the Level menu.
  - R79 and R177 are fixed in 7b. Undo and Redo on the Graph page only touch that graph. If the next step in the list is about something
    else, they change nothing and say so. The rebuild stays in 5-4.
  - The help beside a script comes from one lookup, from a function's name to its text, which 3-1 replaces. A function without a text shows
    its name only, never the text of another one.
  - Replace, search in all files, suggestions, go to and Fix are a new step, 5-12.
  - Renaming or deleting a picture that is in use, or renaming a tileset, asks first. The question lists the uses in levels, palette, clips and
    scripts, also in open files that are not saved, and says that a script can put a name together itself, so some may be missing.
  - The tile editor says that tiles already placed keep their old look, until 3-2.
  - Fields with nothing behind them are left out. Each is written under the step that adds it (roadmap, docs/ui/README.md).
  - Pichu saw Project Settings and the questions after part 3, with the three names of the turn orders, and said to go on (2026-12-24).
    After part 5 the rest may go to a fresh chat. Pichu accepted the three things part 5 decided without asking (2026-12-24).
  - How to work: commit and push after each part as `1-17 (n/8): ...` with all tests passing (7 is 7a and 7b). Every new page goes through `can_do`, and
    leaving it with Escape or a tab never loses work or saves by itself. Both are tested for each page: add it to `PAGES` in `editor_pages.rs`.
- **Part 1, done:** `pages.rs`. Every page has its own panels and layout, the bars, and one path for drawing and input (`draw_work_area`,
  `update_page`); only the graph still has the window to itself. The Script page has the Console and Files under the text. `can_do` lists every
  action. The menus' keys with Ctrl and F1 to F12 now work on every page. Save saves what the page shows; it saved the level.
  The insides of the old dialogs look as before, in the middle of their page.
- **Part 1, changed on the way:** Escape leaves the importer without a question, because nothing is lost: File > Import Tileset goes back to it.
  `[ Cancel ]` still asks. (Since part 5 it is Tilesets..., in the Edit menu now, and closing the tab asks.) Tools, Grid and Collision are grey away from the map. "?" from the menu shows on every page; it was
  only seen back on the map.
- **Part 2, done:** `editor/windows/` has every window: names, sizes, questions and Open Level. They look as in 19 and give back the
  mode they interrupted; a text box used to end on the map with the brush. New Level asks for the size too. What cannot be done is
  said in the window, which stays. Tag, Script and Exit (I, T, D) go to the field in the Inspector. Fixed: R216, and two found on the way: a
  window lost the keyboard while the mouse was over the map, and the press that opened one went on to the button under it.
- **Part 2, still different from 19:** the names of files with changes are longer, `Emberfall (town)`, because two levels can have one name. No `start as`
  and `music` in New Level (5-3, 2-8). A field starts with all of it selected, as everywhere in the kit; the old boxes added to the end.
- **Part 3, done:** Project Settings has the boxes Game, Screen and Turns, with a list of them at the left (`impl_render/project_settings.rs`).
  Everything is typed or picked in place. `typing` (`Typed`) remembers which field of a page is typed in, so Ctrl+S, F5, another page and
  closing the window take that text along; Escape gives it up. A number outside its limits is moved inside them.
- **Part 3, still different from 14:** only what exists has a box or a row; docs/ui/README.md says when the others come. The list has an X, because it is a
  panel like any other. The rows about turns are grey in real time. `[ Save ]` and `[ Close ]` are gone, as in the picture: Ctrl+S and Esc. The view
  says "black edges on some screens" when it does not fit them all. The three turn orders have names in words: Equal, Energy, Cost.
- **Part 4, done:** the tile and colour editor is a page (`impl_render/tile_page.rs`, `tile_inspector.rs`), about the tile picked in the Palette. A
  character is picked or simply typed. A colour is offered, mixed, typed as code or numbers, or taken from what the project has already.
  Sprite and clip are picked from lists, `[ + Group ]` is new, and so is `[Copy]`. `[Delete]` asks nothing: undo brings the tile back, and
  nothing is saved until the user saves. The page says that tiles already placed keep their old look.
- **Part 4, still different from 13:** no `terrain`, `layer` and count of uses (3-2). Extra: "no colour" at the end of both rows, a choice of what the own
  colour is for, and the character ` at the end. The sprite stands on the tile's own colour and not on grass. The buttons of the Palette stay at
  the bottom, as on the map.
- **Part 5, done:** the tilesets are a page (`tileset_page.rs`, `tileset_inspector.rs`), and each open one is a document (`tileset_doc.rs`) with
  its own undo and a tab. Every tileset of the project can be opened again: with Edit > Tilesets, which is new, or a double click in
  Files. A click names a picture and a drag picks several cells. Renaming or deleting one that is used asks, and lists the uses (`uses.rs`).
  F5 plays unsaved tilesets too. Fixed: R213. The kit's `sheet` takes cells of any shape, margins and gaps.
- **Part 5, decided without asking, and accepted by Pichu since:** saving a tileset does not fill the palette any more. `[ Add to palette ]` adds one picture and `[ Add all
  to palette ]` all, and they save the tileset first. A picture the grid does not reach any more stops the saving; it was left out without a word.
  Only a tileset without a file can be given a name, because a rename would take the picture from every tile.
- **Part 5, still different from 11:** no "When placed" (3-2) and no autotiles (5-5). Extra: `Tilesets...` in the Edit menu, `[ Take the name away ]`
  beside the Del key, `[ Add all to palette ]`, and the name of a new tileset. A green frame is around every picture with a name.
- **Checked after part 5:** 1108 tests passed and 1 ignored, and `check.ps1`, on Windows. Linux passed at ee77f9f (1108 tests, 1 ignored, Rust 1.97).
  Each new page was looked at on the screen at 1440 by 900, beside its picture. Not looked at since: the question before a rename, whose long
  lines go on in the next line now (tested). Still to do at the end of the step: replay three times.
- **Decided (Pichu):** `Import Tileset...` stays in the File menu. `Tilesets...` and `Animation Clips...` are in the Edit menu, though 09 has no
  `Tilesets...` and shows the clips under File (2026-12-24, after part 6; both were in File before).
- **Part 6, done:** the clips are a page (`clip_page.rs`, `clip_inspector.rs`), and the old dialog with all that only it used is gone. A list with Find that
  scrolls (R203), a tab for each tileset, the frames under the sheet, and the preview in the Inspector. A clip that has a file keeps its name. With
  frames in it, another tileset's tab changes nothing and says why. A frame whose picture is gone stays, marked as missing. Of pictures that
  overlap a click takes the smallest; `[ + ]` lists all of them by name, so the bigger one can be added too. A tileset with unsaved changes is named
  on the page. The keys are the field's while one is typed in; after a click on a button, Space still plays.
- **Part 6, still different from 12:** no ASCII clips, `On frame` and `Used by` (5-11), and no `Back and forth` (an idea). The name has no brackets once
  there is a file. Extra: a green frame around every picture that can be clicked, a grey one around the frame that plays, and an X on each panel.
  The number between `[ - ]` and `[ + ]` stands at the left, as in every field.
- **Part 6, decided without asking, and accepted by Pichu since (2026-12-24):** what `[ + ]` does, because the picture does not say. Animation Clips shows the first clip of the project
  and no empty one. A clip that does not loop stops at its end, and Play begins again. Pause stops at the frame that shows.
- **Part 6, added after it (Pichu asked for it):** right-click a clip in the list > Duplicate. It opens a new clip that is not saved, like the other one as
  it is on the screen, with a free name (`walk_2`) that has the keyboard. The other one and its file stay as they are. This is how a clip is copied:
  before part 6 a new name typed over a saved one did that. A right click on the list also works while something is typed; that is entered first.
- **Found, and fixed right after part 6 (Pichu asked for it):** R223, undo after the first save of a tileset brought back its old name, and the next save
  made a second tileset. Its test is in `editor_tilesets.rs`.
- **Checked, on Windows:** 1135 tests passed and 1 ignored, `check.ps1`, and the replay test three times, with Duplicate and the menu in it. Linux passed at 1f247a1 (1132 tests,
  1 ignored, Rust 1.97). Duplicate and the move of `Animation Clips...` came after that and were not tested on Linux.
- **Part 7a, done:** the scripts are a page (`script_page.rs`, drawn by `impl_render/script_page.rs` and `script_lists.rs`). A tab for each open script, with its
  own cursor, scroll position and undo; right click or middle click closes one, and asks if it has changes. The search has a strip and counts. The functions
  with their lines come from the text itself (`script_code.rs`), so they stay while there is a mistake. Files is only at the left, by folder. What is wrong stands
  under its line and in the Console, until it is put right. The Inspector has the help about the word the cursor is on (`script_help.rs`). Fixed: R77.
- **Part 7a, still different from 07:** no Replace, All files, Ctrl+Space, F12, Fix and `[ Insert ]` (5-12), Watch (5-10), Events and Data (their steps). In the help no kinds of
  the inputs, `Example` and `Also` (3-1): the reference has none. The Console says only "Checked as you type." The game does not go on with an older version on F5, as the picture says.
  Only mistakes that Rhai finds while reading are shown, so not a wrong function name (5-12). Extra: X on each panel, a block as the cursor, dots at the end of a line that
  goes on, `Esc: back to map` in the status bar, and `project` as the folder of scripts that are in none.
- **Part 7a, decided without asking:** the Script tab also opens with no script open, because the list to open one from is on that page. After the last tab is closed the page stays too. What was looked for
  stays when another script is shown. The script reference got the inputs of the State functions, and seven sentences that name what they are about, because the help shows them.
  A layout of this page saved before 7a is not used: it had only Console and Files, at the bottom.
- **Checked after part 7a, on Windows:** 1153 tests passed and 1 ignored, and `check.ps1`. Looked at 1440 by 900 beside its picture.
- **Part 7b, done:** the node graph is a page (`graph_page.rs`, `graph_layout.rs`, `graph_nodes.rs`, drawn by `impl_render/graph_page.rs` and `graph_lists.rs`), with
  the bars, the panels and the size of the rest. It belongs to one tile in one level (`GraphAt`). A click only selects a node; its value is typed in the Inspector and
  starts with what it has. Wires are dragged, or clicked at both ends as before. A click in the list Nodes, a right click or Space adds a node.
  Undo and Redo take only steps that changed this graph and nothing else; for any other they change nothing and say so, the step that made the graph included.
  When the tile or its graph is gone, the page goes to the map and says why, also in the Console. Save, F5, another page and closing the window all keep a node
  that is being dragged and a value that is being typed. Escape keeps the node where it was dragged to, and gives up the value (Pichu, after the step was closed; it entered it first). Fixed: R79 and R177.
- **Old graphs:** no node had to move. A node in the file has its place in cells, as before. A cell is 10 by 24 units on the page now, and a new node always fits where the old one was: narrower
  than 20 cells, and never higher. `a_node_fits_where_the_old_one_was` checks it for every kind. The view starts at the upper left node, which can be left of nothing.
- **Part 7b, still different from 03:** no parts that fold, `As events`, `As script`, outputs and help (5-4), Watch (5-10), counts like `3 ev` (3-5) and no small map (5-4, decided by Pichu). The nodes are
  the 65 there are, with their names and groups, and show their value inputs, because values come by wires until 5-4. So each port has a small square to take hold of, and wires that carry a value are blue.
  Extra: X on each panel, the filters of the Console, and what is wrong with a wire in the strip at the top.
- **Part 7b, decided without asking:** signs of Math and Compare are picked from a list, so a wrong one cannot be typed. A number that is no number changes nothing; it became 0. `T` tidies, as in the picture; it was `F`.
  The Hierarchy goes to the graph of what is clicked, and makes none. From another page the Graph tab leads back to the graph that was shown last. The wheel with Shift moves the view sideways.
- **Checked after part 7b, on Windows:** 1176 tests passed and 1 ignored, and `check.ps1`. The page is tested at all sizes of the interface (1x, 1.5x, 2x, 3x, 4x). Looked at 1440 by 900 beside its picture.
- **Part 8, done:** the old drawing code is gone: rows in letters, boxes with drawn edges (`draw_nine_slice` and all under it) and what measured in cells for the graph. The
  picture that follows a dragged file is made of the kit too, so only the start screen has the old look (1-18). A theme file may still have edges, and loads as before.
  `check.ps1` allows the size of a letter in three files of the editor now, not nine. The tutorials and the checklist speak of the pages. 19 pictures in the tutorials are new (R193),
  taken on copies of the projects; the two of the New Project screens wait for 1-18. Found fixed already: R97 (tested now) and R107 (all of it was rebuilt).
- **Part 8, decided without asking:** the tutorial for the tactics game says `player 2` where it said `player 1`: the Inspector counts from 1 and scripts from 0.
- **Found, not fixed:** R224 and R225. `LevelGrid::clear_all` is used by nothing.
- **"Done when", gone through on 2026-12-24 after part 8:** 03, 07, 11, 12, 13, 14 and 19, each looked at again at 1440 by 900 beside its picture. Those of parts 2 to 6 are as they were.
  Each matches but for the differences listed above. Only the start screen is drawn the old way, in letters on a grid (`start_screen/`, and `draw_menu_item` in `ui/widgets.rs`, which only it uses).
  The map itself is drawn in cells of the game, and that stays (`ui/canvas.rs`). Taken again after Escape was changed: every pixel the same.
- **Checked, on Windows:** 1167 tests passed, 0 failed, 1 ignored (12 fewer than 7b, which only tested deleted functions, and 3 new); `check.ps1`; replay three times; no clippy warnings that were not there at 0a751ab.
- **Linux** passed at 0a751ab (1135 tests, 1 ignored, Rust 1.97), which is part 6. Nothing after it was tested there: not 7a, 7b and 8. It is tested again when Phase 1 is done, not after each step (Pichu).
- **Not done:** nothing of 1-17.
- **Decided afterwards (Pichu):** Escape gives up a value typed in the graph; `T` stays the key for Tidy; edges from the picture of a theme come back later (the ideas in the roadmap).
  New step 1-19, the player as a normal object, comes before 1-18. Its text in the roadmap is a draft made from the code.
- **Try by hand at the end of Phase 1,** one list for all its steps so far. 1 to 10 are 1-17, the rest the steps before it. The checklist has the same with more detail, by step number:
  1. Pages: go from page to page with the tabs, the menus and Escape, with something half typed on each. Nothing is lost and nothing is saved by itself. Move a panel
     on one page: the others stay as they are, also after a restart.
  2. Windows: New Level with a size, a name that is taken, Rename, Save As, Open Level. Close the editor with a changed level, script, clip, tileset, palette and settings.
  3. Project Settings: every field. A view that does not fill every screen says so. F5 with settings that are not saved.
  4. Tile: a new tile with a character, two colours, a sprite, a clip and a group. Copy, Delete, Ctrl+Z.
  5. Tilesets: import a sheet of your own with a margin or a gap, name one cell and a block of several, save, add to the palette, paint. Rename a picture that is used.
  6. Clips: make one from that sheet, save, duplicate, add it to the palette and paint with it; F5 with a clip that is not saved; more frames than fit in a row;
     take the name of a used picture away and look at the clip.
  7. Script: three scripts open, each with its own cursor, place and undo. Close one with changes. Type a mistake: the functions at the left stay. The help on `get_path`, on a function
     of your own and on a word in a comment. Find something far down. Scripts of a folder that is folded.
  8. Graph: make a counter (On Update, Get Variable + 1, Set Variable, Draw HUD) and play it. Drag a node and press Ctrl+S, F5 or Escape with the button down. Type a value and press Escape: the old one stays. Paint a tile, come back and
     press Ctrl+Z: it says why nothing happens. Take the object out of the file with another program and press Ctrl+S. An older graph of yours, if there is one.
  9. All of it once at 3x in Editor Settings, and once in a small window.
  10. Drag a clip and a picture from Files to the map and to the palette: what follows the mouse is readable and never over the place to drop it.
  11. Main screen (1-16): the menus by mouse and by Alt, arrows and Enter. Tabs of several levels. Hide a layer and lock another. Every tool; ten rectangles quickly on a screen faster than
      60 Hz. The right-click menus. Find and fold in the Hierarchy and the Palette. The filters of the Console.
  12. Panels (1-13): drag each to every side and let one float. Double-click a title, then click the name at the edge. Escape during a drag. The layout is the same after a restart; Ctrl+0.
  13. Inspector (1-11): every field by mouse, then with F2, Tab, arrows, Space, Enter and Escape. Type a tag and click another tile. Untick all of the player's "hits", F5, walk through a
      wall, and take it back (R210). Leave the editor alone: Task Manager shows no graphics use. `cargo run --example ui_kit`: F1, F2, F3, also with a gamepad.
  14. Lost work (1-2, 1-15): two levels and two scripts changed, then Save All. The window's X, Close Project and Export with changes, also during F5. A script changed here and in another program.
      A new project with a name in use, and a project whose levels are in subfolders.
  15. While F5 runs (1-9, 1-10): change a script, once with a mistake; change `scripts/common.rhai` in the roguelike. Restart a level that is not saved.
  16. Emberfall: from New Game. Escape in a shop closes only the menu. A battle's backdrop covers the whole view. Save and Continue, also your old save.
  17. Roguelike: from New Game. Aim a fireball with the arrows and with the mouse near the bottom, cancel one with Backspace, choose a bonus at a new level. Save right after a monster hits
      you, and Continue, also your old save.
  18. Shooter: move, fire, die, press R, and play the boss. Ember Front: two people at one keyboard, then the Great War map against the computer, with keys and with the mouse.
  19. Screen (1-8, 1-21): resize the window during a game, F11 twice, and back to the editor from a full-screen preview. The game is always as big as fits. On a 1080p, 1440p or 4K screen F11 leaves no bars, and on others they have the background colour. During F5, F3 shows the real frame rate.
  20. Graphs (1-4, 1-10): a score, a dice roll, and two objects that add to one global (2 a step). Close the level and open it again: the graph is still there.
  21. Export (1-3, 1-9): a demo, and a project with levels in a subfolder. Play it, save, close it, Continue. The game has the plain icon; the editor has the hedgehog on the taskbar, the title
      bar and the file (1-1).
  22. Shrink a level past its spawn points, then Ctrl+Z (1-3).
  23. Objects (1-19): a new level is empty. Add Player with the Level menu and with a right click, Add Object, type names. Drag them, copy, cut, paste and delete them on painted
      ground, with Ctrl+Z each time: the ground stays as it is. Escape during a drag. Drag one onto another object, and out of the level.
  24. Drag a picture, a clip and a script from Files, and a tile from the Palette: onto the ground, and onto an object. A second script asks first.
  25. Make Object on a painted wall and on a painted trigger, and Ctrl+Z.
  26. A level without a player: F5 with a script that reads keys in `on_update`, one that opens a menu, and one that moves the camera. The title screens of the demos.
  27. An old level of yours (Projects/front): it looks and plays as before, and has names. Your old saves of Emberfall and Depths of Ember name a folder that was renamed in 1-0, so Continue does not find them (R185).
  28. The first tutorial from start to end, as somebody who has never seen the editor.
  29. Start screen (1-18): your old projects are in the list, and still in `Projects`. Open one with one click, change to another level, close the project: it opens there again.
  30. Find, the arrows with the mouse resting on the list, Del, Play and Quit, Show folder, and the three lines under Learn.
  31. New Project: an empty one, one with a name that is used, `CON`, `Café`, `!!!`, and one in another folder. It goes in your real Documents, also with OneDrive.
  32. A copy of each demo: it has your name for it, plays, and Continue finds only its own saves.
  33. Rename a project's folder, then put it back. Break a level in Notepad and look at the start screen, Open and Play.
  34. Open a folder with photos in it: it asks, and Cancel changes nothing.
  35. Both screens at 2x and at 3x, and in a window as small as it gets.
  36. No black squares (R231): Emberfall's title beside the well, and the corners of both Ember Front maps with Fog off, which is a choice on its title screen.
  37. Open a folder on `scripts` of one of your projects: it offers that project. New Project with a place inside a project, and inside `demos`: it says why not (R232).
  38. Exported games (1-12): `powershell -ExecutionPolicy Bypass -File scripts/build.ps1`, start `target/release/bristlebit.exe`, and export Depths of Ember to a USB stick or another drive. Play it there, save and quit,
      close it, start it again and Continue. If you can, on a computer that never had Bristlebit.
  39. Export one of your own games, then rename a level and export to the same place again: the Console names the old level, and it is still there.
  40. Rename `bristlebit-player.exe` and choose Export Game: it says what is missing and how to build it, and asks for no folder. Name it back.
  41. Take the levels out of an exported game, and cut one short in Notepad in another: would you understand the message if you had only downloaded the game?
  42. A game you exported before today still plays.
  43. A real mouse and a touchpad (1-20): short taps on list boxes, buttons and the map (R241); the wheel one notch at a time over a list and over the map (R242).
  44. Dictation (Windows+H) into a name and into a script: every letter arrives (R246).
  45. Sound, which nobody has heard yet: music and effects in the demos, in F5 and in an exported game.
  46. A gamepad in a game: walk, and go through its menus.
  47. A larger screen: 4x in Editor Settings, and a game with F11 (with 19).
  48. All the tutorials from start to end, not only the first (28). Their pictures of the map still show it at its own size.
  49. Linux, after 1-21: the tests, `scripts/check.sh`, `scripts/build.sh`, the editor, and an exported game.
  50. A maximised window (1-21): walk in Emberfall and in a game of your own. Nothing shimmers, and menus and text are sharp. Then the same with **Whole numbers only** in Project Settings. Which do you like better?
  51. A release (1-21), started with a double click: the editor and an exported game open one window each. The log files: `%APPDATA%\Bristlebit\editor.log`, and `problems.log` beside a game that had a problem.
  52. Characters (1-21): a game of yours with coloured ground, on the map and in F5. No grey box, also while something moves.
  - **Also asked for by 1-20,** and in the list already: old projects and saves (16, 17, 27, 29), the demos to their ends and Ember Front with two people (16 to 18).
  - **Marks (2026-12-25):** what the playtest did of the first 42, with the results, is a table in [playtest-phase-1.md](playtest-phase-1.md). Not touched at all: 8, 10, 20, 25, 27, 28, 33 to 35, 37, 40 and 42. No number is ticked off completely.
- **Old tests that needed more than another key or row:** in part 5 the importer's tests are `editor_tilesets.rs` now, r196 and r205 for tilesets
  among them, and two that said names off the grid are dropped say the opposite. In part 4 `r95_the_color_pickers_…` and `r65_…` (the new page), and
  `editing_a_palette_item_…` (there is no Save & Close). In part 3 the first of `editor_project.rs`, written again for the fields. In part 2 `typing_into_the_save_as_…`, `backspace_removes_…`, `enter_commits_…` (the
  selection), `r132_…` (two fields for the size), `r202_…` (the window stays). In part 1 `r196_an_import_with_names_…` (Escape, as above); two that open the tile editor run one
  more frame; `script_editor_click_past_…` goes to the Script page first.
- **Next chat should know:** the tests build faster without debug information and with `rust-lld`, in a target folder of their own (`CARGO_PROFILE_DEV_DEBUG=0`,
  `RUSTFLAGS=-Clinker=rust-lld`): all of them in under a minute after a change. A test must never choose Import Tileset, Export or Script Functions in a menu: they open a window of the system and
  the test waits for ever.

### 1-16 The main screen, 2026-12-24, done

- **The eight parts,** one commit each: 1 the kit serves every panel; 2 title bar, menus, page tabs, status bar; 3 level
  tabs, tool strip, layer list, map; 4 Hierarchy and Palette with groups; 5 Files and Console; 6 shortcuts, right-click
  menus, Editor Settings; 7 the old code deleted; 8 tutorials and checklist. Then the fixes below, in a commit of their own.
- **Decided (Pichu):**
  - The shortcuts of picture 18. One table holds every map key, and the key handling, menus, status bar and "?" page read it.
  - An optional `group` for each tile in the palette file, written only when it is set. Finding a tile's palette entry is a
    guess (`same_paint`) and stays in one function, until 3-2 makes it a real link.
  - Files keeps folders, as cards, with one to go up and the folder's name in view.
  - Editor Settings starts as the "Look" box of picture 18, with theme and size. 5-11 adds the rest to it.
  - Hidden and locked layers are the editor's only: saving, F5 and export still have them.
  - Old tests change only in the key or row they use. Any that need more are listed here.
  - The differences from the pictures below are accepted. H stays as it is: the Hierarchy, and turning the piece over while pasting.
  - Duplicate has Ctrl+D and stands between Paste and Delete. It never uses the cell under the mouse.
- **Part 1, done:** `KitState::zone` gives each panel its own mouse and Tab key, so that parts under a floating panel stay
  dark. `kit_panel_at` is the one answer to "whose is this press". **Fixed on the way:** R218, the press that closed an open
  list over the map went on to paint when the mouse moved. 994 tests passed and 1 ignored.
- **Part 2, done:** title bar, menus, page tabs and status bar on the kit, also over the Script screen. `shortcuts.rs` is the
  one table of keys. `run_action` (impl_state/actions.rs) does what a menu, tab or key
  asks for, in the step after the frame. Alt opens the menus. File > Open Level (Ctrl+O) is new. Fixed: R99 (Script
  Functions opens the reference, which is built into the program) and R215.
- **Part 2, still different from 01:** letters 3% narrower, as in 1-11. The Graph screen has its own top lines until 1-17. Save
  messages show where the project's name is.
- **Part 3, done:** level tabs (`map_strips.rs`; right-click or middle-click closes one, and only that level is asked about),
  the tool strip with Erase and one size for the brush and the eraser, the layer list, and grid, frames and names over the tiles
  (`map_marks.rs`). `layers.rs` says whether a layer may be changed; every tool, key, drop and the Inspector ask it. Saving, F5
  and export are tested with hidden and locked layers. `names.rs` is the one guess of a tile's palette entry. Fixed: R214.
- **Part 3, decided without asking:** other layers are not dimmed any more, because the pictures show them bright; hide or
  lock them instead. The right button now erases for as long as it is held, at every size. No ASCII/Sprites switch until 2-1.
- **Still different from 10:** the map keeps the game's own letters and cell size until 2-1. Select comes first on the strip, Exits and Spawns are
  two groups, and the Palette has its List and Pictures line, all as in 01.
- **Part 4, done:** the Hierarchy lists every object (`hierarchy.rs`; the rule is `TileRecord::is_static`, as in the game), and
  the Palette has groups, List and Pictures. Both use the kit's new `tree`. `group` is an optional field of the palette file, typed in
  the tile editor and written only when set. The RPG and tactics palettes have groups, and the RPG one has the Elder and the Shopkeeper.
  The arrow keys belong to a list until the mouse is over the map again. 10,000 objects: 6 ms for a step and a frame.
  Fixed: R160, and R219, found on the way: a black line between two rows of tiles while scrolling.
- **Part 4, still different from 01:** exits are called after the file they lead to, `inn` and not `Inn`, because the name of a level is only in
  its own file. The player is a character on the map, not a picture: the RPG's script gives it its sprite.
- **Part 5, done:** Files shows cards (`bottom.rs`), folders first, with one to go up and `rpg / scripts` at the right of its tab. What the
  preview said stands beside the mouse. The Console has Problems, Log, All and Clear, shows whole messages, scrolls back, and stays there
  when more comes (the kit's `log`). It keeps 1000 messages. The bottom is 176 high; a saved layout keeps its own height until
  Ctrl+0. Every panel is made of the kit now. Fixed: R161, R202 (New Folder), and R100 (grid over the tiles, a scroll bar in Files).
- **Part 5, still different from 01 and 07:** folders, palette and settings are cards too, and Clear is extra.
- **Part 6, done:** the keys of picture 18. B, R, L, F, E and Q pick a tool, and L and F draw nothing by themselves any more. S, U, O and F3
  do nothing; Save, Undo and Redo need Ctrl; Ctrl+G is the Graph. Right-click menus are the kit's (`context.rs`), also on the map with
  Select: on an object, a spawn or the ground. With a drawing tool the right button erases, as before. Closing a menu keeps the tool that was in use.
  Edit > Editor Settings is a page with the "Look" box at its place in picture 18 (`settings_page.rs`); the Theme menu is gone.
  Fixed: R81 and R83, which were for 5-6.
- **Still not in the menus of 09,** until their steps. File: New Event, Import Sound, Back Up Project. Edit: History, Find Anything, Find In
  Files. Level: Level Settings, Add Exit, Add Area, Backgrounds (Rename, Resize and Collision Layers stay there until 2-8). View: Watch, Events,
  Move ranges, Sprites and ASCII. Tools: Autotile, Test Online, Check Project. Help: all but Script Functions and Shortcuts. Right-click: Edit
  Events, Save As Enemy, Add Object, Rename, Show In Folder, Where Is It Used.
- **Part 6, still different from 18:** the swatches
  have no blue, because the theme has none, and the sizes have 1.5x.
- **Part 7, done:** what was left of the old drawing and clicking for these panels is gone, and comments that spoke of it are rewritten.
  The old look is left only in the dialogs, the script editor's inside, the node graph (1-17) and the start screen (1-18).
- **Part 8, done:** tutorials, theming guide and checklist have the new keys and menu names; the checklist has "Step 1-16" lines in
  sections 4 to 9. The tutorials' pictures of the editor wait for 1-17 (R193). Fixed on the way: Enter pressed together with the last
  letters in Open Level opened the wrong level.
- **Fixed after Pichu's review,** each with a test that failed first (`editor_selection.rs`):
  - R220: with Select, Del erased what was under the mouse when the player, the ground or nothing was selected. Now it changes nothing and says
    why. While copying or pasting an area it does not erase either; only drawing tools do.
  - R221: Edit > Delete on the Script page deleted a spawn nobody saw. `can_do` is the one rule for grey lines. Copy, Cut, Paste, Duplicate,
    Delete and the whole Level menu need the map. Undo and Redo were wrong too in Editor Settings, where they changed the level behind it.
  - R222: a copied spawn was called `gate Copy` every time and could stand in a wall or outside the level. Now it is `gate 2`, `gate 3`, in the
    nearest cell without a wall, an object, an exit or another spawn, and it is selected. An object in the last corner can be copied now too.
- **Checked:** 1066 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings. On Windows, by screenshot at
  1440 by 900, on copies: beside pictures 01, 09, 10, 18 and 30, and Ctrl+D twice. An idle editor uses about 1.5% of one processor core.
  Linux passed at 9eca37c (1057 tests, Rust 1.97). **The fixes after it were not tested there.**
- **Try by hand:** the "Step 1-16" lines of the checklist, sections 4 to 9.
- **Not done:** Tools and View are not grey on the Script page. Choosing a tool there goes to the map, as before; it changes nothing in the level.
- **1-17 should know:**
  - What a menu, tab, button or key asks for goes through `ToolbarAction` and `run_action`. Add new ones there, in `shortcuts.rs`, and in `can_do`
    if they need the map. A page that gets the menus is without the map unless `is_on_map` names its mode.
  - Panels answer while they are drawn, and what was asked for is done one step later. In a test, that is one frame after the click.
  - Still drawn the old way: the dialogs and text boxes, the inside of the script editor, and the whole Graph screen, which has no menus yet.
  - The Palette's `[ + Tile ]` and `[ Edit ]` wait for the new tile editor. R193, R203, R213 and R216 are for 1-17, and the
    tutorials' pictures are taken again there.
- **Old tests that needed more than another key or row:** in `panel/tests.rs` five numbers, because the bars are 20 units
  lower now (68 and 862, as in the picture); `the_theme_menu_lists_one_entry_per_available_theme`, because the line between two groups is no
  entry of its own any more; `r88_…`, because the status bar shows whole cells. `click_menu_item` runs one more frame. Part 3: none. Part 4: only
  `r95_every_palette_rows_…`, which looks for letters the kit wrote, because the old drawing of characters is gone. Part 5:
  `the_file_browser_lists_thumbnails_and_previews_…`, because the preview is help beside the mouse now; `r72_the_file_browser_wheel_…` runs one
  more frame; and the bottom's height in one layout test (176). Part 6:
  the test of the Theme menu is one of Editor Settings now (every theme, every size); the four that read a right-click menu ask
  `context_menu()` for it, and those that then delete something run one more frame.

### R210 A collider that hits nothing, 2026-12-24, done

- **Changed:** "hits" in the Inspector has "Everything" as its own row. Unticking the last layer shows "nothing", and such
  an object goes through walls and objects. Level format 10, save format 4, `API_VERSION` 11 with two new calls.
- **Decided (Pichu):** the type `CollisionMask`, `Everything` or `Only` a list. Old script calls stay as they were.
- **Decided without asking:** files say `"everything"`, `"nothing"` or a list, so that a misspelt word is an error.
  With "Everything" on, every layer has its tick, and unticking it keeps those ticks as a list. The calls are named
  `set_collider_hits_nothing(id)` and `collider_hits_nothing(id)`. The demo levels were saved again in format 10.
- **Checked:** 992 tests passed and 1 ignored; replay three times; `check.ps1`. On Windows, on a copy of the shooter: the
  list in all three states, saving, and F5, where the player walked through a wall. **Linux was not tested.**
- **Try by hand:** untick every layer in the player's "hits", press F5 and walk through a wall. Go back, press Ctrl+Z
  until it says "everything", and see that the wall stops the player again.
- **Not done:** nothing. Found and left: R215 for 1-16, R216 for 1-17, R217 for 2-5. R214 is confirmed, for 1-16.
- **Next chat should know:** 1-16 is next, with R160, R161, R202, R214 and R215. The map must ask "is the button still down"
  and never `left_just_released` (R195). `inspector.rs` is at 715 of 750 lines; new rows go beside `inspector/layers.rs`.
  `raycast`, `get_path` and `is_solid_at` ask for layers and not for "hits".

### Review fixes before 1-16, 2026-12-24, done

- **Fixed:** six findings from a review of 1-15, and the rest of R195. All had a failing test first.
  - R206: a change made in the middle of a brush stroke went into the undo list before the stroke, so Undo took
    things back in the wrong order. `LevelDoc::record` now ends the stroke first.
  - R195: the map and the node graph no longer ask "was the button just let go", but "is it still down".
  - R207: a `project.palette.ron` that cannot be read is no longer written over without asking.
  - R208: Find in a script crashed on letters such as a capital I with a dot. Only A to Z match their small letters now.
  - R209: painting over a tile that differs only in colour changes it.
  - R211: importing a tileset again keeps regions that are more than one cell big, cut off at the edge of the sheet.
  - R212: Backspace and Delete that change nothing are no undo step, also with an empty selection.
- **Also decided:** a question that opens in the middle of a rectangle, copy or cut drops it. Otherwise answering
  the question would finish it. Deleting a graph node while dragging it is undone in the right order too.
- **Checked:** 984 tests passed and 1 ignored; `check.ps1`; no new clippy warnings. The editor was not run by hand.
  **Linux was not tested.**
- **Try by hand:** on a screen faster than 60 Hz, draw ten rectangles quickly with the Rectangle tool; all are filled.
- **Not done:** R210, unticking the last layer in "hits". It has the entry above.
- **Next chat should know:** R213 and R214 were found on the way and are in the defects. 1-16 is next.

### 1-15 Documents, 2026-12-23, done

- **Changed:** levels, scripts, clips, tilesets, the palette and the project settings each have their own undo, save and
  unsaved mark. Several levels, scripts and clips stay open at once, and going from one to another asks nothing. A `*` in
  the Files panel shows what is not saved, and File > Save All saves it. Undoing back to the saved state clears the mark.
- **Decided (Pichu):** several files open at once; Undo is for whatever was clicked in last; project settings are saved
  with Ctrl+S and not at every change; F5 plays all unsaved work as it is on the screen, without saving it.
- **Also decided:** when the palette has nothing left to undo, Undo goes on with the map, because clicking the map first
  would paint on it. S on the map saves only the level. New Level no longer saves the open level, so it asks nothing.
  A file another program changed is read again if there are no changes here, and asked about if there are.
- **Fixed:** R90, and six found on the way: R196 (closing lost clip and import changes), R197 (palette changes marked the
  level), R198 (collision layers had no undo), R199 (deleting an open file), R200 (a clip or import took another's name),
  R201 (clicking a graph node was a change). R196 to R200 were run against the old code first, and all failed there.
- **Found in the close-out, fixed:** R204 (Save As with the level's own name wrote over another program's changes) and
  R205 (importing a different picture with a tileset's name replaced that tileset's own). Both had a failing test first.
- **Removed:** the old yes/no box. Deleting is a question like the others, as in picture 19.
- **Checked:** 973 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings. Six parts broken on
  purpose, one at a time: each makes a test fail (two needed a better test first). On Windows, by screenshot, on copies:
  stars, menu, all four questions, settings, clips, and F5 with an unsaved script and an unsaved cell size.
  File > Export Game was only tested up to its question. **Linux was not tested.**
- **Try by hand** (also in the checklist, sections 5 and 6, "Step 1-15"):
  1. Change two levels and two scripts, going to and fro in Files. Undo in each. Then Save All.
  2. Press [+New] in the Palette, paint, and press Ctrl+Z three times.
  3. Change a script here and in another program, then save here.
  4. Change a script and the settings, save neither, and press F5.
- **Not done:** nothing. Found and left: R202 (New Folder does nothing) for 1-16, R203 (only six clips listed) for 1-17.
- **Next chat should know:** 1-16 is next. Its level tabs are `EditorState::level.iter()`, in the order they were opened;
  `Open::close` exists, but closing one tab still needs a question of its own. Note a change to a level with
  `level.record` or `level.change`; never set a flag. Files are
  handled only in `documents/` (`saving.rs`, `naming.rs`).

### 1-13 The panel system, 2026-12-23, done

- **Changed:** panels have fixed places: two on the left, two on the right, and tabs at the bottom. Drag one by its
  title or tab and boxes show where it can land; it is always in front afterwards (R158). A double click shrinks it to
  the edge. Sizes, places and what is closed are there again after a restart (R159). Everything around the panels has
  the new look, text is cut at a panel's edge (R162), and Ctrl+0 or View > Reset Layout puts all back.
- **Removed:** Stats (R98) and the script panel. View > Scripter goes back to the open script, full screen.
- **Decided (Pichu):** a panel let go away from every box floats there. No Save Layout: the layout saves itself.
- **Also decided:** the layout belongs to the user and not to the project (`editor_prefs.ron`). It is in the pictures'
  units, so it fits every interface scale. A key or View line first brings a panel behind another tab forward, and
  closes it the next time. F4 is the Palette, and B still works, until 1-16 settles the shortcuts.
- **Found on the way:** a press on an empty part of a panel, moved over the map, painted on it (fixed). Some drops did
  nothing on a 74 Hz screen: the engine loses "just let go" in frames without a step. Fixed for panels; the map's
  rectangle, copy and cut, and the graph, still rely on it: R195, for 1-16.
- **Checked:** 939 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings (86 before and
  after). Seven parts broken on purpose, one at a time: each makes a test fail. On Windows, by screenshot, on a copy of the RPG:
  drag, drop, float, shrink, right-click menu, restart, reset, scales 1.5, 2 and 3, F5. An idle editor uses at most 3% of one
  processor core. **Linux was not tested.**
- **Differences from the pictures** (01, 29, 30; at scale 1.5 titles, gaps and strips are on the same pixels):
  1. The letters are 3% narrower, as in 1-11.
  2. The insides of Hierarchy, Palette, Files and Console, and the bars at the top and bottom, are the old ones until
     1-16. The bars are 20 units higher at the usual scale, so panels start lower there.
  3. The bottom is 240 high and not 176: the old Files rows are higher, and only two would fit. Set it to 176 in 1-16
     (`Sizes::default`, `panel/arrange.rs`).
  4. All boxes are shown, also "above" and "as a tab"; 30 shows one per side. The panel under them is faded, so that
     the words can be read. The bottom box is in the middle of the map.
  5. The dragged panel is not see-through. The panel's own place stays, empty, until it is dropped.
  6. The right-click menu has the old look and no line between its parts. Lines that would do nothing are left out.
  7. Not there yet: Watch (5-10), the top tabs and the layer list (1-16).
- **Try by hand** (also in the checklist, section 9, "Step 1-13"):
  1. Drag every panel to the left, the right and the bottom, and let one go over the map.
  2. Double-click a title, then click the name at the edge.
  3. Change the layout, close the editor and open it again. Then Ctrl+0.
  4. Press Escape while dragging a panel.
- **Not done:** nothing. R193's tutorial pictures now differ more (Palette on the left); they wait for 1-17.
- **Next chat should know:** 1-15 is next. Never ask `left_just_released` in the editor: ask whether the button is
  still down (R195). Layouts are kept by page, only "map" so far: a new page adds its own name in
  `theme_loader.rs`. What a panel draws goes in `impl_render/contents.rs`, which already cuts it off.

### 1-11 The UI kit and the Inspector, 2026-12-23, done

- **Changed:** `bristlebit::kit` has every part that 1-13 to 1-18 need, and the test page `cargo run --example
  ui_kit` shows them all. The Inspector is made of it: everything is changed where it stands, by mouse or keyboard,
  with no boxes over the map. An idle editor draws nothing. The editor and games now use the whole window; before,
  a strip narrower than one letter could stay black at the edge.
- **Decided:** the plan changed first (`3ef2399`): the editor's new look moved from Phase 5 to Phase 1. Speed stays 120 and
  not the picture's 1.2, because scripts and tutorials use that number.
- **Checked:** 909 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings. The kit page
  differs from picture 04 in 1.26% of its pixels, mostly because two controls are in use there. An untouched editor
  drew 0 frames in 11 seconds, with a tile selected and without. The kit adds 145 KB to a finished program. On Windows, by screenshot: the Inspector, its lists and
  colour box, scale 1.5 and 3, menus, Palette, graph, script, F5 and start screen; and two boxes ticked and
  undone with the keyboard alone. **Linux was not tested**, and no real gamepad: only the kit's part of it has a test.
- **Differences from the pictures** (01 and 10, the Inspector):
  1. Pictures 01 and 10 are drawn in another font than 04. The editor uses 04's, Cascadia Mono, which is 3% narrower.
  2. The two pictures disagree: 01 leaves out colour, layer, hits and Turns, and has a wider gap at the top. All
     fields are shown, as in 10, with 01's two previews and gap.
  3. No feature yet: moves, Events and + Page (3-5, 3-6), team (4-1), "changed from 3" with its Undo (3-2). The node
     graph has a part of its own where Events will come, and "played by" is there because it exists today.
  4. Size is only on the player, because tiles have none. "No colour" is a crossed box, not black.
  5. Glyph and sprite are in brackets, as in 10. Stats are in alphabetical order, all in brackets, since all can be
     edited. A long Inspector gets a scroll bar, because the old bars above it leave less room.
  6. Everything around the Inspector is still the old editor (1-13, 1-16).
- **Found in the close-out, fixed:** the line around the part with the keyboard ran through its last letter.
- **Try by hand** (also in the checklist, section 6, "Step 1-11"):
  1. Press Q, click a tile, and change every field once with the mouse. U takes each change back in one step.
  2. The same without a mouse: F2, then Tab, arrows, Space, Enter and Escape.
  3. Type a tag, then click another tile without pressing Enter: only the first tile gets it.
  4. Open a list or the colour box over the map and click in it: the map under it does not change.
  5. Leave the editor alone, and see in Task Manager that it uses no graphics.
  6. `cargo run --example ui_kit`: F1 beside `docs/ui/04-ui-kit.png`, then F2 and F3, also with a gamepad.
- **Not done:** nothing. Left: R193 (tutorial pictures, for 1-17) and R194 (two old comments in demo scripts).
- **Next chat should know:** 1-13 is next. One kit unit is one pixel of the pictures; measures are in `kit/style.rs`. The
  kit answers while drawing, so the editor takes the answers in the next step (`inspector_edit.rs`). Anything
  new that moves by itself must be in `is_moving`, or it stands still on screen until the mouse moves.

### 1-10 The script API settled, 2026-12-23, done

- **Changed:** script calls are carried out in the order they were made (R149). An error stops one object, not all
  that share its script (R137). Scripts share files with `import`; the RPG and the roguelike do. Values a save
  cannot hold are refused (R179), `sleep()` and `timestamp()` are errors (R180), and a pausing scene's timers run
  (R181). Graphs have Add to Global and Add to Persist (R178). R94 was closed: the generators it names are gone.
- **Decided (Pichu):** keys keep working everywhere (R182). Each player's keys and mouse go along with their orders;
  an object a player controls sees only that player's, and everything else sees everyone's. `API_VERSION` 10,
  save format 3, level format 9.
- **Also decided:** a script that never ends still stops for every object, or a hundred of them would freeze the
  game. Tiles and views keep their own order, apart from the rest, because generated floors set thousands.
- **Found on the way:** the RPG's walking and the graph's key nodes read keys in `on_update`, which R182 had missed.
- **Checked:** 889 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings, and 11 fewer in the
  simulation. `script_contract.rs` holds most of the new tests; `player_slots.rs` compares two computers whose scripts
  read keys. Breaking any one of nine parts makes a test fail (one needed a better test first). Pichu's two old saves
  opened and played on for 300 ticks, automatically. **Great War is about 3% slower:** 1.04 ms a tick, from 1.01,
  measured three times against the old code; the roguelike and the shooter's stress test are unchanged.
  On Windows, by screenshot, on copies: all four demos start, the RPG walks and opens its menu, and the running
  roguelike took over an edited shared file and refused a broken one. Not tried by hand: the graph nodes in the editor,
  an export, and Continue in the program itself. **Linux was not tested.**
- **Try by hand** (also in the checklist, sections 10 and 13, "Step 1-10"):
  1. Play the RPG and the roguelike from New Game.
  2. Change `scripts/common.rhai` while the roguelike runs from F5, once with a mistake in it.
  3. Two objects with a graph that adds to one global: it climbs by 2 a step.
  4. Continue your old roguelike and RPG games.
- **Not done:** nothing. Found and left: R190 (a newer level gives an unclear error), for 7-1; R191 (`print()` goes
  nowhere useful) and R192 (the script editor does not notice a missing import), both for 5-6.
- **Next chat should know:** 1-11 is next. A new call that changes the world is a new `Write` (`scripting/writes.rs`), and
  `on_input` then refuses it by itself. bristlebit, bristlebit-sim and bristlebit-editor must ask for the same `rhai`
  features. `TickInput`'s keys count only in `read_players` and `tick`; `tick_with` takes them from the orders.
  Orders now exist in every tick, so ask `PlayerOrders::is_idle` whether a player did something.

### 1-9 One play session, 2026-12-23, done

- **Changed:** F5, a level file and an exported game all run on one object, `PlaySession`. The simulation opens
  no files at all: levels, scripts and saves go through its `LevelSource` (R141). `check.ps1`, `check.sh` and
  `clippy.toml` now refuse any file access in that crate, with no exceptions.
- **Decided (Pichu):** saves go in the project's folder, and older ones are still found where the program was
  started (R187). Exported games do not watch their scripts. F5 plays unsaved edits also after a restart or on
  the way back into the level (R186). `API_VERSION` stays 9; the level and save formats are unchanged.
- **Found on the way, fixed:** the Console got the script log of only the last level of a preview (R188), and a
  mistake in a changed script was reported twice a second (R189).
- **Checked:** 864 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings, and 20 fewer
  kinds of them. `play_session.rs` plays one game as a preview, a level file and an export, and compares
  everything a save holds. Breaking any one of ten parts makes a test fail.
  On Windows, by screenshot: Continue on copies of Pichu's two old saves, a new RPG save in its project's
  folder, F5 with an unsaved tile through a restart and a load, back to the editor, the shooter laid out as an
  export, and Ember Front's first screens. File > Export Game itself was not clicked. Speed was not measured,
  and **Linux was not tested.**
- **Try by hand** (also in the checklist, section 13, "Step 1-9"):
  1. Change a level without saving, press F5, and restart it or walk out and back in.
  2. Edit a script while the game runs from F5, once with a mistake in it.
  3. Continue your old roguelike and RPG games, then save again.
  4. Export a demo, play it, save, close it and Continue.
- **Not done:** nothing. Found and left: R185 (moving a game's folder breaks its saves), for 7-2.
- **Next chat should know:** 1-10 is next. `LevelData::load` and `save` need the prelude or
  `bristlebit::files::OnDisk`. A test that runs scripts must call `set_level_source`. After Shift+F5 (play from
  the cursor), a restart begins at the cursor again. 1-12 can use `PlaySession` and `standalone.rs` as they are.

### 1-8 Fixed view size, 2026-12-23, done

- **Changed:** a project says how much of the game a player sees (`view` in `project.ron`, "View size" in
  Project Settings). It is drawn the largest whole number of times that fits, with a black border. The game's
  camera moves once a tick inside `SimState`, so scripts read the same camera and view in every window.
- **Decided (Pichu):** 640×360 for new projects and the four demos; a project without the setting has 640×384,
  as its window had. Camera calls in `on_input` move only that player's screen, while they go on, and
  `get_camera_x/y` are exact: `API_VERSION` 9. Saves hold the camera's place and stay format 2. F11 fills the
  screen in games; the option in a menu is still 2-7.
- **Found on the way, fixed:** a big sprite vanished when its top-left corner left the view, and the mouse could
  name the cell beside the one it was on. In Ember Front, a map that scrolled pulled the cursor along with it.
- **Checked:** 852 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings. Breaking any
  one of six parts makes a test fail. 640×360 fills 720p, 1080p, 1440p and 4K exactly by calculation; the screen
  here is 1440 by 900. Ember Front on two computers now compares the camera too, also on the map that scrolls.
  On Windows, by screenshot: all four demos, three window sizes, F11, an F5 preview left from full screen,
  Continue on copies of Pichu's two old saves, and a project without the setting. Speed was not measured, and
  **Linux was not tested.**
- **Try by hand** (also in the checklist, sections 2, 6 and 13, "Step 1-8"):
  1. Resize the window during a game, press F11 twice, and go back to the editor from a full-screen preview.
  2. Ember Front on the Great War map, with keys and with the mouse; end a turn and watch the other side.
  3. Aim a fireball with the mouse in the roguelike, near the bottom of the map.
  4. If you have a 1080p, 1440p or 4K screen: F11 there should leave no border.
- **Not done:** nothing. Found and left: R184 (the engine's log lines cover the bottom of a game), for 7-2.
  Tutorial pictures of play still show the old, slightly taller view; only the settings picture was retaken.
- **Next chat should know:** 1-9 is next. `TickInput` has no window or camera any more; tests call
  `set_view_size`, and give the mouse's place in the world as `MouseSnapshot::world`. 360 pixels are 22 and a
  half text rows: scripts count 22, and a panel at the bottom needs one row extra.

### 1-7 Player slots, 2026-12-23, done

- **Changed:** a player is a number, the same on every computer (R142). Menus and dialogue belong to a
  player (R147). `Simulation::read_players` turns this computer's keys into `PlayerOrders` and changes
  nothing in the game; `tick_with` carries out everyone's. `tick` does both, for play at one computer.
- **Decided (Pichu):** a level's `on_input` can only submit commands, use its own player's menus and
  change this screen. Other calls do nothing and log a warning once: `API_VERSION` 8. Save format 2,
  with older saves still opening. A key tapped during an animation is no longer saved. `team` waits
  for 4-1. The camera is left out of the comparison until 1-8.
- **Also changed:** the roguelike's player script was rewritten too, not only the shooter's.
- **Found on the way, fixed:** keys tapped while the other player's piece slid were kept for your turn.
- **Checked:** 844 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings.
  `player_slots.rs` plays a small game and eight turns of Ember Front as two computers that pass only
  orders, and compares the whole game after every tick. Breaking any one of six parts makes a test
  fail. Speed is unchanged (Great War 1.2 ms a tick). On Windows, by screenshot: the shooter, the
  roguelike's menus, Ember Front's first screen, Continue on copies of Pichu's two old saves, and the
  shooter tutorial's script, whose picture is new. **Linux was not tested.**
- **Try by hand** (also in the checklist, section 13, "Step 1-7"). The first two were only tested
  automatically:
  1. In the roguelike, aim a fireball with the arrows, then with the mouse, and cancel one with Backspace.
  2. Gain a level in the roguelike and choose a bonus.
  3. In the shooter, move, fire, die and press R.
  4. Play a few turns of Ember Front with two people at one keyboard.
- **Not done:** nothing. Found and left: R182 (keys read outside `on_input`), for 1-10, and R183 (Escape
  pauses one computer only), for 6-1.
- **Next chat should know:** 1-8 is next. Scripts still read the camera and window size, and a dialogue
  box is paged by the window's width, so two window sizes can still differ there. What is left for
  online play is in `design.md`, "Online play". `on_input` runs before the tick, not inside it.

### 1-6 One tick, one clock, 2026-12-23, done

- **Changed:** one function, `Simulation::tick`, has the whole order of a step, and both time modes run
  it 60 times a second. Timers in turn-based games no longer follow the frame rate (R125). Saves are
  written at the end of the tick, so saving in a turn does not give it back (R128). The wait for an
  animation is counted in ticks and saved (R148). An attached object slides beside its parent (R169).
- **Decided (Pichu):** an animation holds up only its own actor's turn; `on_update`, timers and menus go
  on. Nothing waits in real time. Saves hold the waits, still save format 1. `animate_move` takes the
  numbers `set_position` does. `API_VERSION` stays 7.
- **Found on the way, fixed:** a slow frame could run a level again after it was left, a save made in
  `on_start` had no turn order, and F3 always said 60 in real-time games.
- **Checked:** 833 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy warnings.
  Breaking any one of seven parts makes a test fail. Speed is unchanged (Great War's slow steps 8.4 ms,
  8.7 before). On Windows at 74 Hz a 5-second timer took 4.99 s in both modes. By screenshot: all four
  demos, save and Continue in the roguelike, a computer match, and F5. **Linux was not tested.**
- **Try by hand:** the checklist, section 13, the four "Step 1-6" lines.
- **Not done:** nothing. Found and left: R181 (timers in a pausing scene never fire), for 1-10.
- **Next chat should know:** 1-7 is next. Turn-based games run slower than before on a screen faster
  than 60 Hz; that is the fix. `GameState::advance_frame` is for looks only, and `update` is one tick.
  The camera still moves at the screen's speed and scripts can read it, until 1-8.

### 1-5 One SimState, 2026-12-23, done

- **Changed:** the whole running game is one struct, `SimState`, and a save is that struct. Saves now
  keep the random stream, clock, timers, camera and what it follows (R126) and node graphs (R127).
  They have a version number: older saves open, newer ones are refused by name (R139).
- **Decided (Pichu):** timers and camera settings are saved. A save keeps its own copy of each node
  graph, so correcting a graph does not reach old saves; script files are read again. Old saves open.
- **Also decided:** a script stopped by an error stays stopped after a load unless its text changed.
  `on_load` sees the real time and turn number. `API_VERSION` stays 7.
- **Checked:** 822 tests passed and 1 ignored; replay three times; `check.ps1`. The roguelike (4 save
  points) and Ember Front (2) match a game never saved for 500 ticks. Breaking any one of nine saved
  values makes a test fail. On Windows, by screenshot: a graph, clock, dice and zoom go on after a
  load, a newer save is refused, and the roguelike's Continue works. Copies of Pichu's two old saves
  open. **Linux was not tested.**
- **Try by hand:** the checklist, section 13, the three "Step 1-5" lines.
- **Not done:** nothing. Found on the way and left: R179 (three rare kinds of value become text in a
  save) and **R180 (S2: a script can freeze the program with `sleep()`)**, both for 1-10.
- **Next chat should know:** 1-6 is next. `Engine` no longer has a world: `sim.rs` borrows it through
  `GameState::world_mut` for physics, which 1-6 moves into the simulation. Saving in the middle of a
  step still loses the rest of it (R128). A new value that affects the game goes in `state.rs`.
