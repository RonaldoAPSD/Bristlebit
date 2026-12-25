# Tutorial: Emberfall, a small sprite RPG

You'll build **Emberfall**, a short top-down RPG made from sprite tiles,
using only the Bristlebit editor and its scripting language (Rhai). It
covers:

- a title screen, with New Game and Continue;
- a town with people who talk, a branching choice, a shop and an inn;
- a field where walking through tall grass starts random battles;
- a turn-based battle screen;
- a pause menu that saves the game;
- a boss that stays beaten.

The finished game ships with the engine in `demos/rpg/`. Play it first to
see where you're heading:

```
cargo run -- demos/rpg/title.level
```

Everything in it was made the way this tutorial makes it. Its levels are
checked by a test (`bristlebit-editor/tests/editor_demo_levels.rs`) to be
exactly what the editor saves, so you can open any of them in the editor
(`cargo run -- --editor demos/rpg/town.level`) and compare as you go.

![The title screen](img/rpg/10_title.png)

**What you need:**

- Bristlebit, built (`cargo build`).
- Two free sprite packs by Kenney, both public domain (CC0):
  [Tiny Town](https://kenney.nl/assets/tiny-town) and
  [Tiny Dungeon](https://kenney.nl/assets/tiny-dungeon). From each zip you
  only need `Tilemap/tilemap_packed.png`.
- A few extra sprites the packs don't have: walking frames for the hero
  and the mage, slash effects, a battle backdrop. Copy
  `demos/rpg/assets/tilesets/extras.png` (CC0, made for the demo), or draw
  your own: one row of 16x16 cells.

Paths below are relative to your project folder.

---

## 1. A sprite project

Run `cargo run` to reach the start screen. Choose **New Project**, then:

1. **Start from** stays on **Empty**.
2. **Name:** type `Emberfall`.
3. **Tile**, under **More choices:** pick **16 x 16**. A new project has cells of
   8 by 16 pixels, the shape of a letter, and the Kenney tiles are square.
4. Click **Create and open**.

The editor opens an empty level, `main.level`. **File > Project Settings...** shows
what you chose, in the box **Screen**: **tile** is `16` x `16` pixels, and **one
unit** is `16` pixels of art, so one 16-pixel tile fills one cell. **scaling** says how
the game fills a screen, and can stay as it is. Escape goes back.

![Square cells](img/rpg/01_project_settings.png)

Glyphs and sprites can share a level either way; the cell only decides
the shape of the grid. The same page sets the level the game starts on and more.

Then copy the three sprite sheets into the project folder: name the two
Kenney sheets `tiny_town.png` and `tiny_dungeon.png`, plus `extras.png`.

## 2. Import the tilesets

**File > Import Tileset...** asks for an image. Pick `tiny_town.png`. It opens on
the page of the tilesets, cut into a 16x16 grid. Change **name** in the Inspector
to `town`, then name the cells you'll use: click a cell, type its name, Enter. A
drag picks several cells for one bigger picture. A cell only becomes a usable
region once it has a name. The demo names these cells
(column, row):

| Region | Cell | Region | Cell | Region | Cell |
|---|---|---|---|---|---|
| grass | 0,0 | roof_tl | 4,4 | fence_l | 8,6 |
| grass_b | 1,0 | roof_t | 5,4 | fence | 9,6 |
| flowers | 2,0 | roof_tr | 6,4 | fence_r | 10,6 |
| tree_autumn | 3,1 | roof_bl | 4,5 | sign | 11,6 |
| tree | 4,1 | roof_b | 5,5 | well | 8,8 |
| bush | 5,0 | roof_br | 6,5 | barrel | 10,8 |
| sprout | 5,1 | wall | 1,6 | pot | 11,8 |
| mushrooms | 5,2 | window | 0,7 | beehive | 10,7 |
| dirt | 1,2 | door | 2,7 | coin | 9,7 |
| plaza | 7,3 | floor_stone | 1,9 | | |

Click **[ Add all to palette ]** under the list of pictures. It saves the
tileset first: the sheet is copied to `assets/tilesets/town.png`, with its slicing
beside it as `town.ron`. Then every named region gets an entry in the palette.
(**[ Save ]** only saves, and leaves the palette alone.)

![Naming regions](img/rpg/02_import_tileset.png)

Import the other two sheets the same way:

- **`dungeon`** (`tiny_dungeon.png`): sand 0,4 · brick 1,3 · torch 5,2 ·
  table 0,6 · shelf 3,6 · barrel 6,5 · chest 5,7 · hero 4,7 · mage 0,7 ·
  elder 3,9 · shopkeeper 2,7 · innkeeper 3,8 · slime 0,9 · cyclops 1,9 ·
  bat 0,10 · ghost 1,10 · spider 2,10 · potion 7,9.
- **`extras`**: hero, hero_step, mage, mage_step, slash_a, slash_b, heart,
  cursor, shadow, sparkle, battle_bg, in that order along the row.

If you forget a region, open the tileset again with **Edit > Tilesets...**, name
it, and add it to the palette.

## 3. Paint the town

Pick a region's entry in the palette (**F4** shows it if you closed it), then
a tool from the strip above the map:

- **Brush** (**B**): click or drag. **Size** makes it bigger.
- **Rect** (**R**): drag a rectangle.
- **Line** (**L**): click the start, then click the end.
- **Fill** (**F**): click; it fills the area of matching tiles.
- **Erase** (**E**): takes tiles away. So does the right button, with any of
  these.

There are three layers (the list at the right of the strip, or keys 1-3):

- **Background:** ground (grass, dirt, plaza, flowers).
- **Main:** things that stand on the ground (trees, houses, fences, the
  well, people).
- **Foreground:** drawn over everything, including the hero.

To make something block movement, select its palette entry, click
**[ Edit ]** and tick **Solid**. The demo makes the trees, roofs, walls,
windows, fences, the well, barrels and bushes solid. Paths, grass and the
house doors stay walkable.

Make the level bigger with **Level > Resize...** (the demo's town is
48x30). Then lay out a town:

- fill it with `grass`, sprinkle in `grass_b` and `flowers`;
- run a `dirt` road east-west across the middle;
- put a `plaza` square with the `well` on it;
- border the map with `tree` and `tree_autumn`, leaving a gap on the east
  edge for the road out;
- build three houses: a roof row (`roof_tl`, `roof_t`..., `roof_tr`), a
  lower roof row (`roof_bl`, `roof_b`..., `roof_br`), and a wall row of
  `wall`/`window` with a `door` in it.

![Painting](img/rpg/03_painted.png)

Press **Ctrl+S** to save often. Press **F5** (or **File > Play**) to play the
level, and **Escape** to come back.

## 4. The hero walks

**File > New Script**, type `scripts/player.rhai`, then Enter. The file
opens on the **Script** page. Type:

```rust
// scripts/player.rhai - walk one tile at a time with the arrow keys.
fn on_start(id, ctx) {
    ctx.set_var(id, "wait", 0.0);
}

fn on_update(id, ctx) {
    let wait = ctx.get_var(id, "wait") - ctx.get_delta();
    ctx.set_var(id, "wait", wait);
    if wait > 0.0 { return; }
    let dx = 0;
    let dy = 0;
    if ctx.is_held("left") { dx = -1; }
    else if ctx.is_held("right") { dx = 1; }
    else if ctx.is_held("up") { dy = -1; }
    else if ctx.is_held("down") { dy = 1; }
    if dx == 0 && dy == 0 { return; }
    let nx = ctx.get_x(id) + dx;
    let ny = ctx.get_y(id) + dy;
    if ctx.is_solid_at(nx, ny) { return; }
    ctx.set_position(id, nx, ny);
    ctx.set_var(id, "wait", 0.14);
}
```

![The script editor](img/rpg/04_scripter.png)

Press **Ctrl+S** to save it, then Escape to return to the level.

`on_start` runs once; `on_update` runs every frame (60 a second). The hero
waits 0.14 seconds between steps, and won't step onto a solid tile.
`set_var`/`get_var` keep values between frames, one set per entity.

Now the hero. Press **Q** for Select, right-click a cell in front of the inn, choose
**Add Player**, and press Enter to keep the name. In the Inspector:

- open the **Script** part and choose `scripts/player.rhai` beside **file**;
- set both numbers beside **size** to `0.8`.

**Camera follow** is ticked already, so the view scrolls with the hero. With Select
you can drag the hero to another place whenever you like.

![The script in the Inspector](img/rpg/05_inspector_script.png)

Press F5 and walk around.

**Make it a sprite.** The hero is still drawn as an `@` glyph. Open
**Edit > Animation Clips...**, click **[ + New clip ]** and name it `hero_walk`.
Click the tab of the `extras` tileset, then `hero` and `hero_step` to add them as
frames. Set **speed** to 8 and leave **Loop** ticked. Make `mage_idle` too (`mage`,
`mage_step`, speed 3), and `slash` (`slash_a`, `slash_b`, `sparkle`, speed 10,
**Loop** off) for the battles. **Ctrl+S** saves the clip you see, under
`assets/clips/`.

Back on the map, select the hero, and in the **Look** part of the Inspector choose
`hero_walk` beside **clip**. The map shows it at once. Set **draw order** to 10, which
is that of everything on Main, such as trees and people. Then add to `on_start`:

```rust
    ctx.set_y_sort(true);          // whoever is lower on screen is in front
```

To face the way the hero walks, add this after the line with `dx == 0`.
It mirrors the sprite when walking left:

```rust
    if dx != 0 { ctx.set_flip(id, dx < 0, false); }
```

The finished `demos/rpg/scripts/player.rhai` also remembers which way the
hero faces (`fx`, `fy`). It turns the hero even when the way is blocked,
so you can face someone across a counter.

## 5. People who talk

People are objects. With the **Main** layer in use, drag them from the palette onto
the map: an `elder` by the well, a `shopkeeper` between two barrels, and a
`sign` by the crossroads (from `town`). Each stands on the ground that is there.
For each one, in the Inspector:

- tick **Solid**;
- set **Tag** to who it is: `elder`, `shop` or `sign`;
- under **Script**, choose `scripts/npc.rhai`.

One script serves everyone: it reads the object's tag to know who it is.
(Two different scripts can share code too. `player.rhai` and `title.rhai`
both start a new game, so the finished demo keeps that in
`scripts/party.rhai`, and each of them begins with
`import "scripts/party.rhai" as party;`.)

**Starting a conversation (player side).** When Space is pressed, look at
the tile the hero faces. If it's someone you can talk to, tell everyone
through two *globals* (values every script can see). Add this near the
top of `on_update`, before the walking code:

```rust
    // Someone is talking (an NPC script sets this): stand still.
    if ctx.has_global("talking") { return; }

    if ctx.just_pressed("space") || ctx.just_pressed("enter") {
        let e = ctx.get_entity_at(ctx.get_x(id) + ctx.get_var(id, "fx"),
                                  ctx.get_y(id) + ctx.get_var(id, "fy"));
        if e >= 0 && !ctx.is_tilemap(e)
            && ["elder", "shop", "inn", "sign", "boss"].contains(ctx.get_tag(e)) {
            ctx.set_global("talk", e);
            ctx.set_global("talking", true);
            return;
        }
    }
```

(Set `fx`/`fy` to the last direction walked, as the finished script does.)

**The other side.** Create `scripts/npc.rhai`. Each character checks
whether it's the one being talked to, then steps through its lines. One
`step` is one dialogue box or one menu:

```rust
fn on_update(id, ctx) {
    if !ctx.has_global("talk") || ctx.get_global("talk") != id { return; }
    let tag = ctx.get_tag(id);
    if tag == "elder" { elder(id, ctx); }
    else if tag == "shop" { shop(id, ctx); }
    else { sign(id, ctx); }
}

fn step(id, ctx) {
    if ctx.has_var(id, "step") { ctx.get_var(id, "step") } else { 0 }
}

/// Shows `text` (once) and returns true once it has been read.
fn said(id, ctx, text, who) {
    if !ctx.has_var(id, "dlg") {
        ctx.set_var(id, "dlg", ctx.draw_dialogue(text, who));
        return false;
    }
    if ctx.dialogue_done(ctx.get_var(id, "dlg")) {
        ctx.remove_var(id, "dlg");
        return true;
    }
    false
}

fn next(id, ctx, n) { ctx.set_var(id, "step", n); }

fn done(id, ctx) {
    ctx.remove_var(id, "step");
    ctx.remove_global("talk");
    ctx.remove_global("talking");
}

fn sign(id, ctx) {
    if said(id, ctx, "EMBERFALL. East road: the Wild Fields.", "Sign") {
        done(id, ctx);
    }
}
```

`draw_dialogue` opens a box at the bottom of the screen. A long text pages
itself; Enter turns the page and closes the box. The script keeps the
box's handle in a var and asks `dialogue_done` each frame.

![The elder speaks](img/rpg/11_elder_talk.png)

## 6. A choice, and things to remember

The elder asks for help. A **menu** asks the question:

```rust
/// Opens `items` (once) and returns the choice once made: -1 while still
/// open, -2 if cancelled with Escape.
fn chose(id, ctx, items, title) {
    if !ctx.has_var(id, "menu") {
        ctx.set_var(id, "menu", ctx.menu_open(items, #{ title: title }));
        return -1;
    }
    let m = ctx.get_var(id, "menu");
    if !ctx.menu_closed(m) { return -1; }
    let sel = ctx.menu_selection(m);
    ctx.menu_close(m);
    ctx.remove_var(id, "menu");
    if sel < 0 { -2 } else { sel }
}

fn elder(id, ctx) {
    let s = step(id, ctx);
    if s == 0 && said(id, ctx, "A cyclops has taken the Wild Fields. Will you help us?", "Elder") { next(id, ctx, 1); }
    if s == 1 {
        let c = chose(id, ctx, ["Yes, we'll go", "Not right now"], "Help the elder?");
        if c == 0 {
            ctx.set_persistent("quest", "accepted");
            ctx.set_persistent("potions", ctx.get_persistent("potions") + 2);
            next(id, ctx, 2);
        } else if c == 1 || c == -2 {
            next(id, ctx, 3);
        }
    }
    if s == 2 && said(id, ctx, "Bless you! Take these two potions.", "Elder") { done(id, ctx); }
    if s == 3 && said(id, ctx, "Come back if you change your mind.", "Elder") { done(id, ctx); }
}
```

![A branching choice](img/rpg/12_elder_choice.png)

**Persistent state** (`set_persistent`/`get_persistent`) is how the game
remembers things. It survives moving between levels and goes into save
files. The demo keeps everything there:

- the party: a list of maps with `name`, `hp`, `max`, `atk`, `def`, `mag`;
- `gold` and `potions`;
- the `quest`, and `boss_done`.

Set it up once, in the player's `on_start`, unless a title screen already
did:

```rust
    if !ctx.has_persistent("party") {
        ctx.set_persistent("party", [
            #{ name: "Ash", hp: 24, max: 24, atk: 5, def: 1, mag: 0 },
            #{ name: "Lyra", hp: 16, max: 16, atk: 2, def: 0, mag: 6 },
        ]);
        ctx.set_persistent("gold", 20);
        ctx.set_persistent("potions", 2);
        ctx.set_persistent("quest", "");
        ctx.set_persistent("boss_done", false);
    }
```

Draw a status line in the player's `on_update`. HUD text sits on the
screen's text grid (80 columns and 22 and a half rows), not on the world:

```rust
    ctx.draw_hud(1, 0, " Gold " + ctx.get_persistent("gold") + "   Potions "
        + ctx.get_persistent("potions") + " ", "Yellow", "#202028");
```

The shop is the same pattern: a menu `["Buy a potion (10 gold)", "Leave"]`
that takes gold and adds a potion. See `shop` in
`demos/rpg/scripts/npc.rhai`.

A Rhai tip: functions in a script can't see the script's top-level
`let`/`const` values. For a tuning number, write a tiny function instead,
such as `fn step_time() { 0.14 }`.

## 7. Going inside: exits and spawn points

The inn is its own level. **File > New Level** asks for a
name: type `inn`, and it creates `inn.level` beside `town.level`. The town
stays open, and its tab above the map goes back. Resize it with **Level > Resize...** (`40x24`). A level smaller than the view stays
pinned to the top-left, so the demo makes the inn 40x24, a little more than
the 40 by 22 and a half cells in view, and paints the room in the middle. Paint:

- a `floor_stone` floor;
- `brick` walls with a gap at the bottom;
- tables, shelves and torches;
- and drag the `innkeeper` onto the map (tag `inn`, script `scripts/npc.rhai`).

Doors work in both directions with **exits** and **named spawn points**:

- An exit is an object. On the town map, right-click the inn's `door` with
  **Select** and choose **Make Object**: the painted tile becomes an object that
  looks the same. Tick **Trigger** in the Inspector. Open the **Exit** part, choose `inn.level` beside
  **level**, and type `door` beside **arrive at**: "go to `inn.level`,
  arriving at the spawn named `door`".
- In the inn, choose **Level > Add Spawn...**, name it `door`, and click
  the tile just inside the doorway.
- Drag a `door` from the palette into the inn's doorway and tick Trigger. Set its exit
  to `town.level`, arriving at `inn_door`.
- Back on the town map, **Add Spawn** `inn_door` on the tile just below
  the inn's door.

Exits on the map's edge work the same way. The demo's town has a column
of them on its east edge, each a trigger with the exit
`field.level#west`. Make one, and **Ctrl+D** makes the others.

Paths in exits and scripts are relative to the project folder, so a
project still works when you move it.

![The inn](img/rpg/16_inn.png)

## 8. Tall grass and random battles

Make `field.level` (50x30) with a winding `dirt` path and a few patches of
tall grass. Tall grass is the `sprout` region:

1. Paint `grass` on Background under each patch.
2. Paint `sprout` over it on the **Foreground** layer, so it half-hides
   the hero.
3. Edit the `sprout` palette entry and give it the **Tag** `tallgrass`
   before painting.

The player script checks where it just stepped:

```rust
fn encounter_odds() { 7 }      // 1 in this many steps on tall grass

    // ...after set_position:
    if ctx.get_tile_tag(nx, ny) == "tallgrass" && ctx.random_int(1, encounter_odds()) == 1 {
        let foes = ["slime", "slime", "bat", "spider", "ghost"];
        ctx.push_scene("battle", #{ data: #{ enemy: ctx.random_choice(foes), boss: false } });
    }
```

`random_int` and `random_choice` use the level's seeded random numbers.
The same seed and the same key presses always give the same fights, which
is what lets `bristlebit/tests/rpg_demo.rs` replay a battle exactly.

![The Wild Fields](img/rpg/14_field.png)

## 9. The battle scene

A **scene** is a script that runs on top of the level. While it's open,
the level underneath is paused. **File > New Scene**, name it `battle`.
That creates `scenes/battle.rhai` from a template you can open and close
right away (`ctx.push_scene("battle")`, then Escape).

![A first scene](img/rpg/06_first_scene.png)

The demo's battle (`demos/rpg/scenes/battle.rhai`, about 230 lines) is
built from four pieces. Copy it, then read it with these in mind:

- **`on_start` builds the screen out of sprites.** It reads the enemy from
  `ctx.scene_data()`. Then it spawns, relative to the camera
  (`get_camera_x/y`, `get_viewport_width/height`):
  - a backdrop: `spawn_entity`, then `set_sprite(bg, "extras", "battle_bg")`
    and `set_size` to cover the view, with a cell to spare on every side;
  - the enemy: `set_sprite(foe, "dungeon", e.region)`, sized up;
  - the two heroes: `play_project_clip(ash, "hero_walk")`, `set_size(ash, 2, 2)`,
    and `set_flip` to face the enemy;
  - a hidden effect sprite for the slash.

  A higher `set_layer_order` puts the battle above the map.
- **A state machine.** One var, `state`, says what's happening:

  ```
  intro -> choose -> result -> enemy -> choose ...
                            -> won / fled / lost
  ```

  Each state waits for its dialogue box or menu, using the same
  `said`/menu pattern as the townsfolk.
- **Menus per hero.** Lyra's has "Fire spell"; Ash's doesn't. Menus open
  with `cancelable: false`, so Escape can't skip a turn. An attack plays
  the slash once: `play_project_clip_once(fx, "slash")`.
- **`finish`** despawns the battle's sprites and calls `ctx.pop_scene()`.
  The map picks up where it left off, with the party's new HP and gold
  already in persistent state. Losing heals the party, halves the gold
  and calls `ctx.load_level("inn.level", "door")`, waking up at the inn.

The battle also blanks the first and last rows of the HUD with `fill_rect`. The
map's own status line stays on screen underneath, frozen with the map; a
scene's HUD is drawn over it.

![A battle](img/rpg/15_battle.png)

**The boss** is a `cyclops` tile at the end of the field's path (tag
`boss`, script `scripts/npc.rhai`). Talking to it roars, then pushes the
same battle with `#{ enemy: "cyclops", boss: true, boss_id: id }`.
Winning sets `boss_done` and despawns it. Its `on_start` despawns it again
whenever the field is entered after that:

```rust
fn on_start(id, ctx) {
    if ctx.get_tag(id) == "boss" && ctx.has_persistent("boss_done")
        && ctx.get_persistent("boss_done") == true {
        ctx.despawn(id);
    }
}
```

![The boss](img/rpg/17_boss.png)

## 10. The pause menu and saving

Escape opens the engine's built-in pause menu. To replace it, add a scene
named `pause` (**File > New Scene**, `pause`). The demo's
`demos/rpg/scenes/pause.rhai` offers Party, Items (use a potion), Save,
Title screen and Close. Save is two lines:

```rust
        ctx.pop_scene();                 // close the menu first...
        ctx.save_game("emberfall.sav");  // ...so the save doesn't include it
```

A pause menu of your own takes the place of the built-in one, and with it goes
**Back to Editor**. **Shift+F5** always leads back to the editor while you test.
If you want a row for it as well, offer it only when `ctx.is_editor_preview()` is
true, and call `ctx.return_to_editor()`.

![The pause menu](img/rpg/13_pause.png)

## 11. The title screen

Make `title.level`: a bit of scenery, and an object called `Title` (**Add Object**)
with `scripts/title.rhai`. Nobody plays there, so it needs no player: menus work
without one. The script's `on_start` opens a menu: New Game, Continue, Quit.

- **New Game** sets up the persistent party (the same code as the player
  script) and calls `ctx.load_level("town.level")`.
- **Continue** calls `ctx.load_game("emberfall.sav")`.
- **Quit** calls `ctx.quit_game()`.

The whole file is `demos/rpg/scripts/title.rhai`.

In **File > Project Settings...**, choose `title` beside **starts on** and press
**Ctrl+S**. Your game now starts at the title.

## 12. Ship it

**File > Export Game...** writes a folder holding a program that only plays
your game, your levels and every folder of the project (not hidden ones or save
files), ready to zip and share. If you built Bristlebit yourself, build the player
too: [Your first project](first-project.md) says how, at its end.

Exporting again to the same place writes over the old files. The Console names
what is left there from before, such as a level you renamed or a game you saved
while trying it. Nothing is deleted for you.

---

## Where to go next

- `docs/bristlebit-scripting-api.md` lists every script function. The ones
  this tutorial leans on are in its "Scenes", "Menus and dialogue",
  "Camera" and "Sprites" sections.
- The finished project is `demos/rpg/`. `bristlebit/tests/rpg_demo.rs` plays
  it from a test: the title menu, the elder's quest, a battle, the boss
  and a save/load round trip.
- The art is by Kenney (CC0). See `demos/rpg/assets/CREDITS.md`.
