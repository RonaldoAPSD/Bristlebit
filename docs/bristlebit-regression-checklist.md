# Bristlebit — Regression Checklist

**Written against:** the `claude` branch — current phase/step status lives
in `docs/roadmap.md`, not duplicated here.
**Purpose:** the definition of "working" for everything automated tests
still can't see — editor interactions, visual rendering, and anything
needing a live window. **Corrected in Step 4k**: Phase 4 added real
automated tests (headless, via `TurnHarness` and `PlayState` directly —
combat, turn-cadence, determinism, and level integrity), grown
substantially through Phases 5–7A since; run `cargo test --workspace` for
the current count rather than trust a number quoted here, which would go
stale the next time a step adds tests. This list is no longer the *only*
safety net the way it was through Phase 3, but it's still the right net
for anything automated tests can't reach.

**Before first use:** open `demos/roguelike/title.level` (or `--editor` a
level) — the sections below that name `floor1`/`floor2`/`floor3` mean the
classic hand-built floors, test fixtures since Step 9.5-3 in
`bristlebit/tests/fixtures/classic_roguelike/` (the demo itself is a generated
dungeon now) —
the original `demo/` this checklist targeted is archived at
`docs/archive/demo/` (Phase 4; see that folder's own README) and isn't run
by anything anymore.

Legend: `[ ]` untested · `[✓]` passes · `[✗]` already broken (see §14)

---

## 1. Launch

**Phase 5 Step 5i** (docs/bristlebit-phase5-plan.md) split this into a Cargo
workspace (`bristlebit-sim`/`bristlebit`/`bristlebit-editor`/`bristlebit-app` — see
CLAUDE.md's "Workspace"). Since step 1-12 there is a second program,
`bristlebit-player`, and plain `cargo run` still starts the editor.

- [ ] Step 1-12: `powershell -ExecutionPolicy Bypass -File scripts/build.ps1` makes both programs
      in `target/release`, and with `-Dev` in `target/debug`

- [✓] `cargo run` opens the start screen
- [ ] Step 1-18: `cargo run -- --editor` opens the start screen, as `cargo run` does (R168)
- [✓] `cargo run -- --editor path/to.level` opens that level
- [✓] `cargo run -- path/to.level` plays directly
- [✓] Bad path prints an error and exits without panicking
- [✓] Step 1-18: `--editor` with a path that cannot be opened shows the start screen, which says why (R155) (Phase 1 gate, 2026-12-25)
- [✓] No args + unrecognised args print usage
- [✓] `project.ron`'s `world_cell`/`pixels_per_unit` are applied on
      launch (the RPG: square 16x16 cells). The old `visual_style` key is
      gone and an old file that still has it loads (9.5 gate, 2026-10-01)
- [✓] `project.ron`'s `gameplay_loop` is applied — confirmed by the two
      demos' actual behavior matching their `project.ron` (roguelike:
      `TurnBased`, advances only on keypress with a visible turn counter;
      shooter: `RealTime`, continuous AI/physics with a live FPS counter)
      (7B gate, 2026-09-07)

## 2. Window and surface

- [ ] Step 1-21: start a release of the editor and an exported game with a double click: one window, no console.
      Start the editor in a terminal with `--help`: the lines come there
- [✓] Step 1-21: put a script with a mistake in an exported game: `problems.log` appears beside it. Without a mistake there is none (Phase 1 gate, 2026-12-25)
- [ ] Step 1-21: rename the folder `themes` and start the editor: it looks as before. Put a letter too much in
      `themes/bristle-clean/theme.ron`: it looks as before, and the Console says why
- [ ] Step 1-20: start the editor and an exported game: the whole window is on the screen, in its middle. Move the
      editor's window, or maximise it, close the program and start it: it is where it was (R252)
- [ ] Step 1-20: the window has the game's name during F5, in Play on the start screen and in an exported game
- [ ] Step 1-20: start `bristlebit` from another folder than its own: colours and letters are the same (R170)
- [ ] Step 1-8, changed in 1-21: resize the window while a game runs. It always shows the same part
      of the world, as big as fits and never stretched, with bars at two sides in the background
      colour. In a window smaller than the view, all of it is still there
- [✓] Step 1-21: Project Settings > Screen > scaling. With **Whole numbers only** the bars are on all four
      sides, and the picture grows in jumps. It works at the next F5, before saving (Phase 1 gate, 2026-12-25)
- [ ] Step 1-21: in a maximised window, walk through a level: nothing shimmers, lines stay as thick as they
      are, and menus, dialogue and the HUD are sharp. The mouse hits what it points at, at the edges too
- [ ] Step 1-8: F11 in a game fills the screen, and again brings the window back.
      Through a level change it stays filled. From an F5 preview, going back to the
      editor also brings the window back. In the editor itself F11 does nothing
- [ ] Step 1-8: a game started by itself (`cargo run -- <level>`) opens in a window
      with no border
- [✓] Window resize reflows the cell grid (the editor and start screen) and reconfigures the surface
      (7B gate, 2026-09-07 — screenshot before/after a `SetWindowPos` resize)
- [✓] Minimise and restore does not crash or panic on zero-size surface
      (7B gate, 2026-09-07)
- [✓] `SurfaceError::Outdated` / `Lost` recover without a crash — exercised
      by the same minimize/restore cycle above (that's the code path that
      hits it); not independently forced (7B gate, 2026-09-07)
- [ ] DPI scaling: mouse cell position matches the cursor at non-100% scaling —
      **needs a live non-100%-scale display**, not something a synthetic
      input pass can force; unverified this gate (7B gate, 2026-09-07)

## 3. Start screen and projects

- [✓] A build started with no arguments opens the start screen
- [ ] Step 1-12: an exported game plays its start level, also one in a subfolder, from any working
      directory and from a folder with spaces, `&` and `é` in its name (R120). A game that was
      exported before 1-12 still plays
- [ ] `bristlebit main.level`, typed inside a project's folder, plays with
      that project's settings: a turn-based game stays turn-based (R138)
- [ ] Project name falls back to folder name when `project.ron` is missing
- [✓] `project.palette.ron` loads if present (8 gate, 2026-10-01)

Step 1-18, the start screen:

- [ ] The last project is marked. One click on Open opens it, or Enter, or a double click
- [ ] It opens on the level that was open last, also after a crash
- [ ] Find narrows the list. N, O, P and Del typed in it are letters. Escape never quits
- [ ] The arrows work with the mouse resting on the list (R105), and after a click beside everything
- [ ] Play runs the saved game. Quit in the game comes back here; the window's X closes the program
- [ ] Show folder opens the file manager, and the three lines under Learn a page in the browser
- [ ] Del and Remove from list take a project off the list. Its folder is still there
- [✓] A folder that was renamed says "folder not found". A level with a letter missing shows "?" and why (Phase 1 gate, 2026-12-25)
- [✓] Open a folder on a folder with photos asks first. Cancel leaves it as it was (Phase 1 gate, 2026-12-25)
- [ ] Open a folder on a folder inside a project says which project, and opens that one (R232). A folder that
      holds projects says so and cannot become one. A project inside another one still opens
- [ ] Projects from the old `Projects` folder are listed at the first start
- [ ] In every size that is offered, and in a small window, everything can be reached
- [ ] Learn opens in the browser for a user whose name has a `&` in it (R233)

Step 1-18, New Project:

- [ ] The folder shows while the name is typed. A used name gets `_2`. `CON`, `...`, `!!!` and `Café` work
- [ ] Empty: an empty level, saved, and nothing else. F5 plays it
- [ ] A copy of each demo plays, has the typed name, and Continue finds no game from another copy (R230)
- [ ] Fast typing right after N keeps every letter and capital, and the N is not one of them (R156)
- [✓] A place inside a project or inside `demos` is refused with the reason, and what is typed stays (R232) (Phase 1 gate, 2026-12-25)
- [ ] Time, tile and view are in Project Settings afterwards. A tile of 16 x 16 has `one unit` 16
- [ ] Opening a project whose levels are in subfolders opens one, and its
      `project.ron` is unchanged (R153)

## 4. Editor — painting and tools

- [ ] Left-click/drag paints; with a drawing tool, right-click/drag erases (changed in 1-16)
- [ ] Step 1-16: Size on the tool strip, 1 to 9, is for the Brush, the Eraser and the right button.
      A frame shows which cells
- [ ] Step 1-16: every tool by its name on the strip, in the Tools menu and by its key: B, R, L, F, E, Q
- [ ] Step 1-16: a tap on a touchpad paints one cell. Escape in the middle of a rectangle drops it, and
      moving on paints nothing (R214, R215)
- [ ] Step 1-16: hide a layer and lock another in the list at the right of the strip. Neither can be
      changed, and the title bar says why. Save, F5 and Export still have them
- [✓] Rectangle fill, line tool (Bresenham), flood fill (8 gate, 2026-10-01)
- [✓] Scatter paint (8 gate, 2026-10-01)
- [✓] Palette selection by number and by click (8 gate, 2026-10-01)
- [✓] **Layers:** active layer switching; painting only affects the active layer (8 gate, 2026-10-01)
- [ ] Tiles on different layers at the same (x, y) coexist
- [✓] **Zoom** in/out; painting lands on the correct tile at every zoom level (8 gate, 2026-10-01)
- [✓] Smooth scroll/pan reaches the target and clamps at bounds (8 gate, 2026-10-01)
- [✓] Middle-drag pans (8 gate, 2026-10-01)

## 5. Editor — clipboard and undo

- [ ] Step 1-20: copy an area with sprites, press V and move the mouse: the pictures show, not letters. The same for
      a line and a rectangle (R260)
*(The level's own clipboard and undo. Since step 1-15 every level, script, clip,
tileset, the palette and the project settings have an undo each; the script
editor's is checked in §8.)*

- [✓] Copy-select, cut-select, paste (8 gate, 2026-10-01)
- [✓] Paste flip-X, flip-Y, rotate CW/CCW — found R103 (H also hid the Hierarchy), fixed (8 gate, 2026-10-01)
- [✓] Undo/redo single edits (8 gate, 2026-10-01)
- [ ] Rect fill, line, flood fill, paste, multi-erase each undo as **one** batch
- [✓] Redo stack clears after a new edit (8 gate, 2026-10-01)
- [✓] Undo after save re-marks unsaved (8 gate, 2026-10-01)
- [ ] Step 1-15: undoing back to what was saved takes the `*` away
- [ ] Step 1-15: press [ + Tile ] in the Palette, then paint. Ctrl+Z takes the paint
      back. Click in the Palette, and Ctrl+Z takes the new item back. Once nothing
      is left there, Ctrl+Z goes on with the map

## 6. Editor — properties and inspector

- [ ] Step 1-20: rename a level that an exit leads to: it asks and names every place. Keep changes nothing (R235)
- [ ] Step 1-20: File > Save As, type a plain name: the new level is in the project, with that name on its tab. `../x`
      is refused (R236, R253)
- [ ] Step 1-20: select an object in the Hierarchy, rest the mouse on another, press `;` `'` `I` `T` `D`: it is always the
      selected one (R237). Ctrl+S while a field is typed in saves (R243). `+ Add stat`, a name, Tab, a value (R254)
- [ ] Step 1-20: press N a few times: the present name is there, and never an n (R240)
- [✓] Rename level; resize level (what is outside the new bounds is removed; since 1-19 it says how many objects and spawns that were) (8 gate, 2026-10-01)
- [ ] Give an object a script, a tag, a character and an exit
- [✓] Toggle solid / trigger (8 gate, 2026-10-01)
- [ ] Set "layer" and "hits" on an object and on the player; "layer" on the ground
- [ ] R210: open "hits" on the player and untick every layer: it says "nothing", with a
      note below it. F5: the player walks through walls. Tick "Everything" again
- [ ] Save, close, and reopen a level whose objects use non-default collider
      layers/masks — layer/mask filtering behavior survives the round trip
      unchanged (Phase 6 Step 7's bitmask is `#[serde(skip)]` and only
      recomputed from the saved layer/mask strings on load —
      `bristlebit/tests/collision_layers.rs`'s save→load test is the automated
      form of this check; this is the manual editor-side cross-check)
- [ ] The player has the fields every other object has, and nothing of its own
- [✓] Step 9-6: a tile's fg/bg, sprite and clip; the Actor section (on/off,
      speed, physics, tints, stats add/edit/remove); the player's fg/bg
      and collider size — all from the Inspector, scrolled with the wheel
      (9-6, 2026-10-01; automated in `tests/editor_inspector.rs`)
- [ ] Step 1-17: File > Project Settings: type in every field, pick from both lists. Ctrl+Z takes each back,
      Ctrl+S saves. **tile** changes the map at once, and play at the next F5. The rows about turns are grey
      in real time. A name typed without Enter is saved by Ctrl+S, F5 and another page too
- [ ] Step 1-11: press Q and click a tile. Change every field of the Inspector once with
      the mouse; Ctrl+Z takes each change back in one step
- [ ] Step 1-11: the same without a mouse: F2, then Tab, arrows, Space, Enter and Escape.
      Letters typed in a field are not shortcuts, and F2 from a field leaves it
- [ ] Step 1-11: type a tag, and click another tile without pressing Enter: the first
      tile gets the tag, the second does not
- [ ] Step 1-11: an open list or colour box takes the click; the map under it does not
- [ ] Step 1-11: leave the editor alone: Task Manager shows no graphics use for it
- [ ] Step 1-11: `cargo run --example ui_kit`: F1 beside docs/ui/04-ui-kit.png, then F2, F3.
      Also with a gamepad: cross and shoulder buttons move, South presses, East leaves
- [ ] Step 1-17: Project Settings, **view**: 5 x 5 becomes the smallest there is, and a size that does not
      fill every screen says "bars on some screens". It shows at the next F5
- [✓] Step 9-6: File > New Scene writes `scenes/<name>.rhai` and opens it;
      New Script `scripts/x` creates the folder (9-6, 2026-10-01)
- [✓] Step 9-6: a copy of a demo, run from another working directory,
      plays (project-relative paths) (9-6, 2026-10-01)
- [ ] Add a named spawn, and drag it to another cell
- [ ] Step 1-19: File > New Level: the map and the Hierarchy are empty. F5 plays it without a warning
- [ ] Step 1-19: right-click the ground: Add Object, type a name, Enter. Add Player: a green @ that walks at F5 once it has
      a script. The Level menu does the same. A second Add Player is player 2, without the camera
- [ ] Step 1-19: put an object on painted ground. Drag it away, copy it, cut and paste it, delete it, and Ctrl+Z each time.
      The ground under it never changes, and each is one step of undo
- [ ] Select a spawn that is on painted ground and press Del twice: the ground stays (R227)
- [ ] Step 1-19: while dragging, the object shows where it would land. Escape puts it back. It never lands on
      another object of its layer, outside the level or on a locked layer: the frame is red there
- [ ] Step 1-19: drag onto the map: a picture, a clip and a script from Files, and a tile from the Palette. On the ground
      each makes an object; on an object the first three change it. A script for an object that has one asks first
- [✓] Step 1-19: right-click a painted wall, Make Object: it looks the same and has a name. Ctrl+Z makes it ground again (Phase 1 gate, 2026-12-25)
- [ ] Step 1-19: two objects on two layers in one cell: a second click selects the one behind. The eraser takes neither
- [ ] Step 1-19: open a level from before 1-19 (the Projects folder has one). It looks and plays as it did, its objects have
      names, and it keeps its old file until it is saved
- [ ] Step 1-19: continue a saved game of Emberfall and one of Depths of Ember that was made before 1-19
- [ ] Step 1-19: the title screens of the demos have no player: their menus work with keys and mouse. "Play From Here" is
      grey there, and Home goes to the middle of the map
- [ ] Text input: typing, backspace, Enter, Escape — for every `TextInputPurpose`
- [ ] Switching level with a click in Files paints nothing on the new level (R104)

## 7. Editor — palette

- [ ] Step 1-16: the Palette scrolls, Find follows each letter, groups fold, and Pictures shows only pictures
- [ ] Step 1-16: type a Group in the tile editor. The tile moves there, and so does what was painted with
      it in the Hierarchy, if it is an object. An old palette without groups is one plain list
- [ ] Step 1-17: [ Edit ] opens the page of the tile. Type a character, click one, pick a colour in front and
      behind, mix one, and type a code and numbers. The two pictures at the right follow
- [ ] Step 1-17: pick a sprite and a clip there, tick Solid and Trigger, type a tag. [Copy], [Delete], Ctrl+Z.
      [ + Group ] makes a group. Escape goes back and saves nothing; Ctrl+S saves (`project.palette.ron`)

## 8. Editor — script editor

- [ ] Step 1-20: copy text in another program and paste it in a script (R238). Ctrl+Home, Ctrl+End, Page Up, Page Down,
      and selecting with the mouse, also past the lower edge (R257, R78)
- [ ] Step 1-17: open a script from the map's Files, from the list at the left, and with the Script tab. Make one
      with + and with [ + New script ]
- [ ] Step 1-17: three scripts open: go from tab to tab. Each keeps its cursor, its place and its undo. Close one
      with changes by the right and by the middle button: it asks. Close the last: the page stays
- [ ] Step 1-17: the functions at the left with their lines, also while a line is wrong. A click goes there
- [ ] Step 1-17: put the cursor on `get_path`, on a function of the script, and on a word in a comment. The
      Inspector shows the reference, only the name, and nothing. [ More ] opens the reference
- [ ] Type, navigate with cursor keys, scroll. Save; the `*` goes on the tab and in the list
- [ ] Edited script takes effect on next play
- [ ] Type a mistake and wait a moment: the line is red, the reason stands under it and in the Console with
      its line. Put it right: both go, without saving (7C-7, 1-17)
- [ ] A runtime script error during F5 preview appears in the editor
      console after returning (7C-7, R18)
- [ ] Shift+arrows and Shift+click select text; Ctrl+A selects all; a
      plain arrow move afterward collapses the selection (7C-8)
- [ ] Cut/copy/paste round-trips text, including non-ASCII, within the
      editor; cut/copy also lands on the OS clipboard for pasting into
      another application (7C-8)
- [ ] Typing while a selection is active replaces it
- [ ] Ctrl+Z/Ctrl+Y undo/redo script edits; a burst of typing (or of
      Backspace) undoes as one step, not one per character (7C-8)
- [ ] Ctrl+F goes to the search; typing searches live and counts (`2 of 5`); Enter goes to the next (wrapping);
      Escape goes back to the text. The place found is always on the screen (R77)
- [ ] A line longer than the panel width scrolls horizontally as the
      cursor moves past the edge, with a `…` marker where it's clipped
      (7C-8)

## 9. Editor — panels, menus, files

- [ ] Step 1-20: open a level for the first time: all of it is seen, with its edge. Zoom, go to another tab and back:
      the view is as it was left
- [ ] Step 1-20: tap list boxes on a touchpad, and turn the wheel one notch at a time over a list and over the map (R241, R242)
- [ ] Step 1-20: right-click a script in use in Files, Delete: every place is named (R245). A double click on a folder opens
      it (R255). Make a folder with a script in the Explorer and come back: it is there (R261)
- [ ] Step 1-20: export a game with a script that has a mistake and an exit to nowhere: both are named, and no SUCCESS (R244)
- [ ] Step 1-13: drag each panel by its title or tab to the left, the right and the
      bottom. Boxes show where it can land, and it is always the one you see after
- [ ] Step 1-13: let a panel go away from every box: it floats. Its corner makes it
      bigger. Escape during a drag puts it back
- [ ] Step 1-13: double-click a title: only its name is left at the edge. A click on
      the name brings it back
- [ ] Step 1-13: drag every gap. Right-click a title and try each line of the menu
- [ ] Step 1-13: change the layout, close the editor and open it: the same. Ctrl+0 and
      View > Reset Layout give the standard one
- [ ] Step 1-13: F1, F2, F4 and H show their panel, also one behind another tab
- [✓] Panels don't swallow canvas clicks (8 gate, 2026-10-01)
- [ ] Step 1-16: the menus by mouse and by keyboard: a tap on Alt, arrows, a letter, Enter, Escape. Alt+Tab
      and Alt+drag do not open them. Nothing under an open menu reacts
- [ ] Step 1-16: a tab for each open level. The right or middle button closes one, and it asks about that
      level only. The last one stays
- [ ] Step 1-16: the Hierarchy lists every object, exit and spawn. A click selects it and shows
      it on the map. Find, fold, and the arrow keys
- [ ] Step 1-16: right-click a panel's title, a level's tab, a file, a line of the Hierarchy, and with
      Select an object, a spawn and the ground. Try each line, also close to the edge of the window
- [ ] Step 1-16: Edit > Duplicate and Ctrl+D copy what is selected, an object or a spawn, and select the copy.
      Twice in a row makes two. Since 1-19 the player is copied like any object. With nothing selected the line is grey
- [ ] Step 1-16: with Select, Del deletes only what is selected, and says why when it does nothing. With a
      drawing tool and nothing selected it erases under the mouse
- [ ] Step 1-16: on the Script page and in Editor Settings, the lines of Edit and Level that are about the map
      are grey. Undo and Redo on the Script page are for the script
- [ ] Step 1-16: Help > Script Functions opens the reference in the browser, also without the docs folder
- [ ] Step 1-16: File > Open Level (Ctrl+O): type a part of a name, Enter. One Escape closes it
- [ ] Edit > Editor Settings: a theme and each size take effect at once and are there after a restart.
      Every bar, panel and dialog follows, the map does not, and clicks land where things are drawn
- [ ] Step 1-16: Files: go into a folder and up again; its name is at the right of the tab. New Folder makes
      one there. Rest the mouse on a picture, a tileset and a clip: it says what they are
- [ ] Native file dialog (`rfd`) opens where wired
- [ ] Grid (over the tiles since 1-16), Collision and the "?" page; Escape or a click closes the page
- [ ] Step 1-16: the Console: Problems, Log, All and Clear. Long messages go on over more lines. Scroll up
      while a game writes more: it stays there
- [✓] (8 gate, 2026-10-01: Save, New Script, Close Project — found R106, Close Project quit the app after an `--editor <level>` launch, fixed) Save, Save-As, New, Open, Close Project — **known gap, see D18** (§14): saving scrambles the level's tile order (`LevelGrid.tiles` is a `HashMap`, not sorted before writing `LevelData.tiles`). Not a reason to fail this item — tile *content* survives correctly, only *order* is unspecified — but don't use an editor-saved level to check for a clean diff, (The classic roguelike floors are test fixtures in `bristlebit/tests/fixtures/classic_roguelike/` since Step 9.5-3; their generator is retired.)
- [ ] With unsaved work, the window's close button, Close Project and Export all
      ask first. Escape changes nothing, and each unsaved file has its own tick
      box (R124, R167)
- [ ] Step 1-15: change two levels and two scripts, going from one to the other in
      Files. Nothing asks, each keeps its changes and its undo, and each has a `*`
- [ ] Step 1-15: File > Save All saves them, and the stars go
- [ ] Step 1-15: change a clip, press Escape, open Animation Clips again: the
      change is still there. So are the names of a tileset after Escape
- [ ] Step 1-17: import a picture as a tileset: type the size of a cell, margin and spacing, name cells by a
      click and by a drag, [ Save ], [ Add to palette ] and [ Add all to palette ]. Open it again with Edit >
      Tilesets and by a double click in Files. Close its tab with changes: it asks
- [ ] Step 1-17: rename a picture that is used, and take a name away: both ask first, and list where it is used
- [ ] Step 1-17: a clip: [ + New clip ], frames by clicking the sheet and with [ + ], < > Copy Delete, Space, comma and
      full stop, speed and Loop. Duplicate by a right click. A long one scrolls. F5 plays it unsaved
- [ ] Step 1-15: open a script here and change it. Change it in another program as
      well and save it there. Ctrl+S here asks: Cancel, Keep mine, Take theirs
- [ ] Step 1-15: right-click a file > Delete asks, and says when it is open with
      changes
- [ ] Step 1-15: Project Settings: Ctrl+Z and Ctrl+S. F5 plays unsaved settings,
      scripts and other levels as they are on the screen
- [ ] The close button during an F5 preview goes back to the editor and asks;
      Quit Game in a preview goes back to the editor (R124)
- [ ] New Level, Rename Level and Save As with a name in use offer a free name,
      Rename and Replace (R164)
- [ ] With the Console in front of the Files, the wheel and clicks leave the list
      of files alone (R157)

## 10. Editor — node graph

Visual scripting stays: roadmap step 1-4 fixed its bugs and 5-4 rebuilds it.

- [ ] Step 1-17: open the graph of an object with the Graph tab. Add a node from the list, with a right click and with
      Space. Drag it, connect by dragging and by two clicks, delete with Del
- [ ] Step 1-17: a click only selects. Type its value in the Inspector; it starts with what the node has. Copy
      and paste a node with Ctrl+C and Ctrl+V. T and [ Tidy ] put everything in columns
- [ ] Step 1-17: a graph made before looks right, nothing lies on something else, and opening it leaves the level
      without a `*`
- [ ] Step 1-17: Ctrl+Z and Ctrl+Y there. Paint a tile, go back to the graph, Ctrl+Z: nothing changes, and it
      says why (R177)
- [ ] Step 1-17: drag a node, and with the button still down press Ctrl+S, F5 or Escape: it stays where it
      is. While typing a value, Ctrl+S and F5 enter it, and Escape gives it up: the node keeps the old one
- [✓] Step 1-17: with a graph open, take its object out of the level in another program and press Ctrl+S here: the map,
      and the reason (Phase 1 gate, 2026-12-25)
- [ ] Step 1-17: the graph at 2x and 3x in Edit > Editor Settings (R79)
- [✓] Graph saves into the `.level`; close the level, open it, and the graph is
      still there to edit (R174) (Phase 1 gate, 2026-12-25)
- [✓] Generated Rhai runs in play mode (Phase 1 gate, 2026-12-25)
- [✓] A counter: On Update > Set Variable > Draw HUD, with Get Variable + 1 wired
      into Set Variable. The number climbs and shows without ".0" (R143, R171, R172) (Phase 1 gate, 2026-12-25)
- [ ] A score: Key Press > Set Global, with Get Global + 1. It starts at 0 (R144)
- [✓] Step 1-10: two objects with the same graph, On Update > Add to Global: the total
      climbs by 2 a step (R178) (Phase 1 gate, 2026-12-25)
- [ ] A dice roll: Random Int with number nodes 1 and 6. Show it and store it:
      both get the same number (R146)
- [ ] Two events wired to one action both run it (R145), and two wires from one
      output both run (R173)
- [ ] Drawing the same wire again removes it. A wrong wire is refused, with the
      reason at the top
- [ ] Click a Math or Compare node and pick another sign in the Inspector (R175)
- [ ] An object with a graph and a script file runs both (R176)

## 11. Play mode

- [ ] Step 1-20: F5 with a mistake in a script: a short line says what is wrong first, and goes away. The Console has all of
      it. An exported game shows no line of the engine at all (R184, R250)
- [ ] Step 1-20: Shift+F5 leads back to the editor, also in the pause menu and in a battle, and does nothing in an exported
      game (R249)
- [ ] Step 1-18: an object without a picture draws nothing (R231): Emberfall's title beside the well, and the
      corners of both Ember Front maps without fog. A script that gives it a character, a picture or a colour shows it
- [✓] F5 enters play; Escape opens the pause menu (7B gate, 2026-09-07)
- [✓] F5 from the editor shows ONLY the play screen — no editor panels,
      bars, dock tabs, or the editor's own viewport bleeding through where
      play draws nothing (R51, master plan §3.2: the paused editor used to
      be drawn underneath every preview). Esc's pause panel draws OVER the
      still-visible play screen. Back to Editor restores the editor
      cleanly — its menus open and panels respond on the first click — also
      after resizing the window while in play. Check both demos.
- [✓] Pause menu: Resume, Back to Editor, Quit — all three render; only
      Resume actually clicked/keyed through this pass (7B gate, 2026-09-07)
- [ ] Shrink the play window well below the pause panel's own size
      (~400×220 physical px) and press Esc: the panel draws flush to the
      top-left, no panic (R86, master plan §3.2)
- [✓] Tiles spawn with correct solid/trigger/tag/layer/collider layer —
      via `roguelike_level_integrity.rs`/`trigger_collider_layer.rs`
      (automated) plus visual confirmation walls block movement and floor
      doesn't (7B gate, 2026-09-07)
- [✓] The player stands where its object is on the map, with its glyph, tag, texture
      (7B gate, 2026-09-07 — green `@` at the level's authored spawn)
- [ ] **Corrected in Step 4k**: movement is entirely script-driven as of
      Phase 4 — `PlayState` itself contains no movement code, no
      tag-specific strings, no score. `demos/roguelike/`'s own `player.rhai` does
      turn-gated grid movement (bump-to-attack instead of colliding; no
      corridor snapping or diagonal normalization — those were
      realtime-AABB-movement concepts and no longer apply to this demo's
      grid-based turn model). A different script-driven project could
      still implement realtime AABB movement itself; the engine no longer
      assumes either.
- [✓] Wall bump consumes no turn; a move onto open floor does — via
      `roguelike_floor1.rs`'s
      `walking_into_a_wall_does_not_move_the_player_or_consume_a_turn`/
      `pressing_w_moves_the_player_one_cell_up_and_triggers_a_turn`
      (automated); live movement confirmed the player's screen position
      advances on open-floor presses, but the demo's own on-screen "Turn N"
      HUD counter (a `player.rhai` display, not engine state) appeared to
      increment on every keypress including an apparent wall bump — not
      re-litigated live since the automated test is the authoritative
      check for the actual engine-side invariant (7B gate, 2026-09-07)
- [ ] Bump-to-attack: walking into a tagged "enemy"/"boss" entity attacks instead of moving, and still consumes a turn — not exercised live this pass (floor2's nearest monster wasn't reachable in a short move sequence); covered by `roguelike_combat.rs` (automated)
- [ ] Step 1-21: put an object without a background on coloured ground: on the map and in F5 it has that colour behind it, and the
      sign of the ground is gone. Walk from one colour onto another: no grey box on the way. One with a background keeps it
- [ ] Step 1-21: in an exported game F3 and Shift+F5 do nothing, and no line of the engine appears. F11 fills the screen. In F5, F3 works as before
- [✓] F3 toggles a debug overlay (level name, position, backend, FPS) — off by default, not a permanent bar (Step 4g; matches the standing preference that this kind of info be a toggle, not always-on chrome) (7B gate, 2026-09-07 — confirmed `Mode:WGPU AS FPS:75`, also a live sanity check that R23's frame-pacing fix didn't peg FPS to some stale cap)
- [ ] Camera follows with lerp and clamps at level edges — not exercised;
      floor2's viewport didn't scroll during this pass (7B gate, 2026-09-07)
- [ ] Camera shake fires and decays — relies on the automated
      `render_time_shake_jitter_never_touches_the_deterministic_rng_stream`
      test; a transient per-frame jitter isn't reliably catchable in a
      static screenshot, not independently confirmed live (7B gate, 2026-09-07)
- [ ] Particles spawn, move, and expire — not exercised live this pass
- [ ] Glyph animation clips play (`register_clip` + `play_clip`/`play_clip_once`) — the legacy `Sprite.frames`/`frame_rate` glyph-cycling fields were removed in Step 3e — not exercised live this pass
- [ ] Texture sprites render when a tile has a texture — neither shipped
      demo uses a textured tile; not exercisable without one
- [✓] Script-drawn HUD (`ctx.draw_hud`) survives opening the pause menu instead of vanishing (Step 4g fixed a real bug here, catalogued as D16) (7B gate, 2026-09-07 — HP/Gold/Potions/Depth/Turn HUD stayed visible with the pause overlay open)
- [ ] Last 3 log lines render at the bottom of the viewport (now full-height as of Step 4g — no bottom bar to sit "above" anymore) — no loggable event triggered this pass
- [✓] Exit trigger loads the next level; relative paths resolve — live
      in the Phase 9 gate pass (2026-10-01): floor 1's stairs to
      `floor2.level#door`, arriving at the named spawn; also covered by
      `an_unlocked_exit_triggers_a_level_transition`/
      `a_locked_exit_does_not_trigger_a_level_transition` (automated)
- [ ] Script log transfers to the editor console on exit — not exercised live

### Phase 9 — scenes, camera, menus/dialogue, spawns (gate pass 2026-10-01)

- [✓] Esc in play pushes the "pause" scene: the engine menu (PAUSED,
      Resume / Back to Editor / Quit Game) in the bundled TTF font, world
      frozen beneath; Up/Down + Enter drive it; Escape resumes. In a
      direct run (`bristlebit level.level`) there is no Back to Editor
- [✓] A project's `scenes/pause.rhai` replaces the built-in menu; a scene
      it pushes with `data` reads it back; closing the top scene returns
      the keyboard to the menu beneath; resuming leaves no HUD behind
      (R112)
- [✓] A scene pushed with `pauses_world: false` draws over the level while
      the player still moves
- [✓] Script camera: `set_camera_zoom(2)` zooms around the player,
      `set_camera_target(id)` pans smoothly to that tile,
      `clear_camera_target()` pans back
- [✓] `draw_dialogue`: speaker line, word-wrapped text, three lines a page,
      Enter turns the page and closes it; `menu_open`: title, highlight
      moves with Up/Down (the player doesn't), Enter confirms
- [✓] Named spawns: an exit to `path#spawn` (or `load_level(path, spawn)`)
      enters at that spawn; a v6 level opens in the editor with its named
      spawns in the Hierarchy and saves as v7 (duplicate names renamed
      `_2`)
- [ ] Save mid-scene / mid-menu and load — covered by
      `a_save_made_with_a_scene_open_reopens_it_on_load` and
      `an_open_menu_survives_a_save_and_load` (automated); not live (the
      RPG's Save closes its menu first, by design)

### Phase 9 — the RPG demo (`cargo run -- demos/rpg/title.level`, Step 9-8)

- [✓] Title: New Game / Continue / Quit; Continue with no save says so
- [✓] Town: square 16x16 sprite tiles; the hero walks tile by tile with a
      two-frame walk clip, faces left/right, and passes in front of or
      behind trees and people by height (y-sort); Space facing the elder pages his dialogue, the "Help the
      elder?" menu branches, accepting adds 2 potions; the sign and the
      shop (buy a potion for 10 gold) talk too
- [✓] The inn door enters the inn at its doorway; resting costs 5 gold
      and heals; its door leads back out to the inn's door in town
- [✓] The east road enters the field; tall grass (drawn over the hero)
      starts a battle now and then: backdrop, foe and both heroes as
      sprites, a menu per hero (Lyra has Fire), the slash effect, enemy
      hits shake the screen; winning pays gold; the map's hint line is
      blanked during battle
- [✓] The cyclops at the path's end roars, then fights (no running);
      losing wakes the party at the inn with half its gold
- [✓] Esc opens the RPG's own menu (Party / Items / Save / Title / Close);
      Save shows "Game saved"; Title screen > Continue returns to the
      spot it was saved at

### Phase 9.5 — the roguelike demo (`cargo run -- demos/roguelike/title.level`, Step 9.5-3)

- [✓] Title: the "DEPTHS OF EMBER" banner; New game starts depth 1;
      Continue with no save says so; Quit quits
- [✓] A generated floor: rooms and corridors, the first room in view,
      the rest black until seen, seen-but-out-of-view cells dimmed
- [✓] Arrows move; walls block; monsters wake when they come into view,
      chase and attack; bumping a monster attacks it; the log reports
      every hit in colour; a kill leaves a `%` and pays XP
- [✓] G picks up the item underfoot; Q drinks a healing potion
- [✓] Enter on `>` goes one floor deeper (depth in the panel goes up);
      floors get nastier with depth (the latter by test:
      `floors_1_10_and_20_are_whole_connected_and_stocked_by_depth`)
- [✓] Dying shows the death screen; Enter returns to the title; a death
      overwrites the save (Continue can't undo it)
- [✓] Esc: Continue / Save and quit / Quit without saving; Continue on the
      title returns to the saved floor, log and all
- [✓] Mouse-look names what's under the mouse when it's in view
- [✓] (9.5-4) I opens the pack; potions heal; lightning strikes the nearest
      monster in view; confusion and fireball show a cursor (arrows/mouse
      to aim, Enter or click to cast, Backspace to cancel) and the
      fireball burns you too if you're in it
- [✓] (9.5-4) Equipping a weapon or armour swaps it with the old one;
      the panel's power/defense and gear line update; C shows the
      character sheet
- [✓] (9.5-4) Enough XP opens the level-up choice; floor 20's Amulet
      carried to the `<` wins (the victory screen, then the title)

### Phase 9.5 — the shooter demo (`cargo run -- demos/shooter/arena.level`, Step 9.5-5)

- [✓] The 160x60 arena scrolls with the player (camera bounded to it);
      floor dots show motion; the HUD's row 0 leaves F3's bar visible
- [✓] A countdown, then wave 1's grunts arrive away from the player;
      holding the mouse fires; kills score and explode (sound)
- [✓] Gunners keep their distance and shoot; the spread/shotgun/rapid
      powerups change the shot and time out (HUD timer)
- [✓] Wave 12's Core: an armoured ring, a health bar, rings of shots
- [✓] Esc: Resume / Restart / Screen shake ON-OFF (saved to
      `ember_assault_options.sav`) / Quit
- [✓] A death saves a new best score (`ember_assault_best.sav`): "A NEW
      BEST SCORE!" on the death screen, the file holds it (9.5 gate,
      2026-10-01; also `a_death_saves_the_best_score`)
- [✓] `stress.level`: 300+ live entities at 60 FPS in a debug build (F3)

### Phase 9.5 — the first-project tutorial (`docs/tutorials/first-project.md`, Step 9.5-6)

- [ ] Step 1-18: followed from New Project on: the room is painted with Fill and Rect before Add Player
- [✓] Followed in a fresh project: the wizard with Basic Room, a Coin
      palette entry ([+ New], [ Edit ], trigger, tag, colour), coins on
      Foreground, a wall on Main, the script typed in the script editor
      and set on the Player; F5 collects all five ("You found them all!");
      Escape's pause menu
- [✓] A script whose lifecycle function ends on a value (the coin pickup's
      `add_global`) keeps running (R119)
- [✓] File > Export Game through the OS folder picker; the exported
      program plays the level

### Step 1-3 — export, Escape, undo, characters

- [ ] Export a project with levels in a subfolder and a `notes.txt`. The
      Console says SUCCESS and names `notes.txt`; the game plays (R133)
- [✓] Step 1-12: export a demo from `target/release` to a folder on another drive or a USB stick. In it
      are the program, the project and `.standalone`, and nothing of the editor (Phase 1 gate, 2026-12-25)
- [ ] Step 1-12: rename `bristlebit-player.exe`. Export says that it is missing and how to build it,
      and asks for no folder. With a copy of `bristlebit.exe` under that name it says it is no player
- [ ] Step 1-12: rename a level and export again to the same place: the old level and your saved
      games are named, and still there
- [ ] Step 1-12: take the levels out of an exported game, or cut one in half in Notepad: a window says
      what to do, in words for somebody who only plays
- [ ] Step 1-12: a PNG, JPEG, BMP and GIF as a tileset: the same in the editor, with F5 and exported
- [ ] In Emberfall's shop or inn, Escape closes the menu and nothing else;
      a second Escape opens the pause menu (R131)
- [ ] Resize a level smaller than its objects and spawns: it says how many are
      removed. Ctrl+Z: all are back (R132)
- [ ] `draw_hud` with "é ñ ─ █" shows those characters, in ASCII games and
      on tiles; an emoji shows a hollow box (R130)

### Phase 9.6 — Ember Front, the tactics demo (`cargo run -- demos/tactics/skirmish.level`, Step 9.6-4)

- [✓] The board: ASCII terrain under sprite buildings and units, the map
      left of the panel, row 0 under the HUD bar; both armies in team
      colours; a "BLUE ARMY'S TURN" curtain first (hot seat with fog)
- [✓] Enter or a click dismisses it; arrows, WASD or the mouse move the
      cursor; the panel names the terrain (with defence) and the unit under
      it
- [✓] Selecting a unit shows its move range (blue), what it could hit
      (red) and the route to the cursor (`*`); choosing a cell opens Attack
      / Capture / Wait; the unit walks the route and greys out
- [✓] Attack shows the damage forecast (and the counter), then deals it;
      HP below 10 shows as a digit on the unit
- [✓] An empty cell opens End turn; red's curtain, then red's view: its own
      army, blue's units hidden in fog, blue's buildings dimmed
- [✓] Capture and Build live (Phase 9.6 gate: a full hot-seat match and a
      full match against the computer, each to "BLUE ARMY WINS")
- [✓] R122: the day limit — the title's "Day limit" row (30/50/20/Off,
      remembered); "DAY 3/30" in the HUD; past it the banner names the
      winner and why ("Day limit: more buildings" / "a stronger army" /
      "A DRAW")
- [✓] Step 9.6-5: the title (`demos/tactics/title.level`, the project's
      start level): Hot seat / Versus computer / Watch / Map (Twin Bridges,
      Great War) / Fog on-off (remembered next run) / Continue / Quit
- [✓] Step 9.6-5: Versus computer — end blue's turn and red's computer
      moves every unit, builds and hands back (day 2) in a second or two
- [✓] Step 9.6-5: Watch on Great War (60x40, 120 units) — the camera
      follows the unit moving; F3 shows the frame rate in the HUD bar's
      right half (76 FPS in a debug build)
- [✓] Step 9.6-5: Escape > Save game > Title screen > Continue restores the
      board, funds and whose turn it is
- [✓] Step 9.6-5: `docs/tutorials/tactics.md` replayed in a fresh project
      (painted and wired in the editor; hot seat and versus computer play)

## 12. Turn-based mode

**Corrected in Step 4k: promoted to the primary play-mode section** —
`demos/roguelike/` is turn-based (`GameplayLoop::TurnBased`), and this is the
model most of Phase 4's own automated tests (`tests/roguelike_*.rs`)
already exercise headlessly via `TurnHarness`. This section is for what
those tests can't see: how it actually *feels* to play.

**Rewritten in Phase 5 Step 5f** (docs/bristlebit-phase5-plan.md): `ctx.trigger_turn()`
is gone, replaced by `TurnScheduler` (`scheduler.rs`) plus the `on_turn`
lifecycle function and `ctx.act(cost)` — see `docs/bristlebit-scripting-api.md`'s
"The command boundary" section. Looking for collisions
is now gated on whether `TurnScheduler` actually resolved an actor's turn
this step, not on a script explicitly flagging one.

- [ ] A TurnBased project only looks for collisions
      (and runs `on_collide`) on a step that actually resolved an actor's turn —
      physics itself never integrates in turn mode at all anymore (D7,
      fixed Step 5f)
- [ ] Rendering stays responsive while the world is idle
- [ ] FPS (F3 overlay) stays reasonable on floor2/floor3, not just floor1 —
      **regression found and fixed live in Step 5f** (docs/bristlebit-phase5-plan.md,
      D11 row of the defect table). Two contributing causes, both fixed:
      (1) Step 5e/5f's `on_input`/`on_turn` passes each rebuilt a full
      `World`-derived `ScriptState` snapshot, turning "one rebuild per step"
      into up to three — fixed by sharing one `WorldSnapshot` (`Rc::clone`,
      O(1)) across all three passes per step instead of each rebuilding its
      own; (2) the much bigger one — `Cargo.toml` had no `[profile.dev]`
      overrides at all, so `wgpu` and every other dependency compiled fully
      unoptimized in a debug build (a well-known wgpu-specific debug-perf
      trap, unrelated to anything in this codebase), *and* `bristlebit`'s own
      code (the `WorldSnapshot`/`ScriptState` construction and `apply_ctx`
      loops (1) is about) was itself unoptimized too. Fixed with
      `[profile.dev.package."*"] opt-level = 3` (dependencies) plus
      `[profile.dev] opt-level = 1` (this crate's own code — confirmed via
      headless benchmarking that the dependency-only override alone changed
      nothing; the crate-level one is what cut floor2's per-step
      script-logic cost ~3.75x). floor2 will still run somewhat slower than
      floor1 even now — that's the still-open part of D11 (per-step
      snapshot cost is `O(entities)`, opt-level 1 lowers the constant
      factor, doesn't remove the O(entities) itself) — the bar here is "no
      longer visibly janky on capable hardware," not "identical to floor1."
- [ ] Scripts still run each frame in turn mode (current behaviour — confirmed intended: it's what lets a rat's hp/death check and a stairs tile's lock-state update every frame, even between player turns)
- [ ] One keypress moves the player exactly one cell and advances exactly one turn — no double-moves on a slow frame, no dropped presses on a fast one (automated: `tests/roguelike_floor1.rs`)
- [ ] Enemies visibly act on the frame(s) *after* your turn, not the same frame — should read as "they wait for you," not simultaneous. As of Step 5f each enemy resolves its own turn on its own frame (`TurnScheduler`'s "one actor per step"), so a floor with several enemies takes that many extra frames to finish a round — at 60fps this should still read as instantaneous, not as a visible stagger
- [✓] An asleep enemy (no line of sight yet, Step 4h's amendment) visibly does nothing until it wakes — tinted differently while asleep vs. awake (`DarkRed`/`DarkMagenta` vs `Red`/`Magenta`)
- [✓] Waiting (Space) and quaffing (Q) both visibly cost a turn, same as moving does
- [ ] Death screen appears the instant hp reaches 0; R restarts from floor 1
- [ ] A rat/boss's move visibly slides one cell rather than teleporting (Phase 5.5 Part 3's animation queue, `docs/bristlebit-phase5.5-plan.md` — `enemy.rhai` calls `ctx.animate_move` alongside `ctx.set_position`); the player's own movement is deliberately left un-animated (instant, as before) — not a bug if it looks different from an enemy's move
- [ ] The SAME actor's next turn does not advance while its own move animation is still playing (no double-move, no enemy acting twice on top of itself) — automated: `tests/turn_animation.rs`
- [ ] A DIFFERENT actor's turn resolves promptly even while another entity's animation is still draining — on floor2 (3 rats), the player should regain control almost immediately after moving, not feel a stall/freeze that scales with enemy count (D20, fixed in Phase 6 — automated: `tests/turn_animation.rs::two_actors_animations_overlap_instead_of_stacking`)
- [ ] A movement key tapped while the front actor's animation is playing still registers once it's your turn again — it must not need a second press (D19, fixed in Phase 6)

## 13. Save/load and scripting

### Input buffering (after Phase 1)
- [ ] One keypress triggers a script action exactly once, under sustained frame drops
- [ ] One keypress in the editor undoes/paints/menu-selects exactly once, under frame drops
- [ ] A press on a frame where the accumulator runs zero steps is still observed
- [ ] Press and release inside a single frame still registers
- [ ] `is_held` stays true for the whole hold, for one step at least, and false in the next step after the release
- [ ] Turn-based: a press while waiting for the turn is honoured when the turn arrives
- [ ] Mouse and gamepad buttons behave the same as keys

- [ ] Step 1-5: save in the roguelike, load, and the monsters, the turn order and
      the explored map are as they were. The same in Ember Front halfway through
      a match against the computer. Automated: `tests/save_and_continue.rs`
- [ ] Step 1-5: a level with a node graph (a counter, say) that also saves and
      loads: the count goes on after loading (R127)
- [ ] Step 1-5: a save made before 1-5 still opens (Continue on a title screen)
- [ ] Step 1-6: Ember Front against the computer, on a screen faster than 60 Hz
      if there is one: units slide and the computer moves at a comfortable
      speed, the same as on a 60 Hz screen. Automated: `tests/one_clock.rs`
- [ ] Step 1-6: in the roguelike, hold a direction key and then tap quickly:
      every tap is one step, none are lost, and the camera glides smoothly
- [ ] Step 1-6: save in the roguelike straight after a monster hits you, then
      load: the health, the monsters and whose turn it is are the same (R128)
- [ ] Step 1-6: F3 shows the real frame rate in real-time games as well
- [ ] Step 1-7: the shooter plays as before: move, aim with the mouse, hold to
      fire, die, press R. Automated: `tests/shooter_siege.rs`
- [ ] Step 1-7: in the roguelike, use, drop and cancel from the pack, aim a
      fireball with the arrows and with the mouse, cancel one with Backspace, read
      the character sheet (C), and take a level-up
- [ ] Step 1-7: Ember Front with two players at one keyboard: each has the cursor
      in their own turn only. Automated, on two computers: `tests/player_slots.rs`
- [ ] Step 1-7: a save made before 1-7 still opens (Continue on a title screen)
- [ ] Step 1-7: `set_var` in a level script's `on_input` does nothing, and the
      Console says so once, with the script's name
- [ ] Step 1-8: point with the mouse at small things near the bottom of the view: a
      monster in the roguelike (its name shows), a unit in Ember Front, an enemy in
      the shooter. The cell under the mouse is the one that answers
- [ ] Step 1-8: Ember Front on the Great War map: the view follows the cursor by keys
      and by mouse without running away, goes to a unit while it moves, and stays
      where it is behind the pause menu
- [✓] Step 1-8: an RPG battle's backdrop covers the whole view from the first moment (Phase 1 gate, 2026-12-25)
- [ ] Step 1-9: change a level without saving, press F5, and restart or go to another
      level and back: the change is still there. The file is unchanged
- [ ] Step 1-9: log something in two levels of a preview, then go back to the editor:
      the Console has both
- [ ] Step 1-9: Continue finds a save made before 1-9; a new save lands beside the
      demo's `project.ron`
- [ ] Step 1-9: edit a script while the game runs from F5: it changes within half a
      second. A mistake in it is reported once. An exported game does not change
- [✓] Step 1-9: export a demo, play it, save, close it and Continue (Phase 1 gate, 2026-12-25)
- [✓] Step 1-10: play the RPG and the roguelike from New Game: their scripts share files now (Phase 1 gate, 2026-12-25)
- [ ] Step 1-10: while the roguelike runs from F5, change `log.push(m)` in
      `scripts/common.rhai` to `log.push(["! " + m[0], m[1]])` and press G: the new
      message begins with "!". A mistake in that file is reported, and the game goes on
- [ ] Step 1-10: make a mistake in one object's part of a shared script: only that
      object stops, and the Console says which
- [ ] Step 1-10: `sleep(5)` in a script gives an error at once, and nothing freezes
- [ ] `save_game` writes a `.ron`; `load_game` restores world + persistent state
- [ ] Loading a save resumes at the right level with entities intact, including per-entity global state (`hp_<id>`, `aware_<id>`, etc.) — **D17 fixed in Phase 5 Step 5c** (docs/bristlebit-phase5-plan.md): `SaveState` now carries `globals`/`clips` too, restored directly by `PlayState::from_save` without re-running any script's `on_start`. Automated: `tests/save_load_globals.rs`.
- [ ] `on_start`, `on_input`, `on_update`, `on_turn`, `on_collide` all fire; missing ones don't error
- [ ] **Corrected in Step 4k** — deleted a wrong item that used to read "Per-entity scope persists across frames; removed on despawn." Rhai does not provide this: a script's own `let` does *not* survive between calls (`CallFnOptions::rewind_scope: true`) — see `bristlebit-scripting-api.md`'s "Per-entity scope" section, also corrected this step. What actually needs checking instead: per-entity state kept in globals/persistent (e.g. `"hp_" + id`) survives across frames and is cleaned up on despawn (nothing explicitly clears these keys today, but a despawned entity's id is never reused within a level, so stale keys are harmless, not a leak that matters).
- [ ] Hot-reload recompiles on file change and logs
- [ ] Compile errors show the file name; runtime errors log once

Exercise at least one function from every API group (see `bristlebit-scripting-api.md` §3):
- [ ] Transform · [ ] Tags · [ ] Glyph/colour/texture/animation · [ ] Input · [ ] Gamepad
- [ ] Globals · [ ] Persistence · [ ] Timers · [ ] RNG · [ ] Spatial queries
- [ ] Raycast · [ ] Pathfinding · [ ] Camera · [ ] Mouse · [ ] HUD widgets
- [ ] Particles · [ ] Audio (incl. spatial) · [ ] Hierarchy · [ ] Save/load · [ ] Turn

## 14. Known defects

`docs/defects.md` is the one list of open bugs. Check it before assuming a
manual test failure is new.

## 15. Determinism / replay gate (Phase 5 Step 5h+)

**Phase 5.5** (docs/bristlebit-phase5.5-plan.md Part 1) added CI
(`.github/workflows/ci.yml`, `windows-latest` + `ubuntu-latest`) that ran
`tests/replay.rs` on every push. That config was deleted at some point
before the 2026-09-06 review (R37) and stayed gone until master plan step
7A-7 restored it. **Since step 1-1 it runs only when started by hand**, until
step 1-14 turns it back on. The current `.github/workflows/ci.yml` runs
`cargo test --workspace` (which includes `tests/replay.rs` once) and then
`cargo test --test replay` two more times as independent fresh processes
(3× total per OS per run), plus `scripts/check.ps1`/`check.sh`. That is
still short of the 5×-independent-fresh-process discipline below, which
stays a **manual gate**: run it explicitly before trusting a Phase 5+
change that touches sim ordering, deferred writes, or RNG — CI's 3× isn't
sufficient proof for that class of change on its own. `tests/common/mod.rs`'s
`TurnHarness` was also rewritten in Phase 5.5 to drive
`bristlebit_sim::simulation::Simulation` directly, with no
`InputManager`/`MouseState`/`GamepadState`/winit `Key` anywhere in it — a
simplification, not a behavior change; nothing in this section's checklist
changes because of it.

- [✓] `cargo test --test replay` passes as 5 independent fresh process runs
      (not `--test-threads=1` reruns within one process — the point is
      catching anything that could only ever vary *between* processes, e.g.
      a stray `HashMap` reintroduced somewhere) (Phase 1 gate, 2026-12-25)
- [ ] If it fails, the reported checkpoint action number narrows down where
      to look before diffing the full RON dump by hand

## 17. Performance baseline (Phase 6, docs/bristlebit-phase6-plan.md)

`bristlebit-sim/examples/bench_sim.rs` — a headless, sim-only benchmark (no
wgpu/winit/kira in its build), run via
`cargo run --release -p bristlebit-sim --example bench_sim` from the repo root.
Not a CI gate (shared runners make ms numbers noise) — a manual perf check
to re-run after any change touching `Simulation::tick`,
`WorldSnapshot`, or `World::detect_collisions`, and compare against the
baseline table in `docs/bristlebit-phase6-plan.md` §1.

- [x] `cargo run --release -p bristlebit-sim --example bench_sim` runs clean
      (warns loudly if accidentally run in debug)
- [x] allocs/step at floor2 has dropped from the ~35,300 baseline (Steps
      3/4/5/6/9 land) — not required to hit a specific number, but should be
      a clear, large drop, not noise. **Final: 35,299 → 6,598 (-81%),
      measured after Step 8** (Steps 9-12 don't touch anything `bench_sim`'s
      counting allocator would see move — see their own write-ups in
      `docs/bristlebit-phase6-plan.md`).
- [x] The synthetic n=500 vs. n=2000 allocs/step ratio is closer to 1:1 than
      the ~3.6× baseline, once the non-collision per-step allocation stops
      scaling with entity count. **Final: 3.18× after Step 7** (down from
      3.61× at baseline) — closer to flat but not fully there, since
      `WorldSnapshot::build` is still `O(entities)` by nature, just far
      cheaper per entity; the O(colliders²) term that used to dominate that
      ratio at scale is gone as of Step 8.
- [x] `detect_collisions`'s share of total step time has fallen sharply at
      every scale after the collision-layer bitmask (Step 7) and
      sweep-and-prune (Step 8) land, most visibly at the 10,000-entity
      synthetic level. **Final: floor2 65% → 17%; n=10,000 synthetic 86% →
      22%.**
- [x] Manual: `cargo run -- bristlebit/tests/fixtures/classic_roguelike/floor2.level` (was `demos/roguelike/`, before Step 9.5-3) with the F3 debug
      overlay feels smooth (informal cross-check against the bench numbers,
      not a replacement for them — the bench doesn't see the render path).
      **Confirmed at Step 13's conditional check: F3 overlay read `FPS:59`
      on an unoptimized-own-code debug build (`cargo build`/`cargo run`),
      effectively pegged at the engine's 60fps cap — this is what closed
      Step 13 (`DrawList` buffer reuse) as skipped rather than built.**

## 18. Before you start

- [ ] Merge/rename so there is one trunk branch
- [ ] Port `demo/` forward from `main`; confirm all three levels load and play
- [ ] Screen capture: start screen → new project → paint → save → F5 → play → pause → editor → script editor → graph editor
- [ ] Copy `demo/` outside the repo as a migration reference
- [ ] Tag `v0.5.0-pre-refactor`
