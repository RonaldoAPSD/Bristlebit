# Ember2D — Claude Code Instructions

Ember2D is a 2D game engine and editor in Rust. The goal of 1.0 is an easy way
for people to make 2D games, in ASCII or with sprites, whether or not they can
program.

**Current version:** 0.5.11 · **Working branch:** `claude` · `main` is trunk

## Read before starting work

| Document | Purpose |
|---|---|
| `docs/roadmap.md` | Phases and steps to 1.0, with status. **Read the step you are on before writing code.** Update its marker in the same commit. |
| `docs/design.md` | How the engine is built, what is changing and why, and the rules it must keep. |
| `docs/defects.md` | Open bugs, each with the step that fixes it. |
| `docs/log.md` | What earlier chats did, newest first. **Read the newest entry before starting, and add one before finishing.** |
| `docs/ui/` | The agreed screens. Look here before building any editor UI. |
| `branding/` | The logo and icons. Its README says which file to use where. |
| `docs/ember2d-scripting-api.md` | The Rhai API. Treat breaking it like breaking the level format. |
| `docs/ember2d-regression-checklist.md` | Manual tests. Run the sections a phase touched before closing it. |
| `docs/ember2d-theming.md` | Editor theme files. |
| `docs/tutorials/` | Build-along tutorials, one per demo. |
| `docs/archive/` | History only; never update it. The old master plan is here, and older code comments refer to its steps and sections. |

## Build and run

```
cargo run                                      # Editor, at the start screen
cargo run -- <path/to/level.level>             # Play a level
cargo run -- --editor <path/to/level.level>    # Open a level in the editor
cargo test --workspace
```

`cargo test` does not rebuild the program. Run `cargo build --workspace --bins
--examples` before testing the built executable by hand.

## Workspace

| Crate | Contains | Depends on |
|---|---|---|
| `ember2d-sim/` | World, components, levels, saves, scripting, scheduler, node graphs. No window, GPU or input device. | serde, ron, rhai, rand only |
| `ember2d/` | Main loop, renderer, input, audio, camera, `PlayState`, projects | `ember2d-sim` |
| `ember2d-editor/` | The editor | `ember2d-sim`, `ember2d` |
| `ember2d-app/` | `main.rs`, and switching between editor and play | `ember2d`, `ember2d-editor` |

- `demos/` and `docs/` sit at the repository root. `Projects/` is created there
  for local projects and is not in git.
- Integration tests run from their own crate's folder. Build level paths with
  `concat!(env!("CARGO_MANIFEST_DIR"), "/../demos/...")`, or load them through
  `TurnHarness`.
- `use ember2d::prelude::*;` covers the simulation and engine types. Editor
  types come from `ember2d_editor::prelude`.

## Numbers the check script compares

`scripts/doc-check.ps1` fails if these fall behind the code.

- Level format: `LEVEL_FORMAT_VERSION` (currently 7), in `ember2d-sim/src/level.rs`
- Scripting: 268 registered functions, `API_VERSION` 7

## Key Source Locations

| Area | Path |
|------|------|
| Core engine loop | ember2d/src/engine.rs |
| Shared per-step simulation sequence | ember2d/src/sim.rs |
| Turn scheduler | ember2d-sim/src/scheduler.rs |
| Tactics demo, Ember Front (Steps 9.6-4/9.6-5) + its tests | demos/tactics/ (scripts/game.rhai the director, scripts/commander.rhai the cursor, orders and the computer player, scripts/title.rhai, scenes/pause.rhai; skirmish.level, the 60x40 great_war.level), ember2d/tests/tactics_demo.rs, tactics_ai.rs (a computer match replayed from its orders), shared harness ember2d/tests/tactics/mod.rs; locals: ember2d-sim/src/scripting/locals.rs |
| World overlays (Step 9.6-3) | ember2d-sim/src/scripting/overlay.rs, ember2d/src/play/overlay_draw.rs, ember2d/src/renderer/overlay.rs |
| Weighted movement + army fog (Step 9.6-2) | ember2d-sim/src/movement.rs, ember2d-sim/src/scripting/tactics.rs, ember2d-sim/src/scripting/fov_api.rs (`compute_fov_from`, `set_fov_terrain`) |
| Two local players, `set_controller`/`hold_turn` (Step 9.6-1) | ember2d-sim/src/scripting/players.rs, ember2d-sim/src/scheduler.rs (`controller_rank`) |
| Spawn points + transitions | ember2d-sim/src/level/spawns.rs, ember2d-sim/src/simulation.rs (`load_transition`) |
| World cell size | ember2d/src/project.rs (`world_cell`, `PlaySettings`), ember2d/src/camera.rs (`cell_scale`), ember2d-editor/src/editor/ui/canvas.rs (`CanvasView`) |
| Inspector rows, Project Settings, New Scene | ember2d-editor/src/editor/ui/panels/inspector.rs, input/inspector_edit.rs, project_settings.rs, ui/panels/project_settings_panel.rs |
| Sprite scripting | ember2d-sim/src/scripting/sprite.rs, ember2d-sim/src/simulation/sprites.rs, ember2d/src/play/render.rs (`flipped_src`, y-sort) |
| Script menus + dialogue | ember2d-sim/src/ui.rs, ember2d-sim/src/scripting/widgets.rs, ember2d/src/play/ui_draw.rs |
| Script camera | ember2d-sim/src/scripting/camera.rs, ember2d/src/play/camera_ctl.rs |
| Scene stack | ember2d-sim/src/scripting/scene.rs (+ builtin_pause.rhai), ember2d-sim/src/simulation/scenes.rs |
| World / ECS | ember2d-sim/src/world.rs |
| Tilemap (static tiles, Step 8-1) | ember2d-sim/src/components/tilemap.rs, ember2d-sim/src/level/bake.rs |
| Animation clips | ember2d-sim/src/clip_asset.rs, ember2d-sim/src/simulation/tilesets.rs, ember2d-editor/src/editor/clip_editor.rs, ui/panels/clip_editor_panel.rs |
| Asset browser + drag-and-drop | ember2d-editor/src/editor/assets.rs, impl_state/asset_drop.rs, ui/panels/file_browser.rs |
| Tilesets | ember2d-sim/src/tileset.rs, ember2d-sim/src/simulation/tilesets.rs (load-time resolution), ember2d-editor/src/editor/{sprites,importer}.rs, ui/panels/importer_panel.rs |
| Components | ember2d-sim/src/components/ |
| Renderer | ember2d/src/renderer/ |
| GPU backend + shader | ember2d/src/renderer/backend.rs, shader.wgsl |
| Scripting API | ember2d-sim/src/scripting/api.rs |
| Scripting engine | ember2d-sim/src/scripting/engine.rs |
| Commands / input snapshots | ember2d-sim/src/command.rs |
| Play mode (presentation) | ember2d/src/play.rs, ember2d/src/play/{animation,render}.rs |
| Headless simulation + entity spawning | ember2d-sim/src/simulation.rs, ember2d-sim/src/simulation/spawn.rs |
| Font system | ember2d/src/renderer/font/ |
| Editor core | ember2d-editor/src/editor/mod.rs, impl_state/mod.rs |
| Editor docking | ember2d-editor/src/editor/panel/mod.rs |
| Editor pixel-space UI (`UiRect`, `UiFrame`) | ember2d-editor/src/editor/ui/rect.rs, ui/frame.rs |
| Editor panels & UI | ember2d-editor/src/editor/ui/ |
| Editor input | ember2d-editor/src/editor/input/ |
| Node graph (data + codegen) | ember2d-sim/src/graph/ |
| Node graph editor UI | ember2d-editor/src/editor/graph_ui.rs |
| Start screen | ember2d-editor/src/editor/start_screen/ |
| Level serialization | ember2d-sim/src/level.rs |
| Project settings | ember2d/src/project.rs |
| Math utilities | ember2d-sim/src/math.rs |
| Top-level Editor↔Play orchestration | ember2d-app/src/app.rs |
| Exported-game launch (R120) | ember2d-app/src/standalone.rs |
| RPG demo + its tests | demos/rpg/, ember2d/tests/rpg_demo.rs, ember2d-editor/tests/editor_demo_levels.rs |
| Shooter demo + its tests | demos/shooter/, ember2d/tests/shooter_siege.rs; the classic 80x24 arena: ember2d/tests/fixtures/classic_shooter/ |
| Roguelike demo (generated floors, Step 9.5-3) + its tests | demos/roguelike/ (dungeon.rhai builds each floor), ember2d/tests/roguelike_dungeon.rs; the classic floors: ember2d/tests/fixtures/classic_roguelike/ |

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
- **Return a `Result` and a diagnostic.** `eprintln!` is allowed in `ember2d` and
  `ember2d-editor`, and forbidden in `ember2d-sim`.
- **A broken script must never crash, hang or close the editor.** No `unwrap` or
  indexing on values from scripts. Setting something on a missing entity does nothing.
- **Never branch on genre or look.** Add a part that any game can use.

**Editor**

- Clicks on menus and panels must never reach the canvas.
- Panels must never draw over open menus.
- Anything that destroys work asks first.

**Simulation (`ember2d-sim`)**

Saves, replays and online play all need identical results on every machine.

- No looping over a `HashMap` or `HashSet`. Use a `BTreeMap`, or sort by `EntityId`.
- No clocks, files or printing, and no random numbers except the seeded generator.
  Script loading and saves still use files; step 1-9 fixes that. Do not add more.
- No `sin`, `cos`, `atan2`, `exp` or `powf`. `math::atan2_approx` is allowed.
- Sort floats with `f32::total_cmp`.
