# Bristlebit design

How the engine is built, what is changing, and the rules it must keep.
**Written:** 2026-12-22, against `842701f` (v0.5.11). Updated 2026-12-23 for Phase 9.6 and steps 1-5 to 1-10. When a step changes the
design, update this file in the same commit.

- "Today" sections describe the code as it is.
- "Proposed" sections describe where [roadmap.md](roadmap.md) is taking it.

Bristlebit's foundation is sound and should stay: four crates, a simulation with no window or GPU in it, and scripts as the way games are built. What needs redesign before 1.0 is ownership. Game state (until step 1-5), the order of a step (until step 1-6) and player identity (until step 1-7) were each spread over several places, and most of the serious bugs in the December review come from that.

This design proposes eight changes. The first four are the ones networking and tactics games depend on, so they come before new features.

It describes the `claude` branch at `842701f` (v0.5.11). R-numbers refer to [defects.md](defects.md).

## The engine today

Five crates, about 68,000 lines with tests. An arrow means "depends on", and nothing points back up.

```mermaid
flowchart TD
  app["bristlebit-app<br/>the editor's program, switches editor and play"]
  player["bristlebit-player<br/>the program in an exported game"]
  editor["bristlebit-editor<br/>level grid, scripts, tilesets, clips, export"]
  engine["bristlebit<br/>main loop, renderer, input, audio, PlaySession"]
  sim["bristlebit-sim<br/>World, Simulation, ScriptEngine, content formats"]
  app --> editor
  app --> engine
  player --> engine
  editor --> engine
  editor --> sim
  engine --> sim
```

Three ideas carry the engine:

- **Games are data plus scripts.** A project is a folder of levels, Rhai scripts, tilesets and clips. No engine code knows which genre it is running.
- **Scripts never touch the world directly.** They read a snapshot and queue changes, which are applied after the pass, in the order of the calls. Every script in a pass therefore sees the same world.
- **The simulation is repeatable.** The same level, seed and input give the same result, and the replay test checks it.

## How one step runs

Since step 1-6 the whole order is one function, `Simulation::tick`
(`bristlebit-sim/src/simulation/tick.rs`). The window, the tests and the replay all call it. It
takes only plain input and has no clock: a tick is always 1/60 of a second.

```mermaid
flowchart TD
  subgraph host["bristlebit (window side)"]
    clock["sim.rs: 60 ticks a second,<br/>however many frames are drawn"]
    looks["play.rs: camera, particles,<br/>animations, drawing, sound"]
  end
  subgraph tick["bristlebit-sim: Simulation::tick"]
    read["read_players: this computer's keys,<br/>then on_input. Changes nothing"]
    order["1. Orders: every player's menus<br/>2. Animation waits, timers, clips<br/>3. Scenes, then on_update<br/>4. The next turn, or several<br/>5. Physics and collisions<br/>6. Walls, exits, on_collide<br/>7. The camera<br/>8. Save, then load"]
  end
  clock -->|TickInput| read
  read -->|PlayerOrders| order
  order -->|TickOutput| looks
```

- **One clock.** `StepClock` turns frames of any length into ticks. A frame runs none, one or several,
  and at most 8, so a long hitch is dropped and not made up for. A level that is being left gets no
  more ticks.
- **What the user does waits in a line** (step 1-20, `press_buffer.rs`). The system tells of presses between
  two drawn frames, and a frame can have no tick or three. So each tick takes from the front of the line what
  it can tell apart: a key that goes down is down for all of that tick, and that it came up is told in the
  next. Nothing is lost, nothing counts twice, and the order stays, at any frame rate. The mouse is where it
  was when the button went down, and the wheel says how far it was turned. Letters go along with their keys.
- **One session runs every game** (step 1-9). `PlaySession` (`bristlebit/src/session.rs`) goes from level to
  level and into saved games, for the editor's preview, a level file and an exported game alike. They
  differ in a few answers, in `Launch`: is there somewhere to go back to with Shift+F5, are changed scripts
  picked up, and do the engine's own lines show on the screen (`play/notices.rs`).
- **Players change the game only through orders** (step 1-7). `read_players` turns the keyboard and
  mouse of this computer into `PlayerOrders`: menu keys, menus opened, commands, and what is pressed.
  Scripts may read keys outside `on_input`, so everyone's go along (step 1-10, `Devices`). It runs `on_input`,
  which can only submit, handle its own menus and change the screen. `tick_with` carries out everyone's
  orders, sorted by player, and cannot tell where they came from. `tick` does both.
- **Two time modes, one order.** Real time runs all of it. Turn-based games skip physics, and look for
  collisions only after a turn was taken.
- **Animations hold up one turn.** In a turn-based game an actor's next turn waits for its own
  `animate_…`, counted in ticks in `SimState`. Everything else goes on. Nothing waits in real time.
- **Saves are written last,** so a save is always the game between two ticks.
- **Looks have their own speed.** The drawn camera, shake, particles and animations move with the screen in
  turn-based games, and with the ticks in real time.
- **The rules never see the screen** (step 1-8). A project has a view size, such as 640×360. The window
  draws it as big as fits, and the simulation is not told how big the window is.
- **The picture fills the screen and keeps its shape** (step 1-21). `Scaling` in a project's settings: "Fill the
  screen", which is also what a project without the setting does, or "Whole numbers only". Nobody ever sees more
  or less of the level. When a whole number of times fits, to within a pixel or two, the picture is exactly that.
  Otherwise the world is drawn at the next whole number in a picture of its own, and each pixel of the window
  gets the average of what it covers (`renderer/backend/shrink.rs`). So every pixel of the art is as big as every
  other, and nothing shimmers when the camera moves. HUD, menus and dialogue come after `Renderer::begin_text`:
  they are drawn on the window itself, at its own pixels. What is left over has the background colour.
- **A character without a background stands on its ground** (step 1-21). Whoever draws a map tells `renderer/behind.rs` what
  is in each cell, from the back to the front. A character then gets the colour there as its own background, and one between
  two cells gets each part from the cell under it. The editor's map uses the same code. Nothing of it is in the simulation.
- **The game has its own camera,** moved once a tick (`simulation/camera.rs`). Scripts read that one. What
  `on_input` asks of the camera is kept beside it, and moves only that player's screen while it is asked.

In turn mode, the scheduler picks the actor with the earliest due time. A player's `on_input` queues a command, `on_turn` carries it out, and the cost of the action sets when that actor is due again.

## Where game state lives

Since step 1-5 a running game is one struct, `SimState` (`bristlebit-sim/src/state.rs`). `Simulation` owns it, and a save is that struct with a version number and the level's path in front. The rule is short: **a value that can change what happens in the game belongs in `SimState`.**

| In `SimState`, so in every save | Not in it | Why not |
| --- | --- | --- |
| World: entities, components, tilemaps, fog, exits, which player controls each actor | The level file, layers, project settings | Read again from their files on loading |
| Globals, persistent values, clips | Compiled scripts, and the copies scripts read | Built again from `SimState` |
| Scheduler, turn number, step count, waiting commands | `set_local` values, such as a cursor | They belong to one screen and never affect the rules |
| Random stream, timers, scripts waiting for `on_start`, how long turns wait for animations | HUD drawings, sounds, particles, shake, where a player's own `on_input` has moved the camera | Presentation |
| Objects whose script stopped with an error, scripts made from node graphs | How far an animation has been drawn (`PlayState`), key presses that are not orders yet, which players sit here | Presentation, input, and what differs between two computers |
| Scenes, every player's menus and dialogue, the camera's settings and place | | |

- **Passes borrow, then give back.** A script pass takes the maps out of `SimState`, and `apply_ctx` puts them back. `ScriptEngine` keeps nothing of the game between passes.
- **Persistent values go from level to level** through `GameState::take_persistent`. Everything else in `SimState` starts fresh with each level.
- **The random stream is our own code** (`random.rs`). It gives the same numbers as the library generator used before, which could not be saved.
- **Files belong to the host** (step 1-9). The simulation asks its `LevelSource` for every level, script,
  tileset and save, and opens none itself. In a real game that is `ProjectFiles`
  (`bristlebit/src/level_source.rs`): saves go in the project's folder, and in a preview the level being
  edited stands in for its file, saved or not. `bristlebit/src/files.rs` does the reading and writing.
- **Old saves:** a save with no version number is brought up to date in `save.rs`. Format 1 (steps 1-5 and 1-6) had one set of menus, which become player 0's. One from a newer version is refused, and the running game carries on.
- **What a collider hits** (R210) is a type of its own, `CollisionMask` in `layers.rs`: `Everything`, or `Only` a list of
  layers, where an empty list hits nothing. Tiles, the player and `Collider` all use it. Two colliders meet only if each
  hits the other. In files it is `"everything"`, `"nothing"` or a list, since level format 10 and save format 4. A plain
  empty list, as in scripts and older files, is read as everything, always through `CollisionMask::from_list`. A cell of
  the tilemap has a layer and no mask, so only a tile that hits everything is baked into it.
- **The check:** `bristlebit/tests/save_and_continue.rs` plays the roguelike and Ember Front on for 500 ticks from a save, next to a game that was never saved, and compares every value. `save_at_any_moment.rs` does it with all four demos and the recorded keys: ten saves in each, and every tick compared. What belongs to one screen is in no save: after Continue the cursor of Ember Front is back at its start and nothing is picked.

A script call reads and writes in two halves:

- **Reads** come from a `WorldSnapshot`, rebuilt each step and again for each extra AI turn in that step.
- **Writes** go into one list, `Write` (`scripting/writes.rs`), and are carried out in the order of the calls (step 1-10). Before, they went into 43 separate fields, applied one kind at a time. Three things have lists of their own, because they never affect the rest: tiles with the field of view, scenes with menus, and what only the screen or the speakers get. Of a global or persistent value, only the last one counts.

**Scripts share files** with Rhai's own `import` (step 1-10, `scripting/shared_files.rs`). The files are read through the `LevelSource` and compiled into the script that uses them, so a mistake in one shows when the level loads.

**An error stops one object** (step 1-10). A script that runs for too long stops for all of them, since a hundred objects each trying an endless loop would freeze the game.

## Levels

Since step 1-19 (level format 11) a level is three things (`bristlebit-sim/src/level/`):

| | What it is | In the game |
| --- | --- | --- |
| **Ground** (`TileRecord`, `ground.rs`) | What the brush paints: a look, solid or trigger, a tag. One tile for each cell and layer. It never has a script, an exit or a turn | One tilemap (`bake.rs`). Triggers and animated tiles are an entity each, drawn just under the objects of their layer |
| **Objects** (`ObjectRecord`, `object.rs`) | Everything else, with a name, a body size and a draw order. One can stand on the ground of its own cell and layer | One entity each |
| **Spawns** | Named places | Where a transition arrives, and `get_spawn_point` |

- **The order of the objects is kept,** in the file and in the editor. They are made in that order, after the ground, and it decides who
  comes first at an equal turn time and what `find_by_tag` finds.
- **A player is an object whose actor a player drives** (`ActorRecord::player`), and nothing else makes it one. There may be none, or several. Nothing in
  the engine makes a player by itself.
- **Entering a level** at a named spawn moves player 1's object there (`LevelData::enter`): the one tagged "player", or else the first. Without a
  name it starts where it stands. `"player"` is the name of that place for scripts and exits, as it was before.
- **At equal draw order the ground is drawn first** (`DrawList`), so an object is never hidden by the tile it stands on.
- **A solid object is on the collision layer it says,** or on none. Only the ground has the old rule that a solid tile without a layer is on "solid".
- **Older levels** are read by `old.rs`, and only there. What did something becomes an object, in the same order, and the player the last one.
  `bristlebit/tests/recordings.rs` plays whole games in levels of format 10 and compares every tick with the engine of that day.
- **The version is read before the rest** (R190), so a file from a newer engine says so whatever is in it.

## Where the design strains

One weak point is left. Seven more are gone: state without a single owner in step 1-5, a step split across crates with two clocks in step 1-6, rules that knew who was at the keyboard and menus shared by the whole game in step 1-7, rules that could see the screen in step 1-8, two copies of the play loop in step 1-9, and an editor with no idea of a document in step 1-15. Rows marked "new" were found while writing this design, by reading the code, and are not in the review.

| Weak point | What it causes |
| --- | --- |
| **An entity can be described two ways:** `ObjectRecord` in a level, and script spawn calls. There was a third, `PlayerRecord`, until step 1-19. | No clean home for a large cast of units |

## Proposed design

The simulation becomes one function over one state. The crates stay as they are; what moves is who owns what.

```mermaid
flowchart TD
  host["Host: window, network, replay or test"]
  subgraph tick["Simulation::tick, 60 a second in both time modes"]
    order["1. Commands from each slot<br/>2. Timers and clips<br/>3. Scenes, then on_update<br/>4. Next turn, if due<br/>5. Physics and collisions<br/>6. on_collide and level exits<br/>7. Save or change level, last"]
    state["SimState<br/>world, scheduler, counts, random, timers,<br/>globals, persistent values, scenes, camera, clips"]
    order --- state
  end
  out["Presentation and files"]
  uses["Save, reconnect, desync check, replay test"]
  host -->|TickInput| order
  order -->|TickOutput| out
  state --> uses
```

### Core: before new features

**1. One `SimState`.** Move every value that affects the game into one serializable struct. `ScriptEngine` keeps only compiled scripts and its Rhai engine. Saving writes the struct, with a version number, so a new field is saved without anyone remembering to add it. *Done in step 1-5; closed R126, R127 and R139.*

**2. One `tick`, one clock.** Move the order from `bristlebit/src/sim.rs` into the simulation and run it 60 times a second in both modes. Turn mode still skips physics. Saves and level changes happen last, after the turn is paid for. *Done in step 1-6; closed R125, R128 and R148.*

**3. Player slots.** Replace `Local` and `Remote` with `Player(slot)`. The host knows which slot is yours. `on_input` may only submit commands or open that player's own menus, so those orders are the only thing sent over a network. *Done in step 1-7; closed R142 and R147.* `bristlebit/tests/player_slots.rs` plays a match on two computers without a network: it passes only the orders across, and compares the whole game after every tick. A `team` on each actor waits for step 4-1, which is the first to use it.

**4. Rules never see the screen.** Give each project a fixed view size, such as 640×360. Animation waits are already counted in ticks inside the simulation (1-6). Scripts then read the same numbers on every machine. *Done in step 1-8.*

### Around the core: each one stands alone

**5. One `PlaySession`, with files on the host side.** The editor preview and the standalone game share one object that starts, loads and switches levels. It loads the next level fully before letting go of the current one. All reading and saving goes through `LevelSource`. *Done in step 1-9; closed R141.* `bristlebit/tests/play_session.rs` plays one game as a preview, as a level file and as an exported game, and compares everything a save holds.

**6. Entity definitions.** One named record describes a thing: sprite, collider, script, stats, team. An object in a level and `ctx.spawn("goblin", x, y)` all point at it, with optional overrides. This is the unit catalogue and most of prefabs.

**7. A script contract worth freezing.** Put all writes in one ordered list, so calls apply in the order they were made. Allow shared script files, so one damage formula serves the forecast, the attack and the enemy AI. One script error stops that entity, not every entity using the script. *Done in step 1-10; closed R137 and R149, and R178 to R182.* `bristlebit/tests/script_contract.rs` checks all of it.

**8. Editor documents.** Levels, scripts, clips, tilesets, the palette and the project settings are each a document with a file, an unsaved mark, undo and a save. Closing, renaming and overwriting are checked in one place. *Done in step 1-15; see "Documents" below.*

### What should not change

- **The four crates and the no-window rule.** They held up for over 200 commits.
- **`World` as plain ordered maps.** An ECS library would add speed you do not need: 293 entities cost 2.7 ms a step, and most of that is script time.
- **Snapshot reads.** They cost 0.29 ms in the same test and keep scripts predictable.
- **The tilemap, scene stack, own editor chrome and own renderer.** All are working and tested.

The order of work is in [roadmap.md](roadmap.md). Changes 1 to 5, 7 and 8 are its Phase 1, and change 6 is part of Phase 3.

## Making games: three ways in, two looks out

People can build with events, a node graph or scripts, and mix them in one project. All three use the same actions, so none of them falls behind when the engine grows.

```mermaid
flowchart TD
  events["Events"] --> cat
  graph1["Node graph"] --> cat
  scripts["Scripts (Rhai)"] --> cat
  cat["Action catalogue<br/>each action described once"] --> state["SimState"]
  state --> ascii["ASCII look"]
  state --> sprites["Sprite look"]
```

### Looks

A look is a project setting that chooses how things are drawn. It never changes speed, collisions or turn order, so one game can be played in either look.

- **Most of the data exists.** A placed tile already stores a character and can also store a sprite. Today the sprite replaces the character when the level loads; the change is to keep both.
- **Units stay the same.** Gravity, jump height and speed are measured in world cells, never in pixels or characters.
- **ASCII gets its own choices:** tall or square cells, and smooth movement or stepping from cell to cell. A roguelike suits stepping and a platformer suits smooth.
- **Mixed stays possible.** Each object can override the project's look.

### Events

An event belongs to an object, an area or the whole project. It has one or more pages, and each page has conditions, an appearance, a trigger and a list of commands. When several pages qualify, the highest-numbered one is used, as in [RPG Maker](https://rpgmakerofficial.com/product/MZ_help-en/01_09_03.html), so its users will feel at home.

| Part | First version |
| --- | --- |
| Triggers | Action button, touch, enter area, automatic, background, timer, signal, a stat reaching a set value |
| Conditions | Switch, variable, the object's own switch, item held, definition present |
| Talking | Show text, show choices, enter text or a number |
| Flow | If/else, loop, wait, call a shared event, stop |
| Memory | Set switch, set variable, give or take item |
| World | Move along a route, change level, create, remove, change appearance or behaviour |
| Presentation | Sound, music, camera move, shake, fade |
| Advanced | Send signal, open scene, run script, save |

Three design rules make events dependable:

1. **Events are run directly, not turned into scripts.** A Rhai function cannot pause halfway, but "show text, then wait" must. The runner keeps its place in the list instead.
2. **That place is part of `SimState`.** Saving mid-conversation, replays and online play then work without extra code.
3. **An object's own switches are stored by level and object,** outside the level itself. That is why an opened chest stays open when you come back.

## UI kit

The engine has its own small set of UI parts, `bristlebit::kit`, shared by the editor and by games (step 1-11). It adds no new libraries: it builds on `UiPainter`, which draws text, images and framed panels in the `bristlebit` crate.

One call places a control, draws it and reports what the user did. The whole main screen of the editor is made of it since 1-16. So is every page since 1-17, and the start screen since 1-18. The text of a script and the nodes of a graph are drawn by themselves, with the kit's sizes and colours. `ScriptLayout` and `graph_layout.rs` tell drawing and clicking alike where everything is. What a menu, tab, button or key asks for is carried out in the step after the frame (`run_action`), because some of it opens a window of the system. `can_do` says which lines of the menus work now. The others are grey, and choosing them does nothing: whatever changes the level needs the map on the screen (R221). `cargo run --example ui_kit` shows every part, and its first page is picture 04.

**How it is used.** The host keeps one `KitState`. Every update step it hands over what was pressed (`waiting.gather`). While drawing it calls `begin`, then the parts, then `finish`, which draws lists and windows over everything else. One frame gets one press or release of the mouse, and Tab by itself: what came right after it is for the next frame (`KitInput::earlier`), so no part has to think about clicks that are shorter than a frame. An answer comes while drawing, so a host that keeps an undo history takes the answers in the next update step, as the Inspector does with `Answers`.

**Several panels.** A host whose areas can cover each other calls `KitState::zone` before it places each one. Only the zone on top gets the mouse, and Tab and the arrows go round inside one zone. A zone can also leave the keyboard alone, which is what a tool bar wants. In the editor `kit_panel_at` says which panel that is, for drawing and for input.

**Sizes.** One unit of the kit is one pixel of the pictures in `ui/`, at a UI scale of 1. All measures and colours are in `kit/style.rs`.

**When nothing moves, nothing is drawn.** `GameState::is_still` says whether anything on the screen moves by itself, and a game never says so by default. `engine/rest.rs` then waits for a key, the mouse or the window, and draws three frames after each, because a part may answer a frame late.

| Group | In 1.0 |
| --- | --- |
| Layout | Row, column, split, scroll area, folding section, tabs |
| Controls | Label, button, checkbox, choice, number, slider, text field, dropdown |
| Showing data | List, tree, table, image, progress bar |
| On top | Menu, tooltip, dialog, message |
| Shared behaviour | Mouse, keyboard and gamepad focus, copy and paste, drag and drop, themes, UI scale |

That is 23 parts. The editor alone also needs docking panels, the script editor and the node canvas, which stay outside the kit so that games do not carry them.

**Left out of 1.0:** rich text, animation, charts, typing for languages that need an input method, and screen reader support. The last two matter for a public tool, so they come first after 1.0.

### Keeping it light and solid

- **Light:** nothing is redrawn when nothing changed. Only rows in view are laid out, so a list of 10,000 items costs the same as one of 20.
- **Small:** at most 200 KB added to an exported game.
- **Solid:** no size, text or value can crash it, which is the R165 kind of bug. Every part has tests that run without a window.
- **Limited:** a new part goes in only when two screens need it.

## Panels

Each panel has one job, and each job has one panel. There are six, in fixed places around the work area.

| Place | Its job | Panels |
| --- | --- | --- |
| Left, top | What is in it | Hierarchy |
| Left, bottom | What you can add | Palette on the map, Commands for events, Nodes for graphs |
| Middle | What you work on | Map, event, graph, script, table, tileset, clip, settings, help |
| Bottom | Things to look up | Files, Console, Watch |
| Right | What you picked | Inspector |

Built in step 1-13 (`bristlebit-editor/src/editor/panel/`), except Watch (5-10). Watch is new: switches, variables, speed and turns while the game runs. The Commands and Nodes lists are the Palette with other contents, not extra panels. In the Data tab, the left side holds the tables and their rows.

What goes away:

- **Stats.** It counted tiles by tag, so tiles with no tag all showed the same number. Gone since 1-13.
- **The Script Editor panel** (gone since 1-13), **and the palette, tileset, clip and project dialogs** (gone since 1-17). They are pages in the middle now, with the Inspector beside them. A script opens only in the Script tab, never beside the map.
- **Pop-up text boxes.** Values are typed in the row itself. Only a new name or size still has a window, because there is no row for it yet (since 1-17).
- **The Layers and Theme menus.** Layers are on the tool strip, and themes in Editor Settings (since 1-16).

Rules for the panel system:

1. **Only a panel you can see takes the keyboard, the mouse or the wheel.** One function answers "which panel is here", and it uses the panels that were drawn.
2. **A side can hold two panels stacked, or several as tabs.** The bottom holds tabs.
3. **A dropped panel becomes the visible one.** Boxes show where it can land before you let go. Away from every box, it floats.
4. **Text is always cut at the panel's edge, and every list scrolls.**
5. **The layout is saved for each tab.** Reset Layout puts it back. It is saved by itself after every change, in the user's preferences and not in the project, so there is no Save Layout.
6. **A panel keeps its place** while it floats, is shrunk to the edge or is closed, so it always has somewhere to go back to.
7. **A press that starts on a panel never reaches the map**, also when the mouse is moved there.

## Pages

A page fills the window between the bars: the map, a script, the graph, the tile editor, the tilesets, the clips, and the two pages of settings (`editor/pages.rs`, since step 1-17). A question or a text box is a window, which lies over a page and leaves it as it is.

- **Each page has its own panels** (`PageId::panels`) and remembers its own layout. The work area is `PanelId::Viewport` on all of them.
- **`can_do` is the one place that says which action works on which page.** It lists every action and has no "all others", so a new one does not compile until somebody has decided. A line of a menu that would do nothing is grey, and its key does nothing.
- **Leaving never saves and never loses anything.** A page shows documents, and those stay open.
- **`mode` says what the user is doing, `page` where.** `settle_page` lets the second follow the first, once after each step.
- **Text that is still being typed is not lost.** A page notes which field has the keyboard and what it is for (`Typed`). `enter_typed_text` puts it there before anything that saves, closes or leaves.
- **A window gives back what it interrupted** (`editor/windows/`), on Escape, the X and Cancel. It keeps the keyboard wherever the mouse is, and the press that opened it does nothing in it.
- **The page of the scripts reads the text by itself** (`editor/script_code.rs`), for the colours, the list of functions, the search and the help. Rhai's own reader stops at the first mistake, and a script that is being typed has one most of the time. Only what is wrong comes from Rhai.
- **The help beside a script is one lookup, from a function's name to its text** (`editor/script_help.rs`). It takes both out of the script reference, which is built in, and shows only what that says: a function without a text has none, and never that of another. A word after `ctx.` is asked of the engine; of any other only the name shows. **Step 3-1 replaces this file** with its description of each function.
- **The page of the graph belongs to one object in one level** (`GraphAt`), because a graph has no file and no undo of its own. When the object or its graph is gone, the page goes to the map and says why (`check_graph`, after every step). Undo there looks at the next step first, and takes it only if it changed this graph and nothing else.
- **A node's place in the file is in cells** of the old letters. What a cell is on the screen is only decided in `graph_layout.rs`, and chosen so that a node fits where it was when nodes were drawn in letters. A change there must keep that, or old graphs get nodes that cover each other.
- `tests/editor_pages.rs` tries every line of every menu and every key on every page, and every way of leaving one.

## Documents

Everything open in the editor that has a file is a document (`bristlebit-editor/src/editor/documents/`, named by `DocId`).

- **Several at once.** `Open<D>` holds the open levels, scripts and clips, one of them in front. It stands for the front one, so `self.level.grid` is the grid on the screen. Going to another asks nothing, because nothing is lost. Levels have tabs above the map, tilesets above their sheet, and scripts above their text. Each script keeps its own cursor, scroll position and undo. Clips have a list, because the tabs above their sheet are the tilesets.
- **Objects have names, and what a tile was painted with is a guess.** A level does not say which palette entry a tile came from. `palette_entry` (`editor/names.rs`) takes the first entry that would paint the same tile. The group of an object, such as People, is found in the same way (`object_entry`). Step 3-2 replaces the guess with a real link to a definition.
- **An object has a number while its level is open** (`ObjectId`, `editor/grid.rs`). Moving, renaming and changing it keep the number, and undo gives it back. It is not in the file: 3-3 needs an identity that is.
- **Ground and objects have a command each.** So a change to one cannot touch the other by accident, and what is meant to change both, such as cutting an area, is one step made of both.
- **Groups** such as Ground and People are a word on each palette entry (`group` in `project.palette.ron`). The Palette and the Hierarchy use the same ones. What has none stands under Things.
- **Hidden and locked layers** belong to the open level in the editor, like its scroll position, and never to its file (`editor/layers.rs`).
- **The mark is never set.** Each state of a level has a number, and the saved one is remembered (`History`). The small documents are compared with what their file holds (`Watched`). Undoing back to the saved state therefore clears the mark by itself.
- **Noting changes.** A level's changes are `Command`s, noted with `level.record` or made with `level.change`. The palette, settings, clips and tilesets are looked at once after every update step, so no code can forget to say that it changed something.
- **One place for files.** `documents/saving.rs` saves, reads again, replaces and deletes, and `naming.rs` beside it does New Level, Rename and Save As. All three take a name, with a folder of the project in front if wanted, and nothing that is typed leads out of the project (R236). `save_docs` takes a list and what to do afterwards. When it has to ask something, the rest of the list waits in the question (`Pending`).
- **Other programs.** `DiskCopy` remembers what a file held. If that changed outside, a document without changes is read again when it is next opened, played or saved, and one with changes asks before it is saved.
- **F5** plays what is on the screen. The level in front goes with the order to play, and the other unsaved files, tilesets included, go in `UnsavedFiles`, which `ProjectFiles` looks in before the disk.
- **Names other files use.** Tiles, palette entries, clips and scripts name a picture as `tileset:picture`, so a new name or none leaves them without it. `uses_of_picture` (`editor/uses.rs`) looks in open files as they are on the screen and in the others on the disk, and the question lists what it finds. `uses_of_file` does the same for a level, a script, a clip, a tileset and a picture file, before one is deleted and before a level is renamed (R235, R245). A name means the file that the game would find: beside the level first, then in the folders above it. A script can put a name together itself, which no search finds; the question says so. A tileset or a clip that has a file cannot be renamed yet, and undo does not bring back a name from before its first save (`Watched::rewrite`). All of it waits for "rename and update everywhere" in 5-11.
- **A frame of a clip is a name** of a picture that is saved in a tileset, and all frames of a clip are from one. When the picture is gone, the frame stays in its place and says so, because leaving it out would change the clip. The game does not play a clip with a missing picture.
- **Which one Undo means:** the document on the screen. With the map that is the one clicked in last, the map or the palette. When the palette has nothing left to undo, it is the map.

## Projects and the start screen

The start screen (`editor/start_screen/`) has two pages, the projects and New Project. It never opens an editor or a game itself: it ends with a `Transition`, and `bristlebit-app` does that. While a game that was started there runs (`Launch::StartScreen`), it waits underneath, as the editor does during F5. What it knows about projects is in `editor/projects/`, which draws nothing but their pictures.

- **It only reads, with two exceptions:** Create on New Project, and a yes to "make a project here?". Both go through `projects/making.rs`.
- **Making a project works completely or leaves nothing.** Every file and folder it makes is noted, and exactly those go away again when something fails. It never writes over a file, and never removes a folder that has something in it. `project.ron` comes last, so half a project does not look like one.
- **No project inside another one** (`projects/nesting.rs`, R232), because a level belongs to the nearest `project.ron` above it. A folder in a project leads to that project. A folder that holds projects cannot become one. Those that are nested already still open.
- **The page shows the folder before it is made.** If that name gets used in between, Create shows the new one first.
- **The list of recent projects is a file of its own** (`recent_projects.ron`, beside the editor's settings). Every change reads the file, changes it and writes it, so two open editors do not undo each other. The editor notes in it which level is open.
- **A project opens on the level that was open last, else the one the game starts on, else the first.** One that cannot be read is passed over, and the editor says so. Play never does that: another level would not be the game.
- **Demos are only copied**, without saved games, and their `preview.png` stays behind. They are looked for beside the program, and in the repository while it is being developed (`Places`).
- **A save outside the project's folder belongs to one project** (R230): to the one its level is in, and never to a project that is younger than it.
- **What comes with the program is looked for beside it,** then in the repository, then where it was started: themes and their font as well as the demos (`with_the_program`, R170).
- **The window** is never larger than the screen and stands in its middle. The editor's comes back where it was left, if that is still on a screen (`engine/place.rs`, and `window` in the settings).
- **Tests bring their own folders.** `Setup` holds everything that comes from outside: Documents, the demos, the list, the settings, and what is asked of the system. Only `bristlebit-app` asks for the user's own.

## Online play

Online play is off until the developer turns it on in project settings. They then choose one way to connect, or both.

|  | A player hosts | The developer's server |
| --- | --- | --- |
| Who runs it | The host's own computer | A small server the developer runs |
| How players join | A list of games on the same network plus saved addresses, or a new address typed in | An invite code such as FOREST-42, a list of open games, or both, as the developer chooses. Works from anywhere |
| Setup | None for the developer. Over the internet, the host sets up port forwarding once, with steps shown in the game. A few providers do not allow it, and those hosts need the server option | The developer keeps the server running. Players set up nothing |
| When it stops working | When the host leaves | When the server is off |

Three rules keep the two choices the same underneath:

1. **Both carry the same messages.** Players send commands, and every computer runs the same simulation. Only the connection differs, so events and scripts cannot tell which one is in use.
2. **The server never runs the game.** It gives out codes, can list open games, and passes messages along. One server program works for every Bristlebit game, and it stays small.
3. **The network code stays out of the simulation.** It lives on the host side, beside the window and the files.

Step 1-7 built the seam for this: `read_players` on each computer, the orders sent across, then `tick_with` with everyone's. Four things are left for Phase 6:

- **Delay.** Orders are read and carried out in the same tick today. With some ticks between, a menu opened in `on_input` needs an id that nothing else can have taken meanwhile.
- **Trust.** A player can only touch their own menus, but a command is not checked against who sent it, nor whose keys the `Devices` in an order say they are.
- **Size.** Every order holds the mouse and the keys that are down, so there is one every tick. Send only what changed.
- **Scenes** are shared, and Escape opens the pause menu on one computer only (R183).

Both refuse to connect players whose game versions differ. Both treat everything that arrives as untrusted: a command is checked against the rules before it runs. Codes run out when a game ends, and the server limits how fast anyone can guess them.

## Exported games

Since step 1-12 an exported game holds a program of its own, `bristlebit-player`, and nothing of the editor. Export copies it from beside the editor and names the copy after the game. It plays the project in its own folder and ignores whatever else it is started with.

Sizes are for the program alone, on Windows, without debug information. A megabyte is a million bytes. Linux has not been measured since.

| Build | Size | Zipped |
| --- | --- | --- |
| Before: Bristlebit itself, editor and all | 23.7 MB | 8.9 MB |
| The player, optimised as before, reading only PNG, JPEG, BMP and GIF | 17.5 MB | 6.4 MB |
| **The player as it is built now**: the whole program optimised as one | **15.4 MB** | **5.9 MB** |

That is 35% smaller. The editor is built in the same way and had 19.0 MB then, 7.4 MB zipped. After step 1-20 the player has 16.0 MB (5.7 MB zipped) and the editor 19.7 MB (7.2 MB zipped), and after 1-21 they have 16.0 and 19.8 MB. It costs no speed. These are times in release builds on the developer's computer, the middle one of three runs. The benchmark (`bench_sim`) plays the same ticks each time.

| What | Before | Now |
| --- | --- | --- |
| One tick of the shooter's stress level, 301 things moving | 2.79 ms | 2.66 ms |
| One turn in Depths of Ember | 0.082 ms | 0.079 ms |
| One turn on the old roguelike's second floor | 0.063 ms | 0.058 ms |
| The running stress level, drawing included: work of the main thread per second, middle one of seven runs | 1,004 million cycles | 1,019 million cycles |

The last line says "the same": single runs were between 953 and 1,170.

- **Speed comes before size,** because games should run well on old computers. Nothing is optimised for size alone. The player got small enough without it.
- **A crash can still be caught** (`panic`), although turning that off would save space. Rhai's `sort` needs it when a script's comparison contradicts itself, and so do the window and graphics libraries.
- **Each program is built by itself** (`scripts/build.ps1`, `build.sh`). In one command, Cargo gives the libraries that both use the features that either asks for. So the player's program is left out of `cargo build --workspace`, and `check.ps1` tests that and what it depends on.
- **The editor knows a player that fits** by a stamp in its file: version, level format, save format and script API (`player_program.rs`). Another one, or none, is refused before anything is written. During development Export also says when the player is older than the editor.
- **The same pictures everywhere.** `IMAGE_EXTENSIONS` lists the four kinds, for the editor, F5 and exported games. A test fails when the decoders that are built in are not those.
- **It never starts another level than the right one.** The start level is found as Play on the start screen finds it (`start_level.rs`). If that one or `project.ron` is damaged, or there is no game beside the program, a window says what the player can do.
- **Export looks at the whole game** (step 1-20, `simulation/check.rs`). It compiles every script and every graph and looks for every exit, spawn and script an object names, without playing anything. It says SUCCESS only when nothing is wrong. What a script loads by a name it puts together cannot be checked.
- **The engine says nothing on the screen of an exported game.** Errors and warnings go in a file, `problems.log`, which is made beside the game only when something goes wrong (step 1-21). Where a game may not write there, it is `<game> problems.log` in the system's folder for temporary files.
- **A released program opens one window** (step 1-21): no console beside the editor or a game. A development build has one. `bristlebit/src/report.rs` is the one place where the engine says something to whoever looks for it: in the file, and in the terminal the program was started from. The editor's file is `editor.log` beside its settings (`%APPDATA%\Bristlebit`, or `~/.config/bristlebit`). It begins anew in each run that has something to say, and ends at 200 KB. The program joins that terminal only while it writes a line, because Ctrl+C or closing the terminal would end the editor with it, unsaved work and all.
- **A crash says so in a window,** in the editor and in games, and is in the file. Before, the console closed with it.
- **What a player can still reach of the engine** in an exported game (step 1-21, looked through one by one):

| What | When | Why it stays |
| --- | --- | --- |
| F11 | Always | Fills the screen, and brings the window back |
| The menu PAUSED, with Resume and Quit Game | Escape, in a game without a `scenes/pause.rhai` of its own | Without it a game could only be left by the X of its window. A game with its own scene never shows it |
| How menus and dialogue look, and the keys that move in them | `menu_open`, `draw_dialogue` | The game asked for them. Their look is the game's own from 2-6 on |
| A magenta square | In place of a picture that is missing or damaged | It marks a hole. Export does not look for pictures yet |
| A box in place of a letter | A letter that the engine's font does not have | It marks a hole |
| A window of the system | The game can't start, or had to stop | Nothing else could say so |

  F3 and Shift+F5 do nothing there, script files that change are not loaded again, and what is typed after the program's name is ignored. A level started by its name (`bristlebit my.level`) counts as testing.
- **Export names what does not belong.** Files that an earlier export left in the folder, and saved games in it, are listed and never deleted.
- **The editor is only a part of the size.** Graphics, scripting, sound and windowing are most of the rest, and every game needs them.
- **Optional parts could go further.** A game with no sound or no gamepad support could leave those out, but each option is one more version to test. Measure first.

## Gaps for other kinds of 2D game

Top-down, grid and turn-based games are well covered. Platformers, physics games and effects-heavy games are not. These gaps apply to both looks, because characters and sprites already share one renderer.

| Gap | Today | Games it blocks | Priority |
| --- | --- | --- | --- |
| Platformer movement | Velocity and box collisions; no gravity, ground check, one-way platforms or slopes | Platformers, metroidvanias | High |
| Input actions | Scripts name physical keys; no rebinding, mouse wheel or text entry | All, for players who need other controls | High |
| Player settings | Scripts cannot set volume, fade music or go fullscreen | Any released game | High |
| Sprite rotation and transparency | The renderer can rotate; sprites have no angle or alpha | Shooters, racing, most effects | High, small |
| HUD in pixels, with images | HUD draws on the character grid, text and boxes only | Anything with icons or portraits | High |
| Particles, parallax, screen fades | Particles are single characters; the others do not exist | Polish in every genre | Medium |
| Autotiling | Each wall or grass edge is placed by hand | Large sprite maps | Medium |
| Circle shapes, bouncing, joints | Boxes only | Pinball, physics puzzles | Low |
| Lighting and custom shaders | One built-in shader | Horror, stylised looks | Low |
| Web and mobile export | Export copies the program for the current system | Browser and phone games | After 1.0 |

Phase 2 covers the High rows and the effects. Its platformer demo, playable in both looks, is the proof.

## Visual scripting

Step 1-4 fixed the bugs that made simple graphs fail. A counter, a score and a dice roll now work when built in the editor. No demo uses the node graph yet.

### How it works now

- **The level file keeps the graph.** When the level starts, the graph becomes a Rhai script, joined with the object's own script file if it has one. They cannot both define the same event function; that is reported by name.
- **Variables belong to the object.** They are stored with `set_var`, start at 0, last between steps and go into saved games. Globals and persistent values that were never set also count as 0.
- **An action sees what the actions before it stored,** although the engine applies a script's writes after the script ends. This covers one event of one object. Two objects that change the same global in one step use Add to Global or Add to Persist, as scripts use `add_global`: with Set Global one of the two is lost (R178).
- **Values convert on the way in.** Numbers fit whole-number inputs (the fraction is dropped), text inputs (5 shows as "5") and conditions (0 is false). Text plus a number joins them.
- **A random node rolls once per event,** however many wires leave it.
- **Several wires may lead to one action, and several may leave one output.** They run in the order drawn. Drawing the same wire again removes it.

**Graphs survive saving.** Since step 1-5 a save holds the script made from each graph (`GraphScript`), so graphs go on after loading. An object's own script file is read again from disk and joined on. Correcting a graph therefore does not reach games already saved, but correcting a script file does.

### Missing

There are 65 kinds of node, which reach about 55 of the 206 differently named script functions. Nothing covers sprites, animation clips, turns, tiles, menus, scenes, gamepads or pathfinding. There are no loops or reusable functions, and actions such as Set Position only affect the graph's own entity.

### Proposed redesign

1. **Fix the bugs first.** Done in 1-4 and 1-5.
2. **Describe each script function once:** name, inputs, types, category and help text. Build the Rhai registration, the node and the documentation from that entry, so new functions get a node without extra work.
3. **Type the connections.** Colour them by type, convert numbers automatically and refuse wires that cannot work.
4. **Add a Target input, loops, and the `on_input` and `on_turn` events.**
5. **Show errors on the node that caused them,** with live values while previewing.
6. **Rebuild one demo with graphs only.** That is the test that it works.

In the plan, item 1 is steps 1-4 and 1-5, item 2 is step 3-1, and the rest is step 5-4.

Items 2 to 6 have not been prototyped.

## Rules the engine must keep

Each rule names what enforces it. A rule marked with a step is not true yet.

### The simulation is repeatable

| Rule | Enforced by |
| --- | --- |
| No looping over a `HashMap` or `HashSet`; lookups are fine | `bristlebit-sim/clippy.toml`, review |
| Random numbers come only from the seeded generator | `bristlebit-sim/Cargo.toml` leaves out system randomness |
| No clocks, files or printing inside `bristlebit-sim` | `scripts/check.*`; no file in the crate is exempt since 1-9. For scripts, `timestamp()` and `sleep()` are errors (`refuse_clocks`, R180). Rhai's own `print()` still writes to the program's output (R191) |
| No `sin`, `cos`, `atan2`, `exp` or `powf`; use `math::atan2_approx` | Review |
| Sort floats with `total_cmp` | Review |
| Drawing never affects the rules | `TickInput` has no window or camera in it; `bristlebit/tests/camera_script.rs` |
| A player changes the game only through orders | `scripting/input_pass.rs`, `bristlebit/tests/player_slots.rs` |
| The game runs at the same speed on every screen | `bristlebit/tests/one_clock.rs` |
| Every value that affects the game is in `SimState` | `bristlebit/tests/save_and_continue.rs`, `save_at_any_moment.rs`, review |

### The simulation stands alone

`bristlebit-sim` depends on serde, ron, rhai and rand, and nothing else.
`scripts/check.sh` fails if that changes.

### Scripts are a contract

- `bristlebit-scripting-api.md` lists every function, updated in the commit that changes it.
- A breaking change raises `API_VERSION` and says how to update a script.
- Every function takes `1` and `1.0` alike. `Functions::add` (`scripting/numbers.rs`) is the only way to register one, and `numbers_tests.rs` calls all of them with both.
- A script can never crash, hang or close the editor.
- Setting something on a missing entity does nothing; reading returns the documented default.

### The screen of a game belongs to the game

The engine draws nothing on it that the game didn't ask for, except while testing. So an exported game shows no message, panel or name of the engine's own, and no key opens one. In F5, Play on the start screen and a level started by its name, the engine's short lines and F3 are there for whoever makes the game.

### Looks and genres are never special cases

- No rule asks which look or genre a project uses.
- New genre features are parts anyone can use, not modes.

### The editor never loses work

- Anything that destroys work asks first: `ask_to_save` for unsaved changes, `request_level_name` and `save_docs` for a name in use, `save_docs` for a file another program changed, `QuestionKind::Delete` for a file.
- Levels, scripts, palettes, clips, tilesets, settings and saves are written with `files::write_file`, so a crash part-way keeps the old file. Copied images and exported games are not.
- Clicks and the wheel go to the panel `PanelManager::panel_at` names, which is always one the user can see.
- Clicks on menus and panels never reach the canvas.
- Panels never draw over open menus.
- Every clickable thing is registered when it is drawn (`UiFrame`).
