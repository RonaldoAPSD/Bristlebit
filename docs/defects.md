# Bristlebit open defects

Only open bugs live here. When one is fixed, add a test named after it, delete
its row, and name the number in the commit message. The next free
number is **R218**. Rows R123 to R142 come from the December 2026 review
of `842701f`. R166 and R167 were found and fixed in step 1-2; R169 and R170 were found in step 1-3. R171 to
R176 were found and fixed in step 1-4, and R177 and R178 were found there. R179 to R182 were found in steps 1-5 to 1-7 and fixed in 1-10. R183 was found in step 1-7, and R184 in step 1-8.
R185 was found in step 1-9, where R186 to R189 were found and fixed. Step 1-10 fixed
the last rows of Phase 1's own table, and R94 no longer applied: the demo generators are gone. R190 to R192 were found there, and R193 and R194 in step 1-11. R195 was found in 1-13. R196 to R201, R204 and R205 were found and fixed in step 1-15, and R202 and R203 were found there. R206 to R212 come from a review of 1-15 on 2026-12-24. They were fixed the same day, with R195, and R213 to R217 were found there. R121 and
R122 are older, fixed defects from Phase 9.6; they and the rest of the history are in the
[archived plan](archive/bristlebit-master-plan.md), section 3.

**Confirm before fixing.** The review was done at `842701f`, before Phase 9.6 changed the
code. Phase 9.6's engine changes were read on 2026-12-23, and none looks like a fix for a
defect listed here. That was reading, not testing, so still check that each defect happens
in today's code before fixing it. File and line numbers may have moved too.

**S1** loses work or crashes · **S2** wrong behaviour a player notices ·
**S3** rarer, or a gap in the contract · **S4** cosmetic or internal

## Scripts and formats

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R190 | S3 | A level from a newer Bristlebit with something this one does not know, such as a new graph node, fails with a long parser message ("Unexpected variant named...") and not with "saved by a newer engine". The version is only looked at after the whole file has been read; saves read it first | `level.rs`, `LevelData::from_ron` | 7-1 |
| R217 | S3 | `get_path` does not know the level's edges: a wall from top to bottom is walked around on the outside. A script that follows the path leaves the map (seen in the R210 test) | `scripting/api_spatial.rs`, `get_path_diag` | 2-5 |
| R191 | S4 | Rhai's own `print()` and `debug()` in a script write to the program's output, which nobody sees, and not to the Console. `ctx.log` is the one that works | `scripting/engine.rs`, `ScriptEngine::new` | 5-6 |
| R192 | S4 | The script editor does not mark an `import` of a file that is missing or broken. It only shows when the level is played | `impl_state/mod.rs`, `check_script_syntax` | 5-6 |
| R194 | S4 | Two demo scripts still say that scripts cannot share code, which `import` made untrue in 1-10. The shotgun pellet still keeps its own copy of the bullet's collision rules because of it | `demos/rpg/scripts/npc.rhai:11`, `demos/shooter/scripts/pellet.rhai:4` | 5-6 |

## Repository

| # | Sev | Problem | Step |
| --- | --- | --- | --- |
| R150 | S4 | CI cannot pass on Linux: `ci.yml` does not install the ALSA, D-Bus and udev packages the build needs. Automatic runs are off meanwhile, because a GitHub billing lock stops every job. The test that compared Windows paths was fixed in 1-1 | 1-14 |
| R47 | S4 | Unused helpers in `bristlebit/tests/common/mod.rs` | 7-7 |
| R91 | S4 | About 66 lookup-only `HashMap` uses lack the annotation clippy wants | 7-7 |

## Drawing and input

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R46 | S4 | Smooth scrolling assumes 8 by 16 cells | `engine/window.rs` | 2-2 |
| R49 | S4 | Two parts of the renderer disagree on whether a glyph is 8×8 or 8×16 | `font/bitmap.rs`, `backend.rs` | 2-1 |
| R184 | S4 | The engine's own last log lines, such as "3 script(s) compiled, 0 failed", are drawn over the bottom rows of every game and never go away, in exported games too | `play/render.rs`, `draw_recent_log` | 7-2 |
| R82 | S4 | No padding between glyphs in the font texture; matters once glyphs rotate | `font/atlas.rs` | 2-3 |

## Editor

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R77 | S3 | Find, Select All, and multi-line undo or paste can leave the cursor off-screen | `input/script_editor.rs` | 5-6 |
| R99 | S3 | View > API Docs opens a file that does not exist, and says nothing | `impl_state/mod.rs` | 5-6 |
| R75 | S4 | A new glyph re-uploads the whole font texture (partly fixed) | `renderer/text.rs` | 5-6 |
| R78 | S4 | No Page Up, Page Down or drag-select in the script editor | `input/script_editor.rs` | 5-6 |
| R79 | S4 | The node graph ignores the editor's UI scale | `graph_ui.rs` | 5-4 |
| R177 | S3 | Ctrl+Z and Ctrl+Y do nothing in the node graph editor; its edits can only be undone after leaving it | `input/graph.rs`, `update_graph_mode` | 5-4 |
| R80 | S4 | The start screen ignores the theme and UI scale | `start_screen/` | 1-18 |
| R105 | S4 | Start screen: text overruns its box, and a resting mouse blocks the arrow keys | `start_screen/` | 1-18 |
| R154 | S3 | Projects go in `Projects/` under the folder the program was started from, not the user's Documents | `start_screen/logic.rs`, `default_projects_dir` | 1-18 |
| R155 | S3 | When a project cannot be made or opened, the start screen comes back with no message | `bristlebit-app/src/main.rs`, `run_start_screen` | 1-18 |
| R156 | S3 | Fast typing in the project name loses capitals and swaps letters; the field polls keys instead of reading typed text | `start_screen/logic.rs`, `NewName`, `NewFolder` | 1-18 |
| R160 | S3 | The Hierarchy lists only the player and spawns, and stops at the panel's height | `ui/panels/dock.rs`, `draw_hierarchy` | 1-16 |
| R161 | S4 | The Console cannot scroll back and cuts long messages | `ui/panels/dock.rs`, `draw_console` | 1-16 |
| R170 | S3 | The editor looks for `themes/` in the folder it was started from, so opened from anywhere else its panels are solid magenta | `theme_loader.rs`, `Theme::load("themes/…")` | 5-11 |
| R81 | S4 | Menus can open partly off-screen | `ui/menu.rs`, `ui/panels/chrome.rs` | 5-6 |
| R83 | S4 | The context menu stores its position in cells, not pixels | `ui/panels/chrome.rs` | 5-6 |
| R168 | S3 | `bristlebit --editor` with no file opens an unnamed level that saves to `level.level` in the current folder. Since 1-15 it asks before it replaces a file that is there. The help text says it opens the start screen | `bristlebit-app/src/main.rs`; `EditorState::new` | 1-18 |
| R97 | S4 | Shortcut help: the closing hint covers a heading | `ui/panels/modals.rs` | 5-6 |
| R100 | S4 | The grid is hidden under tiles, and the Files panel gives no hint that it scrolls | `impl_render/mod.rs` | 5-6 |
| R107 | S4 | Small layout faults in the palette, title bar, Add Node menu and context menus | `ui/` | 5-6 |
| R202 | S3 | Right-click > New Folder in the Files panel does nothing, and says nothing | `input/context_menu.rs`, `NewFolder` | 1-16 |
| R203 | S3 | The clip editor lists six clips at most and does not scroll, so the others cannot be opened | `ui/panels/clip_editor_panel.rs`, `max_rows` | 1-17 |
| R213 | S4 | Importing a sheet again keeps only one of two regions that start in the same cell, such as a tree and its trunk. The importer cannot make those, only a tileset file edited by hand has them (read in the code) | `importer.rs`, `names` | 1-17 |
| R214 | S3 | A click on the map that goes down and up within one step, as a tap on a touchpad can, paints nothing: painting only asks whether the button is still down (confirmed 2026-12-24) | `input/canvas.rs` | 1-16 |
| R215 | S3 | Escape while drawing a rectangle drops it, but the button is still down, so moving the mouse goes on to paint single tiles (confirmed 2026-12-24) | `input/shortcuts.rs`, Escape: `ignore_drag` is not set | 1-16 |
| R216 | S4 | Saving over a `project.palette.ron` that cannot be read asks "That name is taken ... it was not made here", which is not what is wrong. "Take theirs" then only says that it cannot be read | `questions.rs`, `ChangedOutside`; `DiskCopy::unread` | 1-17 |
| R193 | S4 | Three tutorial pictures show the Inspector from before 1-11, and `rpg/01_project_settings.png` the settings from before 1-15. The words are up to date. They wait until the whole editor has its new look, so they are taken once | `docs/tutorials/img/`: `first/06_inspector.png`, `rpg/05_inspector_script.png`, `tactics/04_red_commander.png` | 1-17 |

## Exported games

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R185 | S2 | A save holds the full path of its level, scripts and pictures. When the game's folder is moved or renamed, Continue no longer works: "its level can't be loaded" | `level_path` and `World::scripts` in `SimState`; the paths come from `resolve_exit_path` | 7-2 |

## Online play

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R183 | S3 | Escape opens the pause scene directly, on the computer where it is pressed. In a match on two computers only that one would pause. It has to become an order, like menu keys | `simulation/scenes.rs`, `request_pause`; `play.rs`, `update` | 6-1 |
