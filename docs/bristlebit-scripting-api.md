# Bristlebit — Scripting API Reference

**Written against:** `claude` branch, v0.5.0 (`bristlebit-sim/src/scripting/api.rs`, registrations in `bristlebit-sim/src/scripting/engine.rs` — moved here from bare `src/scripting/` by Phase 5 Step 5i's workspace split, docs/archive/bristlebit-phase5-plan.md §5.5)
**Status:** the API is largely **built**. This document is a reference plus a record of what the refactor changes.

---

## What to know first

- **Numbers.** `1` and `1.0` are the same to every function, also mixed in one call
  (step 1-20). Where a whole number is needed, such as an id, a layer, a count or a
  frame, `2.0` is taken and `2.5` stops the script with a message that names the value:
  `set_frame: value 2 has to be a whole number, and it is 2.5`. Places are counted as you
  write them, without `ctx`. Cells take decimals and mean the cell the place is in.
- **When there is nothing to return,** a function returns something harmless and never
  fails: `-1` for an entity, `0.0` or `0` for a number, `""` for a text, `[]` for a list,
  `false`, and `()` for a stored value that was never set. Each line below says it only
  where it is something else.
- **What you change is changed after your function,** see "Deferred mutation". The one
  answer that changes at once is `timer_done`.
- **A function of your own with the name of a built-in one replaces it** in that script,
  also after `ctx.`: with your own `fn log(x)`, `ctx.log("hi")` calls yours. If it
  calls `ctx.log` itself, it calls itself, and the script stops with "Stack overflow".
- **A tile with an animation clip is an object,** and so is one with a script, an exit or a
  trigger. `raycast` and `get_entity_at` return its own id and not the tilemap's, and
  `get_tile_tag` and `get_tile_sprite` do not see it: they return `""` there.

---

## 1. Why this matters

The scripting API is Bristlebit's real public contract. Games are written in Rhai, not Rust. Treat a breaking change here like a breaking change to the level format.

**Completion test:** build the demo into a full game — controller, enemy AI, combat, inventory, HUD — using only `.rhai`, with zero Rust changes. Phase 4 of the refactor is the first real attempt at this, since the player controller is still hardcoded in `play.rs`.

---

## 2. Model

### Lifecycle
```rhai
fn on_start(id, ctx)
fn on_load(id, ctx)
fn on_input(id, ctx)
fn on_update(id, ctx)
fn on_turn(id, ctx)
fn on_collide(id, other, ctx)
```
All optional. A missing function is not an error, and since Step 9.5-5 it
costs nothing either: the engine notes which of these each script defines
when it compiles it, and doesn't call the rest. A bullet whose script has
only `on_collide` is free every frame until it hits something. Before,
every scripted entity's `on_update` was looked up every step, and a miss
built an error value that was then thrown away.

`on_load` (Step 7.5-5, docs/bristlebit-master-plan.md §5.6) runs once per
scripted entity, **instead of** `on_start`, on the one path `on_start`
never runs: loading a save. Several scripts' `on_start` writes are
unconditional (a fresh "hp"/"hp_max" seed, say) — re-running them on load
would silently reset a run already in progress, which is exactly why
`Simulation::on_start`'s loading-save branch has always skipped `on_start`
entirely (R7, 7A-3). `on_load` gives a script a hook on that same path for
whatever it still needs to do once, on load — starting its music again, say —
without touching anything the save already restored faithfully (see "What a
save holds" under Flow). `get_elapsed()` and `get_turn_number()` give the
time and turn the game had reached (step 1-5; they gave 0 before). Missing `on_load` is exactly as
fine as a missing `on_start`; most scripts need neither —
`demos/roguelike/scripts/player.rhai`'s own `on_start` is the "fresh
'hp'/'hp_max' seed" example above verbatim (moved there from a lazy-init
inside `on_update` by this same step, once `on_start` became reliably
fresh-spawn-only rather than needing to double as "first on_update after
either a fresh spawn or a load"), and it has no `on_load` at all — nothing
it owns needs re-deriving after a load.

`on_input` is Step 5e (docs/bristlebit-phase5-plan.md) — see "Input" in §3
below for what it's for and why `on_update` shouldn't read raw keys
anymore. `on_turn` is Step 5f — see "The command boundary" in §3 for what
it's for and why `on_update` shouldn't mutate turn-based gameplay state
anymore either. In a `TurnBased` project, per-step call order is:
`on_input` (only for a player's actor awaiting a command, and only on the
computer that player sits at) → every
scripted entity's `on_update` → `on_turn` (only for whichever single actor
`TurnScheduler` is resolving this step) → `on_collide` (only if a turn was
actually resolved). `on_update` running *before* `on_turn`, not after, is
deliberate and load-bearing: `on_update` is where a script's own lazy-init
typically lives (see `demos/roguelike/scripts/player.rhai`'s header comment), and
`on_turn` reads that same state — the reverse order would mean a level's
very first turn reads pre-init values.

### Deferred mutation
Writes queue and apply after all scripts run. Consequences:
- `set_position` isn't visible to a later `get_x` in the same pass.
- `spawn_entity` returns a usable id immediately, but the entity doesn't exist until the queue drains.

**In the order you wrote them** (step 1-10, API 10, R149). When the pass is over,
calls are carried out in the order they were made, one script after the other,
lowest entity id first. So `set_tint` after `set_sprite` colours the picture,
and `clear_hud()`, `stop_music()` and `clear_all_persistent()` remove only what
came before them. Two scripts writing the same thing: the later one wins.
Something done to an entity after `despawn` does nothing. Before, calls were
grouped by kind and their order was lost between two kinds.

Scenes and menus are carried out after changes to entities, and tiles and the
field of view after those. Within each group the order is kept, and nothing in
one group changes what a call in another does.

### Shared files
Scripts can use each other's functions (step 1-10):
```rhai
import "scripts/rules.rhai" as rules;

fn on_turn(id, ctx) {
    let hurt = rules::damage(5, 1);
}
```
- Put `import` at the top of the file. The path is project-relative, like every
  other path, and the name after `as` is yours to choose.
- A shared file is an ordinary `.rhai` file with functions in it. Give it `ctx` as
  an argument when a function needs it. Its functions cannot see those of the
  file that imports it. Mark one `private fn` to keep it to the file.
- For a number both need, write `export const BONUS = 10;` and use
  `rules::BONUS` in the other file, or a small function: `fn bonus() { 10 }`. The
  functions of the shared file itself see only the second.
- A shared file can import others. Two files that import each other are an
  error.
- `on_start`, `on_update` and so on in a shared file are not called by themselves.
- A missing file or a mistake in one is reported when the level loads, with the
  names of both files. While you test, a change to a shared file reaches every
  script that uses it.

This is the foundation Phase 5's command layer builds on.

### Per-entity scope
**Corrected in Step 4k — this section previously claimed the opposite of
the truth.** Each entity keeps a persistent `rhai::Scope` object, but a
script's own `let` declarations do **not** survive between
`on_start`/`on_update`/`on_collide` calls: `ScriptEngine::call_fn` uses
Rhai's default `CallFnOptions`, whose `rewind_scope: true` discards
anything the script itself declared once the call returns (verified
against the rhai 1.24 source, not just observed behavior).

**Corrected again, Phase 6 Step 9** (docs/bristlebit-phase6-plan.md): this
section used to go on to say the scope persists as a place the *engine*
writes into directly between calls, with timers as the one example
(`__timer_*` variables, set via `Scope::set_value` from `apply_ctx`). That
stopped being true the moment Step 9 gave timers their own store (part of
`SimState` since step 1-5), keyed by entity id directly, never smuggled
through Rhai `Scope` variables at all. Nothing writes into an entity's `Scope`
between calls anymore; it is currently dead state, kept alive only for
hot-reload/despawn bookkeeping (R22, docs/bristlebit-master-plan.md §3.2,
scheduled for cleanup in step 7.5-10).

A per-entity value a script needs to remember across calls goes through
`ctx.set_var`/`get_var`/`has_var`/`remove_var` (Step 7.5-3, docs/bristlebit-
master-plan.md §5.6) — real per-entity component state (`Vars`,
`components/vars.rs`), automatically cleared when that entity despawns. See
`demos/roguelike/scripts/enemy.rhai` and `demos/shooter/scripts/
director.rhai`'s `spawn_enemy`/`resolve_hits` for this in practice. Before
7.5-3, the only way to fake per-entity scope was `ctx.set_global`/
`get_global` keyed by string concatenation (`"hp_" + id`) — that
convention is gone from every shipped script, but the mechanism it was
built on (`set_global`/`get_global`, still the right tool for a
genuinely LEVEL-scoped value — resets on every level load — with
`set_persistent`/`get_persistent` for a value that must survive a level
transition) has the same sharp edge `set_var`/`get_var` inherits: **a
`get_*` never observes a `set_*` from earlier in the same script pass** —
every write is deferred and only applied after every script has run that
frame, so a value lazy-initialized this same call still reads back as `()`
(or, via `add_global`/`add_persistent`/`add_var`, accumulates correctly
regardless — see §4 "State" below), not the value just set. A read that
might race its own same-pass lazy-init needs either restructuring (pass
the just-computed value as a parameter instead of re-reading it — see
`demos/roguelike/scripts/player.rhai`'s `on_update`/`draw_hud`) or to
simply happen in a LATER pass than the write (every `on_turn` read in the
demo scripts qualifies, since `on_turn` always runs after that step's own
`on_update` has fully committed — see either script's header comment for
the two real bugs this caused before that ordering guarantee was
understood, and how they were found).

### `ctx` carries the calling entity
`ctx.with_entity(id)` means `start_timer` / `timer_done` / `cancel_timer` need no id argument, and `raycast` skips self.

---

## 3. The live surface

Everything below is registered and callable today.

### Transform
`get_x(id)` → number · `get_y(id)` → number · `get_position(id)` → `[x,y]` · `get_vel_x(id)` → number · `get_vel_y(id)` → number · `get_velocity(id)` → `[x,y]` · `set_position(id,x,y)` · `set_velocity(id,vx,vy)`

Places are in cells from the top left corner, and speeds in cells a second.

### Tags and lookup
`get_tag(id)` → text · `set_tag(id,tag)` · `has_tag(id,name)` → bool · `find_by_tag(name)` → the lowest id with that tag, or `-1` · `find_all_by_tag(name)` → list of ids, the lowest first · `count_by_tag(name)` → how many entities have it, as a whole number · `entity_exists(id)` → bool

### Appearance
`get_glyph(id)` → text of one letter · `set_glyph(id,"X")` · `get_color(id)` → `[fg,bg]` · `set_tint(id,fg,bg)` · `get_texture(id)` → path · `set_texture(id,path)` · `is_visible(id)` → bool · `set_visible(id,bool)` · `get_layer_order(id)` → whole number · `set_layer_order(id,z)`

> **Tileset sprite tiles (Step 8-2, level format v5).** A tile painted from
> an imported tileset (`<project>/assets/tilesets/<name>.ron`) is drawn as
> that sheet's named region. Scripts see it as a textured sprite:
> `get_texture(id)` returns the sheet image's path, and `get_glyph(id)` has
> no glyph to report (the tile's authored glyph is only a fallback used when
> the tileset can't be found). `set_texture(id, path)` replaces it with the
> whole image at `path`, as before; `set_sprite` (below) picks a region by
> name. `set_src_rect` (§7) is still outstanding.

**Sprites** (Step 9-7): `set_size(id,w,h)` · `set_flip(id,fx,fy)` · `set_sprite(id,tileset,region)` · `play_project_clip(id,name)` · `play_project_clip_once(id,name)` · `set_y_sort(on)`

- `set_size(id, w, h)` draws `id` at `w`×`h` world units (one unit is one
  level cell); `0` or less goes back to natural size.
- `set_flip(id, fx, fy)` mirrors the image left-right and/or upside down —
  a character facing the way it walks. Images and clip frames only; a
  glyph draws as it is.
- `set_sprite(id, tileset, region)` draws `id` as a named region of a
  project tileset (`assets/tilesets/<tileset>.ron`, made with File >
  Import Tileset), one cell big, untinted (`set_tint` after it still
  colours it). A missing tileset or region logs one warning and leaves the
  sprite alone.
- `play_project_clip(id, name)` loops the project clip
  `assets/clips/<name>.ron` (Edit > Animation Clips) — loading it the
  first time, unlike `play_clip`, which only knows clips a script
  registered or a tile uses. `play_project_clip_once(id, name)` plays one once and
  stops on the last frame.
- `set_y_sort(true)`: among sprites with the same layer order, whichever
  is lower on screen draws in front — characters walking past each other
  and in front of / behind furniture. Saved with the game. Give the
  sprites that should interleave the same `set_layer_order`.

Colours are **name strings** (`"Red"`, `"Reset"`) or an explicit `"#RRGGBB"` hex value (Step 3e). Unknown names silently become `Reset`. As the background of an object, a tile or a particle, `Reset` is the colour of the ground under it (step 1-21): the character hides the sign that is there, and keeps its colour, also on its way from one cell to the next. On a picture it stands right on the picture.

### Animation clips
`register_clip(name,"abc",fps,looping)` defines (or redefines) a named clip from a string of glyphs. `play_clip(id,name)` plays a clip respecting the clip's own `looping` flag; `play_clip_once(id,name)` plays one but always stops on the last frame. `stop_clip(id)` · `set_clip_speed(id,x)` · `get_frame(id)` → int · `set_frame(id,n)` · `clip_finished(id)` → bool, true for exactly the tick a non-looping run reaches its last frame.

Since Step 8-3 a project can also author **sprite-sheet clips** in the editor (Edit > Animation Clips...), saved as `<project>/assets/clips/<name>.ron` — frames are named regions of one tileset. A tile placed from a palette entry that names a clip plays it on loop automatically (level format v6). Every clip a level's tiles use is loaded with the level, so `play_clip(id, name)` can play it on any entity too; a project clip that no tile in the level uses is loaded by `play_project_clip` (Step 9-7, below).

> Replaces `set_animation(id,"abc",rate)`, removed in Step 3e — a clip is named and shared, not a bag of fields re-set every call.

### Entity lifecycle
> **Paths** (Step 9-6): every path a script passes — `set_script`,
> `set_texture`, `play_sound`/`play_sound_at`/`play_music`,
> `load_level`, a scene's `script` — is **project-relative**:
> `"scripts/bullet.rhai"`, `"audio/hit.ogg"`, `"floor2.level"`. It's
> looked for beside the current level, then in each folder above it up to
> the project root (the folder with `project.ron`), then in the working
> directory — so a project works wherever its folder is, and an older
> repo-relative path (`"demos/roguelike/..."`) still loads when the game
> runs from the repo root.

`spawn_entity(glyph,x,y,tag)` → id · `despawn(id)` · `set_script(id,path)`

`set_script` (Step 7.5-5) attaches (or replaces) `id`'s script — deferred
like every other setter, so `on_start` for the newly-attached script runs
at the *next* step, not this one (matching `spawn_entity`'s own "usable id
immediately, entity exists once the queue drains" contract above). What
`spawn_entity` alone could never do: give a spawned entity its own
`on_update`/`on_collide`, rather than needing every enemy/bullet driven by
hand from whichever script spawned them — see `demos/shooter/scripts/
director.rhai`'s pre-7.5-5 header comment for what that used to force. A
path that fails to compile is never attached (logged the same way a bad
`script:` field in a level file already is).

> **Defect D10, fixed in Phase 1** (docs/bristlebit-refactor-plan.md §3): this
> 4-arg overload used to hardcode every appearance/collider detail
> regardless of what the script asked for. It's now deliberately kept as a
> convenience default (white glyph, z-order 2, a 1×1 non-solid trigger with
> no layer) — existing scripts calling it see no behavior change — with a
> second, extended overload for everything else:
>
> `spawn_entity(glyph,x,y,tag,fg,bg,z,solid,w,h,layer)` → id — same Rhai
> name, picked by argument count. `fg`/`bg` are color names/hex exactly
> like `set_tint`; `z` is draw order; `solid` marks a physical obstacle
> rather than a trigger; `w`/`h` are the collider size; `layer` is the
> collision layer name (empty = unlabeled, matching the trigger-layer
> default from defect D4).

### Colliders
`get_collider_w(id)` → number · `get_collider_h(id)` → number · `set_collider_size(id,w,h)` · `is_collider_solid(id)` → bool · `set_collider_solid(id,bool)` · `get_collider_layer(id)` → name · `set_collider_layer(id,name)` · `get_collider_mask(id)` → list of names · `set_collider_mask(id,array)` · `set_collider_hits_nothing(id)` · `collider_hits_nothing(id)` → bool · `is_collider_locked(id)` → bool · `set_collider_locked(id,bool)`

A mask says what an object hits, and is one of three things (R210):

| It hits | Set it with | `get_collider_mask` | `collider_hits_nothing` |
| --- | --- | --- | --- |
| everything, as at first | `set_collider_mask(id, [])` | `[]` | `false` |
| only some layers | `set_collider_mask(id, ["solid", "enemy"])` | that list | `false` |
| nothing | `set_collider_hits_nothing(id)` | `[]` | `true` |

Two objects meet only if each hits the other. So an object that hits nothing
goes through walls and objects, and nothing hits it either: no `on_collide`, no
exit, no pushing. To undo it, call `set_collider_mask`. Because
`get_collider_mask` gives `[]` for both everything and nothing, ask
`collider_hits_nothing` as well before giving one object's mask to another.

`raycast`, `get_path`, `is_solid_at` and the other questions about the map ask
what layer something is on, and not what it hits. They still find an object that
hits nothing. An empty list in `raycast` and `get_path` still means everything.

`is_collider_locked`/`set_collider_locked` are a real flag, not a layer
name (defect D12, docs/bristlebit-refactor-plan.md §3) — an exit trigger
checks this to gate a level transition (a locked door/stairs still detects
overlap normally, it just doesn't fire). Independent of layer/mask
filtering entirely; `false` by default.

> **Layer/mask names resolve to a bitmask internally (Phase 6 Step 7,
> docs/bristlebit-phase6-plan.md), with no script-facing API change** —
> `get_collider_layer`/`set_collider_layer`/`get_collider_mask`/
> `set_collider_mask`, and `raycast`/`get_path`'s own `mask` array argument,
> still take and return plain name strings exactly as before. Semantics
> worth knowing, since the bitmask has a hard limit a string-based API
> didn't:
> - A level's usable layer names are `LevelData.collision_layers: Vec<String>`
>   (a project/level-authored list, `["solid"]` by default for any level
>   saved before this field existed). Names are assigned bits **in list
>   order** — the Nth name gets bit N — not by hashing the name, so two
>   machines given the same list always agree on the same bits.
> - **At most 31 layer names per level.** Bit 31 is reserved internally
>   (`NO_LAYER`); a 32nd name has no bit left to claim.
> - The registry is built once, from `collision_layers`, before any script
>   runs, and is **never grown at runtime** — a layer name a script sets
>   that isn't in that list doesn't get a new bit allocated for it.
> - An empty layer name, or a name not present in `collision_layers`,
>   resolves to no bit at all, so an
>   unregistered-layer collider still meets one that hits everything, and an unregistered layer name
>   is functionally indistinguishable from having no layer at all.
> - A **mask** naming a layer the registry doesn't recognize gets nothing
>   from that name. A list with no other name in it hits **nothing**, and not
>   everything: a mistyped layer must not turn into its exact opposite.

### Spatial queries
- `get_entity_at(x,y)` → the id of what has a collider there, or `-1`. Of several it is the lowest id. A solid tile answers with the id of the tilemap (`is_tilemap`), and an object without a collider is not found.
- `is_solid_at(x,y)` → bool: whether something solid is there, a tile or an object.
- `find_entities_in_rect(x,y,w,h)` → list of ids, the lowest first, of everything with a collider that touches the rectangle.
- `get_distance(a,b)` → number: cells between two entities, or `0.0` when one is gone.
- `get_angle_to(from,to)` → radians: the direction from one entity to the other, or `0.0` when one is gone.

These, `raycast`, `get_path` and `reachable_within` all use positions on
the map. An entity attached to another with `set_parent` is found where it
really is (`get_world_x`/`get_world_y`), not at its offset from its parent,
which is what `get_x`/`get_y` return for it (step 1-3, R129).

> **Static tiles are cells of a tilemap, not entities (Step 8-1,
> docs/bristlebit-master-plan.md §5.7).** Every tile with no script, node
> graph, trigger, actor, `next_level`, collider mask, or camera follow — in
> the shipped demos, every wall and floor — is stored in the level's one
> `Tilemap`, which is itself a single entity. What that means for these
> functions:
>
> - `is_solid_at`, `get_path`, `reachable_within`: **unchanged** — a solid
>   cell blocks exactly as the wall entity it replaced did (same mask
>   filtering; an unregistered layer still blocks unmasked queries only).
> - `get_entity_at`, `find_entities_in_rect`, `raycast` (and a script's
>   `on_collide(me, other)`): a solid cell reports **the tilemap's entity
>   id**, not a per-wall id (a cell has none). `find_entities_in_rect` lists
>   the tilemap once however many of its cells the rect touches. Ties for
>   "first" still go to the lowest id. A non-solid cell (a floor) is
>   invisible to all three, as a floor tile always was (it never had a
>   collider).
> - So a script that recognised a wall by `has_tag(hit, "wall")` must test
>   `is_tilemap(hit)` instead (or both — see `demos/shooter/scripts/
>   bullet.rhai`). `find_by_tag("wall")`/`count_by_tag("wall")` no longer
>   see collapsed walls either; `get_tile_tag(x,y)` reads a cell's tag.
> - The tilemap entity has a position (`get_x`/`get_y` = its grid's
>   top-left cell) and `entity_exists` is true for it, but moving it does
>   **not** move the walls — cell geometry is fixed at level load.

`is_tilemap(id)` → `bool` (Step 8-1) — `true` for the tilemap entity every static-tile hit above reports, `false` for anything else (including an id that doesn't exist).

`get_tile_tag(x,y)` → `String` (Step 8-1) — the tag of the static tile covering (x, y) — the topmost layer's that has one — or `""` if none. Unlike the queries above it answers for non-solid cells too (floors). Accepts int or float coordinates. Interactive tiles are still entities: use `get_entity_at`/`get_tag` for those.

`get_tile_sprite(x,y,layer)` → `String` (Step 9.6-5) — the tileset region the static tile on `layer` (0 Background, 1 Main, 2 Foreground) at (x, y) shows, as `"tileset:region"` (the form `tile_def`'s `sprite` takes), or `""` for a glyph tile, an empty cell, a cell off the map or a layer that doesn't exist. Lets a script read a map painted with imported regions, which carry no tags: Ember Front finds its starting units and its buildings by the regions they're painted with (`demos/tactics/scripts/game.rhai`'s `painted`). A tile that plays a clip is an object and also gives `""`: ask `get_entity_at` for it.

> **`get_angle_to` is deterministic; a script's own `.cos()`/`.sin()` on its
> result usually isn't.** As of Phase 6 Step 12 (docs/bristlebit-phase6-plan.md,
> §5.2 H2) `get_angle_to` no longer calls the platform's `atan2` — it uses a
> rational (`+ - * /` only) approximation instead, accurate to within ~0.01
> radians (~0.6°), which produces the exact same bits on every platform. But
> Rhai's own `cos()`/`sin()` functions (what a script would naturally call on
> the angle this returns to turn it back into a direction) are Rhai's
> libm, not this engine's — calling them reintroduces the same
> cross-platform nondeterminism this fix exists to remove, just one step
> later. **If you need a direction vector, skip the angle entirely**: divide
> `(get_x(to)-get_x(from), get_y(to)-get_y(from))` by `get_distance(from,to)`
> — both IEEE-754-exact operations, so the whole computation stays
> deterministic end to end. See §4's chase example, rewritten this way.

`raycast(x1,y1,x2,y2,mask)` → `[id, hit_x, hit_y]` or `[]`. Finite segment, solids only, skips self. A hit on a static wall reports the tilemap's id (see the Step 8-1 note above), and one on a tile that plays a clip that tile's own id, because it is an object; `hit_x`/`hit_y` are the exact point it entered that cell, computed the same way as for a wall entity.

`get_path(x1,y1,x2,y2,mask)` → `[[x,y],…]`. A\* on the integer grid, 4-directional, 2000-node cap. Empty array means no path, already there, or a start or end that is not a cell (infinite, or past what a cell number can hold).

`get_path(x1,y1,x2,y2,mask,diagonal)` (Step 7.5-6, docs/bristlebit-master-plan.md §5.6) — the same A\*, 8-directional when `diagonal` is `true`. A diagonal step costs more than a straight one (so the heuristic stays admissible) and is refused when it would cut between two solids that share only a corner. Registered under the same name as a 6-argument overload — the 5-argument form above is unchanged and still 4-directional.

`reachable_within(id,budget)` → `[[x,y],…]` (Step 7.5-6) — every cell reachable from `id`'s own current position within `budget` orthogonal steps (a plain BFS; no `diagonal`/`mask` option — every solid blocks, matching `is_solid_at`). Never includes `id`'s own starting cell. An unknown `id` or `budget <= 0` returns `[]`. At most 65,536 cells, the nearest first, the same limit as `move_range` (step 1-3, R134). The tactical-RPG movement-range preview the old refactor plan's open question 4 asked for.

### Weighted movement (Step 9.6-2)
`move_range(x,y,budget,costs)` · `move_range(x,y,budget,costs,opts)` → `[[x,y,cost],…]` · `move_path(x,y,tx,ty,budget,costs)` · `move_path(x,y,tx,ty,budget,costs,opts)` → `[[x,y],…]`

How far a unit can go, and the way there, when terrain costs differ
(`reachable_within` counts every cell as one step).

- **`costs`** maps a tile tag (what `get_tile_tag` reads) to the cost of
  entering a cell with that tag: a whole number, at least 1. Zero, a
  negative number or a non-number means it can't be entered (a river for
  a tank). `"*"` prices every tag the map doesn't list; without it, an
  unlisted tag costs 1 unless the cell is solid, which can't be entered.
  `#{ plain: 1, forest: 2, mountain: 3, river: 0 }`.
- **`opts`** (optional): `block` — cells nobody can enter (`[[x, y], …]`,
  the enemy's units); `pass` — cells that can be walked through but not
  stopped on (your own units). Units are entities, not tiles, so they
  block nothing unless listed here.
- `move_range` lists every reachable cell with its cheapest cost, the
  starting cell included (cost 0), row by row. `move_path` gives the
  cheapest route as the cells stepped onto, ending at the target; `[]` if
  it's out of budget, can't be entered or is a `pass` cell.
- Coordinates may be floats (`ctx.get_x(unit)`): the cell they fall in.
  The budget is capped at 1024. Ties always resolve the same way (lowest
  cost, then top row, then left column), so two machines agree.

See `bristlebit/tests/tactics_queries.rs`.

### This screen's state (Step 9.6-4)
`set_local(key,value)` · `get_local(key)` · `has_local(key)` · `clear_local(key)`

What the person at this screen is doing — a cursor, a menu's highlighted
row, whether a hand-over screen is still up — rather than what has
happened in the game.

- **Written at once**, unlike every other write: nothing in the game reads
  them, so there's no pass order to protect. `get_local` of a missing key
  is `()`.
- **Never saved, never part of the game.** Globals are saved with the game
  and, in a match on two computers, would differ between the two
  the moment one player moved a cursor. Locals are this screen's
  alone. A new level starts with none. At most 4,096 keys.
- **Don't feed them into the game.** A local can decide what's drawn and
  which order a script submits (`submit`); the order is what changes the
  game, the same way on every machine.

`get_level_width()` · `get_level_height()` — the level's size in cells, as
its file says (Step 9.6-4).

See `demos/tactics/scripts/commander.rhai` for both in use.

### World overlays (Step 9.6-3)
`highlight_cell(x,y,colour)` · `highlight_cell(x,y,colour,alpha)` · `highlight_cells(cells,colour)` · `highlight_cells(cells,colour,alpha)` · `draw_world(x,y,glyph,fg,bg)`

Drawn in world cells, every frame, over the map and under the units:
a move range, an attack range, a route, a cursor.

- `highlight_cell(x, y, colour)` tints a cell with a see-through colour (`alpha` 0 to
  1, default 0.45). `highlight_cells(cells, colour)` tints a whole list of
  `[x, y, …]` — `move_range`'s result as it comes.
- `draw_world(x, y, glyph, fg, bg)` puts a glyph in a cell. A `"Reset"` background is no
  background at all, so the glyph sits on a highlight. In `draw_hud` and the other HUD
  calls `"Reset"` is the dark grey of the empty screen.
- **Order:** overlays draw at layer order 11 — over the Background and
  Main tile layers and anything at layer order 10 or below, under the
  Player (15), Foreground tiles (20) and any entity at 11 or more. Give
  units a layer order of 12 or so (`spawn_entity`'s draw-order argument).
- **Lifetime:** like the HUD, cleared when the frame's `on_update` pass
  starts and drawn until the next one, so redraw them every frame in
  `on_update`; one drawn in `on_input` or `on_turn` is gone before it's
  seen. At most 16,384 a frame.
- Coordinates may be floats (the cell they fall in). Presentation only:
  nothing here changes the simulation.

See `bristlebit/tests/world_overlays.rs`.

### Tiles (Step 9.5-1)
`tile_def(name, #{…})` · `tilemap_resize(w,h)` · `tile_set(x,y,name)` · `tile_set_layer(x,y,layer,name)` · `tile_fill(x,y,w,h,name)` · `tile_fill_layer(x,y,w,h,layer,name)` · `tile_clear(x,y)` · `tile_clear_layer(x,y,layer)` · `tile_clear_rect(x,y,w,h)` · `tile_clear_rect_layer(x,y,w,h,layer)` · `get_tile(x,y,layer)` → `String`

Scripts can place static tiles: cells of the level's tilemap (Step 8-1),
not entities, so a generated 80×45 floor costs what a painted one does.

- **Declare a tile once.** `tile_def("wall", #{ glyph: "#", fg: "Grey",
  bg: "Reset", solid: true, tag: "wall", layer: 1 })` names it. Every key
  is optional; the defaults are a space, white on nothing, walkable,
  layer 0.
  - `sprite: "tileset:region"` draws a project tileset region instead of
    the glyph. A missing region warns once and falls back to the glyph.
  - `collider_layer` is the tile's collision layer, as a painted tile's.
  - A key only an entity can have (`trigger`, `clip`, `script`, `exit`,
    `actor`) is refused with a warning: spawn an entity for those. So is
    an unknown key, to catch typos.
  - Declaring a name again changes the tiles placed after that; cells
    already placed keep their look.
  - Declarations are part of `World`, so saves keep them.
- **Place.** `tile_set`/`tile_fill` put the tile on its own layer;
  `_layer` puts it on another.
- **Clear.** `tile_clear`/`tile_clear_rect` empty every layer of a cell;
  `_layer` empties one.
- **Read.** `get_tile` returns the name a cell's tile was declared with,
  or `""` for an empty cell or an editor-painted tile (read those with
  `get_tile_tag`).
- **Which map.** The level's own tilemap. Before the first edit it grows to
  cover the whole level, since a painted level's map spans only its
  painted box. A level with none gets an empty one the level's size.
- **Resize.** `tilemap_resize(w,h)` replaces the map with an empty `w`×`h`
  grid at (0, 0), up to 2048×2048 cells.
- **Out of range.** A rect is clipped to the map. A request entirely
  outside it, or naming a tile no `tile_def` declared, does nothing and
  warns once per pass.
- **When changes show.** Ops apply in call order, after the pass. This
  step's collision already sees them. The script's own reads
  (`is_solid_at`, `get_tile`, `get_tile_tag`, `get_path`) see them from the
  next step, like every deferred write.

Coordinates and layers accept ints or floats (floats floor to a cell); the single-cell calls also take float coordinates with an int layer (`get_tile(ctx.get_x(id), ctx.get_y(id), 0)`). See
`bristlebit/tests/tile_script.rs`.

### Field of view (Step 9.5-2)
`compute_fov(x,y,radius)` · `compute_fov_from(viewers)` · `set_fov_terrain(on)` · `is_in_fov(x,y)` → `bool` · `is_explored(x,y)` → `bool` · `fov_reset()` · `set_fov_visibility(id,mode)`

Fog of war, opt-in.

- **Turning it on.** Nothing changes until a script calls
  `compute_fov(x, y, radius)`. That makes the view: every cell visible
  from (x, y) within `radius` (a disc), solid tilemap cells blocking
  sight. Call it again whenever the viewer moves. The radius is capped at
  256.
- **The algorithm.** Symmetric shadowcasting in exact integer slopes: if A
  sees B, B sees A, and a wall's whole face is visible from the room it
  bounds. Entities don't block sight.
- **What play mode draws:**
  - a cell never seen isn't drawn;
  - a cell seen before but out of view is drawn dimmed;
  - an entity out of view follows its `set_fov_visibility` mode:
    `"hide"` isn't drawn, `"remember"` is drawn dimmed once its cell has
    been seen, `"always"` is drawn normally.

  The default mode is `"always"` for the player, `"hide"` for an actor and
  `"remember"` for anything else (items, stairs). A bad mode name warns.
- **Reading.** `is_in_fov`/`is_explored` read the view as of the start of
  the pass. While fog is off (before the first `compute_fov`, or after
  `fov_reset()`) they answer `true` everywhere, so a monster's "can I see
  the player?" works the same in a level without fog.
- **Ordering.** `compute_fov` and tile calls are carried out in the order
  they were made (step 1-10; before, tiles always came first). So carve the
  floor, then compute the view, and one `on_start` sees the new floor. Like every write it's deferred: compute from the
  position you're moving *to*, since `get_x` still reads the old one
  this pass.
- **Grid and saves.** The view covers the level's tilemap grid. A
  `tilemap_resize` (a new floor) starts a fresh one; a new level starts
  with none. The explored map is part of a save.

**An army's view (Step 9.6-2).** `compute_fov_from([[x, y, r], …])`
makes the view everything any of those viewers sees — each unit with its
own sight range. Like `compute_fov` it replaces the view; `[]` leaves
nothing in view, and an entry that isn't `[x, y, r]` is skipped with a
warning.

**Terrain fog (Step 9.6-2).** `set_fov_terrain(true)` switches to the
fog of war of a war game: the whole map is always drawn, dimmed outside
the view; units out of view (`"hide"`) still disappear, and
`"remember"` things (a city) are drawn dimmed even where never seen. Off
(the default) is the roguelike's fog, where an unseen cell isn't drawn.
It turns fog on, and a save keeps it.

`compute_fov` also takes float coordinates with an int radius
(`compute_fov(ctx.get_x(id), ctx.get_y(id), 8)`). See
`bristlebit/tests/fov_script.rs`.

### Hierarchy
`get_parent(id)` → id · `set_parent(id,parent)` · `set_parent_keep_world(id,parent)` · `get_world_x(id)` → number · `get_world_y(id)` → number

Pass `-1` as parent to detach. `set_parent` rejects a reparent that would create a cycle as a no-op (Step 7.5-9, docs/bristlebit-master-plan.md §5.6) — checked up front, not discovered later; `get_global_position`'s own depth-100 walk still exists underneath as a safety net for a cycle that bypasses `set_parent` entirely (hand-edited save/level data), which is now the only way one can still occur. `despawn(id)` also clears every child's own `parent` link (rather than leaving it pointing at a dead id), preserving each child's current world position so it doesn't visually jump.

### Input
`is_held(key)` · `just_pressed(key)` — lowercase names: every letter `"a"`–`"z"` (R108: only twelve of them worked before Step 9-3), digits `"0"`–`"9"`, `"up"`/`"down"`/`"left"`/`"right"`, `"space"`, `"enter"`, `"escape"`, `"tab"`, `"backspace"`, `"shift"`, `"ctrl"`, `"f1"`–`"f12"`. **F11** also fills the screen, and while a game is being made **F3** also opens the engine's panel; in an exported game F3 is only the game's (step 1-21). While an engine menu or dialogue box is open, the keys it uses (arrows, W/S, Enter, Space, Escape) are taken out of what scripts see — see "Menus and dialogue".

**Semantics (from Phase 1 onward): buffered until consumed.** `just_pressed` is true in exactly **one** simulation step per physical press — no matter how many steps run in a frame — and a press is never lost to a frame that ran zero steps. A press held for less than one step still registers, and since step 1-20 `is_held` is true for one step then, so a tap always moves a character that looks only at `is_held`. Several presses of one key between two steps are told one after the other, and the mouse is where it was pressed in the step that sees a click.

The buffer window is ~100–150ms, which also gives you input forgiveness for free: a jump pressed slightly before landing still fires. In a turn-based game, a key tapped while the next character's animation is still playing is kept for the `on_input` that follows it (see "Turn animation"). It is not kept while a player at another computer is playing.

> Before Phase 1 the behaviour is broken in both directions: a press can fire on several sub-steps in one frame, or be dropped entirely on a light frame (defect D1).

**Whose keys** (step 1-10, API 10, R182). Keys, mouse and gamepads can be read in
`on_input`, in `on_update`, and in every function of a scene, and in a match on two
computers they read the same on both. An object a player controls sees only
that player's. Any other object, and every scene, sees what anyone presses, and
the mouse of the lowest-numbered player. `on_turn`, `on_collide`, `on_start` and
`on_load` see nothing pressed. `on_input` with a command is still the way to
steer a turn: only it keeps a key tapped a moment too early, and only its
commands can be recorded and played again on their own.

**The command boundary.** `on_input` runs once per step, for the player's
actor whose turn it is, and only on the computer that player sits at. Inside
it, translate raw input into an action:
```rhai
fn on_input(id, ctx) {
    if ctx.just_pressed("w") { ctx.submit(id, "move", [0.0, -1.0]); }
}
```
- `submit(actor_id, action, params)` — queues a `Command` for `actor_id`.
  `action` is a name your own scripts choose and interpret; the engine
  never looks inside it. Meant for `on_input`. From any other function the
  command waits for the next step.
- `submit(actor_id, action, params, cost)` (Step 7.5-7, docs/bristlebit-
  master-plan.md §5.6) — same as above, plus a turn cost the command
  itself carries. Only ever read back by `TurnModel::ActionCost` (see
  below); every other model ignores it, so calling this instead of the
  3-argument form is harmless under `Alternating`/`Energy`.
- `command_action()` → the calling entity's command's action this step, or
  `""` if none was submitted.
- `command_param(i)` → the `i`-th param (`f64`), or `0.0` if there's no
  command or the index is out of range.

**What `on_input` may do (step 1-7, API 8).** It can read everything, but it
can only give orders and change this screen. Only one computer runs it, so a
change it made to the game would be made there and nowhere else.

| Works in `on_input` | Does nothing there, and logs a warning once |
| --- | --- |
| `submit` | `set_var`, `set_global`, `set_persistent` and their `add_`, `remove_` and `clear_` forms |
| `menu_open`, `menu_close`, `draw_dialogue`, `dialogue_advance`, `close_dialogue`, for its own player | `set_position`, `set_velocity`, `set_parent`, `spawn_entity`, `despawn` and everything else that changes an entity |
| `draw_hud` and the other HUD calls, sounds, music, particles, `shake_camera` and the camera calls | `load_level`, `save_game`, `load_game`, `save_data`, `push_scene`, `pop_scene` |
| `set_local`, `clear_local`, `log`, `quit_game`, `return_to_editor` | Timers, `random_…`, `animate_…`, tiles, field of view, `act`, `hold_turn` |

Submit a command, and make the change where it is carried out. In a turn-based
game that is `on_turn`. In a real-time game it is `on_update`, in the same step:
```rhai
fn on_input(id, ctx) {
    let vx = if ctx.is_held("d") { 1.0 } else { 0.0 };
    ctx.submit(id, "steer", [vx, ctx.get_mouse_world_x(), ctx.get_mouse_world_y()]);
}
fn on_update(id, ctx) {
    if ctx.command_action() == "steer" { ctx.set_velocity(id, ctx.command_param(0) * 12.0, 0.0); }
}
```
An actor has one command per step, so put everything a step needs in it. Where
the mouse points belongs in the command too, because no other computer knows
this one's mouse. A menu opened in `on_input` returns an id that
`on_input` cannot keep with `set_var`; if you need the id later, submit a
command and open the menu in `on_turn`, as `demos/roguelike/scripts/player.rhai`
does. A scene's `on_input` has none of these limits.

**`on_turn` reads the command back out and does the actual game-state
mutation** — move/attack/quaff, whatever your actions mean:
```rhai
fn on_turn(id, ctx) {
    if ctx.command_action() == "move" {
        let dx = ctx.command_param(0);
        let dy = ctx.command_param(1);
        ctx.set_position(id, ctx.get_x(id) + dx, ctx.get_y(id) + dy);
        ctx.act(100.0); // this turn cost 100 energy — see below
    }
}
```
Under `TurnScheduler` (Step 5f), `on_turn` runs exactly once, only for
whichever single actor is currently due — an AI actor's turn always, a
player's only once `on_input` has queued something for it. Turn
scheduling functions:
- `act(cost)` — marks this `on_turn` call as having consumed a turn, at
  `cost` energy. **Always wins over whatever the project's `TurnModel`
  would otherwise pick** (see below) — this is the one universal override,
  in every model. Replaces the removed `ctx.trigger_turn()`. For a player's
  actor, **not** calling this is how a rejected action (a wall bump, an
  empty-handed quaff) costs nothing — the same actor is asked again next
  step instead of the turn advancing. An AI actor's turn always counts
  whether or not it calls this (a sleeping monster still "used" its turn
  doing nothing — unconditionally skipping the advance for AI would wedge
  the scheduler on it forever). A cost that is not a finite number, such as
  `1.0/0.0`, counts as a normal turn and logs a warning (step 1-3, R135).
- `get_turn_number()` → how many turns players have completed so
  far this level. Engine-tracked (not a script global), so unlike the old
  "turn" global this has no same-pass deferred-write lag to guard against.
- `get_speed(id)` / `set_speed(id, n)` — an actor's `Actor::speed`. Live
  under `TurnModel::Energy` (Step 7.5-7, docs/bristlebit-master-plan.md §5.6)
  — see `TurnModel` below — and a real, honestly-functioning read/write
  regardless of model, so switching a project's `TurnModel` needs no
  scripting-API change on either side.
- `make_actor(id, speed)` (Step 9.5-3) — makes `id` an AI actor that takes
  turns: its script's `on_turn` runs whenever the scheduler reaches it,
  starting at once. Before this only a level tile could be an actor, so a
  script-generated level couldn't have monsters that act. Deferred; does
  nothing to an entity that's already an actor (use `set_speed`) or doesn't
  exist. Spawn, `set_script`, then `make_actor`: the first turn may come
  before the script attaches (`set_script` lands a step later) and does
  nothing, which is harmless.
- **`ai_turns_per_step`** (project setting, `project.ron` / File > Project
  Settings, Step 9.5-3) — how many turns one simulation step may resolve
  while the next actor due is AI. The scheduler hands out one turn at a
  time, and by default (1, every project before this step) one per step,
  so a level with forty monsters answers each player move one monster per
  step, about two-thirds of a second. A higher number (the roguelike uses
  256; a new turn-based project starts there) resolves them all in the
  player's own step; it always stops when the player is due, the level
  changes or a scene pauses. Each extra turn gets a fresh snapshot, so
  every monster sees the moves the ones before it made.

**Two players (Step 9.6-1).** An object is a player when a player drives it:
choose who in the Inspector, beside **played by** (step 1-19). In scripts the
first is **player 0**. A second player drives an actor of its own, usually a
"commander" that moves a whole side:
- `set_controller(id, "player", n)` — player `n` (0 to 7) drives
  actor `id`: its `on_input` runs whenever it's due. Today everyone shares one keyboard and mouse (hotseat). A player
  number means the same on every computer, and a script cannot ask where a
  player sits, because the answer would not (step 1-7).
  `set_controller(id, "ai")` hands it back to the computer.
  `set_controller(id, kind)` means player 0 for `"player"`. Deferred,
  carried out in the order of the calls, `make_actor` first, so
  `make_actor(b, 100); set_controller(b, "player", 1);` in one pass works.
  An entity that isn't an actor is left alone; an unknown kind or a slot
  out of range is a warning.
- `get_controller(id)` → `"player"`, `"ai"` or `""` (not an actor). `get_player_slot(id)` → the player number, or -1.
- **Turn order.** At an equal turn time, player 0 goes before player 1,
  and every player before the computer. Under `Alternating`, two
  commanders take turns: a command that doesn't call `act()` keeps the
  turn (move one unit, then another), and the command that ends the turn
  calls it.
- `hold_turn()`, inside `on_turn` — this turn isn't over: the same actor
  goes again next step, and no other actor in between. A player's
  turn already lasts until it calls `act()`; this gives a computer actor
  the same, so a computer commander can move one unit per step (animated)
  instead of its whole army in one frame. `act()` wins if both are called.

See `bristlebit/tests/two_players.rs`, and `player_slots.rs` for a match on two
computers.

**`TurnModel` (Step 7.5-7): what `act`'s cost defaults to when a script
doesn't call it at all.** A project selects one via `ProjectData::turn_model`
(`project.ron`); it never needs a scripting-API call of its own — a script
only ever sees its effect through `act`'s own fallback and, for
`ActionCost`, through `submit`'s 4-argument overload above.
- `Alternating` (the default, and the only model that ever shipped before
  this step) — every turn costs `ALTERNATING_COST` (100) regardless of
  `Actor::speed` or the command acted on. Every pre-7.5-7 project keeps
  this exact behavior unless it opts into one of the other two.
- `Energy` — cost scales inversely with `Actor::speed`:
  `ALTERNATING_COST * 100 / speed`. A speed-200 actor's turn costs half a
  speed-100 actor's, so it comes back up to act again twice as often — the
  classic "the faster creature acts more often" order a Pokemon-style
  battle needs. No script-side bookkeeping required: an actor that never
  calls `act` at all (every `demos/roguelike/scripts/enemy.rhai` enemy
  today) already gets this for free the moment a project selects `Energy`.
- `ActionCost` — cost comes from the currently-resolving actor's own
  `Command.cost`, set via `submit`'s 4-argument overload, if it queued one
  this round; `ALTERNATING_COST` otherwise. Lets the ACTION an actor
  chooses (a heavy attack costing more than a quick jab) drive turn order
  instead of a fixed per-actor speed.
- `get_stat(id, key)` (Step 7.5-4, docs/bristlebit-master-plan.md §5.6) — a
  numeric value authored on this object via `ObjectRecord.actor.stats`
  (a `BTreeMap<String, f64>`, e.g. `"hp"`/`"atk"`/`"awareness_range"`). `0.0`
  for a missing key or a non-actor entity, same neutral-default convention
  every other `get_*` uses (R32, 7.5-1) — there's no separate "does this key
  exist" query, same as `get_global`/`get_var`. What lets `enemy.rhai` be
  one shared script for both the roguelike's rat and boss instead of one
  script per role.
- `get_tint_aware(id)` / `get_tint_asleep(id)` (Step 7.5-4) — the color name
  string this actor's sprite should wear once aware of the player, and
  while it's still asleep, authored via `ObjectRecord.actor.tint_aware`/
  `tint_asleep`. Kept as their own fields, not `stats` entries, since
  `stats` is numeric-only and a color isn't. `"Reset"` for a non-actor
  entity.

This whole boundary is what makes a recorded/transmitted command stream
(the eventual replay test, Step 5h; lockstep netcode, Phase 9b) fully
determine what happens next without real key events at replay time. See
`demos/roguelike/scripts/player.rhai` for the full pattern, including how it
handles an action `on_turn` doesn't recognize for the player's current
state (falls through to "no turn consumed", same as no command at all).

### Turn animation

`animate_move(id,to_x,to_y,duration)` · `animate_flash(id,color,duration)` ·
`animate_shake(id,duration)` · `is_animating(id)`

Grid/game state has already resolved by the time you call any of these —
call `set_position`/whatever the real consequence is exactly as before,
then queue one of these to say what to *show* meanwhile. `duration` is in
**seconds**, unrelated to a turn's cost — a 100-cost turn might animate for
0.1s or 1.0s with identical game consequences.

**In a turn-based game, an actor's own turn waits until its own animation has
finished playing.** Without that, an animation is only decoration while the
game races ahead of it. What waits, since step 1-6:

- **Only that actor's turn** (and `on_input`, if it is the player's). Timers,
  `on_update`, menus and everyone else's turns go on. Before, every script and
  timer stopped whenever the actor next in line was still animating.
- **A key tapped meanwhile is not lost.** The next `on_input` sees it.
- **The wait is counted in steps**, rounded up: 0.06 s is 4 of them. It is the
  same on every computer and at every frame rate, and it is saved with the
  game (R148).

**In a real-time game nothing waits.** A player that flashes red goes on
moving. Before step 1-6, all scripts stopped until the flash was over.

`demos/tactics/scripts/game.rhai` slides its units this way. A player's own
move is often better left without an animation, so that it feels instant.

**`animate_move` takes the same numbers as `set_position`**, so for an entity
attached to another with `set_parent` they are measured from its parent, and
the slide follows the parent about (step 1-6, R169). They used to be drawn as
a place on the map.

`is_animating(id)` answers for any entity, in every pass, as things stood when
the pass began.

Gamepad: `gp_is_held(pad,btn)` · `gp_just_pressed(pad,btn)` · `gp_axis(pad,axis)`

Mouse: `get_mouse_x()` · `get_mouse_y()` (cells) · `get_mouse_world_x()` · `get_mouse_world_y()` · `mouse_left_pressed()` · `mouse_right_pressed()` · `mouse_left_held()` · `mouse_right_held()`

`get_mouse_x/y` are the text cell of the view under the mouse, for menus and
other HUD drawings. `get_mouse_world_x/y` are the exact point in the world under
it, wherever the camera is (since step 1-8; use `.floor()` for the cell). They
work wherever keys do (see "Whose keys" above).

### Camera
`get_camera_x()` · `get_camera_y()` · `set_camera(x,y)` · `shake_camera(intensity,duration)` · `set_camera_target(id)` · `set_camera_target(x,y)` · `clear_camera_target()` · `set_camera_zoom(z)` · `get_camera_zoom()` → float · `set_camera_bounds(x,y,w,h)` · `clear_camera_bounds()` · `set_camera_speed(s)`

Step 9-2 (docs/bristlebit-master-plan.md §5.8) made the camera scriptable,
which is what cutscenes need:

- `set_camera_target(id)` follows an entity (back to the default follow if
  it's despawned); `set_camera_target(x, y)` centres on a world point;
  `clear_camera_target()` returns to following the level's camera-follow
  actor. `set_camera(x, y)` is the same as `set_camera_target(x, y)` — it
  used to pin the camera with no way back.
- **Two cameras** (step 1-8). The game has one, which every computer in a match
  agrees on. A level script's `on_input` is different: its camera calls move only
  that player's own screen, and only for as long as it goes on making them, every
  step. Then the screen goes back to the game's camera. Use it for a view that
  follows a player's cursor, or for looking around while a key is held. While
  the game is paused, or the player's own move is being shown, the view stays as
  it was.
- `get_camera_x/y` are the top-left corner of the game's camera, exactly, on
  its way to the target. It moves once a step, so it is the same on every
  computer, and it is part of a save. It may lie between two cells.
- `set_camera_zoom(z)`: screen cells per world unit, clamped to 0.25–8
  (glyphs and sprites scale with it). `get_camera_zoom()` reads the last
  zoom a script set, as of the start of the pass.
- `set_camera_bounds(x, y, w, h)` keeps the view inside that world rect
  instead of the level's; `clear_camera_bounds()` goes back to the level.
  When the bounds are smaller than the view, the view's top-left edge sits
  on the bounds' top-left corner (as a small level always has).
- `set_camera_speed(s)` sets how quickly the camera catches up with its
  target, per second (default 5); `0` jumps straight there.
- **View size** (step 1-8): a project's `project.ron` says how much of the game
  a player sees, as `view: (w, h)` in pixels. It is drawn as big as
  the window has room for, and what is left over at two sides has the background
  colour. With `scaling: WholeNumbers` it is only ever a whole number of times
  bigger (step 1-21). A bigger window shows a bigger picture and never more of
  the world, and a small one never less.
  `get_viewport_width/height` give the view in whole text cells of 8 by 16
  pixels, and never depend on the window: 80 and 22 for the 640 by 360 of new
  projects. That leaves half a row at the bottom, so give a panel that should
  reach the bottom edge one row extra. A project without the setting has 640 by
  384 pixels, which is 80 by 24.
- **World cell size** (Step 9-5): a project's `project.ron` can set
  `world_cell: (w, h)` in pixels — `(16, 16)` for square pixel art. One
  world unit (one level cell) is then that big on screen at zoom 1, so
  square sprites draw square. The default is the glyph cell, `(8, 16)`.
  Only the world stretches: `draw_hud`, menus, dialogue, `get_mouse_x/y`
  and `get_viewport_width/height` stay on the 8×16 glyph grid, so a
  16×16 project's HUD still has 80 columns while the camera shows 40
  world columns.
- The target, zoom, bounds and speed are saved with the game (since step
  1-5), and so is the place the camera had got to (since step 1-8). A script
  that still sets them again in `on_load` does no harm. NaN and other nonsense
  values are ignored (a negative bounds size, a negative entity id).

### State
- Globals (per level): `set_global(key, value)` · `get_global(key)` · `has_global(key)` · `remove_global(key)` · `add_global(key, delta)` → new value
- Persistent (across levels): `set_persistent(key, value)` · `get_persistent(key)` · `has_persistent(key)` · `clear_persistent(key)` · `clear_all_persistent()` · `add_persistent(key, delta)` → new value
- Per-entity (`Vars`, cleared on despawn): `set_var(id,key,value)` · `get_var(id,key)` · `has_var(id,key)` · `remove_var(id,key)` · `add_var(id,key,delta)` → new value

> **Defect D2 (fixed in Phase 1):** `set_persistent` inside `on_start` used
> to be silently discarded — `PlayState::on_start` ran `on_start` scripts
> against a fresh, throwaway `HashMap` instead of the engine's real
> persistent store. Fixed by threading the real store through
> `GameState::on_start`'s signature instead; see `tests/persistent_on_start.rs`
> for the regression test.

> **`add_global`/`add_persistent` (Step 7.5-2, docs/bristlebit-master-plan.md
> §5.6):** read the CURRENT value — this pass's own already-queued write if
> there is one, falling back to the resolved store, falling back to `0` if
> the key has never been set — add `delta`, queue the result, and return
> the new value. This is what makes calling either more than once for the
> same key in the SAME script pass safe: each call sees the previous call's
> write, so N calls this pass land as N additions. A hand-rolled
> `set_global(k, get_global(k) + d)` can't do that — `get_global` never
> observes a `set_global` from earlier in the same pass — which is why
> every script that needed to add to a running total used to either tally
> duplicate writes itself before one `set_*` call, or guard every read
> against an uninitialized key with a local `or_zero()`-style helper.
> `delta` accepts both an int and a float literal (same uniform-typing
> convention Step 7.5-1 gave every coordinate/size argument); the return
> value and the stored value are always a float, even when `delta` was an
> int — a script displaying the result should cast with `.to_int()` if it
> wants to avoid Rhai's string concatenation rendering a whole-number float
> with a trailing `.0`.

> **`set_var`/`get_var`/`has_var`/`remove_var`/`add_var` (Step 7.5-3,
> docs/bristlebit-master-plan.md §5.6):** real per-entity state, backed by a
> `Vars` component (`components/vars.rs`) rather than a level-scoped
> global. `World::despawn` clears an entity's entire `Vars` automatically —
> no `remove_var` bookkeeping needed on death, unlike the `"hp_" + id`/
> `"ehp_" + id` global-key-concatenation convention this replaces (still
> readable in git history; every shipped script has migrated off it).
> Same same-pass-write-invisible rule as `get_global`/`set_global` (see
> `docs/bristlebit-scripting-api.md` §2's note above), and `add_var` gives it
> the same atomic-accumulate guarantee `add_global`/`add_persistent` have.

### Save data (Step 9.5-5)
`save_data(path, value)` · `load_data(path)` → value or `()`

Keeps one script value (a number, a string, a map) in its own small RON
file, for what has to outlive a run: a best score, an option.
`save_game` stores a whole game, which is the wrong tool for that.

- **Paths** work as `save_game`'s do (see "Where saves go", under Flow). The
  demos use `.sav` names, which the repository and exports leave out.
- **`save_data`** writes after the pass, alongside `save_game`.
- **`load_data`** reads at once, from the project's files. A
  missing or unreadable file reads as `()`: test it with
  `type_of(v) == "()"`.
- **Not replay-safe:** a loaded value is whatever is on this machine's
  disk. Keep it for things a replay needn't reproduce.

See `demos/shooter/scripts/player.rhai`.

### Timers
`start_timer(name,seconds)` · `timer_done(name)` → bool, true once · `cancel_timer(name)`

`timer_done` is true for the first call after the time is up, and false for every one
after that until the timer is started again. That holds within one function too: keep
the answer in a `let` if you need it twice.

Per-entity, so names never collide. A despawned entity's timers go with it.

Timers count game time, and since step 1-6 that is the same as real time on
every screen: a step is always 1/60 of a second and 60 of them run a second, in
turn-based games too. Before, turn-based games ran one step for every drawn
frame, so a 5-second timer took 2 seconds at 144 Hz (R125). All timers move on
at the start of a step, before any script runs. While a scene pauses the world
the level's timers stop. The timers of the pausing scene, and of any scene on top
of it, go on (step 1-10, R181).

**Saved with the game** since step 1-5: a timer with two seconds left still
has two seconds left after a load. They used to be lost.

> **`timer_done` really is "true once, then consumes itself"** (Step 7.5-8,
> docs/bristlebit-master-plan.md §5.6, D22 fix). Storage is a real
> `TimerState { Running(f32), Fired, Cancelled, Consumed }` enum now, not a
> single float doing quadruple duty by sign and magnitude — the old bug was
> that a cancelled timer and a just-fired-and-consumed one both collapsed to
> the same stored sentinel (`-1.0`), which was itself still inside the range
> `timer_done`'s own guard treated as "done," so the check after either
> event reported `true` again and kept doing so until enough real steps
> decayed it out of range (roughly 8 minutes at 60 steps/second). Each state
> now means exactly one thing: `timer_done` reads `true` only for `Fired`,
> transitions it to `Consumed` in the same call (R251: until step 1-20 only after the
> pass, so a second call in one function was true as well), and `cancel_timer` moves a
> timer straight to `Cancelled` — a stable dead end `timer_done` always
> reads as `false`, distinct from `Consumed`.

### Randomness
`random_int(min,max)` → whole number, both ends included · `random_float()` → from 0.0 up to, and never, 1.0 · `random_bool(chance)` → bool, `1` is always true · `random_choice(array)` → one of them, or `()` for an empty list

> **Defect D3, fixed in Phase 1** (docs/bristlebit-refactor-plan.md §3): used to
> seed from system entropy on every run, so nothing was reproducible. Now
> seeded once from the level's own stored `seed` field — the same seed
> reused for the level's whole lifetime, so a replay with identical inputs
> reproduces identical `random_*` results. **7A-1** (docs/bristlebit-master-plan.md
> §5.1) additionally guards `random_int`'s argument order (a reversed
> `min`/`max` used to panic) and `random_bool`'s chance against non-finite
> input (a `NaN` used to panic).

`set_random_seed(seed)` (Step 9.5-3) restarts the stream from `seed`, at
once. It isn't a deferred write: every later `random_*` call, this pass and
after, follows from it. A generated level can then be a function of its own
inputs. The roguelike seeds each floor from the run's seed and the depth,
so floor 10 of a run is the same floor 10 however the run got there.

A save keeps the stream's place (step 1-5), so loading a game cannot be used
to roll the dice again. It used to restart from the level's seed.

### HUD
`draw_hud(x,y,text,fg,bg)` · `draw_box(x,y,w,h,fg,bg)` · `fill_rect(x,y,w,h,ch,fg,bg)` · `draw_panel(x,y,w,h,title,fg,bg)` · `draw_menu(x,y,w,options,selected,fg,bg,sel_fg,sel_bg)` · `clear_hud()`

Screen space, in cells. Cleared at the start of each step, before
`on_input`, so anything drawn in `on_input`, `on_update`, `on_turn` or
`on_collide` shows. `clear_hud()` removes everything drawn so far that step,
by any of the level's scripts; what is drawn after it stays. In a scene's
script it clears the scenes' HUD and leaves the level's alone.

The font has ASCII, accented Latin letters, Greek, Hiragana, lines and
corners (`─ │ ┌ ╬`) and blocks (`█ ▀ ░`). Any other character draws as a
hollow box. Tiles and `draw_world` use the same font; menus and dialogue
boxes use their own (step 1-3, R130).

Positions and sizes may be
anything, below zero included: whatever falls off the screen is cut, and a
box with no width or height draws nothing. A `"Reset"` background is black here, and not
see-through as in `draw_world`.

### Menus and dialogue
`menu_open(items)` → id · `menu_open(items, opts)` → id · `menu_selection(id)` → int · `menu_closed(id)` → bool · `menu_close(id)` · `draw_dialogue(text, speaker)` → id · `draw_dialogue(text, speaker, player)` → id · `dialogue_advance()` · `dialogue_open()` → bool · `dialogue_open(player)` → bool · `dialogue_done(id)` → bool · `close_dialogue()` · `wrap_text(text, width)` → array of lines

Step 9-3 (docs/bristlebit-master-plan.md §5.8). Unlike `draw_menu` (which
only draws a list), these are **engine-owned widgets**: open one once, and
the engine handles the keyboard and draws it — in the bundled Cascadia
Mono font on the pixel path, above every HUD — until it closes.

- `menu_open(items, opts)`: `opts` may hold `title`, `x`/`y` (cells;
  default centred, always kept on screen), `width` (cells; default fits the
  longest line), `cancelable` (default `true`), `selected` (starting row),
  `player` (whose menu it is; see below).
  Up/Down or W/S move the highlight (wrapping), Enter or Space confirms,
  Escape cancels when allowed, and then does not also open the pause menu.
  With a dialogue box or a menu that can't be cancelled, Escape pauses as
  usual. Only the newest open menu takes the keys.
- **Every menu and dialogue box is one player's** (step 1-7). Only that
  player's keys move it, and only their screen shows it. Players who share a
  keyboard share its keys: they go to the newest box any of them has open.
  A widget opened by a player's own actor is that player's. Opened by anything
  else, such as a shopkeeper or a scene, it is player 0's, unless the script
  says otherwise: `menu_open(items, #{ player: 1 })`,
  `draw_dialogue(text, speaker, 1)`. Each player has one dialogue box at a time.
- `menu_selection(id)`: the highlighted row while open, the chosen row once
  confirmed, `-1` once cancelled (or for an unknown id). `menu_closed(id)`
  turns true when it's confirmed or cancelled. A closed menu stays
  readable until `menu_close(id)` forgets it (the 32 newest are kept).
- `draw_dialogue(text, speaker)` shows `text` in a box along the bottom,
  with `speaker` (may be `""`) above it. The text is word-wrapped to the
  screen and shown three lines per page; Enter or Space turns the page and
  closes the box after the last. Call it **once** when the conversation
  starts — calling it again with the same text and speaker while it's
  showing does nothing (returns the same id), but after it closes the
  same call opens it again. `dialogue_done(id)` is true once that dialogue
  was read through, closed or replaced; `dialogue_advance()` turns the page
  from a script; `close_dialogue()` closes the box. `dialogue_open()` is true while
  anyone has a box open, and `dialogue_open(player)` asks about one player.
  In `on_input` all of these are about its own player only.
- While a dialogue box is open it has the keyboard, then the newest menu.
  The keys a widget uses are removed from what every script sees that
  step, so a player doesn't walk while a menu is open.
- Widgets opened by a scene's script close when that scene is popped.
  Open widgets are saved with the game.
- `wrap_text(text, width)` is the same word-wrap the dialogue box uses:
  breaks at spaces, honours newlines, and splits a word longer than a line.

### Effects and audio
`emit_particles(x,y,glyph,fg)` · `play_sound(path)` · `play_sound_at(path,x,y)` (volume falls off to 20 units, stereo pans left/right with the camera's horizontal offset) · `play_music(path)` (a no-op if `path` is already the current track — see the note below) · `stop_music()`

> **Step 7.5-11** (docs/bristlebit-master-plan.md §5.6, R30): the audio device
> stream now survives level transitions (it used to live on the per-level
> play state, so every transition reopened it and killed any playing
> music). `play_music` calling itself a no-op when `path` matches the
> already-playing track is what that survival actually buys a script: an
> `on_start` that unconditionally calls `ctx.play_music("theme.ogg")` on
> every level — the natural way to author "make sure this track is
> playing" — now keeps the SAME track running seamlessly across a
> transition into another level that wants the same music, instead of
> restarting it from the beginning every time. Call `stop_music()` first if
> a script genuinely needs to restart the current track from the top.
> Sound/music files are also decoded once and cached by path now, not
> re-read from disk on every `play_sound`/`play_music` call.

### Scenes
`push_scene(name)` · `push_scene(name, opts)` · `pop_scene()` · `current_scene()` → string · `scene_count()` → int · `scene_data()` → any · `quit_game()` · `return_to_editor()` · `is_editor_preview()` → bool

Step 9-1 (docs/bristlebit-master-plan.md §5.8). A **scene** is a named state
layered over the level — a pause menu, a battle, a dialogue — with its own
script and its own hidden entity (the `id` its functions receive, so
`set_var`/`start_timer` work on it like on any entity).

- `push_scene(name)` runs `scenes/<name>.rhai` (found like an exit path:
  beside the level first, then from the working directory). `opts` is a map:
  `script` (a different path), `pauses_world` (default `true`), and `data`
  (anything; the scene reads it back with `scene_data()`). Like every write,
  the push lands at the end of the pass; the scene's `on_start(id, ctx)`
  runs on the next step. An unknown scene logs a warning and pushes nothing.
- While a scene with `pauses_world: true` is on the stack, the level's
  `on_input`/`on_update`/`on_turn`/`on_collide`, physics, collisions and
  clip animators all stop. The level's last HUD stays on screen; the
  scene's HUD draws above it.
- Each step: a newly pushed scene gets `on_start`; the **top** scene gets
  `on_input(id, ctx)` — but not on the step it was pushed, so the key that
  opened a scene never also acts inside it; then `on_update(id, ctx)` runs
  for every scene from the topmost pausing one upward. A scene with
  `pauses_world: false` (a HUD overlay, say) runs alongside the level.
- `pop_scene()` removes the top scene and its entity (there is no
  `on_exit`; clean up before popping). `current_scene()` is the top
  scene's name, `""` when only the level runs.
- `quit_game()` closes the game. In an editor preview (F5) the game is only
  the preview, so it goes back to the editor. `return_to_editor()` goes
  back to the editor, and does nothing outside a preview — check `is_editor_preview()`.
- **Timing:** a pushed scene gets `on_start` the next step, and its first
  `on_update` the step after that — so `on_update` always sees what
  `on_start` set (R110). A scene whose script fails is closed, with an
  error in the log, rather than left on top of a frozen game (R111); its
  HUD goes with it (R112).
- **The Esc pause menu is a scene.** Esc with no scene open, and no menu
  for it to cancel, pushes
  `"pause"`: the project's own `scenes/pause.rhai` if it has one, otherwise
  the engine's built-in menu (Resume / Back to Editor / Quit Game). A save
  made with a scene open restores it on load.

### Flow
`load_level(path)` · `load_level(path, spawn)` · `save_game(path)` · `load_game(path)` · `log(msg)` · `get_delta()` · `get_elapsed()` · `get_spawn_point(name)` → `[x,y]` or `[]` · `get_viewport_width()` · `get_viewport_height()` · `api_version()` → int, this API's breaking-change generation (see §6)

`load_level`, `load_game` and `quit_game` also work in `on_start` and
`on_load`: the level's first step carries them out (step 1-3, R136). A level
whose `on_start` always loads itself restarts for ever.

**What a save holds** (step 1-5). Everything that decides how the game goes
on: entities with their components and `set_var` values, tiles, fog of war,
globals, persistent values, clips, timers, the random stream, the clock, the
turn order, commands waiting to be carried out, scenes, menus, dialogue, the
camera and node graphs. A loaded game goes on exactly as if it had
never been saved. Not saved, on purpose:

- Keys tapped while a turn waits for an animation.
- What only this screen sees: `set_local` values, HUD drawings, sounds and
  music, particles, screen shake, the picture of an animation being played. How
  long a turn still has to wait for one is saved.
- Script files. They are read again, so a corrected script reaches games that
  are already saved. A node graph is kept in the save, so a corrected graph
  does not. A script stopped by an error stays stopped after a load, unless
  its text has changed.

**When it is written:** at the very end of the step, whichever function called
`save_game` (step 1-6, R128). By then the turn is paid for, things have moved
and `on_collide` has run, so the save also holds what other scripts did later in
the same step. `load_game` comes after it: saving and loading one file in the
same step loads the new save.

**Where saves go** (step 1-9, R187). A name such as `"game.sav"` is a file in
the project's folder: the one with `project.ron`, also for a level kept in
`levels/`. A full path is used as it is. The same holds for `save_data`. Saves
used to go in the folder the program was started from. `load_game` and
`load_data` still look there when the project's folder has no such file.

Saves have a version number. Older saves open, with what they did not hold
starting afresh. `load_game` of a save made by a newer version of the engine
logs an error, and the game that is running carries on.

Values come back exactly as they were. A save can hold numbers, text, `true` and
`false`, `()`, and arrays and maps of those, up to 48 deep. Anything else, such as
a blob, a function pointer, a range or `ctx`, is refused by `set_global`,
`set_persistent`, `set_var`, `save_data` and a scene's `data`: nothing is stored,
and a warning says so once (step 1-10, R179). `set_local` takes anything.

**Spawn points and level transitions** (Step 9-4). A level's spawn points
are the names placed with Shift+P in the editor. `"player"` is the place
where player 1's object stands in the level, unless a spawn has that name.
`get_spawn_point(name)` reads any of them, `"player"` included. In a level
without a player object `"player"` is `[]`.

- `load_level(path, spawn)` enters the next level at its spawn point
  `spawn`: player 1's object is put there, and otherwise starts where it
  stands. Walking out of the inn puts the player at the inn's door on the
  town map. If player 1 drives several objects, it is the one tagged
  `"player"`, or else the first. In a level without one, nobody is moved.
- An exit's target can do the same: `town.level#inn_door`.
- A name the level doesn't have logs a warning, and the player starts where it stands.

Structured state needs no new type: `set_persistent` (and
`set_global`) accept nested maps and arrays — a party roster as an array
of maps, an inventory as a map of counts — and they survive save files and
level changes intact.

> `trigger_turn()` was removed in Step 5f (docs/bristlebit-phase5-plan.md) —
> see "The command boundary" above for `ctx.act`, its replacement.

---

## 4. Examples

```rhai
// Chase the player, but only when there's line of sight.
fn on_update(id, ctx) {
    let player = ctx.find_by_tag("player");
    if !ctx.entity_exists(player) { return; }

    let hit = ctx.raycast(ctx.get_x(id), ctx.get_y(id),
                          ctx.get_x(player), ctx.get_y(player), []);

    if hit.is_empty() {
        // A direction vector via get_distance, not an angle via
        // get_angle_to + .cos()/.sin() — Rhai's own cos()/sin() call into
        // the HOST's libm and are not covered by the engine's determinism
        // guarantee, even though get_angle_to itself now is (see the
        // "Spatial queries" note above). Dividing by get_distance (sqrt
        // only, IEEE-754-exact) gets the same normalized direction and
        // stays deterministic end to end.
        let dist = ctx.get_distance(id, player);
        let dx = (ctx.get_x(player) - ctx.get_x(id)) / dist;
        let dy = (ctx.get_y(player) - ctx.get_y(id)) / dist;
        ctx.set_velocity(id, dx * 4.0, dy * 4.0);
        ctx.set_tint(id, "Red", "Reset");
    } else {
        let path = ctx.get_path(ctx.get_x(id), ctx.get_y(id),
                                ctx.get_x(player), ctx.get_y(player), ["solid"]);
        if path.len() > 0 {
            let step = path[0];
            ctx.set_velocity(id, (step[0] - ctx.get_x(id)) * 4.0,
                                 (step[1] - ctx.get_y(id)) * 4.0);
        }
        ctx.set_tint(id, "Yellow", "Reset");
    }
}
```

```rhai
// Fire on a cooldown.
fn on_update(id, ctx) {
    if ctx.is_held("space") && ctx.timer_done("cooldown") {
        let b = ctx.spawn_entity("*", ctx.get_x(id), ctx.get_y(id) - 1.0, "bullet");
        ctx.set_velocity(b, 0.0, -12.0);
        ctx.start_timer("cooldown", 0.25);
        ctx.play_sound_at("assets/shoot.ogg", ctx.get_x(id), ctx.get_y(id));
    }
}
```

---

## 5. Conventions

**Naming.** `get_*` reads, `set_*` writes (deferred), `is_*`/`has_*` return bool, `find_*` returns an id or -1, array returns are `[]` on failure.

**Failure is quiet.** Setters on missing entities do nothing; getters return zero values. A script error stops that script for the object it happened to, and never the game. Other objects with the same script go on (step 1-10, R137; before, one error stopped it for all of them). What the script asked for before the error still happens. The one exception is a script that runs for too long, such as an endless loop: it stops for every object that uses it, because letting each of them try would freeze the game. A stopped script runs again when its text changes, or a file it imports does, or `set_script` gives the object a script. The same mistake is logged once.

**No clocks.** `timestamp()` and `sleep()`, which Rhai has by itself, are errors here (R180). Use `get_elapsed()` and timers. Changed script files are picked up while a game runs from the editor or from a level file, not in an exported game (step 1-9).

**Sentinels.** `-1` means "no entity". Never `0` — that's the reserved null id.

**Numeric parameters.** Every number may be written `1` or `1.0`, also mixed in one
call. See "What to know first" at the top.

**Limits.** An expression may nest 64 deep (32 inside a function) and
calls may go 64 levels deep, the same in debug and release builds (R116,
Step 9-8: a debug build used to keep Rhai's lower debug defaults, 32/16/8,
so the RPG demo's battle script compiled in a release build and failed
"too complex" in a debug one).

**Rhai reminders.** A function can't see the script's top-level `let`s
and `const`s; write a tuning value as a tiny function instead
(`fn step_time() { 0.14 }`). A few ordinary-looking words are reserved by
Rhai (`go` is one) and can't name a function.

---

## 6. What the refactor changes

| Phase | Change | Breaking? |
|---|---|---|
| 1 | `just_pressed` becomes buffered-until-consumed: exactly once per press, never dropped | Behaviour only — fixes both duplicates and drops |
| 1 | RNG becomes deterministic and world-seeded | No (behaviour only) |
| 1 | `set_persistent` works in `on_start` | No (fixes a silent failure) |
| 1 | `spawn_entity` gains colour, layer, collider parameters | Additive |
| 2 | Camera gains zoom (`Camera.zoom` — no scripted control yet) | No |
| 3 | `set_color` → `set_tint`; colour names → explicit values | Yes |
| 3 | `set_z_order` → `set_layer_order` | Yes |
| 3 | `set_animation(chars)` → clip references by name; sheet clips added | Yes |
| 3 | `set_texture(path)` → texture handles | Yes |
| 4 | Player movement, score, HUD move from `play.rs` into scripts | Additive |
| 4 | Mouse world coords lose the HUD-row fudge (`HUD_TOP_ROWS` → 0, Step 4g) | Yes |
| 5 | Step 5e: `on_input` lifecycle plus `submit`/`command_action`/`command_param`; `is_held`/`just_pressed` no longer replay-safe outside `on_input` | Additive (new functions; existing ones keep working, just lose their replay guarantee outside `on_input`) |
| 5 | Step 5f: `on_turn` lifecycle plus `act`/`get_turn_number`/`get_speed`/`set_speed`; `trigger_turn` removed | Yes (`trigger_turn` removal) |
| 5.5 | `animate_move`/`animate_flash`/`animate_shake`/`is_animating` (the animation queue, Part 3) | Additive — no existing function's behavior changed |
| 6 | Collision layers become a bitmask internally (`docs/bristlebit-phase6-plan.md` Step 7) | **No** — corrected here from an earlier "Yes" this table carried since before Step 7 actually shipped: `get_collider_layer`/`set_collider_layer`/`get_collider_mask`/`set_collider_mask` and every level file, the editor, and node-graph codegen still speak plain layer-name strings, completely unchanged. The `u32` bitmask is a private, internal representation swap behind those same signatures. |
| 6 | `get_angle_to`'s `atan2` replaced with a deterministic rational approximation (`docs/bristlebit-phase6-plan.md` Step 12, §5.2 H2) | No — same signature, same units (radians), numerically different by up to ~0.01 rad (~0.6°) from the old libm-backed value. See §3's "Spatial queries" note below for why a script converting the result back to a direction via Rhai's own `.cos()`/`.sin()` is a *separate*, still-unresolved determinism hazard this fix does not (and structurally cannot) close. |
| 7.5 | Step 7.5-1 (docs/bristlebit-master-plan.md §5.6, R31/R32): every registered function taking a coordinate, size, or layer-order argument now accepts BOTH Rhai int and float literals (was a strict type match — Rhai never coerces between them for a registered native function, so `draw_hud(1, 2, ...)` used to fail "function not found" against an `i64`-typed signature, and `set_position(id, 5, 5)` failed the same way against an `f64`-typed one) | **No** — purely additive: each affected function gained a same-name overload for the other numeric type, the original signature/behavior unchanged. A script's numeric literals within one call must still be consistently one style (all int or all float), not freely mixed. |
| 7.5 | Step 7.5-1: `remove_global`/`clear_persistent` no longer alias `set_global`/`set_persistent(key, ())` — both used to signal "delete" by writing `Dynamic::UNIT` into the same pending-write map as a real value, so a script storing unit legitimately (`set_global("k", ())`) was silently deleted instead | Yes — `set_global("k", ())` now actually stores `()` at key `"k"`, readable back via `get_global`/`has_global`, where it used to delete the key instead. |
| 7.5 | Step 7.5-1: `load_level` is last-wins now (matching `save_game`/`play_music`, which already were) — was first-wins | Yes — a script calling `load_level` more than once in the same pass now loads whichever path it named LAST, not the first. |
| 7.5 | Step 7.5-2 (docs/bristlebit-master-plan.md §5.6): `add_global`/`add_persistent` added, for accumulating a running total without the same-pass read-modify-write hazard every other `set_*` call has | **No** — purely additive: two new functions, nothing existing changed shape or behavior. |
| 7.5 | Step 7.5-3 (docs/bristlebit-master-plan.md §5.6): `set_var`/`get_var`/`has_var`/`remove_var`/`add_var` added — real per-entity state (a new `Vars` component), replacing the `"hp_" + id`-style global-key-concatenation convention | **No** — purely additive: five new functions backed by a new component; every existing function's shape and behavior is unchanged. |
| 7.5 | Step 7.5-4 (docs/bristlebit-master-plan.md §5.6): `get_stat`/`get_tint_aware`/`get_tint_asleep` added — numeric stats and an aware/asleep tint pair authored per actor tile via `TileRecord.actor.stats`/`tint_aware`/`tint_asleep`, letting `demos/roguelike/scripts/enemy.rhai` replace the near-duplicate `enemy_rat.rhai`/`enemy_boss.rhai` | **No** — purely additive: three new functions backed by new `ActorRecord`/`Actor` fields; every existing function's shape and behavior is unchanged. |
| 8 | Step 8-1 (docs/bristlebit-master-plan.md §5.7): static tiles become cells of one `Tilemap` entity; `is_tilemap(id)` and `get_tile_tag(x,y)` added | **No bump** — no signature or return shape changed and `is_solid_at`/`get_path`/`reachable_within` answer identically (pinned by `bristlebit/tests/tilemap_equivalence.rs` against the real floor2). But an *identity* changed: `get_entity_at`/`find_entities_in_rect`/`raycast`/`on_collide`'s `other` now return the tilemap's id where they used to return a wall's, so a script recognising walls by `has_tag(hit, "wall")` needs `is_tilemap(hit)`. Every shipped script that did (`bullet.rhai`, the only one) was updated in the same step. |
| 1-2 | `quit_game()` in an editor preview goes back to the editor instead of closing the program; `load_game` of a save whose level is missing logs an error instead of closing the program; HUD boxes with a negative or huge size are cut at the screen's edge instead of crashing | **No bump** — an exported game behaves as before, and no working script could rely on the crashes. |
| 1-3 | `get_entity_at`, `is_solid_at`, `find_entities_in_rect`, `get_distance`, `get_angle_to`, `raycast`, `get_path` and `reachable_within` use an attached entity's place on the map, not its offset from its parent; `reachable_within` stops at 65,536 cells; a turn cost that is not finite counts as a normal turn; `get_path` from or to a place that is not a cell is empty; `clear_hud()`, HUD drawn in `on_input`, and `load_level`, `load_game`, `quit_game`, shakes, particles and animations in `on_start` and `on_load` used to do nothing and now work; Escape that cancels a menu no longer opens the pause menu | **No bump** — names and inputs are the same, and each old result was a bug. Step 1-10 settles the API and its version. |
| 1-5 | Saves also hold timers, the random stream, the clock, the camera settings, waiting commands and node graphs. `get_elapsed()` and `get_turn_number()` give the real values in `on_load`, and `get_turn_number()` in `on_collide`; all of them gave 0. A script stopped by an error stays stopped after a load unless its text has changed | **No bump** — no call changed, and an older save still opens. A script that starts its timers or sets its camera again in `on_load` still works. |
| 1-6 | Turn-based games run 60 steps a second at every frame rate. `save_game` writes at the end of the step, wherever it is called. An animation holds up only its own actor's turn, and nothing at all in a real-time game. `animate_move` of an attached entity is measured from its parent, like `set_position`. Timers move on at the start of the step, so `on_input` sees one that has just fired. `is_animating` also works in `on_start`, `on_load` and `on_collide`, and `get_elapsed()` in `on_collide` is no longer one step ahead of the other functions | **No bump** — names and inputs are the same, and each old result was a bug. A turn-based game made on a screen faster than 60 Hz now runs slower than it did there. |
| 1-7 | A level script's `on_input` can only submit commands, open its own player's menus and dialogue, and change this screen. Calls that change the game do nothing there and log a warning once. Menus and dialogue belong to a player: `menu_open`'s `player` option, `draw_dialogue(text, speaker, player)`, `dialogue_open(player)`. `get_controller` never gives `"remote"`. A `submit` from another function waits for the next step instead of being lost | **Yes** (API 8) — move the change into `on_turn` or `on_update` and send what it needs with `submit`; see "What `on_input` may do". `is_held` and `just_pressed` still work in `on_update` for a game at one computer. |
| 1-8 | Camera calls in a level script's `on_input` move only that player's screen, and only while they go on. `get_camera_x/y` are exact and are the game's own camera, where they used to be the drawn one, rounded to whole cells. `get_mouse_world_x/y` are exact. `get_viewport_width/height` are the project's view and no longer the window's. Saves hold the camera's place | **Yes** — `API_VERSION` 9. A camera call made once in `on_input`, such as a zoom on a key press, now lasts one step: submit a command and make the call in `on_turn` or `on_update`, or repeat it every step. Put `.floor()` around `get_camera_x()` where a whole cell is needed. |
| 1-9 | `save_game` and `save_data` write in the project's folder, not in the one the program was started from; `load_game` and `load_data` look in both, the project's first. Exported games no longer pick up changes to script files while they run. In an editor preview, `load_level` and `load_game` of the level being edited use what is in the editor, saved or not | **No bump** — names and inputs are the same, exported games already saved in their own folder, and older saves are still found. |
| 1-10 | Calls are carried out in the order they were made (R149). An error stops the script for one object instead of all that use it (R137). `import` shares script files. `set_global`, `set_persistent`, `set_var`, `save_data` and a scene's `data` refuse values a save cannot hold (R179), and `timestamp()` and `sleep()` are errors (R180). A pausing scene's timers run (R181). Keys and the mouse read the same on every computer, wherever they are read (R182) | **Yes** (API 10). If two calls about one thing are in the wrong order, swap them: `make_actor` before `set_controller` and `set_speed`, `set_sprite` or `play_project_clip` before `set_tint`, `tile_set` before `compute_fov`. A script that relied on an error in one object stopping the others has to stop them itself. Older saves open: a script stopped in one stays stopped for all its objects |
| R210 | `set_collider_hits_nothing(id)` and `collider_hits_nothing(id)` | **Raised to 11**, although no old call changed: a script can ask `api_version()` whether the two are there. Levels are now format 10 and saves format 4, and older ones open unchanged. An empty list still means everything in `set_collider_mask`, `raycast` and `get_path`. |
| 9 | Step 9-1 (docs/bristlebit-master-plan.md §5.8): the scene stack — `push_scene`/`pop_scene`/`current_scene`/`scene_count`/`scene_data`/`quit_game`/`return_to_editor`/`is_editor_preview`, and the `on_start`/`on_input`/`on_update` contract for scene scripts. The Esc pause menu became a scene. | **No** — purely additive; a level's own scripts run exactly as before whenever no world-pausing scene is open. |
| 9 | Step 9-2: `set_camera_target`/`clear_camera_target`/`set_camera_zoom`/`get_camera_zoom`/`set_camera_bounds`/`clear_camera_bounds`/`set_camera_speed`; `get_mouse_world_x/y` account for zoom | **No** — additive. `set_camera(x,y)` now behaves as `set_camera_target(x,y)` (same effect, but `clear_camera_target()` can now undo it); at the default zoom of 1 every existing function returns what it did before. |
| 9 | Step 9-3: `menu_open`/`menu_selection`/`menu_closed`/`menu_close`, `draw_dialogue`/`dialogue_advance`/`dialogue_open`/`dialogue_done`/`close_dialogue`, `wrap_text`; R108 — every letter key now reaches `is_held`/`just_pressed` | **No** — additive (`draw_menu` and the cell HUD are unchanged). While a widget is open its keys are withheld from scripts, which no script could rely on before because no widget existed. |
| 9 | Step 9-4: `load_level(path, spawn)`; exit targets `path#spawn`; `get_spawn_point("player")` now returns the player's start | **No** — additive. Level format v7 (`spawns`) is a level-file change, not an API one; older levels are migrated when they load. |
| 9 | Step 9-5: `project.ron`'s `world_cell` — `get_mouse_world_x/y` divide by it | **No** — additive; a project without `world_cell` behaves exactly as before. |
| 9 | Step 9-7: `set_size`, `set_flip`, `set_sprite`, `play_project_clip`/`play_project_clip_once`, `set_y_sort` | **No** — additive. |
| 9.6 | Step 9.6-5: `get_tile_sprite` | **No** — additive. |
| 9.6 | Step 9.6-4: `set_local`, `get_local`, `has_local`, `clear_local`, `get_level_width`, `get_level_height` | **No** — additive. |
| 9.6 | Step 9.6-3: `highlight_cell`, `highlight_cells`, `draw_world` | **No** — additive, presentation only. |
| 9.6 | Step 9.6-2: `move_range`, `move_path`, `compute_fov_from`, `set_fov_terrain` | **No** — additive. A save gains the view's terrain-fog flag (`serde(default)`). |
| 9.6 | Step 9.6-1: `set_controller`, `get_controller`, `get_player_slot`, `hold_turn`; `ActorRecord::player`; local players ordered by player number at equal turn times | **No** — additive. A level or save without the new field reads as before; with one local player the turn order is unchanged. |
| 9.5 | Step 9.5-5: `save_data`, `load_data`; lifecycle functions a script doesn't define are no longer called | **No** — additive; skipping an undefined function changes nothing a script can observe. |
| 9.5 | Step 9.5-3: `make_actor`, `set_random_seed`; the project setting `ai_turns_per_step` | **No** — additive; a project without the setting resolves one actor per step, exactly as before. |
| 9.5 | Step 9.5-2: `compute_fov`, `is_in_fov`, `is_explored`, `fov_reset`, `set_fov_visibility` | **No** — additive; a level that never calls `compute_fov` draws exactly as before. A save gains `World::fov`/`fov_visibility` (`serde(default)`). |
| 9.5 | Step 9.5-1: `tile_def`, `tilemap_resize`, `tile_set`/`tile_set_layer`, `tile_fill`/`tile_fill_layer`, `tile_clear`/`tile_clear_layer`, `tile_clear_rect`/`tile_clear_rect_layer`, `get_tile` | **No** — additive. A save gains `World::tile_defs` (`serde(default)`; older saves load without it). |
| 1-20 | Every function takes `1` and `1.0` alike, also mixed, and says which value is wrong where a whole number is needed (R239). `timer_done` uses itself up in the same call (R251). A tap shorter than a step is held for one step | **No bump** — every call that worked works as before, except that a layer with decimals, such as `1.5`, was cut to a whole one in the tile functions and is an error now. |

**Phase 6 is a zero-API-break phase** — `API_VERSION` stayed `6` through
Step 5f. Phase 7.5-1 is the next break after it; 7.5-2 and 7.5-3 (the two
rows directly above) are both additive and do not bump it further.

`api_version()` was added in Step 3e (deferred from the original Phase 1 plan) —
it currently returns `11`: `1` was the pre-refactor baseline, `2` covers Phase 2's
row above (informational only — nothing script-visible actually changed), `3`
covers Phase 3's breaking renames (`set_color`/`set_z_order`/`set_animation`),
`4` covers Step 4g's `get_mouse_world_y` change, `5` covers Step 5e's command
boundary (`on_input`, `submit`, `command_action`, `command_param`), `6`
covers Step 5f's turn scheduler (`on_turn`, `act`, `get_turn_number`,
`get_speed`, `set_speed`, `trigger_turn` removed), and `7` covers Step 7.5-1's
three rows above it (uniform int/float typing, `set_global`/`set_persistent`
unit storage, `load_level` last-wins) — Step 7.5-2's `add_global`/
`add_persistent` row, Step 7.5-3's `set_var`/`get_var`/`has_var`/
`remove_var`/`add_var` row, and Step 7.5-4's `get_stat`/`get_tint_aware`/
`get_tint_asleep` row all shipped after `7` without needing an `8`/`9`/`10`,
being additive. `8` covers step 1-7's `on_input` rule, `9` covers step 1-8's
camera, `10` covers step 1-10's order of calls, errors and refused values, and `11`
covers R210's two calls for a collider that hits nothing. Bump it at every future "yes" above.

---

## 7. Planned additions

**Phase 3 — sprites and animation**
The clip API (`register_clip`/`play_clip`/`play_clip_once`/`stop_clip`/`set_clip_speed`/`get_frame`/`set_frame`/`clip_finished`) shipped in Step 3c and is documented under §3 "Animation clips" — it's live, not planned. `set_size(id,w,h)` is live as well since Step 9-7. Still outstanding: `set_rotation(id,rad)` · `set_src_rect(id,x,y,w,h)`.

Clips referenced **by name**, never by atlas coordinates — that's what keeps levels intact when art changes.

**Phase 5 — turns and animation events**
`act(cost)` · `get_turn_number()` · `get_speed(id)` · `set_speed(id,n)` shipped in Step 5f and are documented under §3 "The command boundary" — live, not planned. `animate_move(id,x,y,dur)` · `animate_flash(id,color,dur)` · `animate_shake(id,dur)` · `is_animating(id)` shipped in Phase 5.5 Part 3 and are documented under §3 "Turn animation" — also live, not planned. Still outstanding: `end_turn()` · `is_my_turn(id)`.

Costs decide turn order; animation durations are seconds, counted in steps. A "fast-forward animations" setting would shorten the wait without touching balance.

In realtime these are no-ops with sensible defaults, so one script runs under either time model.

---

## 8. Documentation debt

`FullScriptingAPI.txt` on `main` was a plan, not a record, and went stale. Avoid a repeat:

- Every function gets a signature, argument units, return value including the failure case, and a runnable example.
- Undocumented means not shipped.
- **Corrected in Step 4k**: this used to also say "keep `demo/scripts/api_test.rhai` exercising every function" — that file never existed on any branch, `demo/` is archived as of Phase 4 anyway (see `docs/archive/demo/README.md`), and no all-API smoke script exists today. Logged as future harness work instead, not a maintenance debt on a file that was never real: a script that calls every registered function once and asserts nothing errors would be a good addition whenever Phase 5's headless harness work happens, alongside the roguelike's own combat/level-integrity tests (`tests/roguelike_*.rs`, Step 4j).
