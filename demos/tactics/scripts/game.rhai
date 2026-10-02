// scripts/game.rhai — Ember Front's director: the rules, the board, and
// every order carried out.
//
// One script runs the game. The two commanders (scripts/commander.rhai)
// only choose orders and submit them; their `on_turn` checks an order and
// leaves it in the global "order", and this script's `on_update` carries it
// out over the next frames: the unit walks its route a cell at a time, then
// attacks, captures or waits. Every change to the game happens here or in a
// commander's `on_turn` — never in `on_input` — so a match is the same on
// every machine that's given the same orders (Phase 10's whole idea).
//
// THE BOARD. The level is painted in the editor:
//   - layer 0: terrain, by tag (plain, road, bridge, forest, mountain, river,
//     sea) — text characters;
//   - layer 1: buildings, painted with the tileset regions blue_city,
//     neutral_factory, red_hq, ... (or tagged city, factory_blue, ...);
//   - layer 2: the starting armies, painted with the regions blue_infantry,
//     red_tank, ... (or tagged so) — on the first frame this script turns
//     each into a unit entity and clears the tile.
// A painted cell is read by the region it shows (`get_tile_sprite`), so a
// map made with imported regions works with no tags at all; the tags are
// the fallback (and what the shipped palette also sets).
//
// THE STATE (globals): "side" (whose turn), "day", "days" (the day limit, 0
// for none), "funds_blue"/"funds_red",
// "own_X_Y" (who owns the building at X,Y), "cap_X_Y" (capture points left),
// "order"/"busy"/"walk" (the order being carried out), "winner" ("blue",
// "red" or "draw") and "how" (what ended the match). Units are
// entities tagged "unit" with vars side, kind, hp (0-100), moved, capturing.
// The rule tables (UNITS, COSTS, DEF, DMG, BUILD) are globals too, written
// once here, so the commanders read the same numbers.

// ── Rules ────────────────────────────────────────────────────────────────

fn unit_table() {
    #{
        infantry:  #{ name: "Infantry",  cost: 1000, move: 3, mt: "foot",   min: 1, max: 1, sight: 2, cap: true  },
        mech:      #{ name: "Mech",      cost: 3000, move: 2, mt: "boot",   min: 1, max: 1, sight: 2, cap: true  },
        recon:     #{ name: "Recon",     cost: 4000, move: 8, mt: "wheels", min: 1, max: 1, sight: 5, cap: false },
        tank:      #{ name: "Tank",      cost: 7000, move: 6, mt: "treads", min: 1, max: 1, sight: 3, cap: false },
        artillery: #{ name: "Artillery", cost: 6000, move: 5, mt: "treads", min: 2, max: 3, sight: 1, cap: false },
        antiair:   #{ name: "Anti-Air",  cost: 8000, move: 6, mt: "treads", min: 1, max: 1, sight: 2, cap: false },
    }
}

/// Movement cost of each terrain for foot, boot, wheels, treads (0: can't).
fn move_costs() {
    let t = #{
        plain:    [1, 1, 2, 1],
        road:     [1, 1, 1, 1],
        bridge:   [1, 1, 1, 1],
        forest:   [1, 1, 3, 2],
        mountain: [2, 1, 0, 0],
        river:    [2, 1, 0, 0],
        sea:      [0, 0, 0, 0],
        city:     [1, 1, 1, 1],
        factory:  [1, 1, 1, 1],
        hq:       [1, 1, 1, 1],
    };
    let types = ["foot", "boot", "wheels", "treads"];
    let out = #{};
    for i in 0..4 {
        let m = #{};
        for k in t.keys() {
            let c = t[k][i];
            m[k] = c;
            // An owned building has its owner in its tag; same cost.
            if k == "city" || k == "factory" || k == "hq" {
                m[k + "_blue"] = c;
                m[k + "_red"] = c;
            }
        }
        out[types[i]] = m;
    }
    out
}

/// Defence stars of each terrain.
fn defence() {
    #{ plain: 1, road: 0, bridge: 0, forest: 2, mountain: 4, river: 0, sea: 0, city: 3, factory: 3, hq: 4 }
}

/// Base damage (percent of a full-health defender), attacker by defender.
fn damage_chart() {
    #{
        infantry:  #{ infantry: 55, mech: 45, recon: 12, tank: 5,  artillery: 15, antiair: 5  },
        mech:      #{ infantry: 65, mech: 55, recon: 85, tank: 55, artillery: 70, antiair: 65 },
        recon:     #{ infantry: 70, mech: 65, recon: 35, tank: 6,  artillery: 45, antiair: 4  },
        tank:      #{ infantry: 75, mech: 70, recon: 85, tank: 55, artillery: 70, antiair: 65 },
        artillery: #{ infantry: 90, mech: 85, recon: 80, tank: 70, artillery: 75, antiair: 75 },
        antiair:   #{ infantry: 105, mech: 105, recon: 60, tank: 25, artillery: 50, antiair: 45 },
    }
}

fn build_order() { ["infantry", "mech", "recon", "tank", "artillery", "antiair"] }
fn income() { 1000 }
fn capture_points() { 20 }
fn heal() { 20 }
/// After this many days the match is decided on what each army holds
/// (`decide`). Two evenly matched armies can trade units across a river
/// for ever (two computers on Twin Bridges were still at it on day 199,
/// R122), so every match needs an end. The title can change it; 0 is no
/// limit.
fn day_limit() { 30 }

// ── Setup ────────────────────────────────────────────────────────────────

fn on_start(id, ctx) {
    ctx.set_visible(id, false);
    ctx.set_global("UNITS", unit_table());
    ctx.set_global("COSTS", move_costs());
    ctx.set_global("DEF", defence());
    ctx.set_global("DMG", damage_chart());
    ctx.set_global("BUILD", build_order());

    // The building tiles a capture changes to (one per kind and owner).
    for kind in ["city", "factory", "hq"] {
        for side in ["blue", "red"] {
            ctx.tile_def(kind + "_" + side, #{
                glyph: kind.sub_string(0, 1), tag: kind + "_" + side,
                sprite: "battle:" + side + "_" + kind, layer: 1,
            });
        }
    }

    // The starting armies: each unit tile becomes a unit, and its tile
    // goes. The buildings are read a frame later (`scan_buildings`): a
    // unit painted on a factory hides the factory's tag until it's gone.
    let w = ctx.get_level_width();
    let h = ctx.get_level_height();
    let kinds = unit_table();
    for y in 0..h {
        for x in 0..w {
            let parts = painted(ctx, x, y, 2).split("_");
            if parts.len() == 2 && (parts[0] == "blue" || parts[0] == "red") && kinds.contains(parts[1]) {
                spawn_unit(ctx, parts[0], parts[1], x, y, false);
                ctx.tile_clear_layer(x, y, 2);
            }
        }
    }

    // The commanders: the Player is blue (player 0), the red_cmd tile red.
    // The title's mode hands one or both to the computer: "cpu" (red),
    // "watch" (both — and no fog, so the whole match shows).
    let blue = ctx.find_by_tag("player");
    let red = ctx.find_by_tag("red_cmd");
    ctx.set_var(blue, "side", "blue");
    if red >= 0 { ctx.set_var(red, "side", "red"); }
    let mode = if ctx.has_persistent("mode") { ctx.get_persistent("mode") } else { "hotseat" };
    if mode == "cpu" || mode == "watch" {
        ctx.set_controller(red, "ai");
        ctx.set_global("vs_cpu", true);
    }
    if mode == "watch" {
        ctx.set_controller(blue, "ai");
        ctx.set_global("watch", true);
    }
    // Every order carried out, as the command that would make it —
    // `["move", unit, x, y, act, target]`, `["build", x, y, kind]`,
    // `["end"]`. Replaying it as a player's orders makes the same game
    // (tests/tactics_ai.rs), which is what Phase 10's two machines rely on.
    ctx.set_global("history", []);

    ctx.set_global("side", "blue");
    ctx.set_global("day", 1);
    ctx.set_global("funds_blue", 0);
    ctx.set_global("funds_red", 0);
    ctx.set_global("busy", false);
    ctx.set_global("turn_started", "");
    // Fog of war and the day limit: as the title screen chose (persistent
    // "fog", "days"), else as last saved in the options file, else the
    // defaults (fog on, `day_limit()`).
    let saved = ctx.load_data("ember_front_options.sav");
    if type_of(saved) != "map" { saved = #{}; }
    let fog = if ctx.has_persistent("fog") {
        ctx.get_persistent("fog")
    } else if saved.contains("fog") { saved.fog } else { true };
    ctx.set_global("fog", fog && mode != "watch");
    let days = if ctx.has_persistent("days") {
        ctx.get_persistent("days")
    } else if saved.contains("days") { saved.days } else { day_limit() };
    ctx.set_global("days", days.to_int());

}

/// What a cell's tile on `layer` was painted as: the tileset region's name
/// (`blue_tank`, `neutral_city`), else the tile's tag.
fn painted(ctx, x, y, layer) {
    let r = ctx.get_tile_sprite(x, y, layer);
    if r != "" { r.split(":")[1] } else { ctx.get_tile_tag(x, y) }
}

/// Every building on the map, its kind ("kind_X_Y") and its owner
/// ("own_X_Y") — from the region it's painted with (`blue_city`,
/// `neutral_factory`) or its tag (`city_blue`, `factory`) — once, on the
/// first frame, after the unit tiles are gone.
fn scan_buildings(ctx) {
    let props = [];
    for y in 0..ctx.get_level_height() {
        for x in 0..ctx.get_level_width() {
            let parts = painted(ctx, x, y, 1).split("_");
            let kind = "";
            let owner = "neutral";
            if parts.len() == 2 && ["city", "factory", "hq"].contains(parts[1]) {
                kind = parts[1];
                owner = parts[0];
            } else if ["city", "factory", "hq"].contains(parts[0]) {
                kind = parts[0];
                if parts.len() == 2 { owner = parts[1]; }
            }
            if kind != "" {
                props.push([x, y, kind]);
                ctx.set_global("own_" + x + "_" + y, owner);
                ctx.set_global("kind_" + x + "_" + y, kind);
            }
        }
    }
    ctx.set_global("props", props);
}

/// A unit of `side` and `kind` at (x, y): a sprite entity, its HP digit (a
/// child, shown below full health) and its vars.
fn spawn_unit(ctx, side, kind, x, y, moved) {
    let u = ctx.spawn_entity("u", x.to_float(), y.to_float(), "unit", "White", "Reset", 12, false, 0.9, 0.9, "");
    ctx.set_sprite(u, "battle", side + "_" + kind);
    ctx.set_var(u, "side", side);
    ctx.set_var(u, "kind", kind);
    ctx.set_var(u, "hp", 100);
    ctx.set_var(u, "moved", moved);
    ctx.set_fov_visibility(u, "hide");
    // The digit sits in the bottom-right quarter, still inside the unit's
    // own cell (so fog hides it with the unit).
    let d = ctx.spawn_entity(" ", 0.45, 0.45, "hp_digit", "White", "Reset", 13, false, 0.1, 0.1, "");
    ctx.set_parent(d, u);
    ctx.set_sprite(d, "battle", "digit_9");
    ctx.set_size(d, 0.5, 0.5);
    ctx.set_visible(d, false);
    ctx.set_fov_visibility(d, "hide");
    ctx.set_var(u, "hp_id", d);
    if moved { ctx.set_tint(u, "#808080", "Reset"); }
    u
}

// ── Helpers ──────────────────────────────────────────────────────────────

fn cell_x(ctx, u) { (ctx.get_x(u) + 0.5).floor().to_int() }
fn cell_y(ctx, u) { (ctx.get_y(u) + 0.5).floor().to_int() }
/// HP as shown: 1 to 10.
fn shown(hp) { (hp + 9) / 10 }
fn other(side) { if side == "blue" { "red" } else { "blue" } }

/// The terrain kind at (x, y): a building's kind, else its tag (without
/// an owner).
fn terrain_at(ctx, x, y) {
    let k = "kind_" + x + "_" + y;
    if ctx.has_global(k) { return ctx.get_global(k); }
    ctx.get_tile_tag(x, y).split("_")[0]
}

fn units_of(ctx, side) {
    let out = [];
    for u in ctx.find_all_by_tag("unit") {
        if ctx.get_var(u, "side") == side { out.push(u); }
    }
    out
}

fn set_hp(ctx, u, hp) {
    ctx.set_var(u, "hp", hp);
    let d = ctx.get_var(u, "hp_id");
    let n = shown(hp);
    if n < 10 {
        ctx.set_sprite(d, "battle", "digit_" + n);
        ctx.set_visible(d, true);
    } else {
        ctx.set_visible(d, false);
    }
}

fn destroy(ctx, u) {
    ctx.emit_particles(ctx.get_x(u), ctx.get_y(u), "*", "#ffb040");
    ctx.despawn(ctx.get_var(u, "hp_id"));
    ctx.despawn(u);
}

/// Damage `att` deals `def`, in HP points (of 100), at their current
/// health: base x attacker's shown HP / 10 x (100 - stars x defender's
/// shown HP) / 100. Whole numbers only, so every machine agrees.
fn damage(ctx, att, att_hp, def, def_hp) {
    let base = ctx.get_global("DMG")[ctx.get_var(att, "kind")][ctx.get_var(def, "kind")];
    let stars = ctx.get_global("DEF")[terrain_at(ctx, cell_x(ctx, def), cell_y(ctx, def))];
    if stars == () { stars = 0; }
    base * shown(att_hp) * (100 - stars * shown(def_hp)) / 1000
}

/// The match is over: `side` ("blue", "red" or "draw") and what did it.
fn win(ctx, side, how) {
    ctx.set_global("winner", side);
    ctx.set_global("how", how);
}

/// The day limit has passed: the army holding more buildings wins; else
/// the one whose units are worth more (cost x health, whole numbers); else
/// it's a draw.
fn decide(ctx) {
    let held = #{ blue: 0, red: 0 };
    for p in ctx.get_global("props") {
        let o = ctx.get_global("own_" + p[0] + "_" + p[1]);
        if o == "blue" || o == "red" { held[o] += 1; }
    }
    if held.blue != held.red {
        win(ctx, if held.blue > held.red { "blue" } else { "red" }, "Day limit: more buildings");
        return;
    }
    let units = ctx.get_global("UNITS");
    let worth = #{ blue: 0, red: 0 };
    for u in ctx.find_all_by_tag("unit") {
        let s = ctx.get_var(u, "side");
        worth[s] += units[ctx.get_var(u, "kind")].cost * ctx.get_var(u, "hp").to_int() / 100;
    }
    if worth.blue != worth.red {
        win(ctx, if worth.blue > worth.red { "blue" } else { "red" }, "Day limit: a stronger army");
        return;
    }
    win(ctx, "draw", "Day limit: even");
}

// ── Each frame ───────────────────────────────────────────────────────────

fn on_update(id, ctx) {
    if !ctx.has_global("props") {
        scan_buildings(ctx);
        return;
    }
    let tick = ctx.add_global("tick", 1).to_int();
    let side = ctx.get_global("side");
    let day = ctx.get_global("day").to_int();

    if !ctx.has_global("winner") {
        let key = side + "#" + day;
        if ctx.get_global("turn_started") != key {
            if ctx.get_global("turn_started") != "" { record(ctx, ["end"]); }
            let limit = ctx.get_global("days").to_int();
            if limit > 0 && day > limit {
                decide(ctx);
            } else {
                start_turn(ctx, side, day);
            }
            ctx.set_global("turn_started", key);
            ctx.set_global("free_tick", tick);
        } else if ctx.get_global("busy") == true {
            carry_out(ctx, tick);
        }
    }

    place_camera(ctx);
    update_fog(ctx, side);
    draw_hud(ctx, side, day);
}

/// The board against the left edge, under the HUD row, leaving the right
/// of the screen for the commanders' panel. When the camera's bounds are
/// smaller than the view, the view's top-left corner sits on theirs — so
/// bounds starting one row above the map put row 0 just under the HUD.
/// (A bigger map than the screen scrolls, still kept inside them.)
fn place_camera(ctx) {
    let w = ctx.get_level_width();
    let h = ctx.get_level_height();
    ctx.set_camera_bounds(0, -1, w, h + 1);
    // A map bigger than the screen scrolls: to the unit carrying out an
    // order, else to this screen's cursor. The board's visible part is left
    // of the panel (from text column 51), so the point followed sits that
    // much left of the screen's centre.
    let cols = ctx.get_viewport_width() / 2;
    if w <= 25 && h + 1 <= ctx.get_viewport_height() { return; }
    let fx = 0;
    let fy = 0;
    if ctx.get_global("busy") == true && ctx.get_global("order").kind == "move" {
        let u = ctx.get_global("order").unit;
        fx = cell_x(ctx, u);
        fy = cell_y(ctx, u);
    } else if ctx.has_local("cx") {
        fx = ctx.get_local("cx");
        fy = ctx.get_local("cy");
    } else {
        return;
    }
    let shift = (cols - 25) / 2;
    ctx.set_camera_target(fx.to_float() + 0.5 + shift.to_float(), fy.to_float() + 0.5);
}

/// The start of `side`'s turn: income, healing on its own buildings, its
/// units ready again; and a side with no units left has lost.
fn start_turn(ctx, side, day) {
    let owned = 0;
    for p in ctx.get_global("props") {
        if ctx.get_global("own_" + p[0] + "_" + p[1]) == side { owned += 1; }
    }
    let _f = ctx.add_global("funds_" + side, owned * income());
    let mine = units_of(ctx, side);
    for u in mine {
        ctx.set_var(u, "moved", false);
        ctx.set_tint(u, "Reset", "Reset");
        let x = cell_x(ctx, u);
        let y = cell_y(ctx, u);
        if ctx.has_global("own_" + x + "_" + y) && ctx.get_global("own_" + x + "_" + y) == side {
            let hp = ctx.get_var(u, "hp").to_int();
            if hp < 100 { set_hp(ctx, u, if hp + heal() > 100 { 100 } else { hp + heal() }); }
        }
    }
    if mine.is_empty() && day > 1 {
        win(ctx, other(side), "Army routed");
    }
    // Hot seat with fog: cover the screen until the next player is ready.
    if ctx.get_global("fog") == true && !ctx.has_global("vs_cpu") && !ctx.has_global("watch") {
        ctx.set_local("curtain", side);
    }
}

/// The order in "order", a frame at a time: walk the route (a cell every
/// four frames), then the action.
fn carry_out(ctx, tick) {
    let o = ctx.get_global("order");
    if o.kind == "build" {
        let kind = o.unit_kind;
        let cost = ctx.get_global("UNITS")[kind].cost;
        let _f = ctx.add_global("funds_" + o.side, -cost);
        spawn_unit(ctx, o.side, kind, o.x, o.y, true);
        record(ctx, o.cmd);
        ctx.set_global("busy", false);
        ctx.set_global("free_tick", tick);
        return;
    }
    let u = o.unit;
    let i = ctx.get_global("walk").to_int();
    if i < o.path.len() {
        if tick % 4 == 0 {
            let c = o.path[i];
            ctx.set_position(u, c[0], c[1]);
            ctx.animate_move(u, c[0].to_float(), c[1].to_float(), 0.06);
            ctx.set_global("walk", i + 1);
        }
        return;
    }
    // Arrived. A unit that leaves a building it was capturing loses its
    // progress.
    if ctx.has_var(u, "capturing") {
        let c = ctx.get_var(u, "capturing");
        if type_of(c) == "array" && (c[0] != o.dx || c[1] != o.dy) {
            ctx.set_global("cap_" + c[0] + "_" + c[1], capture_points());
            ctx.set_var(u, "capturing", ());
        }
    }
    if o.act == "attack" {
        attack(ctx, u, o.target);
    } else if o.act == "capture" {
        capture(ctx, u, o.dx, o.dy);
    }
    // "free_tick": the frame this order (or a turn's start) finished. Its
    // changes land after this pass — a commander deciding in this same
    // step would read the units as they were before it — so the computer
    // waits until a later frame (commander.rhai's `ai_turn`).
    ctx.set_var(u, "moved", true);
    ctx.set_tint(u, "#808080", "Reset");
    record(ctx, o.cmd);
    ctx.set_global("busy", false);
    ctx.set_global("free_tick", tick);
}

/// Adds one carried-out order to "history" (only this script writes it).
fn record(ctx, cmd) {
    let h = ctx.get_global("history");
    h.push(cmd);
    ctx.set_global("history", h);
}

fn attack(ctx, att, def) {
    if !ctx.find_all_by_tag("unit").contains(def) { return; }
    let att_hp = ctx.get_var(att, "hp").to_int();
    let def_hp = ctx.get_var(def, "hp").to_int();
    let hit = damage(ctx, att, att_hp, def, def_hp);
    let left = def_hp - hit;
    ctx.animate_flash(def, "Red", 0.25);
    ctx.shake_camera(0.15, 0.2);
    if left <= 0 {
        destroy(ctx, def);
        check_rout(ctx, ctx.get_var(def, "side"), def);
        return;
    }
    set_hp(ctx, def, left);
    // A direct defender standing next to its attacker hits back.
    let units = ctx.get_global("UNITS");
    let a = units[ctx.get_var(att, "kind")];
    let d = units[ctx.get_var(def, "kind")];
    let dist = (cell_x(ctx, att) - cell_x(ctx, def)).abs() + (cell_y(ctx, att) - cell_y(ctx, def)).abs();
    if a.max == 1 && d.max == 1 && dist == 1 {
        let back = damage(ctx, def, left, att, att_hp);
        if back > 0 {
            ctx.animate_flash(att, "Red", 0.25);
            if att_hp - back <= 0 {
                destroy(ctx, att);
                check_rout(ctx, ctx.get_var(att, "side"), att);
            } else {
                set_hp(ctx, att, att_hp - back);
            }
        }
    }
}

/// `side` just lost unit `gone`: if that was its last, the other side wins.
fn check_rout(ctx, side, gone) {
    for u in units_of(ctx, side) {
        if u != gone { return; }
    }
    win(ctx, other(side), "Army routed");
}

fn capture(ctx, u, x, y) {
    let key = "cap_" + x + "_" + y;
    let left = if ctx.has_global(key) { ctx.get_global(key).to_int() } else { capture_points() };
    left -= shown(ctx.get_var(u, "hp").to_int());
    if left > 0 {
        ctx.set_global(key, left);
        ctx.set_var(u, "capturing", [x, y]);
        return;
    }
    let side = ctx.get_var(u, "side");
    let kind = terrain_at(ctx, x, y);
    ctx.set_global("own_" + x + "_" + y, side);
    ctx.set_global(key, capture_points());
    ctx.set_var(u, "capturing", ());
    ctx.tile_set_layer(x, y, 1, kind + "_" + side);
    ctx.emit_particles(x.to_float(), y.to_float(), "+", if side == "blue" { "#60a0ff" } else { "#ff6060" });
    if kind == "hq" { win(ctx, side, "HQ captured"); }
}

// ── Fog and the HUD ──────────────────────────────────────────────────────

/// With fog on: the map always drawn, enemy units only where the watching
/// side's units (and buildings, one cell) can see.
fn update_fog(ctx, side) {
    if ctx.get_global("fog") != true {
        ctx.fov_reset();
        return;
    }
    let viewer = if ctx.has_global("vs_cpu") { "blue" } else { side };
    let units = ctx.get_global("UNITS");
    let views = [];
    for u in units_of(ctx, viewer) {
        views.push([cell_x(ctx, u), cell_y(ctx, u), units[ctx.get_var(u, "kind")].sight]);
    }
    for p in ctx.get_global("props") {
        if ctx.get_global("own_" + p[0] + "_" + p[1]) == viewer { views.push([p[0], p[1], 1]); }
    }
    ctx.set_fov_terrain(true);
    ctx.compute_fov_from(views);
}

fn side_colour(side) { if side == "blue" { "#60a0ff" } else { "#ff6060" } }
fn side_name(side) { if side == "blue" { "BLUE" } else { "RED" } }

fn draw_hud(ctx, side, day) {
    let vw = ctx.get_viewport_width();
    let vh = ctx.get_viewport_height();
    // The panel's ground (a big map would show through it otherwise).
    ctx.fill_rect(51, 1, vw - 51, vh - 1, " ", "White", "#0c0e14");
    // Only as wide as the stats: the right of row 0 is where F3's debug
    // bar (the frame rate) shows.
    ctx.fill_rect(0, 0, 42, 1, " ", "White", "#101820");
    let funds = ctx.get_global("funds_" + side).to_int();
    let limit = ctx.get_global("days").to_int();
    // "DAY 3/30" with a day limit (past it, the day the match ended on).
    let shown_day = if limit > 0 && day > limit { limit } else { day };
    let of = if limit > 0 { "/" + limit } else { "" };
    ctx.draw_hud(1, 0, "DAY " + shown_day + of, "White", "#101820");
    ctx.draw_hud(11, 0, side_name(side) + " ARMY", side_colour(side), "#101820");
    ctx.draw_hud(22, 0, "Funds " + funds, "#ffd040", "#101820");
    if ctx.get_global("fog") == true { ctx.draw_hud(37, 0, "FOG", "#9090a0", "#101820"); }

    if ctx.has_global("winner") {
        let w = ctx.get_global("winner");
        let col = if w == "draw" { "#d0d0d0" } else { side_colour(w) };
        let title = if w == "draw" { "A DRAW" } else { side_name(w) + " ARMY WINS" };
        let how = ctx.get_global("how");
        let x = vw / 2 - 15;
        ctx.fill_rect(x, 8, 30, 7, " ", "White", "#181010");
        ctx.draw_box(x, 8, 30, 7, col, "#181010");
        ctx.draw_hud(x + 15 - title.len() / 2, 10, title, col, "#181010");
        if type_of(how) == "string" {
            ctx.draw_hud(x + 15 - how.len() / 2, 11, how, "#a0a0a0", "#181010");
        }
        ctx.draw_hud(x + 8, 13, "R: play again", "#c0c0c0", "#181010");
        return;
    }
    // The hand-over curtain (hot seat with fog): nothing of the board shows.
    if ctx.get_local("curtain") == side {
        ctx.fill_rect(0, 1, vw, vh - 1, " ", "White", "#0a0a10");
        let x = vw / 2 - 15;
        ctx.draw_box(x, vh / 2 - 3, 30, 6, side_colour(side), "#0a0a10");
        ctx.draw_hud(x + 6, vh / 2 - 1, side_name(side) + " ARMY'S TURN", side_colour(side), "#0a0a10");
        ctx.draw_hud(x + 4, vh / 2 + 1, "Enter or click: ready", "#c0c0c0", "#0a0a10");
    }
}
