# Bristlebit — Claude Code Instructions

Bristlebit is a 2D game engine and editor in Rust. The goal of 1.0 is an easy way
for people to make 2D games, in ASCII or with sprites, whether or not they can
program.

**Current version:** 0.5.12 · **Working branch:** `claude` · `main` is trunk

## Read before starting work

| Document | Purpose |
|---|---|
| `docs/roadmap.md` | Phases and steps to 1.0, with status. **Read the step you are on before writing code.** Update its marker in the same commit. |
| `docs/design.md` | How the engine is built, what is changing and why, and the rules it must keep. |
| `docs/defects.md` | Open bugs, each with the step that fixes it. |
| `docs/log.md` | What earlier chats did, newest first. **Read the newest entry before starting, and add one before finishing.** |
| `docs/ui/` | The agreed screens. Look here before building any editor UI. |
| `branding/` | The logo and icons. Its README says which file to use where. |
| `docs/bristlebit-scripting-api.md` | The Rhai API. Treat breaking it like breaking the level format. |
| `docs/bristlebit-regression-checklist.md` | Manual tests. Run the sections a phase touched before closing it. |
| `docs/bristlebit-theming.md` | Editor theme files. |
| `docs/tutorials/` | Build-along tutorials, one per demo. |
| `docs/archive/` | History only; never update it. The old master plan is here, and older code comments refer to its steps and sections. |

## Build and run

```
cargo run                                      # Editor, at the start screen
cargo run -- <path/to/level.level>             # Play a level
cargo run -- --editor <path/to/level.level>    # Open a level in the editor
cargo test --workspace
```

`rust-toolchain.toml` pins the Rust version. CI is off until step 1-14, so Linux is tested by hand when a phase is done, not after each step.

`cargo test` does not rebuild the program. Run `cargo build --workspace --bins
--examples` before testing the built executable by hand.

There are two programs: `bristlebit`, the editor, and `bristlebit-player`, which Export puts in every
game. A build of the whole workspace leaves the player out, on purpose (`bristlebit-player/Cargo.toml`).
This builds both, which is what a download needs, and what Export needs to work:

```
powershell -ExecutionPolicy Bypass -File scripts/build.ps1         # a release; -Dev while developing
bash scripts/build.sh                                              # the same on Linux; --dev
```

## Workspace

| Crate | Contains | Depends on |
|---|---|---|
| `bristlebit-sim/` | World, components, levels, saves, scripting, scheduler, node graphs. No window, GPU or input device. | serde, ron, rhai, rand only |
| `bristlebit/` | Main loop, renderer, input, audio, camera, `PlaySession` and `PlayState`, files, projects | `bristlebit-sim` |
| `bristlebit-editor/` | The editor | `bristlebit-sim`, `bristlebit` |
| `bristlebit-app/` | The editor's program: `main.rs`, and switching between editor and play | `bristlebit`, `bristlebit-editor` |
| `bristlebit-player/` | The program inside every exported game. Never depends on the editor (`check.ps1` looks) | `bristlebit`, `bristlebit-sim` |

- `demos/` and `docs/` sit at the repository root. New projects go in the user's
  Documents since 1-18; an old `Projects/` in the root is still listed, and is not in git.
- Integration tests run from their own crate's folder. Build level paths with
  `concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/...")`, or load them through
  `TurnHarness`.
- `use bristlebit::prelude::*;` covers the simulation and engine types. Editor
  types come from `bristlebit_editor::prelude`.

## Numbers the check script compares

`scripts/doc-check.ps1` fails if these fall behind the code.

- Level format: `LEVEL_FORMAT_VERSION` (currently 11), in `bristlebit-sim/src/level.rs`
- Scripting: 222 registered functions, `API_VERSION` 11

## Key Source Locations

| Area | Path |
|------|------|
| Core engine loop | bristlebit/src/engine.rs |
| The whole running game, `SimState` | bristlebit-sim/src/state.rs |
| Saves: `SaveState`, `SAVE_FORMAT_VERSION` (4), older saves | bristlebit-sim/src/save.rs; "goes on as if never saved": bristlebit/tests/save_and_continue.rs, and every demo at ten moments: bristlebit/tests/save_at_any_moment.rs |
| Random numbers | bristlebit-sim/src/random.rs |
| One tick, in order: `Simulation::tick` | bristlebit-sim/src/simulation/tick.rs; scripts and turns within it: simulation/step.rs |
| How many ticks a drawn frame runs (`run_frame`, `StepClock`) | bristlebit/src/sim.rs, bristlebit/tests/one_clock.rs |
| What a player did in a tick (`PlayerOrders`), who sits here | bristlebit-sim/src/orders.rs, bristlebit-sim/src/simulation/players.rs; a match on two computers: bristlebit/tests/player_slots.rs |
| What `on_input` may do | bristlebit-sim/src/scripting/input_pass.rs |
| Script calls in order (`Write`), and what a script can count on | bristlebit-sim/src/scripting/writes.rs, apply.rs; bristlebit/tests/script_contract.rs |
| Compiling scripts, shared files (`import`), hot reload | bristlebit-sim/src/scripting/compile.rs, shared_files.rs |
| Keys and mouse for scripts (`Devices`) | bristlebit-sim/src/scripting/devices.rs, bristlebit-sim/src/orders.rs |
| Turn scheduler | bristlebit-sim/src/scheduler.rs |
| Tactics demo, Ember Front (Steps 9.6-4/9.6-5) + its tests | demos/tactics/ (scripts/game.rhai the director, scripts/commander.rhai the cursor, orders and the computer player, scripts/title.rhai, scenes/pause.rhai; skirmish.level, the 60x40 great_war.level), bristlebit/tests/tactics_demo.rs, tactics_ai.rs (a computer match replayed from its orders), shared harness bristlebit/tests/tactics/mod.rs; locals: bristlebit-sim/src/scripting/locals.rs |
| World overlays (Step 9.6-3) | bristlebit-sim/src/scripting/overlay.rs, bristlebit/src/play/overlay_draw.rs, bristlebit/src/renderer/overlay.rs |
| Weighted movement + army fog (Step 9.6-2) | bristlebit-sim/src/movement.rs, bristlebit-sim/src/scripting/tactics.rs, bristlebit-sim/src/scripting/fov_api.rs (`compute_fov_from`, `set_fov_terrain`) |
| Two players at one screen, `set_controller`/`hold_turn` (Step 9.6-1) | bristlebit-sim/src/scripting/players.rs, bristlebit-sim/src/scheduler.rs (`controller_rank`) |
| What a level holds (step 1-19): the ground (`TileRecord`, `level/ground.rs`), objects (`ObjectRecord`, `level/object.rs`; a player is one whose actor a player drives), and formats 0 to 10 (`level/old.rs`, the only place that knows them) | bristlebit-sim/src/level.rs, level/; how it becomes entities: simulation/spawn.rs; tests: level/old_tests.rs, bristlebit/tests/no_player.rs |
| Whole games played back and compared tick by tick with the engine of level format 10 | bristlebit/tests/recordings.rs, tests/recorded/, tests/fixtures/level_format_10/ (never change these; its README says what to do when one fails) |
| Spawn points + transitions | bristlebit-sim/src/level/spawns.rs, bristlebit-sim/src/simulation.rs (`load_transition`) |
| World cell size | bristlebit/src/project.rs (`world_cell`, `PlaySettings`), bristlebit/src/camera.rs (`cell_scale`), bristlebit-editor/src/editor/ui/canvas.rs (`CanvasView`) |
| UI kit: every part, its sizes and colours (`style.rs`), focus and popups (`state.rs`) | bristlebit/src/kit/; the page that shows them all: `cargo run --example ui_kit`, bristlebit/examples/ui_kit/page.rs; tests: bristlebit/src/kit/tests.rs, bristlebit/tests/ui_kit.rs |
| Not drawing while nothing moves (`is_still`, `Rest`) | bristlebit/src/engine/rest.rs, bristlebit-editor/src/editor/accessors.rs (`is_moving`) |
| The Inspector, made of the kit | bristlebit-editor/src/editor/ui/panels/inspector.rs (what it shows; its layers and "hits": inspector/layers.rs), impl_render/inspector.rs (the kit in the editor), input/kit_input.rs (which presses are the kit's), input/inspector_edit.rs (taking the answers) |
| Project Settings: what each is (`ProjectField`, `SettingsBox`), and its page; New Scene's template | bristlebit-editor/src/editor/project_settings.rs, impl_render/project_settings.rs; tests: bristlebit-editor/tests/editor_project.rs |
| Sprite scripting | bristlebit-sim/src/scripting/sprite.rs, bristlebit-sim/src/simulation/sprites.rs, bristlebit/src/play/render.rs (`flipped_src`, y-sort) |
| Script menus + dialogue | bristlebit-sim/src/ui.rs, bristlebit-sim/src/scripting/widgets.rs, bristlebit/src/play/ui_draw.rs |
| Script camera | bristlebit-sim/src/scripting/camera.rs; the game's camera and the view: bristlebit-sim/src/simulation/camera.rs; the drawn one: bristlebit/src/play/camera_ctl.rs |
| View size and `scaling`, fullscreen (F11) | bristlebit/src/project.rs (`view`, `scaling`), bristlebit/src/renderer/view.rs (`Scaling`, `begin_text`), renderer/geometry.rs (`compute_view_layout`), renderer/backend/shrink.rs, bristlebit/src/engine/fullscreen.rs; tests, pixel by pixel on 13 screens: bristlebit/tests/screen_fill.rs |
| Drawing without a window (`Renderer::for_picture`), and a screenshot of a level at any size | bristlebit/src/renderer/output.rs; `cargo run --example picture -- <level> out.png 1366x768 30 Enter` |
| What a character without a background has behind it | bristlebit/src/renderer/behind.rs, for games and the editor's map; tests: bristlebit/tests/characters.rs |
| The log files and crashes (`report::note`, never `eprintln!`) | bristlebit/src/report.rs, report/terminal.rs |
| Scene stack | bristlebit-sim/src/scripting/scene.rs (+ builtin_pause.rhai), bristlebit-sim/src/simulation/scenes.rs |
| World / ECS | bristlebit-sim/src/world.rs |
| Tilemap (static tiles, Step 8-1) | bristlebit-sim/src/components/tilemap.rs, bristlebit-sim/src/level/bake.rs |
| The page of the scripts: tabs and search (`script_page.rs`), what a word is (`script_code.rs`), the help beside it (`script_help.rs`, until 3-1) | bristlebit-editor/src/editor/, drawn by impl_render/script_page.rs and script_lists.rs, where each letter is: ui/script_layout.rs; keys: input/script_editor.rs; tests: bristlebit-editor/tests/editor_script_page.rs, editor_script.rs |
| Animation clips | bristlebit-sim/src/clip_asset.rs, bristlebit-sim/src/simulation/tilesets.rs; the editor's: bristlebit-editor/src/editor/clip_editor.rs, impl_state/clip_edit.rs, impl_render/clip_page.rs, clip_inspector.rs; tests: bristlebit-editor/tests/editor_clips.rs, editor_clip_names.rs |
| Asset browser + drag-and-drop, also from the Palette (`plan_drop` says what a drop would do) | bristlebit-editor/src/editor/assets.rs, impl_state/asset_drop.rs; the list: impl_render/bottom.rs; what follows the mouse: impl_render/overlays.rs |
| Tile and colour editor | bristlebit-editor/src/editor/impl_render/tile_page.rs, tile_inspector.rs; tests: bristlebit-editor/tests/editor_tiles.rs |
| Tilesets | bristlebit-sim/src/tileset.rs, bristlebit-sim/src/simulation/tilesets.rs (load-time resolution); the editor's: bristlebit-editor/src/editor/{sprites,tileset_doc}.rs, impl_state/tileset_edit.rs, impl_render/tileset_page.rs, tileset_inspector.rs; tests: bristlebit-editor/tests/editor_tilesets.rs |
| Where a picture (`uses_of_picture`) or a file (`uses_of_file`) is used, for the question before it is renamed or deleted | bristlebit-editor/src/editor/uses.rs; tests: bristlebit-editor/tests/editor_names.rs |
| What a collider hits (`CollisionMask`), and layer names as bits | bristlebit-sim/src/layers.rs; tests: bristlebit/tests/hits_nothing.rs, collision_layers.rs |
| Components | bristlebit-sim/src/components/ |
| Renderer | bristlebit/src/renderer/ |
| GPU backend + shader | bristlebit/src/renderer/backend.rs, shader.wgsl |
| Scripting API | bristlebit-sim/src/scripting/api.rs; the only way to register a function, for `1` and `1.0` alike (`Functions::add`): scripting/numbers.rs, and its test of every function: numbers_tests.rs |
| Scripting engine | bristlebit-sim/src/scripting/engine.rs |
| Commands / input snapshots | bristlebit-sim/src/command.rs |
| Play mode (presentation) | bristlebit/src/play.rs, bristlebit/src/play/{animation,render}.rs |
| Headless simulation + entity spawning | bristlebit-sim/src/simulation.rs, bristlebit-sim/src/simulation/spawn.rs |
| Window and program icon; where the window is (`WindowPlace`) | bristlebit/src/engine/icon.rs, bristlebit-app/build.rs; bristlebit/src/engine/place.rs |
| Presses, clicks, letters and the wheel, handed to each step in order | bristlebit/src/press_buffer.rs, input.rs, mouse.rs; for the UI kit: bristlebit/src/kit/input.rs; tests at 20 to 144 Hz: bristlebit-editor/tests/editor_quick_input.rs |
| The engine's own lines on a running game's screen, and Shift+F5 (`Launch`) | bristlebit/src/play/notices.rs, bristlebit/src/session.rs |
| Whether a game's scripts, exits and spawns are all there, for Export | bristlebit-sim/src/simulation/check.rs |
| Font system | bristlebit/src/renderer/font/ |
| Editor core | bristlebit-editor/src/editor/mod.rs, impl_state/mod.rs |
| Every key of the map, in one table (menus, status bar and "?" page read it) | bristlebit-editor/src/editor/shortcuts.rs |
| What a menu, tab or key does (`run_action`) | bristlebit-editor/src/editor/impl_state/actions.rs; Delete, Duplicate and Make Object: impl_state/objects.rs; tests: bristlebit-editor/tests/editor_selection.rs |
| The level in the editor (`LevelGrid`: ground and objects apart, `ObjectId`), and its steps of undo | bristlebit-editor/src/editor/grid.rs, commands.rs; copying and pasting an area: impl_state/area.rs |
| Add Object and Add Player; dragging objects and spawns on the map | bristlebit-editor/src/editor/impl_state/create.rs, map_drag.rs; tests: bristlebit-editor/tests/editor_create.rs, editor_dragging.rs |
| The pages of the editor (`PageId`), their panels, and what works on each (`can_do`) | bristlebit-editor/src/editor/pages.rs; input for all but the map: input/pages.rs; drawing: impl_render/pages.rs; tests: bristlebit-editor/tests/editor_pages.rs |
| Title bar, menus, page tabs, status bar | bristlebit-editor/src/editor/impl_render/bars.rs, ui/menu.rs; tests: bristlebit-editor/tests/editor_bars.rs |
| Level tabs, tool strip, layer list; grid, frames and names over the tiles | bristlebit-editor/src/editor/impl_render/map_strips.rs, map_marks.rs; tests: bristlebit-editor/tests/editor_map.rs |
| Hidden and locked layers (`may_change_layer`); what a tile or an object is called | bristlebit-editor/src/editor/layers.rs, names.rs |
| Hierarchy (what is listed: `hierarchy.rs`) and Palette panels | bristlebit-editor/src/editor/impl_render/lists.rs, hierarchy.rs, palette.rs (`build_layout`); the kit's tree: bristlebit/src/kit/tree.rs; tests: bristlebit-editor/tests/editor_lists.rs |
| Files panel and Console | bristlebit-editor/src/editor/impl_render/bottom.rs, impl_state/project_files.rs (`open_file`); the kit's messages: bristlebit/src/kit/log.rs; tests: bristlebit-editor/tests/editor_bottom.rs |
| Right-click menus; Edit > Editor Settings | bristlebit-editor/src/editor/context.rs, impl_state/objects.rs; impl_render/settings_page.rs; tests: bristlebit-editor/tests/editor_context.rs |
| Panels around the map: places and tabs (`panel/mod.rs`), sizes (`arrange.rs`), dragging and drop boxes (`moving.rs`), the saved layout (`saved.rs`) | bristlebit-editor/src/editor/panel/; drawn by impl_render/frames.rs, their insides by contents.rs; tests: panel/tests.rs, bristlebit-editor/tests/editor_panels.rs |
| Editor pixel-space UI (`UiRect`, `UiFrame`) | bristlebit-editor/src/editor/ui/rect.rs, ui/frame.rs |
| Editor panels & UI | bristlebit-editor/src/editor/ui/ |
| Open files as documents: undo and the unsaved mark (`history.rs`), several open at once (`open.rs`), the ONE place that saves, renames, replaces and deletes (`saving.rs`, `naming.rs`) | bristlebit-editor/src/editor/documents/; tests: bristlebit-editor/tests/editor_documents.rs |
| The windows over a page: names and sizes that are typed, and how every window looks and closes | bristlebit-editor/src/editor/windows/; tests: bristlebit-editor/tests/editor_windows.rs |
| What the questions say: "Save before closing?", "That name is taken", "Changed by another program", "Delete?" | bristlebit-editor/src/editor/questions.rs; tests: editor_lost_work.rs |
| Files on disk: `write_file`, `LevelData::load`/`save` (`OnDisk`) | bristlebit/src/files.rs |
| The files of a running game (`LevelSource`, `ProjectFiles`), what F5 plays unsaved (`UnsavedFiles`), where saves go | bristlebit-sim/src/level_source.rs, bristlebit/src/level_source.rs |
| One run of a game, level after level (`PlaySession`, `Launch`, `run_game`) | bristlebit/src/session.rs, bristlebit/tests/play_session.rs; changed scripts: bristlebit/src/play/script_watch.rs |
| Editor input | bristlebit-editor/src/editor/input/ |
| Node graph (data + codegen) | bristlebit-sim/src/graph/; running one, new or from a save: bristlebit-sim/src/simulation/graph_scripts.rs |
| The page of the graph: whose it is, every change to it and its undo (`graph_page.rs`), how big a node is and where wires run (`graph_layout.rs`), the kinds of node (`graph_nodes.rs`) | bristlebit-editor/src/editor/, drawn by impl_render/graph_page.rs and graph_lists.rs; input/graph.rs; tests: bristlebit-editor/tests/editor_graph_page.rs, editor_graph.rs |
| Start screen and New Project | bristlebit-editor/src/editor/start_screen/ (`Setup` is all that comes from outside); tests: bristlebit-editor/tests/editor_start.rs, editor_new_project.rs |
| Projects as the start screen sees them: the recent ones, folders, names, which level opens, their pictures, and the ONE place that makes one (`making.rs`) | bristlebit-editor/src/editor/projects/ |
| Tutorials and script reference as pages in the browser | bristlebit-editor/src/editor/guides.rs |
| Level serialization | bristlebit-sim/src/level.rs |
| Project settings | bristlebit/src/project.rs |
| Math utilities | bristlebit-sim/src/math.rs |
| Top-level Editor↔Play orchestration | bristlebit-app/src/app.rs |
| The game player (R120, step 1-12): finding the game beside it, and what it says when it can't | bristlebit-player/src/lib.rs; the window for that: bristlebit/src/message.rs |
| Export: `find_player` (which player may be used, and what is said), then what is copied | bristlebit-editor/src/editor/impl_state/find_player.rs, export.rs; tests: export_tests.rs. The stamp by which a player is known: bristlebit/src/player_program.rs |
| Which level a game starts on, for Play on the start screen, the player and Export | bristlebit/src/start_level.rs |
| What of the first view, previews, sizes and coming back to the window the playtest found | tests: bristlebit-editor/tests/editor_view.rs, editor_keys.rs |
| The kinds of picture that can be used (`IMAGE_EXTENSIONS`), the same everywhere | bristlebit/src/renderer/texture.rs; `image` in bristlebit/Cargo.toml names the same ones |
| RPG demo + its tests | demos/rpg/, bristlebit/tests/rpg_demo.rs, bristlebit-editor/tests/editor_demo_levels.rs |
| Shooter demo + its tests | demos/shooter/, bristlebit/tests/shooter_siege.rs; the classic 80x24 arena: bristlebit/tests/fixtures/classic_shooter/ |
| Roguelike demo (generated floors, Step 9.5-3) + its tests | demos/roguelike/ (dungeon.rhai builds each floor), bristlebit/tests/roguelike_dungeon.rs; the classic floors: bristlebit/tests/fixtures/classic_roguelike/ |

## Rules

**Working**

- **One step at a time.** Agree the plan for the step, then build, test and report.
  Pichu tests by hand at the end of each phase, so write what to try in the log.
- **One chat per step.** To finish a chat, done or not: update the roadmap marker,
  defects and log, commit, and push. Another chat has only those files to go on.
- **One commit per step, one tag per phase.** Start the message with the step number,
  such as `1-2: ask before overwriting`. Never commit to `main` directly.
- **The engine runs after every step.** If a step cannot land working, split it.
- **Stay inside the step.** Put anything else you notice in `docs/defects.md`,
  or in the ideas list at the end of the roadmap.
- **Ask before changing** the script API, the level format or the save format.
  When one changes, update the demos and tutorials in the same step.
- **No half-finished features.** Complete or skip.

**Code**

- **No `.rs` file over 750 lines.** Split it into modules; never cut comments to fit.
- **Keep the comment style.** The code is commented as a learning project. When
  code changes, rewrite the comment to match.
- **Every fixed defect gets a test named after it.** Then delete its row from
  `docs/defects.md`.
- **Return a `Result` and a diagnostic.** `bristlebit` and `bristlebit-editor` say what nobody
  sees on the screen with `bristlebit::report::note`, which also writes it in the log file. `bristlebit-sim` prints nothing.
- **A broken script must never crash, hang or close the editor.** No `unwrap` or
  indexing on values from scripts. Setting something on a missing entity does nothing.
- **Never branch on genre or look.** Add a part that any game can use.

**Editor**

- Clicks on menus and panels must never reach the canvas.
- Panels must never draw over open menus.
- The start screen writes nothing before Create, or a yes to its question. Projects are made only through `projects/making.rs`.
- Anything that destroys work asks first. Files of a project are saved, renamed, replaced and
  deleted only through `documents/` (`saving.rs`, `naming.rs`), and a change to a level is noted with `self.level.record` or `change`.

**Simulation (`bristlebit-sim`)**

Saves, replays and online play all need identical results on every machine.

- A value that can change what happens in the game goes in `SimState` (`state.rs`),
  nowhere else. That is what makes it part of a save.
- A value that differs between two computers in one match, such as who sits here
  or what is pressed, stays out of `SimState`. What is pressed goes in `PlayerOrders`. Players change the game only through
  `PlayerOrders`.
- No looping over a `HashMap` or `HashSet`. Use a `BTreeMap`, or sort by `EntityId`.
- No clocks, files or printing, and no random numbers except the seeded generator.
  Files go through the `LevelSource`; `scripts/check.ps1` fails on any other way.
- No `sin`, `cos`, `atan2`, `exp` or `powf`. `math::atan2_approx` is allowed.
- Sort floats with `f32::total_cmp`.
