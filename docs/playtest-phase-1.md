# Playtest at the end of Phase 1

A whole game made with the release editor, as somebody who has never seen Bristlebit: 24 and 25 December 2026, commit `89bbe30`
(0.5.12), Windows 11, one screen of 1440 by 900 at 74 Hz. Claude did it with mouse and keyboard through screen control. The engine's source and the
project's own documents were not read until the game was done. Only the bugs are in the register, as R235 to R262 in
[defects.md](defects.md); F-numbers here are those of the notes. Nothing in the engine was changed.

**Seen or not:** "tested" means done in the running program. What was not done is listed at the end. Claude's input is quicker and more exact than
a hand, and it cannot hear.

**Since then:** step 1-20 fixed most of it on 25 December 2026. The last section says where every remark went, so nothing has to be looked up in the text above it.

## The verdict

1. **Could a new developer make this game? Yes, if they can program.** Title to credits, 20 levels, 50 creatures and 62 moves, made and exported. Without scripts nobody could: graphs have no dialogue or menus.
2. **The editor is quick once you know it.** Seven levels in the first half hour, 13 more in 18 minutes with Save As. Tilesets, clips, objects and exits are a pleasure.
3. **It never crashed, and I lost no work.** Every close with changes asked first. Six saves in the middle of the game all went on from the same place.
4. **The worst faults do something silently:** a renamed level breaks its exits, Save As can put a file outside the project, and a key changes another object than the one you see.
5. **An exported game is not ready to be given away.** The engine's own lines lie over the picture and the window is called "Bristlebit". Both are known, and planned for 7-2.

## The game

"Glyphlings", an ASCII creature-catching RPG in the style of 1998 handhelds; names, creatures, places, texts and sounds are its own. It is not in this repository. 8 types, 62 moves, 23 evolutions that can be refused, 4 conditions
(burn, poison, sleep, numb), fights in turns with items and switching, experience, a forget-a-move choice, a party of 6 and a shelf, trainers who see you and walk up, a rival, shops, a list of what was seen and caught, a start town and 4 towns with
a gym each, 5 routes, 2 caves, guards that want badges, an elite four, a champion, credits. Five signs run on graphs. Creatures and moves are shared script files.

| Run | Result |
| --- | --- |
| Exported game, New Game to credits, keyboard only, quick growth | Done in 34 minutes, 1531 steps, two lost fights on the way |
| Exported game, normal growth, to the first gym | Done in 8 minutes, five lost fights |
| Save, close, Continue | 5 of 5: in the hall, before a gym, after closing the program, inside a cave, between the first two of the elite four. A sixth save before the champion was not loaded |
| Lose on purpose, no money, full party, refuse an evolution | All done |
| Feature Room, a second project | Tilesets, clips, sprites, turns, view distance, all 70 kinds of node in one graph, 101 of 102 checks of script functions right |
| A copy of each demo | All four made from the start screen and played for a minute or two, not to their ends |

## Bugs, worst first

Steps, what was expected and what happened are in the register. "2x" means: again after a new start of the editor, in a new project.
Screenshots are in the evidence folder, `shots/`.

| # | Sev | What happened | How often | Screenshot |
| --- | --- | --- | --- | --- |
| R235 | S2 | Renaming a level breaks all exits to it. Expected: they follow, or a question as for pictures | 2x | F25b |
| R236 | S2 | Save As with a plain name writes outside the project, without `.level`, and says "Saved". In the test the file landed in the repository's root | Seen once; the code always does it | F49, F49b |
| R237 | S2 | `I` `T` `D` `;` `'` change the object under the mouse, not the selected one | 2x, four times by accident | F19 |
| R238 | S2 | No pasting into a script from other programs | 2x | F06 |
| R239 | S2 | `start_timer("t", 1)`, `act(100)` and ten more stop the script: "Function not found". Nine others refuse `1.0` | 2x | F37 |
| R240 | S2 | `N` opens Rename with "n" typed. A file became `nroute2.level` that way | 2x, 4 of 6 | F24 |
| R241 | S3 | Very short clicks do not open list boxes | 2x, 0 of 3 | none |
| R242 | S3 | About one wheel turn in three does nothing | 2x | none |
| R243 | S3 | Ctrl+S in a field of the Inspector does nothing | 2x | F09 |
| R244 | S3 | Export: SUCCESS with a broken script and an exit to nowhere | 2x | F48 |
| R245 | S3 | A script in use is deleted without saying so | 2x | F42 |
| R246 | S3 | Text sent as characters does not arrive | 2x, with a tool only | none |
| R247 | S3 | Signs on offer that the game cannot draw | 2x | F11 |
| R248 | S3 | Sizes 1x and 1.5x do nothing; 4x hides the page buttons | 2x | F44 |
| R249 | S3 | No key leaves F5 | 2x | none |
| R250 | S3 | Errors on the game screen are cut off before they say anything | 2x | F07 |
| R251 | S3 | `timer_done` twice is true twice | 2x | none |
| R252 to R262 | S4 | Window place, names after Save As, Tab after a stat, folders in Files, Find that stays on, Ctrl+End, layers in use, graph nodes out of sight, letters in previews, unnoticed folders, dash and backslashes | see each row | F01, F22, F32, F36, F45 |

**Known before, and met again:**

- **R184,** the engine's lines over the picture. It is S4 in the register. In an exported game it was the first thing I saw, on the title, and "Game saved to glyphlings.sav" stands beside it. I would make it S2.
- **No game name on the window, no icon:** 7-2. **Placed tiles do not follow the palette:** 3-2. **"Where is it used" and renaming everywhere:** 5-11, so R235 and R245 may be fixed there, but a question costs little now.
- **R217** (`get_path` outside the map), **R191,** **R192** and **R185** were not met.

**Withdrawn:** the Console opening at its oldest line (F17; it follows the newest until you scroll) and a lost Ctrl+Shift+S (F26).

**Seen once and not in the register:** a "Stack overflow" names the file and no line or function (F16, my own endless call). A renamed, unsaved picture shows in the map but not in F5 (F43).

## What was confusing or slow

| Where I got stuck | How long | What helped |
| --- | --- | --- |
| Pasting a script (F06) | 8 minutes | Saving the file into the project from outside |
| Tags landing on the wrong object (F19) | 6 minutes | Clicking the object and leaving the mouse on it |
| Buttons that ignored quick clicks (F02) | 5 minutes | Holding the button for a moment |
| A door that stayed blocked, because the wall was still under it (F20) | 3 minutes | Erasing first. Nothing shows that there are two things in the cell |
| Leaving F5 with my own pause scene (F12) | 2 minutes | The X of the window |
| Where a project goes: it says "Documents/Bristlebit", and Windows' Documents was in OneDrive (not a fault) | 2 minutes | Show folder |

- **Zoom:** each new level opens at 25 of 40 columns. There is no "show all of it", and the zoom is not kept from tab to tab. About 15 wheel turns for each of 20 levels (F10).
- **An empty level is a black panel.** Its edge is easy to miss (F05).
- **Two ways to add a spawn:** Shift+P asks for a name and then for a click, the right-click menu places it at once (F18).
- **The Water tile of a new project** is a trigger and does not stop anybody (F14).
- **The Script page without scripts** says "Click a script at the left", and nothing is at the left (F33).
- **Menus made by scripts** move one row for each press, also while the key is held (F41).
- **The first level** is `main` in the files and has the project's name on its tab (F04).

## Where the tutorials and the reference are wrong or silent

- **The reference is written for the people who build the engine.** It opens with why it matters, and explains functions by defect and step numbers. Many functions are only a name, with no word on what they return (`get_entity_at`, `count_by_tag`). 3-1 will generate it; until then a page with one line for each function would help most.
- **Wrong:** `set_size` works, and section 7 lists it as outstanding. `timer_done` is said to use itself up in the same call (R251).
- **Silent:** which functions want `1` and which `1.0` (R239). That a tile with a clip is an object, so `raycast` gives its own id and `get_tile_sprite` gives `""` (F39). That "Reset" behind `draw_hud` is a black box, and behind `draw_world` nothing (F21). That a function of your own replaces a built-in one of that name (F16).
- **The tutorials** tell a newcomer to install Rust and use `cargo run`; there is nothing yet for someone who only has the program (7-4). The RPG tutorial does not say that a pause scene of your own needs a way back to the editor.

## What was missing, and the way around it

| Missing | Way around |
| --- | --- |
| Dialogue, menus, scenes and saving in graphs | A sign with Draw HUD, and scripts for the rest. Planned: 5-4, and events in Phase 3 |
| Changing a palette tile everywhere | Fill again in each level. Planned: 3-2 |
| One table of creatures, moves and items | Two shared scripts of 334 and 134 lines. Planned: 3-2 |
| A copy of a level under a new name in one step | Save As, then Rename, then mind R236 |
| Renaming a script in the editor | Not done. Files only offers Delete |

## What worked well

- **Tilesets and clips.** A sheet is cut at once, a name is a click and typing, clips play while you make them.
- **The question before a used picture is deleted or renamed:** "68 tiles, Palette: brick, scripts/tour.rhai, line 81". Every other delete should have it.
- **Safety.** Changed by another program, name taken, save before closing with the names in it, Resize that says how many objects went and how to get them back.
- **Wrong values.** Letters in a number, zero, huge numbers, `con` or `Feature/Room?` as a project name: always something sensible, always undone by Ctrl+Z.
- **Scripts.** Errors under the line while typing, changes from an outside editor taken over while the game runs, one broken script never stops the others.
- **Export:** under 3 seconds, 16 MB, saves left out, and strange files in the folder named and kept.
- **Objects:** dragging from the Palette, exits with a list of levels, arriving at a spawn. All 20 levels' ways worked at the first test.

## Features, and marks

| Part | Works | Problem | Not tried |
| --- | --- | --- | --- |
| Start screen | New project, recent list, Open, Play, four samples | R241, R252 | Open a folder, Find, Show folder, Remove from list; Learn opens a browser and was read as files |
| File | New Level, New Script, New Scene, Open Level, Save, Save All, Import Tileset, Project Settings, Play, Play From Here, Close Project | Save As R236, R253; Export R244 | |
| Edit | Undo, Redo, Copy, Cut, Paste with flip and turn, Duplicate, Delete, Tilesets, Animation Clips | Editor Settings R248; preview R260 | |
| Level | Add Object, Add Player, Add Spawn, Resize | Rename R235, R240; Collision Layers R258 | |
| View, Tools, Help | All panels, Grid, Collision, Reset Layout; all six tools, brush size; Shortcuts | | The page of Script Functions in the browser |
| Layers | Choose, hide, lock | | |
| Panels | Resize, close, reopen, let one float, reset | R255, R256 | Docking at each side, shrinking to the edge, the layout after a restart |
| Inspector | name, look, body, turns, stats, tag, exit, script, graph | R237, R243, R254 | "awake" and "asleep" colours, unticking "hits" |
| Tile page | Characters, colours, Solid, Trigger, tag, save | R247, R256 | Groups, Copy, Delete |
| Tilesets, clips | Import, name, rename in use, add to palette; frames, speed, undo, save | | Margin and gap, a picture of several cells, Duplicate |
| Script page | Typing, errors, Find, functions at the right, several open | R238, R257 | Help on a word, folded folders |
| Graph page | All 70 kinds of node, wires, Tidy, copy with an object | R259; wires run behind nodes (F29) | Counter, dice, copying nodes |
| Project settings | Every field was seen; view, tile, time and order changed | | "Energy" and "Cost" for more than a look |
| Keys | F5, Shift+F5, F3, F11, Ctrl+0, 1 to 3, flip and turn while pasting | R237, R249 | Home, Shift+drag, Alt+drag |
| Script functions | Every function the reference names was called at least once; 101 of 102 answers checked are right | R239, R251 | |

The long list with every node and function is `FEATURES.md` in the evidence folder.

## Your "Try by hand" list for Phase 1

"Yes" is done and right. The numbers are those of the list under 1-17 in [log.md](log.md).

| No. | Tested | Result and what is left |
| --- | --- | --- |
| 1 | Partly | Pages by tabs, menus and Escape: yes. Not with something half typed on each |
| 2 | Partly | New Level, Rename, Save As, Open Level, a name that is taken, closing with a changed level and a changed tileset. Found R235, R236, R240, R253 |
| 3 | Partly | A strange view says "black edges on some screens"; F5 plays unsaved settings: yes. Not every field |
| 4 | Partly | A tile with character, colours, sprite and clip: yes. No group, Copy or Delete. Found R247 |
| 5 | Partly | Import, name a cell, palette, paint, rename a used picture: yes. No margin, no picture of several cells |
| 6 | Partly | Make, save, palette, paint: yes. The rest not |
| 7 | Partly | Errors while typing: yes. Found R238, R257. Not the help, not three scripts with changes |
| 8 | No | Other graphs worked; not the counter |
| 9 | Partly | 4x and a small window on the map, 3x on Editor Settings. Found R248 |
| 10 | No | |
| 11 | Partly | Menus by mouse, tabs, hide and lock, every tool, right-click menus, Find, Console filters: yes. Not Alt, and not ten quick rectangles |
| 12 | Partly | One panel floated, Ctrl+0: yes. The rest not |
| 13 | Partly | Most fields by mouse. Found R237, R243, R254. Not by keyboard, not "hits", not the graphics use |
| 14 | Partly | Save before closing, also during F5; a script changed in two programs; a project name in use: yes |
| 15 | Partly | Scripts and shared files changed during F5, one with a mistake: yes. Not restarting an unsaved level |
| 16 | Partly | New Game, town, field, one battle: yes. No shop, no save |
| 17 | Partly | Only walked on the first floor |
| 18 | Partly | Shooter: moved and fired. Ember Front: one turn for each army. No boss, no Great War |
| 19 | Partly | F11 and back to the editor from full screen, F3: yes, at 1440 by 900 only |
| 20 | No | |
| 21 | Partly | My own game exported, played, saved, closed, continued: yes. No subfolder |
| 22 | Partly | Shrunk past objects, Ctrl+Z: yes. Not past a spawn |
| 23 | Partly | Empty level, Add Player, Add Object, copy, cut, paste, delete, undo: yes. Not Escape during a drag |
| 24 | Partly | Tiles from the Palette onto the map: yes. Nothing from Files |
| 25 | No | |
| 26 | Partly | Title screens of the demos and of my game, which have no player: yes |
| 27, 28 | No | 27 needs your own projects, which I left alone |
| 29, 30 | Partly | The list was right, and Play works. Your projects were not opened; Find, Del and Learn not used |
| 31 | Partly | Empty, a name in use, `con`, signs that are not allowed, Documents in OneDrive: yes. Not `Café`, `!!!` or another folder |
| 32 | Partly | All four copied and played, with a folder of their own: yes. Not their saves |
| 33 to 35 | No | |
| 36 | Partly | No black square beside the well: yes. Not Ember Front without fog |
| 37 | No | |
| 38 | Partly | My game, on the same drive: saved, quit, continued. Not another drive or computer |
| 39 | Partly | Exported twice to the same place; it named the saves and kept them: yes. Not with a renamed level |
| 40, 42 | No | |
| 41 | Partly | The player without any game: the message is clear. Not with a cut level |

**What still needs you,** shortest first:

1. **Listen.** Music and sounds gave no error, and nobody has heard them. Glyphlings has both.
2. **A gamepad:** the menus of a game, and `gp_…` in a script. None was connected.
3. **A real mouse and a touchpad:** short taps on list boxes (R241), wheel (R242), and whether the zoom feels too slow.
4. **The feel:** walking, the pace of battles, the shooter, Ember Front with two people.
5. **Bigger screens,** with F11, and a second computer that never had Bristlebit.
6. **Your own old projects and saves** (27, 29).
7. **Demos from start to end** (16 to 18), which the phase gate asks for as well.
8. **Linux.**

## Not tested

- Sound, gamepad, touchpad, dictation, a second player at one keyboard for longer than a turn, any screen but this one.
- Demos to their ends. Saves from older versions. Games online.
- The exported Feature Room was started and ran, but not looked at: the screen control was only allowed for programs that had been approved.
- How the editor behaves with hundreds of objects or many hours open. The longest session was about an hour and a half.

## Where each remark went

"Fixed" is step 1-20. A step number means that it is written there, in [roadmap.md](roadmap.md). F-numbers are those of the notes.

| Remark | Where it went |
| --- | --- |
| R235 to R257, R260 to R262, and R78, R170, R184, R224, R234 from before | Fixed |
| R258 Collision Layers, a layer in use (F46) | 3-2 |
| R259 New graph nodes out of sight (F36); wires behind nodes after Tidy (F29) | 5-4 |
| No game name on the window (F31) | Fixed. The icon is in 7-2 |
| Placed tiles do not follow the palette (F13) | 3-2 |
| "Where is it used" and renaming everywhere | 5-11. The questions before renaming and deleting are there now |
| R217, R191 and R192, R185 | 2-5, 5-12, 7-2 |
| A "Stack overflow" names no line or function (F16) | 5-12. That a function of your own replaces a built-in one is in the reference now |
| A renamed, unsaved picture shows on the map and not in F5 (F43) | 5-11 |
| The Console opening at its oldest line (F17), a lost Ctrl+Shift+S (F26) | Withdrawn. F26 was the same fault as R241, which is fixed |

**What was confusing or slow**

| Remark | Where it went |
| --- | --- |
| Pasting a script, tags on the wrong object, quick clicks, leaving F5 (F06, F19, F02, F12) | Fixed: R238, R237, R241, R249 |
| A door that stayed blocked by the wall under it (F20) | Fixed: the Inspector says "Stands in a solid tile", with the tile's name |
| Where a new project goes | 5-6: the full folder is shown |
| Zoom: 25 of 40 columns, 15 turns of the wheel (F10) | Fixed: a level is shown whole until the map is moved. A command to show all of it again is in 5-6. Each tab keeps its own view |
| An empty level is a black panel (F05) | Fixed: grey outside, and a line around it |
| Two ways to add a spawn, and Ctrl+S while one waits (F18) | 5-6 |
| Water of a new project is a trigger (F14) | 5-3 |
| "Click a script at the left" with nothing there (F33) | Fixed |
| Menus made by scripts move one row for each press (F41) | 2-2 |
| The first level is `main` in the files and has the project's name on its tab (F04) | 5-6 |
| `View` offers three sizes and does not say how many cells fit | 5-3 |
| Letters typed in a list of files do not jump (F27) | Fixed: they go by the file's name, not by its folder |
| Copy Area says nothing; Resize only speaks of tiles; keys with nothing to act on say nothing | Fixed |
| No Cut, Copy and Paste in the menus of the Script page | 5-12 |
| The Inspector counts players from 1 and scripts from 0 | 3-1 |
| Only one theme in the list | 5-11, "themes" |

**The tutorials and the reference**

| Remark | Where it went |
| --- | --- |
| The reference is written for the people who build the engine | 3-1, one line for each function first. Until then it begins with "What to know first" |
| What functions return (`get_entity_at`, `count_by_tag`) | Fixed for the lists of names; examples come with 3-1 |
| Wrong: `set_size` as outstanding, `timer_done` | Fixed |
| Silent: `1` and `1.0`, tiles with a clip (F39), "Reset" (F21), functions that replace built-in ones | Fixed, in the reference |
| The tutorials tell a newcomer to install Rust; each expects the ones before it | 7-4 |
| The RPG tutorial does not say that a pause scene needs a way back | Fixed in the tutorial, and Shift+F5 works without one |

**What was missing**

| Remark | Where it went |
| --- | --- |
| Dialogue, menus, scenes, saving in graphs; text and place typed in on Draw HUD (F28) | 5-4 |
| Changing a palette tile everywhere; one table of creatures, moves and items | 3-2 |
| A copy of a level under a new name in one step | Fixed: Save As does it, and the level gets that name |
| Renaming a script in the editor | 5-11 |

**What was not tried.** Those things are not faults. They are in the one list for the end of Phase 1, under 1-17 in [log.md](log.md); 43 to 49 are the ones that came with 1-20. Hundreds of objects and many hours of use are in 7-7.
