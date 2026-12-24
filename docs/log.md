# Bristlebit work log

What each chat did, newest first. It is for whoever picks up next, so keep an
entry under about 15 lines. Plans go in [roadmap.md](roadmap.md) and bugs in
[defects.md](defects.md), not here.

When this file passes 20 entries, move the oldest into
`docs/archive/log-<version>.md`.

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

### 1-17 Every other screen, 2026-12-24, in progress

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
- **Try by hand (6):** make a clip from an own sheet, save it, duplicate it, add it to the palette and paint with it; F5 with a clip that is not saved; a long clip
  with more frames than fit in a row; take the name of a used picture away and look at the clip.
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
  When the tile or its graph is gone, the page goes to the map and says why, also in the Console. Save, F5, Escape, another page and closing the window all keep a node
  that is being dragged and a value that is being typed: Escape enters the value here. Fixed: R79 and R177.
- **Old graphs:** no node had to move. A node in the file has its place in cells, as before. A cell is 10 by 24 units on the page now, and a new node always fits where the old one was: narrower
  than 20 cells, and never higher. `a_node_fits_where_the_old_one_was` checks it for every kind. The view starts at the upper left node, which can be left of nothing.
- **Part 7b, still different from 03:** no parts that fold, `As events`, `As script`, outputs and help (5-4), Watch (5-10), counts like `3 ev` (3-5) and no small map (5-4, decided by Pichu). The nodes are
  the 65 there are, with their names and groups, and show their value inputs, because values come by wires until 5-4. So each port has a small square to take hold of, and wires that carry a value are blue.
  Extra: X on each panel, the filters of the Console, and what is wrong with a wire in the strip at the top.
- **Part 7b, decided without asking:** signs of Math and Compare are picked from a list, so a wrong one cannot be typed. A number that is no number changes nothing; it became 0. `T` tidies, as in the picture; it was `F`.
  The Hierarchy goes to the graph of what is clicked, and makes none. From another page the Graph tab leads back to the graph that was shown last. The wheel with Shift moves the view sideways.
- **Checked after part 7b, on Windows:** 1176 tests passed and 1 ignored, and `check.ps1`. The page is tested at all sizes of the interface (1x, 1.5x, 2x, 3x, 4x). Looked at 1440 by 900 beside its picture.
- **Part 8 should know.** Pichu asked for 7a, 7b and 8 without a stop between them (2026-12-24), and sees all of it at the end.
  - **8, clean up.** The old code: `ui/widgets.rs` keeps `draw_menu_item` for the start screen (1-18), and `draw_row` has no user any more. The comments
    that say "until part 7" or "until step 1-17". The tutorials: rpg.md and tactics.md say Import adds to the palette and has an `[ Import ]`
    button, `Alternating`, `Start level`, `View size` (roguelike.md too), and `FPS` of a clip, which is `speed` now. The checklist: Project Settings
    and View size in section 6 and the palette editor in 7 are about the old dialogs, "Naming pictures in Import Tileset and pressing Escape
    asks" in 9 is not so any more, and nothing is in it yet about the pages of the tilesets and clips. R193: the pictures. Then the "Done when" of
    the step, picture by picture (03, 07, 11 to 14, 19), three replays, and close 1-17 as the roadmap says.
- **Old tests that needed more than another key or row:** in part 5 the importer's tests are `editor_tilesets.rs` now, r196 and r205 for tilesets
  among them, and two that said names off the grid are dropped say the opposite. In part 4 `r95_the_color_pickers_…` and `r65_…` (the new page), and
  `editing_a_palette_item_…` (there is no Save & Close). In part 3 the first of `editor_project.rs`, written again for the fields. In part 2 `typing_into_the_save_as_…`, `backspace_removes_…`, `enter_commits_…` (the
  selection), `r132_…` (two fields for the size), `r202_…` (the window stays). In part 1 `r196_an_import_with_names_…` (Escape, as above); two that open the tile editor run one
  more frame; `script_editor_click_past_…` goes to the Script page first.
- **Next chat should know:** a test must never choose Import Tileset, Export or Script Functions in a menu: they open a window of the system and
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

### 1-4 Node graph bugs, 2026-12-23, done

- **Changed:** graph variables last and are saved (R143). Unset values count as 0 (R144). Several
  events can lead to one action (R145). Numbers fit whole-number and text inputs (R146, R172).
- **Found on the way, fixed:** the editor numbered output ports differently from the code, so only
  the first action of a graph ever ran (R171). A second wire from one output never ran (R173).
  Saving a level threw its graph away (R174). Math and Compare were stuck on + and > (R175). An
  object with both a graph and a script file ran neither (R176).
- **Decided (Pichu):** levels keep their graphs, so the level format is 8. Older levels still open,
  and still run from their generated `_graph_` files. The demos only had their version number raised.
- **Also decided:** a random node rolls once per event. Drawing a wire again removes it.
- **Checked:** 809 tests passed and 1 ignored; replay three times; `check.ps1`. The new tests in
  `graph_run_tests.rs` fail on the old code. `editor_graph.rs` builds the counter, score and dice
  with clicks, saves, loads and plays them. On Windows, by screenshot: a saved graph opened, wires
  drawn and refused, and all three playing with F5. **Linux was not tested.**
- **Try by hand:** the checklist, section 10. Start with the counter, then close and reopen the level.
- **Not done:** nothing. Found on the way and left: R177 (Ctrl+Z only works after leaving the graph)
  and R178 (two objects adding to one global in the same step).
- **Next chat should know:** 1-5 is next. **R127 now matters more:** graphs in saved levels also stop
  after loading a saved game. A port number is its place in `ports_for`'s whole list. In
  `codegen.rs`, `mem` is why a value can be read back in the event that set it.

### 1-3 Wrong behaviour, 2026-12-23, done

- **Changed:** script queries find an attached object where it really is (R129). Accents, lines,
  blocks, Greek and Hiragana draw; other characters are a hollow box (R130). Escape that closes a
  menu does not also pause (R131). Undoing a resize restores every spawn (R132). Export copies
  every folder and says SUCCESS only if all of it worked (R133). `reachable_within` stops at 65,536
  cells (R134). Infinite turn costs and impossible paths no longer crash (R135). `clear_hud()`, HUD
  drawn in `on_input`, and `load_level` or `quit_game` in `on_start` work (R136). A level finds its
  `project.ron` from inside the project and from a subfolder (R138).
- **Decided (Pichu):** Escape still pauses over a dialogue box or a menu that can't be cancelled.
  Export leaves out hidden folders, `.sav` files, older exports and unknown loose files, and names
  the loose ones. `API_VERSION` stays 7; the script reference lists the changes.
- **Checked:** 787 tests passed and 1 ignored; replay three times; `check.ps1`; no new clippy
  warnings; Ember Front's computer match takes 3.62 s, 3.52 s before.
  Most new tests were also run on the old code, where they fail. On Windows, by screenshot: the
  characters, Escape, a project started from inside its folder, `load_level` in `on_start`, and an
  export through the real dialog, then the exported game. **Linux was not tested.**
- **Try by hand** (also in the checklist, "Step 1-3" in section 11, and section 3):
  1. In Emberfall, Escape out of a shopkeeper's menu. Only the menu should close.
  2. Shrink a level past its spawn points, then Ctrl+Z.
  3. Export a project with levels in a subfolder and play it.
  4. Play the shooter's boss and a Great War turn: their attached parts are what R129 touches.
- **Not done:** nothing. Found on the way and left: R169 (`animate_move` on an attached object) and
  R170 (the editor is magenta when started outside the repository folder).
- **Next chat should know:** 1-4 is next. World overlays drawn in `on_input` still vanish; that is
  documented, so it stayed. `font/glyphs.rs` is the only place that knows the font texture's
  layout. `ProjectData::folder_of` finds a level's project. `on_start` is in `simulation/spawn.rs`.

### 1-2 Lost work and crashes, 2026-12-23, done

- **Changed:** closing the window, Close Project, switching level and opening another script ask
  about unsaved work. A level name in use is never taken without asking. New Project refuses a
  taken name, and opening a project never resets its `project.ron`. Files are swapped in whole. A
  save with no level, and any HUD size, no longer stop the game. Hidden panels get no input.
- **Decided (Pichu):** `quit_game()` in an F5 preview goes back to the editor. New Project has no
  Replace and no suggested name: it says the name exists and asks for another.
- **Found on the way, fixed:** switching level reset the palette to the built-in one (R166). Close
  Project and opening a script dropped edits (R167). The docked script swallowed tab clicks.
- **Checked:** 767 tests passed and 1 ignored; replay three times; `check.ps1`. On Windows, by
  screenshot: the save box from the editor and from a preview, `quit_game()` in a preview, a taken
  level name, a taken project name, and boxes of absurd sizes.
- **Checked on Linux:** by hand at `969d182`, reported by Pichu, with Rust 1.97.0 instead of the
  pinned 1.98.1. 767 tests passed, 0 failed and 1 ignored; replay three times; `check.sh`. For
  R163, with the Vulkan drivers hidden, the version before 1-2 quit at startup. The new one ran
  the editor and Ember Front on OpenGL and drew both correctly.
- **Try by hand** (also in the checklist, sections 3 and 9):
  1. Paint a tile and edit a script, then close the window. Try Escape, a tick box and Save.
  2. Do the same with Close Project, by opening another level, and by opening another script.
  3. Close the window during an F5 preview, and use Quit Game in one.
  4. Give New Level, Rename Level and Save As a name in use. Try all three buttons.
  5. Make a New Project with a name in use. Open a project whose levels are in subfolders.
  6. Put the Console in front of an open script, click it and type. The script must not change.
- **Not done:** the R163 check used a software graphics driver, not an old computer; 7-7 tries a
  real one. R163's automatic test is part of 1-14.
- **Next chat should know:** 1-3 is next. Ask before losing work with `ask_to_save`
  (`questions.rs`), and write files with `save::write_file`. HUD positions are signed now.

### 1-1 Repository, 2026-12-23, done

- **Changed:** Rust is pinned to 1.98.1 in `rust-toolchain.toml`. The code is formatted, in a
  commit of its own. The hedgehog is on `bristlebit.exe`, the title bar and the taskbar. The
  stray `.png` is deleted. The version is 0.5.12, Phase 9.6 is tagged `v0.5.12`, and `main`
  matches `claude`.
- **Decided:** Pichu cannot clear the GitHub billing lock yet, so CI only runs when started by
  hand. New step 1-14 turns it back on; skip it until Pichu says billing is fixed. An exported
  game's window has no hedgehog, but its `.exe` file does until 1-12.
- **Also done:** the check scripts now test formatting, because CI was the only thing doing it.
- **Checked:** 736 tests passed and 1 ignored; replay three times; `check.ps1`. On Windows, by
  screenshot: the editor's icons, and a copy set up like an exported game without them.
  **Linux was not tested**, including the fix to the test that compares Windows paths.
- **Try by hand:** look for the hedgehog on the taskbar, the title bar and `bristlebit.exe` in
  Explorer. Export a game and check that its window has the plain icon.
- **Not done:** the missing Linux packages in `ci.yml`, which are part of 1-14 (R150).
- **Next chat should know:** step 1-2 is next. The tag `v0.5.12` is on `982d89c`, where the
  files still say 0.5.11; the number changed in this step.

### Plan compared with Phase 9.6, 2026-12-23

- **Changed:** docs only: the roadmap, design notes, defect list and this log.
- **Decided:** 4-2 (terrain costs) is done, because Phase 9.6 built it. 4-1 and 4-3 to 4-5
  build on Ember Front. Ember Front is the engine's tactics sample and keeps its name.
- **Also done:** `.claude/settings.json` has been cleared.
- **Checked:** `scripts/check.ps1` passes. No code changed, so the tests were not run again.
- **Not done:** nothing here. The two renames in the 1-0 entry below still wait for Pichu.
- **Next chat should know:** step 1-1 is next, and does not wait for those renames. It also
  tags Phase 9.6, which was finished but never tagged.

### 1-0 Rename to Bristlebit, 2026-12-23, done 2026-12-24

- **Changed:** the engine is Bristlebit in every crate, folder, file name, screen and
  document, including the archive. The program is `bristlebit.exe`, and the editor theme
  is `bristle-clean`. The list for this step, `rename.md`, is deleted as it asked.
- **Checked:** a clean build; 732 tests passed and 1 ignored, the same as before;
  `check.ps1`, `check.sh`, and replay three times. By hand on Windows: the start screen,
  editor and shortcuts window show the new name with Pichu's theme and UI size. Emberfall
  plays and saves, and an exported copy of it runs.
- **Found on the way:** the start screen's title was spelled with spaces between the
  letters, so the list's searches missed it. Emberfall's title box is wider to fit the name.
- **The two renames, done by Pichu on 2026-12-24:**
  1. **Done: the GitHub repository** is `RonaldoAPSD/Bristlebit`. `origin` has the new
     address, and `claude` is the same there as here.
  2. **Done: the project folder on the PC** is `bristlebit`. Claude Code keeps its memory per
     folder, so the old folder's memory was copied across. The old copy is still there.
- **Checked again from the new folder:** 973 tests passed and 1 ignored, and `check.ps1`. No
  tracked file or file name has the old name. **Linux was not tested.**
- **Also done:** the old permissions list in `.claude/settings.json` is cleared, with
  Pichu's yes. It was the last tracked file with the old name.
- **Next chat should know:** compare the roadmap with Phase 9.6 before starting 1-1. No
  `cargo fmt` was run; 1-1 does that.

### Planning docs merged with Phase 9.6, 2026-12-23

- **Changed:** docs only. The planning docs were written from `842701f` and did not know
  about Phase 9.6 (the Ember Front tactics demo, 13 commits not yet on GitHub). Put back
  its checklist section, its rows in `CLAUDE.md`, the function count (268) and the full
  archived plan.
- **Decided:** the review's R121 and R122 are now R164 and R165, because code and tests
  already use the old numbers for two fixed Phase 9.6 defects.
- **Not done:** the roadmap has not been compared with Phase 9.6. Phase 4 (Tactics) lists
  terrain costs, enemy decisions and a tactics sample as not started, and 9.6 built at
  least some of each.
- **Next chat should know:** make that comparison with Pichu before starting step 1-1.
  Confirm each defect against today's code before fixing it.

### Planning, 2026-12-22

- **Changed:** new roadmap, design notes, defect list and screens. No engine code.
- **Decided:** seven phases replace the old plan. Look and layout follow the 31
  screens in `docs/ui`. Each game's developer picks how players connect online: a
  player hosts, the developer's own server (invite codes, a game list or both), or
  both.
- **Checked:** `scripts/check.sh` passes. `scripts/check.ps1` passes under PowerShell on
  Linux once its folder paths are read the Windows way; it has not been run on Windows.
  Tests: 694 passed, 1 failed (R150, Linux only), 1 ignored.
- **Also decided:** the Decisions table in the roadmap, 15 rows. The engine's new name is
  Bristlebit, because other 2D engines already use the old one. Do not ask again.
- **Not done:** nothing. Step 1-0, the rename, is next.
- **Next chat should know:** `branding/` holds the finished logo, and its README says
  which file is for what. Putting it on the program is part of 1-1. Today an exported
  game is a copy of the running program, so a Windows icon built into it shows on games
  too, until 1-12 splits them. Until 1-2 lands, New Project can overwrite an existing
  project of the same name (R152).
