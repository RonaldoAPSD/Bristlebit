# Tutorial: your first project

You'll make **Coin Grab**: a room with five coins, and a player who walks
around and picks them up. It takes about fifteen minutes. It covers what
every later tutorial assumes:

- the start screen and New Project;
- the editor's panels;
- the palette, painting and layers;
- objects, such as the player;
- a script, typed in the built-in script editor;
- playing, and getting back to the editor.

You need Rust installed. Run everything from the repository root.

---

## 1. A new project

Run `cargo run`. The start screen opens. It lists your projects, and this one
will be the first. Click **New project**, or press **N**.

![New Project](img/first/01_new_project.png)

1. **Start from** stays on **Empty**. The others are copies of finished games.
2. **Name:** type `CoinGrab`. Under it you see the folder it will make,
   `coingrab` in `Bristlebit` in your Documents. **[..]** picks another place.
3. **More choices** can stay as they are. **Real time** means that the world
   moves all the time, and not only when you do something.
4. Click **Create and open**, or press **Ctrl+Enter**.

The project is saved at once, with one empty level, `main.level`. Next time the
start screen has CoinGrab at the top, and Enter opens it.

## 2. Around the editor

![An empty level](img/first/02_empty_level.png)

- **The canvas** (middle) is the level. Scroll the mouse wheel to zoom;
  drag with the middle button to pan.
- **Above the canvas** each open level has a tab, and under the tabs are the
  tools: Select, Brush, Rect, Line, Fill and Erase. At the right is the layer
  you paint on.
- **The menu bar** (top): File, Edit, Level, View, Tools, Help. The tabs at the
  right go to the map, an object's graph or a script, and **F5 Play** plays.
- **Hierarchy** (left) lists every object of the level, such as people and
  chests. There are none so far.
- **Palette** (under it) holds the tiles you paint the ground with.
- **Inspector** (right) shows whatever is under the mouse, or what you
  selected. There is nothing yet.
- **Files** and **Console** (bottom): the project's files, and messages and
  errors. Click a tab to see the other one.
- **The status bar** (bottom line): the cell under the mouse, the current
  layer, and what the keys do with the tool you are using.

You can drag a panel by its title to another side, and drag the gaps between
them. **Ctrl+0** puts everything back.

A few keys to know:

| Key | Does |
|---|---|
| **Ctrl+S** | save the level |
| **Ctrl+Z** / **Ctrl+Y** | undo / redo |
| **B**, **E**, **Q** | the Brush, the Eraser, or Select |
| **F4** | show or hide the palette |
| **?** | every key there is |
| **Ctrl+0** | put the panels back in their places |
| **1**, **2**, **3** | the Background, Main or Foreground layer |
| **F5** | play the level |

## 3. The room

The level is empty, so paint a room first. You see all of it, up to the line around
it. The mouse wheel zooms, if you want to be closer.

1. Click **Wall** in the Palette and press **F** for the **Fill** tool. Click
   anywhere in the level: all of it is wall now.
2. Click **Floor** and press **R** for the **Rect** tool. Press the mouse one cell
   inside the upper left corner, drag to one cell inside the lower right corner,
   and let go.

![The room](img/first/02_room.png)

That leaves a wall of one cell all around. If a corner went wrong, **Ctrl+Z** takes
the last step back. Point at a wall: the Inspector shows its glyph, its colours and
the **Solid** box, which is what stops people. Click a part's name there, such as
**Look** or **Tag**, to fold or unfold it.

Press **Ctrl+S** to save.

## 4. The player

A level is made of two things. The **ground** is what you have just painted: floor,
walls, water. **Objects** stand on it: a chest, a guard, a door to the next level. Each
has a name, and can have a script. The player is an object too.

1. Press **Q** for the **Select** tool.
2. Right-click a floor cell near the middle, and choose **Add Player**.

A green `@` appears, and it is in the Hierarchy. Its name is open for typing in the
Inspector: press Enter to keep `Player`, or type another one.

![Add Player](img/first/02_player.png)

With **Select** you can drag it to another cell. The floor under it stays as it is.
**Ctrl+D** makes a copy of what is selected, **Del** deletes it, and **Ctrl+Z** takes
every step back. **Add Object** in the same menu makes an object that has no picture
yet, for anything else.

## 5. A coin in the palette

The **palette** holds the tiles you paint with. It already has Wall, Floor and a few others. Add a coin:

1. Click **[ + Tile ]**. A `New Item` entry appears at the bottom.
2. With it selected, click **[ Edit ]**. The tile gets a page of its own: its
   characters and colours in the middle, everything else in the Inspector.
3. Click the field beside **name** and type `Coin`. A field starts with all of
   it selected, so what you type takes its place.
4. Click `o` among the characters, or simply type it while no field is in use.
5. Tick **Trigger**. A trigger doesn't block movement; it reports when something
   touches it.
6. Click the field beside **tag** and type `coin`. Scripts find things by tag.
7. Pick yellow in the row **In front**.

![The Coin entry](img/first/03_coin_entry.png)

Press **Ctrl+S**, then **Escape** to go back to the map. The palette is saved in
the project (`project.palette.ron`), so every level in it can use the entry.

## 6. Paint

Press **B** for the Brush. With **Coin** selected in the palette, press **3** for the
Foreground layer, then click five floor cells to put a coin on each.

Layers stack: **Background** at the bottom, then **Main**, then
**Foreground** on top. The room's floor and walls are on Main. A coin on
Foreground sits over the floor, so when it's picked up the floor shows
again.

Now a wall: press **2** for Main, **4** for Wall (the keys 4 to 0 pick the
first seven tiles of the palette), and drag across a few cells. Walls are
**Solid**: the player can't walk through them. The right button erases ground, and
leaves objects alone.

![Coins and a wall](img/first/04_painted.png)

Coins could be objects as well: drag **Coin** from the palette onto the map, and it
is one, with a name in the Hierarchy. For things there are many of, and that need no
script of their own, painting is quicker.

Press **Ctrl+S**.

## 7. The player script

**File > New Script** asks for a path. Type `scripts/player.rhai`, then
Enter. The new file opens on the **Script** page. Type this:

```rust
// scripts/player.rhai - walk with the arrow keys (or WASD), grab every coin.
fn on_start(id, ctx) {
    ctx.set_global("coins", 0);
    ctx.set_global("total", ctx.find_all_by_tag("coin").len());
}

fn on_update(id, ctx) {
    let vx = 0.0;
    let vy = 0.0;
    if ctx.is_held("left") || ctx.is_held("a") { vx -= 1.0; }
    if ctx.is_held("right") || ctx.is_held("d") { vx += 1.0; }
    if ctx.is_held("up") || ctx.is_held("w") { vy -= 1.0; }
    if ctx.is_held("down") || ctx.is_held("s") { vy += 1.0; }
    ctx.set_velocity(id, vx * 10.0, vy * 10.0);

    let coins = ctx.get_global("coins").to_int();
    let total = ctx.get_global("total").to_int();
    ctx.draw_hud(1, 0, "Coins: " + coins + " / " + total, "Yellow", "Reset");
    if total > 0 && coins == total {
        ctx.draw_hud(1, 1, "You found them all!", "Green", "Reset");
    }
}

fn on_collide(id, other, ctx) {
    if ctx.has_tag(other, "coin") {
        ctx.despawn(other);
        ctx.add_global("coins", 1);
    }
}
```

![The script editor](img/first/05_scripter.png)

At the left are the script's functions, and under them the project's scripts by
folder. A click goes there. Put the cursor on a function such as `set_velocity`,
and the Inspector says what the script reference knows about it. What Rhai cannot
read is marked in red as you type, with the reason under the line.

Press **Ctrl+S** to save it, then **Escape** to go back to the level.

## 8. Attach it and play

In **Files**, click the folder `scripts`, and drag `player` from there onto the `@`
on the map. Or click **Player** in the Hierarchy, open the **Script** part of the
Inspector, click the box beside **file**, and choose `scripts/player.rhai`.
**Camera follow** is ticked for a player, so the view stays on it in a level bigger
than the window.

![The script attached](img/first/06_inspector.png)

Press **Ctrl+S**, then **F5**. Walk with the arrow keys or WASD and collect
the coins.

![The first coin](img/first/07_first_coin.png)

![All five](img/first/08_all_coins.png)

Press **Escape** for the pause menu. **Back to Editor** returns to the
editor; **Resume** carries on. **Shift+F5** goes back at any time.

![The pause menu](img/first/09_pause.png)

If the script has a mistake, the error shows in red at the bottom of the
screen and in the Console, and that script stops running. Fix it, save,
and press F5 again.

## 9. How the script works

A script is a set of functions the engine calls at the right moments.
Each gets `id` (the entity the script is attached to) and `ctx` (the
whole scripting API). A script only needs the functions it uses.

- **`on_start`** runs once, when the level starts. It sets two *globals*,
  values every script can read: the coins collected so far and how many
  coins there are. `find_all_by_tag("coin")` returns every entity tagged
  `coin`.
- **`on_update`** runs every frame (60 a second):
  - **Moving.** `set_velocity` is in cells per second, so the player
    walks at 10. The engine's physics moves the player and stops it at
    solid tiles: the script doesn't check walls itself.
  - **The HUD.** `draw_hud(x, y, text, fg, bg)` writes on the screen, not
    in the world: column 1, row 0 stays put when the camera moves. It has
    to be drawn again every frame.
- **`on_collide`** runs when the player touches something. An object is
  its own entity, and so is painted ground that is a trigger, like the coin,
  so both can be despawned. (Plain ground, like the floor, is packed
  together into one map and can't.)

Two details:

- **Writes wait.** Everything a script changes (a global, a position, a
  despawn) is applied after every script has run that frame. Reading a
  global back in the same frame gives the old value. That's why the
  pickup uses `add_global("coins", 1)` rather than
  `set_global("coins", get_global("coins") + 1)`: two coins touched in
  the same frame both count.
- **`to_int()`.** `add_global` keeps numbers with a decimal point.
  `to_int()` shows `3` rather than `3.0`.

## 10. Playing outside the editor

```
cargo run -- path/to/coingrab/main.level
```

runs the level directly, without the editor. **Play** on the start screen does the
same from the level the project starts on, and comes back when you quit. **File > Project
Settings...** sets which level the project starts on (`main.level` now).
**File > Export Game...** asks for a folder and makes
`coingrab_Export` in it: the game player, named after the game, plus
the project's levels, scripts and folders. The Console says SUCCESS when
everything was copied, and names any file it left out. Run that program and the game
starts. The editor is not in it. Give the whole folder away, not only the program.

If you built Bristlebit yourself, the player is a program of its own, and Export says how to
build it if it is missing. This makes both, for games that run at full speed:

```
powershell -ExecutionPolicy Bypass -File scripts/build.ps1
```

On Linux it is `bash scripts/build.sh`. Then start `target/release/bristlebit` and export from there.

---

## Where to go next

- **[Ember Assault](shooter.md):** a real-time arena shooter. Spawning
  from scripts, collision layers, waves, a boss, sound, a stress test.
- **[Depths of Ember](roguelike.md):** a turn-based roguelike. Levels
  generated by a script, fog of war, monsters taking turns, items.
- **[Emberfall](rpg.md):** a small RPG with sprites. Tilesets, animation
  clips, scenes, dialogue and menus, battles, saving.
- `docs/bristlebit-scripting-api.md` lists every function `ctx` has.
