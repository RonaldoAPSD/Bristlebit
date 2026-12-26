# Bristlebit roadmap to 1.0

**Now:** v0.5.12 on `claude`. **Next step:** closing Phase 1. The Phase gate, below, was gone through on 2026-12-25 (newest entry of [log.md](log.md)), and it waits for what Pichu reports from the list there. All of its steps but 1-14 are done. 1-14 waits for Pichu (the GitHub billing lock) and does not block the phase. **Written:** 2026-12-22.

This file holds what to do next and how far along it is. How the engine is
built is in [design.md](design.md); open bugs are in [defects.md](defects.md).

Markers: `[ ]` not started, `[~]` in progress, `[x]` done. Update the marker in
the same commit as the code, and start the commit message with the step number.
What each chat did is in [log.md](log.md); the agreed screens are in [ui](ui/README.md); the logo is in `branding/`.

Bristlebit 1.0 is an easy way for people to make 2D games, in ASCII or with sprites, whether or not they can program. This plan gets there in seven phases, starting with the fixes. It replaces the old phase numbers and the old master plan.

R-numbers are entries in the defect register.

## What 1.0 must do

- **Any common 2D genre:** roguelike, RPG, tactics, shooter and platformer each have a working example.
- **Two looks, one engine:** every one of those can be made in ASCII, in sprites, or mixed.
- **Three ways to build:** events for people who do not program, a node graph for visual thinkers, and scripts for full control.
- **Safe to rely on:** no lost work, complete saves, and projects that still open in later versions.

## The seven phases

Each phase ends with something playable that proves it worked.

| Phase | Version | What it adds | Proof |
| --- | --- | --- | --- |
| **1. Fix the foundation** | 0.6 | Bugs, complete saves, one clock, player slots, a settled script API, a UI kit, the editor's new look, smaller exports | Save at any moment, reload, and the game continues identically. Every editor screen matches its picture |
| **2. Any genre, both looks** | 0.7 | ASCII and sprite looks, platformer movement, controls, effects | One platformer, playable in both looks |
| **3. Events** | 0.8 | Event pages, commands, switches, a database | The RPG demo's town rebuilt with no scripts |
| **4. Tactics** | 0.9 | Ready-made team turns, range picking and enemy decisions, taken from Ember Front | A small tactics battle made with events only |
| **5. Easy to use** | 0.10 | Templates, autotiling, the new node graph, a safety net | A first-time user finishes a small game |
| **6. Online** | 0.11 | Two-player turn-based games | That battle, played on two computers |
| **7. Release** | 1.0 | Frozen formats, export polish, help and samples | A stranger can download it and start |

Phase 2 comes before Phase 3, so events are built once, with both looks and named controls already in place.

## One chat per step

Use a new chat for each step, not each phase. Phase 1 alone has 22 steps, and several of them are large. Each chat leaves a note in `docs/log.md` for the next one.

**To start a step:**

```
Start the next Bristlebit step. Read CLAUDE.md, the newest entry in docs/log.md, and the next unfinished step in docs/roadmap.md (a step marked [~] comes first), plus the parts of docs/design.md, docs/defects.md and docs/ui that it needs. Check that the working tree is clean and the tests pass. Then tell me in plain words what you will change, how we will know it is done, and anything I need to decide. Wait for my go-ahead before writing code. Do only this step.
```

**To end a step, finished or not:**

```
Close out this step. Run its "Done when" check, the tests and scripts/check.ps1, and show me the real results. Then update the marker and the Next step line in docs/roadmap.md, remove fixed defects from docs/defects.md and add new ones, and update docs/design.md if the design changed. Add an entry to docs/log.md, including what I should try by hand when the phase ends. Commit with the step number first, push, and while CI is off, say which commit last passed on Linux: it is tested when the phase is done, not after each step. If anything is unfinished, mark the step [~] and say exactly where you stopped.
```

**To end a phase, in its own chat:**

```
Close out this phase. Go through the Phase gate in docs/roadmap.md one line at a time and show me the result of each. List every defect still open for this phase. Collect every "try by hand" note from docs/log.md and the checklist into one short list for me to test, and fix what I report. Do not change the version, tag anything or touch main until I say the phase is done.
```

**When your own testing is finished, in that same chat:**

```
The phase is done. Bump the version, add a log entry, commit and tag it, then fast-forward main to claude and push both, as the end of the Phase gate says. Set the Next step line in docs/roadmap.md to the first step of the next phase.
```

## Phase 1: Fix the foundation

This phase adds almost nothing a player would notice. It makes everything after it cheaper, because events, saves and online play all rest on the same state and the same clock. Someone making a game does notice the end of it: from 1-11 on, the editor takes on the look of the pictures in [ui](ui/README.md).

| Step | Change | Done when |
| --- | --- | --- |
| `[x]` **1-0** | Rename the engine to Bristlebit everywhere: the code, the GitHub repository and the folder on the PC | No file, folder or screen shows the old name, and every test still passes |
| `[x]` **1-1** | Repository: `main` fast-forwarded to `claude`, Phase 9.6 tagged `v0.5.12` at `982d89c`, Rust version pinned, code formatted once, automatic CI turned off until 1-14, and the hedgehog icon from `branding/` on the program and the editor window (R40, R53, R151) | Formatting, the tests, `check.ps1` and three replay runs pass, and the taskbar shows the hedgehog |
| `[x]` **1-2** | Lost work and crashes: R123, R124, R140, R152, R153, R157, R163, R164, R165, and two found on the way: R166, R167 | Each has a named test, and closing with unsaved work asks first |
| `[x]` **1-3** | Wrong behaviour: R129 to R136, R138 | Each has a named test |
| `[x]` **1-4** | Node graph bugs: R143 to R146, and six found on the way: R171 to R176. Levels now keep their graphs (level format 8) | A counter, a score and a dice roll work as graphs |
| `[x]` **1-5** | One `SimState` holding the whole game: R126, R127, R139. Saves have a version number (save format 1) | Save, reload, run 500 ticks: identical to never having saved, in the roguelike and in Ember Front |
| `[x]` **1-6** | One `tick` at 60 a second in both time modes: R125, R128, R148, R169 | A 5-second timer takes 5 seconds at 30, 60 and 144 Hz |
| `[x]` **1-7** | Player slots that mean the same on every computer, with menus per player: R142, R147. `on_input` can only give orders (`API_VERSION` 8, save format 2) | Two simulations with the slots swapped stay identical |
| `[x]` **1-8** | Fixed view size with whole-number scaling, and a camera that is part of the game (`API_VERSION` 9). F11 fills the screen in games | A 640×360 project shows the same area at 720p, 1080p, 1440p and 4K |
| `[x]` **1-9** | One `PlaySession`; files handled outside the simulation: R141, and four more: R186 to R189. Saves go in the project's folder | The editor preview and the exported game share the same code |
| `[x]` **1-10** | Script API settled (`API_VERSION` 10, save format 3, level format 9): writes in order, errors stop one entity, shared script files, and keys that read the same on every computer: R137, R149, R178 to R182 | The four demos run on the new API version |
| `[x]` **1-11** | A small UI kit for the editor and for games, with the Inspector rebuilt on it | The Inspector works by mouse and keyboard, and an idle editor draws nothing |
| `[x]` **1-13** | The panel system: five places around the work area, two panels stacked on one side, a preview while dragging, panels that shrink to the edge, and a saved layout. Stats and the script panel are removed. Needs 1-11 (R98, R158, R159, R162) | A dropped panel is always visible, and closing and reopening the editor brings back the same layout |
| `[x]` **1-15** | Every open file is a document with its own undo, save and unsaved mark. Several levels, scripts and clips stay open at once (R90, R196 to R201, R204, R205) | One place decides what happens on close, rename and overwrite |
| `[x]` **1-16** | The main screen on the UI kit: title bar, menus, tabs, map, Palette, Hierarchy, Files, Console and status bar. The Hierarchy lists every object, and the Console scrolls and filters (R160, R161) | It matches its agreed pictures |
| `[x]` **1-17** | Every other screen that exists today, on the UI kit: Script tab, node graph, tilesets, animation clips, tile and colour editor, project settings, dialogs and text boxes. The big dialogs become tabs, and values are typed in place. The node graph gets the new look here; its rebuild stays in 5-4 | Each matches its agreed picture, and nothing in the editor is drawn the old way |
| `[x]` **1-19** | Objects, and the player is one of them. The brush paints ground and walls. Objects are created, dragged, named, copied and deleted, and one can stand on the ground of its own cell and layer without changing it. `Add Object` and `Add Player` are in the Level menu and on a right-click; pictures, clips, scripts and Palette tiles are dragged onto the map. `PlayerRecord` goes: a player is an object whose actor a player drives, and `Set Player Start` and its key P go with it. A new level is empty, and a game without a player object, such as an RTS or a title screen, is normal. The level format goes up by one, and older levels and saved games still open | A new level has nothing in it. Objects and a player are made from the menu and by dragging, then moved, deleted and brought back with undo, and the ground is unchanged. A level without a player works with keys, mouse and menus. Every old demo level, opened in its old format, plays the same as before for a recorded run. No code creates a player by itself |
| `[x]` **1-18** | The start screen and New Project rebuilt on the UI kit in the editor's own look: recent projects and samples; one New Project page with name and folder. Until 5-3 adds templates it offers an empty project and copies of the demos. An empty project starts with an empty level: no ground, no objects, no player. The user adds the player with `Add Player` (1-19). The look choice comes with 2-1, unsaved-work notices with 5-9 and update notices with 7-6 (R80, R105, R154 to R156, R168) | The last project opens in one click, and a new one is made without leaving the page |
| `[x]` **1-12** | A separate game player, `bristlebit-player`, so exported games leave the editor out. **The folders `demos` and `docs/tutorials/img` have to be beside the editor**, or the start screen has no samples and the guides no pictures (`Places`). A game never gets them | An exported roguelike plays, and its program is about 30% smaller than the editor |
| `[x]` **1-20** | What the playtest found ([playtest-phase-1.md](playtest-phase-1.md)), in five parts: files and names (R235, R236, R240, R245, R253); mouse, keys and typing (R78, R237, R238, R241 to R243, R246, R254 to R257); scripts (R239, R251); games (R184, R234, R244, R247, R249, R250, R252, R262); the editor (R170, R248, R260, R261). Then every other remark of the report gets a step or a place on the ideas list | Each fixed defect has a named test and was tried by hand in the release editor, and nothing is only in the report |
| `[x]` **1-21** | How a game looks on the screen, in four parts. The rule: the screen of a game belongs to the game, and the engine draws nothing on it that the game didn't ask for, except while testing. **1 Scaling:** `scaling` in Project settings (14), "Fill the screen" (the default, also for projects without the setting) or "Whole numbers only". Always the same shape and the same part of the world; text stays sharp; the bars have the game's background colour. **2 Testing tools:** F3 does nothing for the engine in an exported game, and everything else a player can still reach is listed. **3 Starting the programs:** a release opens no console window, what was printed goes in a log file, and a standard theme and the editor's font are in the program. **4 Characters without a background** show the colour of the ground under them, in games and in the editor's map, and what lies outside a level looks like the bars | An exported game fills a 1080p, a 1440p and a 4K screen, opens no second window and shows nothing of the engine on F3. The editor without `themes` beside it looks as it does with it. A character on coloured ground has that ground behind it |
| `[ ]` **1-14** | Turn CI back on: Linux packages, automatic runs on push (R150). On Linux, CI also starts the engine on a virtual screen with the Vulkan drivers hidden and confirms it is still running after a few seconds. That is R163's test. **Waits for the GitHub billing lock: new chats skip this step until Pichu says billing is fixed** | CI passes on Windows and Linux |

Step 1-0 goes first and 1-1 second, because the rename changes how code is formatted. Steps 1-2 to 1-4 are independent. Steps 1-5 to 1-7 must go in order, and 1-12 needs 1-9. The rows from 1-11 on are in the order they are done, which is not the order of their numbers: the pictures come first, and 1-13 to 1-19 all need 1-11. Each step is its own commit, and the engine runs after every one.

**After 1-12** there are two programs, and a download holds both side by side: `bristlebit`, the editor, and `bristlebit-player`, which Export copies into every game. `scripts/build.ps1` (Windows) and
`scripts/build.sh` (Linux) build them, each by itself, so that nothing of the editor gets into the player. Sizes and speed are in design.md, "Exported games".

Step 1-14 can be done at any time once billing is fixed. It does not block the end of Phase 1, but it must be done before the 1.0 release.

## Phase 2: Any genre, both looks

A look decides how things are drawn, never how they behave. The same platformer should run in ASCII and in sprites with no change to its rules.

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **2-1** | A project look: ASCII, Sprites or Mixed, chosen in New Project ("How it looks" in 06), shown on the start screen (05), and changeable later. In Project settings (14): `look`, `Players can switch the look`, and the box about switching (`scaling` is in 1-21). **A better font for games:** `@` has to be readable at 8 by 8 pixels, and at 16 by 16 the letters are drawn for that size and not blown up from 8. Text in games is not stretched to twice its height any more (R49) | Switching the look redraws a level and changes nothing else |
| `[ ]` **2-2** | Named controls such as "jump", bound to keyboard, mouse and gamepad, and rebindable by players. Controls in Project settings (14) A menu of `menu_open` goes on moving while a key is held (today one row for each press). The demo scripts are changed here, so R194 and R268 go along | Every demo works on a gamepad, menus included |
| `[ ]` **2-3** | Rotation and transparency for sprites and glyphs. R75: a new glyph uploads the whole font texture again | Both can be set from scripts and the inspector |
| `[ ]` **2-4** | A movement body: gravity, floor, wall and ceiling contact, one-way platforms, slopes | A script can ask "am I on the floor?" |
| `[ ]` **2-5** | Ready-made behaviours: grid walk, free walk, platformer, follow, patrol, projectile | A character walks and jumps with no script |
| `[ ]` **2-6** | A HUD in pixels, with images, bars and the game's own fonts; a text-cell HUD stays available. The lines and corners of boxes and panels are joined, where they are signs with gaps between them today. Menus, dialogue and HUD text have one font, and the game can choose it | A health bar with an icon, and an ASCII one |
| `[ ]` **2-7** | Settings for players: volume, music fades, fullscreen as an option (F11 already works), text entry, bigger text, and less shaking and flashing | A ready-made options menu any game can use |
| `[ ]` **2-8** | Better particles, parallax backgrounds and screen fades. `music` in New Level (19) | Each works in both looks |
| `[ ]` **2-9** | The platformer demo and its tutorial | It is fun to play in both looks |

## Phase 3: Events

This is how people will make games without programming. An event is a list of plain commands, such as "show text" or "give item", attached to something on the map.

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **3-1** | One action catalogue: each engine action described once, with its inputs and help text. One line for each function first: what it is for, what it takes and what it returns, in the words of someone who makes a game, and not of who builds the engine. Whether players are counted from 0 or from 1 is the same in the Inspector and in scripts | The script reference is generated from it |
| `[ ]` **3-2** | Definitions and the Database screen: characters, enemies, items, skills, and tables you add yourself. **Collision layers for the whole project,** with the grid "what bumps into what" of picture 14: today each level has its own list and no grid. This changes the level or project format, so it has to be done before 0.8. For a tile (13): `terrain`, `layer`, and "used 46 times, update those too?". For a picture in a tileset (11): "When placed", with solid, trigger, glyph and terrain New projects start with the layers `player`, `enemy`, `wall`, `item` and `shot`, as in picture 14. What is called `solid` today is really `wall`, so decide here how old projects move over. An object says when a layer it uses is taken away (R258) | A goblin is defined once and placed many times |
| `[ ]` **3-3** | Named switches and variables, plus switches that belong to one object. A switch of one object needs an identity for that object which survives renaming and moving it. Since 1-19 an object has a name, but nothing that stays the same. | An opened chest stays open after leaving the map and after reloading |
| `[ ]` **3-4** | The event runner, inside `SimState` | Saving halfway through a conversation resumes on the same line |
| `[ ]` **3-5** | The event editor: pages, conditions, triggers and a command list. Every line a player reads gets an ID, so it can be translated later. An event must be able to point at an object, such as "move the guard", with the identity of 3-3. | An NPC with a yes/no choice takes no typing beyond its lines |
| `[ ]` **3-6** | Shared events and cutscenes: move routes, camera moves, waits | A short scene with two characters plays through |
| `[ ]` **3-7** | Emberfall's town rebuilt with events, and a "no code" tutorial, "Events in 10 minutes" under Learn on the start screen (05) | `npc.rhai` (183 lines) is deleted and nothing is lost |
| `[ ]` **3-8** | First outside test: someone who does not program makes a small scene with events while you watch and say nothing | What confused them is written down and goes into Phase 5 |

Events are not only for RPGs. Triggers include entering an area, a timer, a stat such as health reaching zero and a named signal, so a platformer checkpoint or a boss door is an event too.

## Phase 4: Tactics

Phase 9.6 already built a full tactics game, Ember Front (`demos/tactics`): two players or a computer opponent, terrain costs, fog, capturing and building. Its rules take about 1,200 lines of script. This phase turns the parts that every tactics game needs into ready-made ones, so nobody has to write them again.

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **4-1** | Ready-made team turns: a team on each unit (left out of 1-7, where nothing used it), act with any unit on your side, then end the turn. Ember Front does this in script, with one commander per side and `hold_turn`. In Project settings (14): `players`, `teams`, and `Wait for it to finish` | Works beside the existing turn models, and Ember Front uses it |
| `[x]` **4-2** | Terrain costs, shared by pathfinding and movement range. Built in Phase 9.6: `move_range` and `move_path` | Forest slows a unit in both |
| `[ ]` **4-3** | Ready-made range and target picking: cursor, move and attack range, route, action menu and cancel, by mouse, keyboard or gamepad. Ember Front has a script version without gamepad | Move, attack and cancel feel right on all three |
| `[ ]` **4-4** | Ready-made enemy decisions: score each move, pick the best, spread over several steps. Start from Ember Front's computer player | Enemies use terrain and focus weak units, and 95% of steps on the Great War map take under 4 ms (8.5 ms at the Phase 9.6 gate) |
| `[ ]` **4-5** | Ember Front moved onto these parts, and a tactics template made with events only: one map, three units a side | Both play start to finish, and Ember Front's two main scripts are at most half as long |

## Phase 5: Easy to use

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **5-3** | Templates per genre and look in New Project, and `My templates` for the user's own (06). `start as` in New Level (19) In the palette of a new project `Water` is a trigger and stops nobody: decide it for each template. `View` says how many cells fit in it | New Project gives something playable at once |
| `[ ]` **5-4** | The node graph rebuilt on the action catalogue, with typed wires and errors on the node. Of picture 03: parts of a graph that fold and have names, `As events`, `As script`, the small map at the upper right, and the outputs and help of a node in the Inspector. Dialogue, menus, scenes, saving, tiles, sprites and camera targets as nodes, which graphs do not have today. `Draw HUD` takes its place and text typed in, without three more nodes. New nodes come where they are seen (R259), and `Tidy` leads no wire behind a node | It can do everything scripts can call |
| `[ ]` **5-5** | Autotiling | Walls and grass edges draw themselves |
| `[ ]` **5-6** | Messages, tooltips, command search, and the leftover editor defects. From the playtest: a command that shows the whole level again after the map was moved; one way to add a spawn, not two (Shift+P asks for a click, the right-click menu does not), and Ctrl+S while it waits; a new project says its full folder; the first level is `main` in Files and has the project's name on its tab | The defect register has no open editor rows |
| `[ ]` **5-7** | A test with someone who has never used it | They finish the first tutorial without help |
| `[ ]` **5-9** | A safety net: autosave, crash recovery, an error log, and projects that record their engine version and are backed up before an upgrade. The start screen shows unsaved work, and `made with` (05) | Ending the program mid-edit loses at most a minute of work |
| `[ ]` **5-10** | Better testing inside the editor: pause, step, speed, a watch panel, and play from any spot | A stuck event can be found without reading a script |
| `[ ]` **5-11** | Files and editor settings: sound import and preview, art credits, ASCII animation clips, themes and changeable shortcuts. **Where Is It Used,** for every kind of file, and with it **rename and update everywhere**: today renaming a picture or a tileset only warns. For clips (12): a sound or a signal on a frame, `Used by`, and `Use on the selected object`. `Swap for...` when something that is used is deleted (19). Sound in Project settings (14) Renaming a script in Files, which can only delete it today. A picture that was renamed and not saved shows on the map and not in F5 | A sound goes from the desktop to an event without leaving the editor |
| `[ ]` **5-12** | Script editor tools, as in picture 07: Replace, search in all files, suggestions while typing (Ctrl+Space), go to a function (F12), Fix for a name that is nearly right, and `Insert` in the help. Needs 3-1, which knows every function. `print()` and `debug()` in the Console (R191), an `import` that is missing marked in the text (R192), a `Stack overflow` that names the function and the line, and Cut, Copy and Paste on a right-click and in the Edit menu | A misspelt function is found, corrected and jumped to without leaving the Script tab |

## Phase 6: Online

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **6-1** | A pretend network inside one program, with a check that both sides match | A mismatch is caught and reported |
| `[ ]` **6-2** | Entity IDs that are never reused; compact snapshots | A player can reconnect mid-game |
| `[ ]` **6-3** | Turn-based play over that network, with host and guest | An Ember Front match finishes at 150 ms delay with no mismatch |
| `[ ]` **6-4** | A player hosts: the game runs on their computer, shows up in a list on the same network, and can be joined by address. Addresses are saved, so friends' games show in the same list. Hosting over the internet uses port forwarding, with in-game steps for it. Co-op and versus | Two computers on one network find each other, and two homes play a full battle by address |
| `[ ]` **6-5** | The developer's own server: a small separate program that passes messages between players. They join with an invite code like FOREST-42 or from a list of open games | Two homes play a full battle by code and from the list with no router changes, and a player who drops out gets back in |
| `[ ]` **6-6** | Online settings in the project: off, a player hosts, the developer's server, or both. The developer also picks a game list, invite codes, or both. Each has a ready-made lobby. Online in Project settings (14) | A project changes from one to the other without touching an event or a script |

The developer chooses how players connect, for each game. If Phase 6 has to shrink, 6-5 can move to after 1.0 and games still have 6-4.

## Phase 7: Release

| Step | Change | Done when |
| --- | --- | --- |
| `[ ]` **7-1** | Freeze project, level, save and script formats, with upgrades for older files | A 0.8 project opens in 1.0 |
| `[ ]` **7-2** | Export with the game's own name, icon and window title, saves in the player's own folder (R185), `made by`, `version`, `icon`, Saves and Export in Project settings (14), licence notices included, and an optional "Made with Bristlebit" screen that is on by default. The program to change is `bristlebit-player` (1-12): it has no icon. It opens no console window since 1-21. The window has the game's name since 1-20. Export gives a finished file its name and icon, so both have to be written into the copy, on Windows and Linux. The save of a game holds full paths (R185): a game must also go on after its folder was moved | It runs on a computer without Bristlebit |
| `[ ]` **7-3** | Help inside the editor, plus the five sample games | Every action has a help entry |
| `[ ]` **7-4** | README, website or store page, licences for bundled art and sound. The tutorials for someone who has only the program: today they begin with installing Rust and `cargo run`, and each expects the ones before it | A stranger can download and start |
| `[ ]` **7-5** | Automatic releases: one version tag builds and signs the Windows and Linux downloads, with `bristlebit`, `bristlebit-player`, `demos`, `docs/tutorials/img` and `themes` side by side (`themes` names the font as `bristlebit/assets/fonts/CascadiaMono.ttf`; without it the font in the program is used), then posts them to GitHub and itch.io. It builds with `scripts/build.ps1` and `build.sh`, never both programs in one command. Try Export from the finished download: it refuses a player that does not fit | A test release reaches both places with no manual steps |
| `[ ]` **7-6** | An updater for people who download directly. It is a separate small program, shows a notice on the start screen, asks first, and is never part of an exported game | An older version updates itself in one click, and a failed update leaves the old one working |
| `[ ]` **7-7** | Cleanup: dead code, stale comments, a final speed check. Try the engine on a real old computer without Vulkan. Also with hundreds of objects in a level, and an editor that is open for many hours | The ASCII demo holds 60 frames a second on a 2-core computer, and a release candidate is tagged |
| `[ ]` **7-8** | Public test: the release candidate goes on itch.io, and what people report gets fixed | Two weeks pass with no open S1 or S2 defect, then 1.0 is tagged |

After 1.0: real-time online play, more than two players online, a translation screen, a Steam release, browser and mobile export, lighting and custom shaders, physics joints, and add-ons made by other people.

## Decisions

Settled by Pichu on 22 December 2026. Do not ask about these again. If one has to change, only the steps listed change with it.

| Decision | Affects |
| --- | --- |
| Looks and platformer movement come before events | Phases 2 and 3 |
| Events come before the rebuilt node graph | 3-5, 5-4 |
| Scripts can share files. This replaces the September decision | 1-10 |
| `on_input` may only send commands and open menus | 1-7; the shooter's and the roguelike's player scripts are rewritten |
| Definitions are in 1.0: define a thing once, place it many times. This replaces putting off prefabs | 3-2 |
| Projects from 0.8 onward open in 1.0. The demos are converted by hand before that | 7-1 |
| Players can switch between ASCII and sprites only if the developer allows it. It is off by default | 2-1, 2-7 |
| Game text is stored so it can be translated. The translation screen comes after 1.0 | 3-1, 3-5 |
| Bristlebit ships a tactics sample with made-up units. Private games and their designs are never named in this repo | 4-5 |
| Online play in 1.0 is turn-based, for two players | Phase 6 |
| The developer picks how players connect. Bristlebit does not run a shared server | 6-4 to 6-6 |
| Bristlebit is released on itch.io and GitHub. Steam can come later | 7-4, 7-5 |
| Exported games show a "Made with Bristlebit" screen by default, and the developer can turn it off | 7-2 |
| Scripts open only in the Script tab, never beside the map. There is no script panel | 1-13, 1-17 |
| The engine is called Bristlebit. RonaldoAPSD owns it, and NanoMoose Network (NMN) publishes it | 1-0, 7-4 |

## Where the old phases went

The old plan is [archived](archive/bristlebit-master-plan.md). Code comments that
name a step such as `7A-5` or a section such as `§5.4` refer to it.

| Old | New |
| --- | --- |
| Phase 9.6: the tactics demo | Done. Ember Front is the starting point for Phase 4 and the test game for Phase 6 |
| Phase 10: networking | Phase 6, with player slots and complete saves moved to Phase 1 |
| Phase 11: presets, cleanup, prefabs | 5-3, 7-7 and 3-2 |
| Phase 7E: editor features | Phases 1 and 5 |

## Phase gate

A phase is finished when all of these are true:

1. `cargo build --workspace --bins --examples` and `cargo test --workspace` pass, and `scripts/build.ps1` makes both programs.
2. `cargo clippy --workspace --all-targets` shows no new warnings since the last gate.
3. `scripts/check.ps1` (Windows) and `scripts/check.sh` (Linux) pass. While CI is off (until 1-14), Linux is tested by hand once, when the phase is done, and not after each step.
4. `cargo test --test replay` passes three times, each in a fresh process.
5. The checklist sections the phase touched are run by hand and ticked.
6. Every demo plays from start to finish.
7. The phase's own proof works.

Step 1-14 (CI) does not have to be done to finish Phase 1 or any phase before the last. It must be
done before 1.0 is tagged at the end of Phase 7.

Then bump the version, tag it, fast-forward `main` to `claude`, and push both.

## Ideas for later

Not part of any step. Promote an idea to a step or delete it.

- A spatial index shared by collisions, raycasts and pathfinding (from R92).
- Dropping image files from the desktop into the editor.
- Skipping collision checks between two objects that never move.
- `Back and forth` for animation clips (picture 12): play to the last frame and back again.
- Panels and buttons with edges from the picture of a theme. The files can have them (`slices`), but since 1-17
  nothing draws them. Pichu wants to come back to it; 5-11, which has the themes, is a good place.
