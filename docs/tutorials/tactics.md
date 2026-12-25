# Tutorial: Ember Front, a two-player tactics game

You'll build **Ember Front**, a turn-based war game for two armies on a
grid, in the style of Advance Wars. Two people play at one keyboard (hot
seat), or one plays the computer. It covers:

- two players on one machine, each with a commander script, taking turns;
- reading a painted map from a script: terrain by tag, units and
  buildings by the sprite region they were painted with;
- how far a unit can move when terrain costs differ, and the route there
  (`move_range`, `move_path`);
- drawing on the board: highlighted cells and marks (`highlight_cells`,
  `draw_world`);
- fog of war seen by a whole army at once (`compute_fov_from`);
- keeping what's on this screen (a cursor, an open menu) out of the game
  (`set_local`);
- **orders**: every change to the game goes through one checked command.
  That makes a match replayable, lets the computer play by the same rules,
  and is what a networked match (Phase 10) sends between two machines;
- a computer opponent, a title screen, a pause menu, and save/Continue.

The finished game ships with the engine in `demos/tactics/`. Play it first:

```
cargo run -- demos/tactics/title.level
```

Its levels are checked by a test (`bristlebit-editor/tests/editor_demo_levels.rs`)
to be exactly what the editor saves, so you can open them in the editor
(`cargo run -- --editor demos/tactics/skirmish.level`) and compare.

![The title screen](img/tactics/09_title.png)

**What you need:**

- Bristlebit, built (`cargo build`).
- Kenney's [Tiny Battle](https://kenney.nl/assets/tiny-battle) pack
  (public domain, CC0). You only need `Tilemap/tilemap_packed.png`. The
  same file ships as `demos/tactics/assets/tilesets/battle.png`.
- The demo's scripts. Two of them are long, so you copy them and this
  tutorial walks through how they work. Every one is commented throughout.

| File | What it does |
|---|---|
| `scripts/game.rhai` | the **director**: the rules, the board, carrying out every order, fog, the HUD |
| `scripts/commander.rhai` | an army's **commander**: the cursor, menus and orders; the computer player |
| `scripts/title.rhai` | the title screen |
| `scenes/pause.rhai` | the Escape menu: save, title, quit |

Paths below are relative to your project folder.

---

## 1. A turn-based project with square cells

`cargo run`, then **New Project**:

1. **Name:** `Front`, then Enter.
2. **Gameplay loop:** press Right for **Turn-Based**, then Enter.
3. **Location:** confirm.
4. **Template:** **Empty Canvas**.

Open **File > Project Settings...** and set, in the box **Screen**:

- **tile:** `16` x `16` pixels. The Kenney tiles are square.
- **one unit:** `16` pixels of art.

Press **Ctrl+S** to save them.

In the box **Turns**, leave **order** on **Equal: everybody goes once**: blue, then
red, then blue. How many **enemies** can act after each move doesn't matter here
(the demo uses 1; the new project's 256 works too), because the computer holds its
turn until each of its orders has played out.

Copy `tilemap_packed.png` into the project folder as `battle.png`.

## 2. Import the tileset

**File > Import Tileset...**, pick `battle.png`. Keep the name
**`battle`**: the scripts ask for regions as `battle:<name>`. Name these
cells (click a cell, type its name, Enter):

| Region | Cell | Region | Cell |
|---|---|---|---|
| neutral_city | 8,0 | neutral_factory | 11,0 |
| neutral_hq | 9,0 | | |
| blue_city | 8,2 | red_city | 8,3 |
| blue_hq | 9,2 | red_hq | 9,3 |
| blue_factory | 11,2 | red_factory | 11,3 |
| blue_recon | 5,7 | red_recon | 5,8 |
| blue_tank | 8,7 | red_tank | 8,8 |
| blue_artillery | 9,7 | red_artillery | 9,8 |
| blue_antiair | 12,7 | red_antiair | 12,8 |
| blue_infantry | 16,7 | red_infantry | 16,8 |
| blue_mech | 17,7 | red_mech | 17,8 |
| digit_1 ... digit_9 | 1,10 ... 9,10 | | |

The names matter. A unit painted with `blue_tank` *is* a blue tank, and a
building painted with `red_factory` is a factory red owns. The digits show
a damaged unit's health.

Click **[ Add all to palette ]**. It saves the tileset, and every named region
becomes a palette entry.

![Naming regions](img/tactics/01_import.png)

## 3. Terrain

Terrain is plain text characters, the "mix" in the demo's look. In the
palette, make one entry per terrain with **[ + Tile ]**, and give it its look with
**[ Edit ]**. The tag is what the rules read:

| Name | Glyph | Tag | Colours (fg / bg) |
|---|---|---|---|
| Plains | `.` | `plain` | Green / DarkGreen |
| Road | `=` | `road` | White / Grey |
| Forest | `%` | `forest` | Green / Black |
| Mountain | `^` | `mountain` | Yellow / DarkYellow |
| River | `~` | `river` | Cyan / DarkBlue |

The demo also has `Bridge` (`bridge`) and `Sea` (`sea`), and mixes its colours
under **Your own colour**. Any colours work. **Ctrl+S** saves the palette.

To change an entry later, type its name in the palette's **Find**,
click the entry, then **[ Edit ]**. Its **Group**, such as `Ground`, is the
heading it stands under.

![A terrain entry](img/tactics/02_terrain_entry.png)

## 4. Paint the battlefield

**Level > Resize...**, `16x10`. The demo's Twin Bridges is 24x16; keep
the first map small. The scripts use three layers (the list at
the right above the map, or keys 1 to 3):

- **Background** (1): terrain. Pick Plains, choose **Fill** (**F**)
  and click the map. Then paint a river down the middle and a road
  across it. **Line** (**L**): click the start, then the end. Dot some forest
  and mountains about with the **Brush** (**B**).
- **Main** (2): buildings. Each army needs an HQ (capture it to win) and a
  factory (to build units). Add cities for income, a few neutral ones in
  the middle. This tutorial's map has blue's HQ at (1,4) and red's at
  (14,5), a factory and a city near each.
- **Foreground** (3): the starting armies. An infantry, a tank and a recon
  each is plenty.

Units can stand on buildings: the director reads both layers.

![The painted map](img/tactics/03_painted.png)

## 5. The director and two commanders

Copy `game.rhai` and `commander.rhai` from `demos/tactics/scripts/` into
your project's `scripts/` folder (or **File > New Script** and paste).

The game needs three objects with a script. None of them has a picture, and the
game draws nothing for them:

1. **The director.** Press **Q** for Select, right-click a corner of the map, choose
   **Add Object**, and type `Director`. In the Inspector, set its **Tag** to
   `director` and its **script** to `scripts/game.rhai`.
2. **Red's commander.** The same in the other corner, called `Red commander`:
   **Tag** `red_cmd` (the director looks for exactly that), **script**
   `scripts/commander.rhai`. Under **Turns**, tick **Takes turns** and
   untick **Stopped by walls**. Beside **played by**, choose `player 2`. (Scripts
   count from 0, so there it is player 1.)
3. **Blue's commander.** Once more, called `Blue commander`: **Tag** `player`, the
   same **script**, **Takes turns** ticked and **Stopped by walls** not, and `player 1`
   beside **played by** (player 0 in scripts). (**Add Player** would do it too. But it
   makes an `@` that can be seen, and that the camera follows.)

![Red's commander](img/tactics/04_red_commander.png)

Press **Ctrl+S**, then **F5**.

![Blue's turn](img/tactics/05_curtain.png)

Fog of war is on, so the screen stays covered until the player whose turn
it is says they're ready. Press Enter. Click a blue unit: the blue cells
are where it can go, red ones are enemies it could hit from there, and
yellow marks show the route to the cursor.

![Where the infantry can go](img/tactics/06_move_range.png)

Click a blue cell, then choose **Wait**, **Attack** or **Capture** from the
menu. Click an empty cell for **End turn**: the curtain comes down and
it's red's turn, with red's view of the fog.

![The action menu](img/tactics/07_action_menu.png)

![Red's turn](img/tactics/08_red_turn.png)

That's the whole game. The rest of this tutorial is how it works, and
then a computer opponent.

## 6. How the director reads the map

`game.rhai`'s `on_start` turns the painting into a game. For each cell of
the Foreground layer it asks which region was painted there:

```rust
fn painted(ctx, x, y, layer) {
    let r = ctx.get_tile_sprite(x, y, layer);
    if r != "" { r.split(":")[1] } else { ctx.get_tile_tag(x, y) }
}
```

`get_tile_sprite` returns `"battle:blue_tank"`. Split on `_`, that's a
side and a kind, so `spawn_unit` makes a unit **entity** there: a sprite
(`set_sprite(u, "battle", "blue_tank")`) with vars `side`, `kind`, `hp`
and `moved`, plus a child entity for its health digit. The tile is
cleared. Units are entities because they move; terrain and buildings stay
tiles.

Buildings are read a frame later (`scan_buildings`), once the units
painted on top of them are gone. Each becomes two globals:
`own_X_Y` (`"blue"`, `"red"` or `"neutral"`) and `kind_X_Y`. A capture
just changes `own_X_Y` and repaints the tile with
`tile_set_layer(x, y, 1, "factory_red")`, from a `tile_def` made at the
start.

The rules are tables at the top of `game.rhai` (`unit_table`,
`move_costs`, `defence`, `damage_chart`), written into globals once so the
commanders read the same numbers. Change a unit's `move` or `cost` there
and both armies follow.

A match is won by capturing the enemy HQ or destroying its last unit. Two
evenly matched armies can also trade units across a river for ever, so
there's a **day limit** (`day_limit()`, 30 days; the title can change
it). When it passes, `decide` gives the match to the army holding more
buildings, then to the one whose units are worth more, else calls it a
draw. The banner says which.

## 7. Orders: the one way to change the game

This is the idea the whole game is built around. A commander script
has three parts, run at different times:

- **`on_input`** reads the keyboard and mouse. It moves the cursor and the
  menus, and keeps all that in **locals** (`ctx.set_local("cx", cx)`).
  A local is this screen's alone: never saved, never part of the game.
  When the player decides something, `on_input` doesn't do it. It
  **submits an order**:

  ```rust
  ctx.submit(id, "move", [u, x, y, if item == "Capture" { 2 } else { 0 }, -1]);
  ```

- **`on_turn`** runs on this army's turn. It reads the order
  (`ctx.command_action()`, `ctx.command_param(i)`) and checks it against
  the rules in `order_move`: is it this side's unit, has it moved
  already, can it reach the cell (`move_path`), is the target in range?
  If the order stands, it goes into the global `"order"` and `"busy"` is
  set.
- The director's **`on_update`** carries out the order a frame at a time
  (`carry_out`). The unit walks its route, one cell every four frames,
  then attacks, captures or waits. When it's done, the order is added
  to the global `"history"`.

Why go to this trouble? Because then **the orders are the game**. Give
the same orders to the same map, and the same match comes out, every
time, on any machine. The engine's tests do exactly that: two computers
play the map, and their history, fed back in as a hot-seat game's orders,
rebuilds the same board (`bristlebit/tests/tactics_ai.rs`). A networked match
is two machines exchanging orders. That's why the order check never looks
at the fog (`targets_from(..., false)`): each screen's view differs, and
the rules must not.

The same split explains the curtain and the cursor. They're locals,
because they're about who's looking at this screen, not about the game.

## 8. Moving across terrain

How far a unit goes depends on what it moves over. A tank can't enter a
river, and forest slows wheels more than boots. `move_costs()` builds one
cost table per movement type, mapping a tile tag to the cost of entering
it (0 means it can't):

```rust
let r = ctx.move_range(x, y, stats.move, costs, #{ block: enemies, pass: friends });
```

`move_range` lists every cell the unit can end on, with what it costs to
get there. `move_path` gives the cheapest route to one cell. `block`
lists cells nobody can enter (the enemy's units); `pass` lists cells that
can be crossed but not stopped on (your own units). Both functions break
ties the same way every time, so two machines agree on every route.

## 9. Drawing on the board

The blue cells, red targets and yellow route are overlays, drawn fresh
each frame by the commander's `on_update` (`draw_selection`):

```rust
ctx.highlight_cells(r, "#3070ff", 0.45);               // where it can go
ctx.highlight_cell(tx, ty, "#ff3030", 0.5);            // something to hit
ctx.draw_world(c[0], c[1], "*", "#ffe060", "Reset");   // the route
```

They're drawn over the map and under the HUD, and they scale with the
world cell. They're presentation only, never part of the game.

## 10. Fog for a whole army

Each army sees what any of its units can see, plus one cell around its
buildings. `update_fog` collects them as viewers and computes one view:

```rust
ctx.set_fov_terrain(true);      // the map always shows; only units hide
ctx.compute_fov_from(views);    // [[x, y, radius], ...]
```

Each unit was made with `set_fov_visibility(u, "hide")`, so an enemy
outside the view isn't drawn. In hot seat, the view follows whose turn it
is, and the curtain keeps one player from seeing the other's.

## 11. A computer opponent

The commander script is also the computer. `on_start` in `game.rhai`
reads which mode the title chose and hands red to the computer:

```rust
ctx.set_controller(red, "ai");
```

An actor driven by the computer gets `on_turn` every step without input.
`ai_turn` makes **one decision per step**: it picks the next unit that
hasn't moved, scores every cell it can reach (an attack by the damage it
trades, a capture by what the building is worth, otherwise by how close
it gets to a goal), and submits the best through the same `order_move` a
player's orders go through. Then it calls `ctx.hold_turn()`, which keeps
the turn while the order plays out. When every unit has moved it builds
what its funds allow, then ends the turn.

Two details keep it honest:

- **It waits a frame after each order.** A script's writes land after
  its pass, so in the step an order finishes, `on_turn` would still see
  the old board. The director records the frame it finished
  (`free_tick`), and the computer waits for a later one.
- **Two computers (Watch mode) tie on turn order.** The one that comes up
  when it isn't its side's turn returns without holding, so the other one
  can play.

## 12. Title, pause and Continue

Copy `demos/tactics/scripts/title.rhai` into `scripts/` and change `maps()`
near its top to list your map:

```rust
fn maps() { [["Front", "main.level"]] }
```

In `commander.rhai`, `map_file()` names the map **R: play again** restarts
when there was no title (you pressed F5 on the map itself). Change its
`"skirmish.level"` to `"main.level"`.

Then make the title level:

1. **File > New Level**, name it `title`. **Level > Resize...**,
   `16x10`. Fill it with Plains.
2. With **Select**, right-click a cell, choose **Add Object**, and type `Title`. Set its
   **script** to `scripts/title.rhai`. A title needs no player: its menu works
   without one.
3. **File > Project Settings...**: choose `title` beside **starts on**, then
   **Ctrl+S**.

![Your title](img/tactics/09_title.png)

The title stores the choice as **persistent** values, which survive
`load_level`: `mode` (`"hotseat"`, `"cpu"` or `"watch"`), `map`, `fog`
and `days` (the day limit). Fog and the day limit are also written to an
options file with `save_data`, so they're remembered next time.

For the pause menu, **File > New Scene**, name it `pause`, and replace its
text with `demos/tactics/scenes/pause.rhai`. **Save game** calls
`save_game("ember_front.sav")`; the title's **Continue** loads it. A save
holds the whole game (board, units, funds, whose turn, who's the
computer) but no locals, so a loaded game starts with a fresh cursor.

Press **F5** on the title and choose **Versus computer**. End your turn,
and red's computer plays its turn in about a second.

![Versus the computer](img/tactics/10_vs_computer.png)

## 13. Bigger maps

The demo's **Great War** (`great_war.level`) is 60x40 with 60 units an
army, and **Watch the computer** on it is a stress test: 120 scripted
units, fog, routes and overlays. A map bigger than the screen scrolls.
`place_camera` in `game.rhai` follows the unit carrying out an order, inside
`set_camera_bounds`. That camera belongs to the game, and both players see it.
While a player is choosing, `look_at_cursor` in `commander.rhai` follows their
cursor. It is called from `on_input`, so it moves only their own screen, and only
for as long as they are choosing. Nothing else changes: the same
scripts run every map.

---

## Where to go next

- Add a unit: a row in `unit_table`, a column and a row in
  `damage_chart`, its regions in the tileset, its name in `build_order`.
- Make the computer smarter in `ai_choose`. Whatever it does, it can only
  submit orders, so it can't cheat the rules (it does see through fog).
- `docs/bristlebit-scripting-api.md`: "Weighted movement", "World overlays",
  "This screen's state", "Field of view", and "Two players" under "Input".
