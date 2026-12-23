# Bristlebit open defects

Only open bugs live here. When one is fixed, add a test named after it, delete
its row, and name the number in the commit message. The next free
number is **R166**. Rows R123 to R142, R164 and R165 come from the December 2026 review
of `842701f`. R121 and R122 are older, fixed defects from Phase 9.6; they and the rest of
the history are in the [archived plan](archive/bristlebit-master-plan.md), section 3.

**Confirm before fixing.** The review was done at `842701f`, before Phase 9.6 changed the
code. Phase 9.6's engine changes were read on 2026-12-23, and none looks like a fix for a
defect listed here. That was reading, not testing, so still check that each defect happens
in today's code before fixing it. File and line numbers may have moved too.

**S1** loses work or crashes · **S2** wrong behaviour a player notices ·
**S3** rarer, or a gap in the contract · **S4** cosmetic or internal

## Phase 1

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R164 | S1 | New Level, Rename and Save As overwrite an existing file without asking | `input/text.rs:296`, `:70`, `:85` | 1-2 |
| R165 | S1 | A negative HUD size panics in debug, and can loop almost forever in release | `renderer/mod.rs:587`; casts in `api.rs`, `api_ext.rs:297-330` | 1-2 |
| R123 | S1 | Loading a save whose level file is missing closes the program | `bristlebit-app/src/app.rs:87`, `:218` | 1-2 |
| R124 | S1 | Closing the window, or `quit_game()` in a preview, discards unsaved work | `engine.rs:389`, `app.rs:162` | 1-2 |
| R140 | S3 | Levels and saves are written straight over the old file; a crash mid-write loses both | `level.rs:608`, `save.rs:115` | 1-2 |
| R152 | S1 | New Project with a name already in use replaces that project's `project.ron`, and the first save replaces its `main.level` | `start_screen/logic.rs`, `confirm_template`; `editor/mod.rs`, `new_from_result` | 1-2 |
| R153 | S1 | Opening a folder with no `.level` file at its top (levels in subfolders, or none saved yet) resets its `project.ron` | `start_screen/logic.rs`, `open_project` | 1-2 |
| R157 | S2 | Clicking a docked panel can focus one hidden behind it. With the Console in front of an open script, typing edits the script unseen | `panel/mod.rs`, `panel_at`; use `drawn_panel_at` as `asset_drop.rs` does | 1-2 |
| R163 | S2 | Without a Vulkan driver the engine exits at start on Linux: "gl not compatible with provided surface". Passing the window as the display handle fixed it in a trial. Also asks for `Limits::default()`; try `downlevel_defaults()` and test on an old computer | `renderer/mod.rs`, `Renderer::new` | 1-2 |
| R129 | S2 | Spatial queries use a child's local position, not its world position | `state.rs:207`, `api_spatial.rs` | 1-3 |
| R130 | S2 | Non-ASCII HUD text and glyphs draw the wrong character | `backend/draw.rs:42`, `:94` | 1-3 |
| R131 | S2 | Escape closes a menu and opens the pause menu | `play.rs:358` | 1-3 |
| R132 | S2 | Undoing a level resize loses named spawns and the moved player spawn | `impl_state/mod.rs:185` | 1-3 |
| R133 | S2 | Export skips folders it does not know and still reports success | `impl_state/export.rs:88` | 1-3 |
| R134 | S3 | `reachable_within` has no cell limit; a budget of 800 took 766 ms | `api_spatial.rs:471` | 1-3 |
| R135 | S3 | `act(1.0/0.0)` and `get_path` with huge coordinates panic in debug | `scheduler.rs:149`, `api_spatial.rs:320` | 1-3 |
| R136 | S3 | In level scripts, `clear_hud()`, `draw_hud` in `on_input`, and `load_level` in `on_start` do nothing | `types.rs:76`, `scripting/engine.rs:483`, `spawn.rs:340` | 1-3 |
| R138 | S3 | Running `bristlebit main.level` inside a project folder ignores `project.ron` | `main.rs:102`, `project.rs:244` | 1-3 |
| R143 | S2 | Node graph variables reset to 0 every step | `graph/codegen.rs`, `hoist` | 1-4 |
| R144 | S2 | A graph that adds to an unset global stops with "Function not found" | `graph/codegen.rs`, Get Global and Get Persistent | 1-4 |
| R145 | S2 | Wiring a second event to a node silently removes the first wire | `graph/mod.rs`, `add_edge` | 1-4 |
| R146 | S2 | Number nodes fail on whole-number inputs such as Random Int | `graph/codegen.rs`, `FloatLit` | 1-4 |
| R126 | S2 | Saves leave out the random state, elapsed time and camera settings | `save.rs:11`, `simulation.rs:488` | 1-5 |
| R127 | S2 | Node graph scripts stop working after a load | `simulation.rs:649` | 1-5 |
| R139 | S3 | Saves have no version number | `save.rs:11` | 1-5 |
| R125 | S2 | Turn-mode time follows the frame rate | `engine.rs:491` | 1-6 |
| R128 | S2 | Saving inside `on_turn` gives a free turn after loading | `step.rs:551` | 1-6 |
| R148 | S3 | An unfinished animation delays the next turn by real time, so two machines can drift apart | `play.rs`, `front_is_animating` | 1-6 |
| R142 | S2 | `Local` and `Remote` are different actors inside the simulation, so two machines disagree | `scheduler.rs:89`, `step.rs:198`, `:316`, `:336`, `:403` | 1-7 |
| R147 | S3 | All players would share one set of menus and one cursor | `ui.rs`, `UiModel` | 1-7 |
| R141 | S3 | Scripts load and hot-reload through `fs` inside the simulation, and `check.sh` misses it | `scripting/engine.rs:248`, `:563` | 1-9 |
| R137 | S3 | One script error disables that script for every entity using it | `scripting/engine.rs:353` | 1-10 |
| R149 | S3 | Script writes apply by kind, not in the order they were made | `scripting/apply.rs` | 1-10 |

## Repository

| # | Sev | Problem | Step |
| --- | --- | --- | --- |
| R40 | S4 | `main` on GitHub is far behind `claude` | 1-1 |
| R53 | S4 | `cargo fmt --check` fails, and no file pins the Rust version | 1-1 |
| R150 | S4 | CI cannot pass on Linux: ALSA and D-Bus packages are missing, and `prefs_path_uses_appdata_on_windows` compares Windows paths | 1-1 |
| R94 | S4 | Regenerating the demos changes files nobody edited | 1-10 |
| R47 | S4 | Unused helpers in `bristlebit/tests/common/mod.rs` | 7-7 |
| R91 | S4 | About 66 lookup-only `HashMap` uses lack the annotation clippy wants | 7-7 |
| R151 | S4 | An image named `.png` sits in the repository root | 1-1 |

## Drawing and input

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R46 | S4 | Smooth scrolling assumes 8 by 16 cells | `engine/window.rs` | 2-2 |
| R49 | S4 | Two parts of the renderer disagree on whether a glyph is 8×8 or 8×16 | `font/bitmap.rs`, `backend.rs` | 2-1 |
| R82 | S4 | No padding between glyphs in the font texture; matters once glyphs rotate | `font/atlas.rs` | 2-3 |

## Editor

| # | Sev | Problem | Where | Step |
| --- | --- | --- | --- | --- |
| R77 | S3 | Find, Select All, and multi-line undo or paste can leave the cursor off-screen | `input/script_editor.rs` | 5-6 |
| R99 | S3 | View > API Docs opens a file that does not exist, and says nothing | `impl_state/mod.rs` | 5-6 |
| R75 | S4 | A new glyph re-uploads the whole font texture (partly fixed) | `renderer/text.rs` | 5-6 |
| R78 | S4 | No Page Up, Page Down or drag-select in the script editor | `input/script_editor.rs` | 5-6 |
| R79 | S4 | The node graph ignores the editor's UI scale | `graph_ui.rs` | 5-4 |
| R80 | S4 | The start screen ignores the theme and UI scale | `start_screen/` | 5-8 |
| R105 | S4 | Start screen: text overruns its box, and a resting mouse blocks the arrow keys | `start_screen/` | 5-8 |
| R154 | S3 | Projects go in `Projects/` under the folder the program was started from, not the user's Documents | `start_screen/logic.rs`, `default_projects_dir` | 5-8 |
| R155 | S3 | When a project cannot be made or opened, the start screen comes back with no message | `bristlebit-app/src/main.rs`, `run_start_screen` | 5-8 |
| R156 | S3 | Fast typing in the project name loses capitals and swaps letters; the field polls keys instead of reading typed text | `start_screen/logic.rs`, `NewName`, `NewFolder` | 5-8 |
| R158 | S3 | A panel dropped on a side that is in use becomes a hidden tab | `panel/mod.rs`, `end_drag` never sets the active tab | 1-13 |
| R159 | S3 | The panel layout is not saved | `prefs.rs`, `EditorPrefs` holds only the theme and scale | 1-13 |
| R160 | S3 | The Hierarchy lists only the player and spawns, and stops at the panel's height | `ui/panels/dock.rs`, `draw_hierarchy` | 5-2 |
| R161 | S4 | The Console cannot scroll back and cuts long messages | `ui/panels/dock.rs`, `draw_console` | 5-2 |
| R162 | S4 | Palette and Stats open in the same spot, and panel text is not clipped to its panel | `panel/mod.rs`, `PanelManager::new`; `ui/panels/dock.rs` | 1-13 |
| R81 | S4 | Menus can open partly off-screen | `ui/menu.rs`, `ui/panels/chrome.rs` | 5-6 |
| R83 | S4 | The context menu stores its position in cells, not pixels | `ui/panels/chrome.rs` | 5-6 |
| R90 | S4 | The largest undo command is much bigger than the others | `commands.rs` | 5-1 |
| R97 | S4 | Shortcut help: the closing hint covers a heading | `ui/panels/modals.rs` | 5-6 |
| R98 | S4 | The stats panel counts by tag, so every tile with no tag shows the same number (or 0). The panel is removed | `ui/panels/dock.rs` | 1-13 |
| R100 | S4 | The grid is hidden under tiles, and the Files panel gives no hint that it scrolls | `impl_render/mod.rs` | 5-6 |
| R107 | S4 | Small layout faults in the palette, title bar, Add Node menu and context menus | `ui/` | 5-6 |
