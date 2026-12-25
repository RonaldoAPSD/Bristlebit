# Bristlebit open defects

Only open bugs live here. When one is fixed, add a test named after it, delete
its row, and name the number in the commit message. The next free
number is **R263**. Rows R123 to R142 come from the December 2026 review
of `842701f`. R166 and R167 were found and fixed in step 1-2; R169 and R170 were found in step 1-3. R171 to
R176 were found and fixed in step 1-4, and R177 and R178 were found there. R179 to R182 were found in steps 1-5 to 1-7 and fixed in 1-10. R183 was found in step 1-7, and R184 in step 1-8.
R185 was found in step 1-9, where R186 to R189 were found and fixed. Step 1-10 fixed
the last rows of Phase 1's own table, and R94 no longer applied: the demo generators are gone. R190 to R192 were found there, and R193 and R194 in step 1-11. R195 was found in 1-13. R196 to R201, R204 and R205 were found and fixed in step 1-15, and R202 and R203 were found there. R206 to R212 come from a review of 1-15 on 2026-12-24. They were fixed the same day, with R195, and R213 to R217 were found there. R218 to R222 were found and fixed in step 1-16. R77, R79, R97, R177, R193, R203, R213, R216 and R223 were fixed in step 1-17. R107, small layout faults in the palette, title bar, Add Node menu and context menus, no longer applied there: all four were rebuilt. R224 and R225 were found there. R190 was fixed in 1-19, where R226 was found and fixed, and R227 to R229 in a review of it the same day. R80, R105, R154 to R156 and R168 were fixed in 1-18, where R230 was found and fixed. R231 came from 1-19 and was found there, R232 and R233 in its review, and all three were fixed before 1-18 was closed. R235 to R262 come from the playtest at the end of Phase 1 (2026-12-25, `89bbe30`), in which a whole game was made
with the release editor. [playtest-phase-1.md](playtest-phase-1.md) has the steps and what to expect; F-numbers are its own. Causes were read and not tried. R121 and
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
| R75 | S4 | A new glyph re-uploads the whole font texture (partly fixed) | `renderer/text.rs` | 5-6 |
| R78 | S4 | No Page Up, Page Down or drag-select in the script editor | `input/script_editor.rs` | 5-6 |
| R224 | S4 | While a window or a question is open, no tool is lit on the strip above the map | `impl_render/map_strips.rs`, `draw_map_strips` | 5-6 |
| R225 | S4 | A Sequence node with fewer outputs keeps the wires of those that are gone. They are not drawn and do nothing, and come back when it gets more | `graph_page.rs`, `set_node_value`; `sim/graph/mod.rs` | 5-4 |
| R170 | S3 | The editor looks for `themes/` in the folder it was started from, so opened from anywhere else its panels are solid magenta. The theme names its font as `bristlebit/assets/fonts/CascadiaMono.ttf` from there too: without that file the letters are the blocky ones, although the font is in the program | `theme_loader.rs`, `Theme::load("themes/…")` | 5-11 |
| R234 | S3 | Play on the start screen plays a project whose `project.ron` is damaged, from the first level by name and with the default rules, although the page says that the file cannot be read. An exported game refuses (`exported_level`) | `start_screen/actions.rs`, `play` | 5-6 |

## Exported games

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R185 | S2 | A save holds the full path of its level, scripts and pictures. When the game's folder is moved or renamed, Continue no longer works: "its level can't be loaded" | `level_path` and `World::scripts` in `SimState`; the paths come from `resolve_exit_path` | 7-2 |

## Online play

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R183 | S3 | Escape opens the pause scene directly, on the computer where it is pressed. In a match on two computers only that one would pause. It has to become an order, like menu keys | `simulation/scenes.rs`, `request_pause`; `play.rs`, `update` | 6-1 |

## From the Phase 1 playtest

Each was done at least twice, the second time after a new start of the editor in a new project, unless it says otherwise.

| # | Sev | Problem | Steps | Where (likely) | Step |
| --- | --- | --- | --- | --- | --- |
| R235 | S2 | Renaming a level breaks every exit that leads to it, without a word. A renamed picture does ask (F25) | Level A has an object with Exit to B. Open B, Level > Rename. The file is renamed at once, and A still says `b.level` | `documents/naming.rs`, `rename_level` | 5-11 |
| R236 | S2 | Save As takes a plain name as a path: the level is written into the folder the program was started from, with no `.level`, and the tab then belongs to that file. The top line says "Saved" (F49; seen once, and clear in the code) | File > Save As, type `tres`, Enter. New Level asks for a plain name in the same kind of window | `documents/naming.rs`, `level_path_for` | 5-6 |
| R237 | S2 | The keys `I`, `T`, `D`, `;` and `'` change the object under the mouse, and not the selected one that the Inspector shows. Nothing says which one it was. Ctrl+D and Del use the selected one (F19) | Two objects. Select the first in the Hierarchy, rest the mouse on the second, press `;` | `impl_state/actions.rs`, `ToggleSolid`, `edit_in_inspector` | 5-6 |
| R238 | S2 | The script page does not paste what another program copied. Ctrl+V gives the last text copied inside the page, or nothing. Copying out works, and so does pasting into text fields (F06) | Copy a line anywhere, click in a script, Ctrl+V | `input/script_editor.rs`, `script_clipboard`; on purpose since 7C-8 | 5-12 |
| R239 | S2 | Some script functions refuse a whole number, and others a decimal one: "Function not found", and the script stops. Whole refused: `start_timer`, `act`, `set_speed`, `submit` with a cost, `random_bool`, `shake_camera`, `set_clip_speed`, `register_clip`, `animate_flash`, `animate_shake`, `highlight_cell(s)` with alpha, `animate_move` with whole cells and a decimal time. Decimal refused: `random_int`, `set_random_seed`, the radius of `compute_fov`, `move_range`, `reachable_within`, `wrap_text`, `set_frame`, `set_controller`, `draw_menu`. The reference does not say (F37) | `ctx.start_timer("t", 1);` | `scripting/registry.rs`: only some have both forms | 3-1 |
| R240 | S2 | `N` (Level > Rename) often opens with the letter n in place of the name. Typed on quickly, the level and its FILE become `nroute2` (F24) | Press N a few times, Escape between: 4 of 6 times | `windows/`: the letter is still in `text_buffer`. The start screen clears it for its own N (`start_screen/mod.rs`, `take_text`) | 5-6 |
| R241 | S3 | A quick click does not open a list box, and a quick click on a row of it only marks the row. A press and release inside one frame, as from a touchpad, is enough. In an earlier session buttons ignored it too (F02) | New project, a very short click on Time: 0 of 3; held for 0.1 s: opens | `kit/overlay.rs`, `opens`: wants the part still held after `touch` | 5-6 |
| R242 | S3 | Turns of the mouse wheel get lost on a screen faster than 60 Hz: 2 of 6 and 10 of 18 single turns over a list, seen at 74 Hz (F34) | Single turns over the Palette or the list of nodes, half a second apart | `engine.rs`, `poll_events` clears `wheel_y` every frame, also after one without a tick. R195 was the same for releases | 5-6 |
| R243 | S3 | Ctrl+S does nothing while a field of the Inspector is typed in, and nothing says so (F09) | Type a new name for an object, Ctrl+S: the star stays. With Enter first it saves | `input/kit_input.rs`: every key is the kit's then | 5-6 |
| R244 | S3 | Export says SUCCESS for a game with a script that does not compile, or with an exit to a level that is not there (F48) | Save `fn x(` in a script, export | `impl_state/export.rs` looks at the start level only | 7-2 |
| R245 | S3 | Deleting a script that is used only says "This cannot be undone". A picture names every place. The Inspector goes on showing the script that is gone (F42) | Give a script to an object, right-click it in Files, Delete | `questions.rs`, `QuestionKind::Delete` | 5-11 |
| R246 | S3 | Text that Windows sends as characters and not as keys does not arrive in text fields. Dictation, the touch keyboard and text expanders may do that; tried with a tool only (F03) | Send text with `KEYEVENTF_UNICODE` into a field | `engine/window.rs`, `KeyboardInput`; not looked into | 5-6 |
| R247 | S3 | The character table of the tile page offers signs the game font does not have. The table and the palette show them, the map and the game a hollow box: `▲`, `●`, `■` and `►` (F11) | + Tile, click the triangle, paint, F5 | `impl_render/tile_page.rs`, its table; `font/glyphs.rs` | 2-6 |
| R248 | S3 | Editor Settings: 1x and 1.5x look exactly like 2x, and nothing says why. At 4x on 1440 by 900 the buttons Map, Graph and Script are gone (F44) | Edit > Editor Settings, choose each size | `impl_render/kit_host.rs`, `fit_kit`: `(ui_scale / 2.0).max(1.0)` | 5-6 |
| R249 | S3 | No key stops F5. If the project's own pause scene does not offer it, or is broken, only the X of the window leads back, and nothing says that it does not close the editor (F12) | A `scenes/pause.rhai` without "Back to Editor", F5, Escape | `play.rs`; F5 and Shift+F5 are free while playing | 5-10 |
| R250 | S3 | An error on the game screen begins with the full path of the script and is cut off at the right edge, so what went wrong cannot be read. The same with "Hot-reloaded" (F07) | Any error in a script of a project in Documents, F5 | `play/render.rs`, `draw_recent_log`; beside R184 | 5-10 |
| R251 | S3 | `timer_done(name)` asked twice in one function is true both times. The reference says that the first call uses it up (F38) | `ctx.log("" + ctx.timer_done("t") + ctx.timer_done("t"));` | `scripting/api_ext.rs`, `timer_done`: `Consume` is carried out after the pass | 3-1 |
| R252 | S4 | The window opens where the system puts it and at a fixed size: on 1440 by 900 its lower edge, and once its close button, are off the screen. It does not remember that it was maximised. Exported games the same (F01) | Start the editor or an exported game on a small screen | `engine/window.rs`, `WindowInit` sets a size and no place | 5-6 |
| R253 | S4 | After Save As under another file name the level keeps its old name, so two tabs can be called the same (F22) | Save `route1` as `route2.level`, open `route1` | `documents/naming.rs`, `save_level_as` | 5-6 |
| R254 | S4 | + Add stat: Tab after the name goes to the next heading and not to the value. The digit typed next changes the layer (F15) | + Add stat, `hp`, Tab, `1` | `inspector.rs`, order of the stops | 5-6 |
| R255 | S4 | Files opens a folder with one click, so a double click opens it and then hits ".." under the mouse: nothing seems to happen (F35; every time, in one session) | Double-click the first folder in Files | `impl_render/bottom.rs` | 5-6 |
| R256 | S4 | What is typed in Find on the Tile page stays on in the Palette of the map, where most tiles are then missing (F32b) | Tile page, Find `wat`, Escape twice | one search text for both | 5-6 |
| R257 | S4 | Ctrl+Home and Ctrl+End in a script go to the ends of the line and not of the script (F47; seen once, and read in the code). Beside R78 | Ctrl+End in a long script | `input/script_editor.rs`, `Key::Home`, `Key::End` | 5-6 |
| R258 | S4 | Collision Layers: a layer that objects use can be taken away without a word. The Inspector goes on showing it (F46) | An object on `solid`, replace `solid` in the window | `windows/typed.rs` | 3-2 |
| R259 | S4 | New nodes of a graph are put below each other, soon out of sight, and the view does not follow (F36, seen once) | Click ten nodes in the list | `graph_page.rs` | 5-4 |
| R260 | S4 | While an area is pasted, or a line drawn, tiles with a picture are shown as letters (F45, both seen once) | Copy Area over sprite tiles, V | `impl_render/map_marks.rs` | 5-6 |
| R261 | S4 | A `scripts` folder that another program made in a new project is not noticed, also not after coming back to the window. Until Files opens some folder, the row "Script: file (none)" does not react and says nothing (F08, seen once) | New project, make `scripts/a.rhai` outside, come back | `documents/`, when the list of files is read | 5-6 |
| R262 | S4 | The game font has no long dash, but the engine's own warnings use it: "no tile named none ▯ declare it". And Export writes its paths with doubled backslashes (F40, F32) | `tile_set` with an undeclared name; File > Export Game | `simulation/tiles.rs:150`; `impl_state/export.rs:110`, `{export_root:?}` | 5-6 |
