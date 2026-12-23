// scripts/commander.rhai — one army's commander: the cursor, the menus,
// and the orders they turn into.
//
// Two of these run: the Player (blue, player 0) and the red_cmd tile (red,
// player 1, "driven by player 1" in the Inspector). They take turns under
// the project's Alternating turn order: an order doesn't end the turn
// (move one unit, then another); "End turn" does (`act`).
//
// Either can be the computer instead (the title's "vs Computer" / "Watch":
// `set_controller(id, "ai")`). Then `on_turn` runs every step without being
// asked: it picks one unit's order by a score, makes it through the very
// same `order_move`/`order_build` a player's orders go through, and holds
// its turn (`hold_turn`) so each order plays out before the next.
//
// THE SPLIT, and why it matters for Phase 10:
//   - `on_input` is this screen's: it moves the cursor and the menus and
//     keeps all that in LOCALS (`set_local`) — never saved, never part of
//     the game. What it decides becomes an ORDER: `submit(id, "move",
//     [unit, x, y, action, target])`, `"build"`, `"end"`.
//   - `on_turn` checks an order against the rules and hands it to the
//     director (scripts/game.rhai), which carries it out. Same orders, same
//     game, on every machine.
//   - `on_update` draws this commander's view (ranges, the route, menus) —
//     only on its own turn.
//
// Keys: arrows or WASD move the cursor (or point with the mouse); Enter,
// Space or a click chooses; Backspace, X or a right-click goes back.

// ── Shared helpers (the director has the same ones) ──────────────────────

fn cell_x(ctx, u) { (ctx.get_x(u) + 0.5).floor().to_int() }
fn cell_y(ctx, u) { (ctx.get_y(u) + 0.5).floor().to_int() }
fn shown(hp) { (hp + 9) / 10 }
fn terrain_at(ctx, x, y) {
    let k = "kind_" + x + "_" + y;
    if ctx.has_global(k) { ctx.get_global(k) } else { ctx.get_tile_tag(x, y).split("_")[0] }
}
fn my_side(ctx, id) { if ctx.has_var(id, "side") { ctx.get_var(id, "side") } else { "" } }
fn dist(ax, ay, bx, by) { (ax - bx).abs() + (ay - by).abs() }

fn unit_at(ctx, x, y) {
    for u in ctx.find_all_by_tag("unit") {
        if cell_x(ctx, u) == x && cell_y(ctx, u) == y { return u; }
    }
    -1
}

/// Who blocks `u`: every enemy unit (can't enter) and every other friendly
/// one (can pass, can't stop).
fn move_opts(ctx, u) {
    let side = ctx.get_var(u, "side");
    let block = [];
    let pass = [];
    for o in ctx.find_all_by_tag("unit") {
        if o == u { continue; }
        let c = [cell_x(ctx, o), cell_y(ctx, o)];
        if ctx.get_var(o, "side") == side { pass.push(c); } else { block.push(c); }
    }
    #{ block: block, pass: pass }
}

fn stats(ctx, u) { ctx.get_global("UNITS")[ctx.get_var(u, "kind")] }
fn costs_for(ctx, u) { ctx.get_global("COSTS")[stats(ctx, u).mt] }

/// Every cell `u` can end its move on: `[[x, y, cost], ...]`.
fn reach(ctx, u) {
    ctx.move_range(cell_x(ctx, u), cell_y(ctx, u), stats(ctx, u).move, costs_for(ctx, u), move_opts(ctx, u))
}

fn in_cells(cells, x, y) {
    for c in cells { if c[0] == x && c[1] == y { return true; } }
    false
}

/// The enemies `u` could attack standing at (x, y). Artillery fires only
/// from where it started the turn. `sighted`: only ones this screen can
/// see — for the cursor and menus. The order check passes `false`: fog is
/// what one screen shows, and an order must be judged the same on every
/// machine (Phase 10), whatever each one's view.
fn targets_from(ctx, u, x, y, sighted) {
    let s = stats(ctx, u);
    let moved = x != cell_x(ctx, u) || y != cell_y(ctx, u);
    if s.min > 1 && moved { return []; }
    let side = ctx.get_var(u, "side");
    let chart = ctx.get_global("DMG")[ctx.get_var(u, "kind")];
    let out = [];
    for o in ctx.find_all_by_tag("unit") {
        if ctx.get_var(o, "side") == side { continue; }
        let ox = cell_x(ctx, o);
        let oy = cell_y(ctx, o);
        let d = dist(x, y, ox, oy);
        if d >= s.min && d <= s.max && chart[ctx.get_var(o, "kind")] > 0 && (!sighted || ctx.is_in_fov(ox, oy)) {
            out.push(o);
        }
    }
    out
}

fn can_capture(ctx, u, x, y) {
    if !stats(ctx, u).cap { return false; }
    let key = "own_" + x + "_" + y;
    ctx.has_global(key) && ctx.get_global(key) != ctx.get_var(u, "side")
}

/// The damage forecast: the same formula as the director's.
fn forecast(ctx, att, att_hp, ax, ay, def, def_hp) {
    let base = ctx.get_global("DMG")[ctx.get_var(att, "kind")][ctx.get_var(def, "kind")];
    let stars = ctx.get_global("DEF")[terrain_at(ctx, cell_x(ctx, def), cell_y(ctx, def))];
    if stars == () { stars = 0; }
    let hit = base * shown(att_hp) * (100 - stars * shown(def_hp)) / 1000;
    let back = 0;
    let left = def_hp - hit;
    let sa = stats(ctx, att);
    let sd = stats(ctx, def);
    if left > 0 && sa.max == 1 && sd.max == 1 && dist(ax, ay, cell_x(ctx, def), cell_y(ctx, def)) == 1 {
        let bb = ctx.get_global("DMG")[ctx.get_var(def, "kind")][ctx.get_var(att, "kind")];
        let s2 = ctx.get_global("DEF")[terrain_at(ctx, ax, ay)];
        if s2 == () { s2 = 0; }
        back = bb * shown(left) * (100 - s2 * shown(att_hp)) / 1000;
    }
    [hit, back]
}

// ── Setup ────────────────────────────────────────────────────────────────

fn on_start(id, ctx) {
    ctx.set_visible(id, false);
}

// ── Input: this screen only ──────────────────────────────────────────────

fn ui(ctx, key, dflt) {
    let v = ctx.get_local(key);
    if v == () { dflt } else { v }
}

fn reset_ui(ctx) {
    ctx.set_local("mode", "free");
    ctx.set_local("msel", 0);
}

/// Where on the screen the mouse is, to tell whether it has been moved.
fn mouse_place(ctx) { ctx.get_mouse_x() + "," + ctx.get_mouse_y() }

/// A map bigger than the screen: this player's own view follows their cursor.
/// Camera calls in `on_input` move only this screen, and only for as long as
/// they go on, so the other player is not dragged along, and the camera goes
/// back to the action when an order is carried out (`place_camera` in
/// game.rhai, which also says what the shift is for).
fn look_at_cursor(ctx) {
    let cols = ctx.get_viewport_width() / 2;
    let h = ctx.get_level_height();
    if ctx.get_level_width() <= 25 && h + 1 <= ctx.get_viewport_height() { return; }
    let shift = (cols - 25) / 2;
    ctx.set_camera_target(ctx.get_local("cx") + 0.5 + shift, ctx.get_local("cy") + 0.5);
}

fn on_input(id, ctx) {
    let side = my_side(ctx, id);
    // Nothing to command until the director has read the board (frame 1).
    if side == "" || !ctx.has_global("props") || ctx.get_global("side") != side { return; }
    let confirm = ctx.just_pressed("enter") || ctx.just_pressed("space") || ctx.mouse_left_pressed();
    let cancel = ctx.just_pressed("backspace") || ctx.just_pressed("x") || ctx.mouse_right_pressed();
    if ctx.has_global("winner") {
        if ctx.just_pressed("r") { ctx.submit(id, "restart", []); }
        return;
    }
    if ctx.get_local("curtain") == side {
        ctx.set_local("mlast", mouse_place(ctx));
        if confirm { ctx.clear_local("curtain"); }
        return;
    }
    if ctx.get_global("busy") == true { return; }
    // A new turn (or the other player's): a fresh cursor on this side's HQ.
    if ctx.get_local("ui_side") != side {
        ctx.set_local("ui_side", side);
        reset_ui(ctx);
        let home = hq_of(ctx, side);
        ctx.set_local("cx", home[0]);
        ctx.set_local("cy", home[1]);
    }
    look_at_cursor(ctx);

    let w = ctx.get_level_width();
    let h = ctx.get_level_height();
    let mode = ui(ctx, "mode", "free");
    let cx = ui(ctx, "cx", 1);
    let cy = ui(ctx, "cy", 8);

    // Menus take Up/Down and the mouse over their rows.
    if mode == "act" || mode == "build" || mode == "end" {
        let items = menu_items(ctx, side, mode);
        let n = items.len();
        let msel = ui(ctx, "msel", 0);
        if ctx.just_pressed("up") || ctx.just_pressed("w") { msel = (msel + n - 1) % n; }
        if ctx.just_pressed("down") || ctx.just_pressed("s") { msel = (msel + 1) % n; }
        // The mouse's text cell (a float: whole it with floor).
        let row = ctx.get_mouse_y().floor().to_int() - menu_y();
        let over = ctx.get_mouse_x().floor().to_int() >= menu_x() && row >= 0 && row < n;
        if over { msel = row; }
        ctx.set_local("msel", msel);
        if cancel {
            ctx.set_local("mode", if mode == "act" { "move" } else { "free" });
        } else if confirm && (!ctx.mouse_left_pressed() || over) {
            choose(id, ctx, side, mode, items[msel]);
        }
        return;
    }

    // The cursor: keys step it, the mouse points it.
    if ctx.just_pressed("left") || ctx.just_pressed("a") { cx -= 1; }
    if ctx.just_pressed("right") || ctx.just_pressed("d") { cx += 1; }
    if ctx.just_pressed("up") || ctx.just_pressed("w") { cy -= 1; }
    if ctx.just_pressed("down") || ctx.just_pressed("s") { cy += 1; }
    let mx = ctx.get_mouse_world_x().floor().to_int();
    let my = ctx.get_mouse_world_y().floor().to_int();
    // Moved on the screen, that is: when the map scrolls under a mouse that
    // lies still, the cursor must not run after it.
    let mouse = mouse_place(ctx);
    let was = ui(ctx, "mlast", mouse);
    ctx.set_local("mlast", mouse);
    if mouse != was {
        if mx >= 0 && my >= 0 && mx < w && my < h { cx = mx; cy = my; }
    }
    cx = if cx < 0 { 0 } else if cx >= w { w - 1 } else { cx };
    cy = if cy < 0 { 0 } else if cy >= h { h - 1 } else { cy };

    if mode == "target" {
        let targets = ctx.get_local("targets");
        let t = ui(ctx, "tsel", 0);
        if ctx.just_pressed("left") || ctx.just_pressed("up") || ctx.just_pressed("a") || ctx.just_pressed("w") {
            t = (t + targets.len() - 1) % targets.len();
        }
        if ctx.just_pressed("right") || ctx.just_pressed("down") || ctx.just_pressed("d") || ctx.just_pressed("s") {
            t = (t + 1) % targets.len();
        }
        // Pointing at a target picks it.
        for i in 0..targets.len() {
            if cell_x(ctx, targets[i]) == cx && cell_y(ctx, targets[i]) == cy { t = i; }
        }
        ctx.set_local("tsel", t);
        let tg = targets[t];
        ctx.set_local("cx", cell_x(ctx, tg));
        ctx.set_local("cy", cell_y(ctx, tg));
        if cancel { ctx.set_local("mode", "act"); }
        if confirm {
            let u = ctx.get_local("sel");
            ctx.submit(id, "move", [u, ctx.get_local("dx"), ctx.get_local("dy"), 1, tg]);
            reset_ui(ctx);
        }
        return;
    }
    ctx.set_local("cx", cx);
    ctx.set_local("cy", cy);

    if mode == "free" && confirm {
        let u = unit_at(ctx, cx, cy);
        if u >= 0 && ctx.get_var(u, "side") == side && ctx.get_var(u, "moved") != true {
            ctx.set_local("sel", u);
            ctx.set_local("mode", "move");
        } else if u < 0 && ctx.get_global("own_" + cx + "_" + cy) == side && terrain_at(ctx, cx, cy) == "factory" {
            ctx.set_local("mode", "build");
            ctx.set_local("msel", 0);
        } else if u < 0 {
            ctx.set_local("mode", "end");
            ctx.set_local("msel", 0);
        }
    } else if mode == "move" {
        if cancel { reset_ui(ctx); return; }
        let u = ctx.get_local("sel");
        if confirm && in_cells(reach(ctx, u), cx, cy) {
            ctx.set_local("dx", cx);
            ctx.set_local("dy", cy);
            ctx.set_local("mode", "act");
            ctx.set_local("msel", 0);
        }
    }
}

/// Where `side`'s HQ stands (the top-left cell if it has none).
fn hq_of(ctx, side) {
    for p in ctx.get_global("props") {
        if p[2] == "hq" && ctx.get_global("own_" + p[0] + "_" + p[1]) == side { return [p[0], p[1]]; }
    }
    [0, 0]
}

fn menu_x() { 52 }
fn menu_y() { 6 }

/// The rows a menu shows.
fn menu_items(ctx, side, mode) {
    if mode == "end" { return ["End turn", "Cancel"]; }
    if mode == "build" {
        let funds = ctx.get_global("funds_" + side).to_int();
        let units = ctx.get_global("UNITS");
        let out = [];
        for k in ctx.get_global("BUILD") {
            let s = units[k];
            out.push(s.name + " " + s.cost + if s.cost > funds { " -" } else { "" });
        }
        out.push("Cancel");
        return out;
    }
    // The action menu, from where the unit would stand.
    let u = ctx.get_local("sel");
    let x = ctx.get_local("dx");
    let y = ctx.get_local("dy");
    let out = [];
    if targets_from(ctx, u, x, y, true).len() > 0 { out.push("Attack"); }
    if can_capture(ctx, u, x, y) { out.push("Capture"); }
    out.push("Wait");
    out
}

fn choose(id, ctx, side, mode, item) {
    if mode == "end" {
        if item == "End turn" { ctx.submit(id, "end", []); }
        reset_ui(ctx);
    } else if mode == "build" {
        let i = ctx.get_local("msel");
        let kinds = ctx.get_global("BUILD");
        if i < kinds.len() && !item.ends_with(" -") {
            ctx.submit(id, "build", [ctx.get_local("cx"), ctx.get_local("cy"), i]);
        }
        reset_ui(ctx);
    } else {
        let u = ctx.get_local("sel");
        let x = ctx.get_local("dx");
        let y = ctx.get_local("dy");
        if item == "Attack" {
            ctx.set_local("targets", targets_from(ctx, u, x, y, true));
            ctx.set_local("tsel", 0);
            ctx.set_local("mode", "target");
        } else {
            ctx.submit(id, "move", [u, x, y, if item == "Capture" { 2 } else { 0 }, -1]);
            reset_ui(ctx);
        }
    }
}

// ── Orders: checked against the rules, then handed to the director ───────

fn on_turn(id, ctx) {
    let side = my_side(ctx, id);
    let ai = ctx.get_controller(id) == "ai";
    let a = ctx.command_action();
    if ctx.has_global("winner") {
        if a == "restart" { ctx.load_level(map_file(ctx)); }
        if ai { ctx.hold_turn(); }
        return;
    }
    if ai {
        ai_turn(ctx, side);
        return;
    }
    if side == "" || ctx.get_global("busy") == true || ctx.get_global("side") != side { return; }
    if a == "end" {
        end_turn(ctx, side);
    } else if a == "move" {
        order_move(ctx, side, param(ctx, 0), param(ctx, 1), param(ctx, 2), param(ctx, 3), param(ctx, 4));
    } else if a == "build" {
        order_build(ctx, side, param(ctx, 0), param(ctx, 1), param(ctx, 2));
    }
}

fn param(ctx, i) { ctx.command_param(i).to_int() }

/// The map being played (the title chooses it), for "play again".
fn map_file(ctx) {
    if ctx.has_persistent("map") { ctx.get_persistent("map") } else { "skirmish.level" }
}

fn end_turn(ctx, side) {
    let next = if side == "blue" { "red" } else { "blue" };
    ctx.set_global("side", next);
    if next == "blue" { ctx.set_global("day", ctx.get_global("day").to_int() + 1); }
    ctx.act(100.0);
}

/// Unit `u` moves to (dx, dy) — along the cheapest route within its move,
/// never onto another unit — then waits (act 0), attacks `target` (1, in
/// range from there; artillery only if it didn't move) or captures (2).
/// `true` if the order stands; the director carries it out.
fn order_move(ctx, side, u, dx, dy, act, target) {
    if !ctx.find_all_by_tag("unit").contains(u) { return false; }
    if ctx.get_var(u, "side") != side || ctx.get_var(u, "moved") == true { return false; }
    let ux = cell_x(ctx, u);
    let uy = cell_y(ctx, u);
    let path = [];
    if dx != ux || dy != uy {
        path = ctx.move_path(ux, uy, dx, dy, stats(ctx, u).move, costs_for(ctx, u), move_opts(ctx, u));
        if path.is_empty() { return false; }
    }
    let what = "wait";
    if act == 1 {
        if !targets_from(ctx, u, dx, dy, false).contains(target) { return false; }
        what = "attack";
    } else if act == 2 {
        if !can_capture(ctx, u, dx, dy) { return false; }
        what = "capture";
    }
    ctx.set_global("order", #{
        kind: "move", unit: u, path: path, dx: dx, dy: dy, act: what, target: target,
        cmd: ["move", u, dx, dy, act, target],
    });
    ctx.set_global("walk", 0);
    ctx.set_global("busy", true);
    true
}

/// A unit of BUILD kind `i` at `side`'s empty factory at (x, y), if it can
/// pay.
fn order_build(ctx, side, x, y, i) {
    let kinds = ctx.get_global("BUILD");
    if i < 0 || i >= kinds.len() { return false; }
    if ctx.get_global("own_" + x + "_" + y) != side || terrain_at(ctx, x, y) != "factory" { return false; }
    if unit_at(ctx, x, y) >= 0 { return false; }
    let cost = ctx.get_global("UNITS")[kinds[i]].cost;
    if cost > ctx.get_global("funds_" + side).to_int() { return false; }
    ctx.set_global("order", #{ kind: "build", side: side, x: x, y: y, unit_kind: kinds[i], cmd: ["build", x, y, i] });
    ctx.set_global("busy", true);
    true
}

// ── The computer: the same orders, chosen by a score ─────────────────────
//
// One decision a step, while the previous order plays out in between: each
// unit in id order (so a match is the same every time), then the
// factories, then End turn. It sees through fog — a simple opponent, not a
// fair one.

fn ai_turn(ctx, side) {
    // Before the board is read: wait.
    if side == "" || !ctx.has_global("props") {
        ctx.hold_turn();
        return;
    }
    // Due, but it's the other army's turn (two computers tie on turn order,
    // so the first one up may be the wrong one): pass the turn on, don't
    // hold it — holding would wait forever.
    if ctx.get_global("side") != side { return; }
    if ctx.get_global("busy") == true {
        ctx.hold_turn();
        return;
    }
    // The last order (or the turn's start) finished this very step: its
    // changes aren't visible to this pass yet. Decide next frame.
    let free = if ctx.has_global("free_tick") { ctx.get_global("free_tick").to_int() } else { -1 };
    if ctx.get_global("tick").to_int() <= free {
        ctx.hold_turn();
        return;
    }
    for u in ctx.find_all_by_tag("unit") {
        if ctx.get_var(u, "side") != side || ctx.get_var(u, "moved") == true { continue; }
        let c = ai_choose(ctx, side, u);
        if !order_move(ctx, side, u, c[0], c[1], c[2], c[3]) {
            order_move(ctx, side, u, cell_x(ctx, u), cell_y(ctx, u), 0, -1);
        }
        ctx.hold_turn();
        return;
    }
    let b = ai_build(ctx, side);
    if b.len() == 3 && order_build(ctx, side, b[0], b[1], b[2]) {
        ctx.hold_turn();
        return;
    }
    end_turn(ctx, side);
}

fn def_stars(ctx, x, y) {
    let s = ctx.get_global("DEF")[terrain_at(ctx, x, y)];
    if s == () { 0 } else { s }
}

/// Where a unit wants to be: every enemy, and (for a unit that captures)
/// every building that isn't its side's.
fn ai_goals(ctx, side, cap, foes) {
    let goals = [];
    for f in foes { goals.push([f[1], f[2]]); }
    if cap {
        for p in ctx.get_global("props") {
            if ctx.get_global("own_" + p[0] + "_" + p[1]) != side { goals.push([p[0], p[1]]); }
        }
    }
    goals
}

/// `u`'s best order, `[x, y, act, target]`: every cell it can reach, scored —
/// an attack by the damage it trades (in unit cost), a capture by what the
/// building is, otherwise by how close it gets to a goal and the cover
/// there. Ties keep the first found (row order), so it's the same each run.
fn ai_choose(ctx, side, u) {
    let s = stats(ctx, u);
    let ux = cell_x(ctx, u);
    let uy = cell_y(ctx, u);
    let hp = ctx.get_var(u, "hp").to_int();
    let chart = ctx.get_global("DMG")[ctx.get_var(u, "kind")];
    let units = ctx.get_global("UNITS");
    let foes = [];
    for o in ctx.find_all_by_tag("unit") {
        if ctx.get_var(o, "side") != side { foes.push([o, cell_x(ctx, o), cell_y(ctx, o)]); }
    }
    let goals = ai_goals(ctx, side, s.cap, foes);
    let best = [ux, uy, 0, -1];
    let best_score = -1000000;
    for c in reach(ctx, u) {
        let x = c[0];
        let y = c[1];
        if s.min == 1 || (x == ux && y == uy) {
            for f in foes {
                let d = dist(x, y, f[1], f[2]);
                if d < s.min || d > s.max || chart[ctx.get_var(f[0], "kind")] == 0 { continue; }
                let fhp = ctx.get_var(f[0], "hp").to_int();
                let fc = forecast(ctx, u, hp, x, y, f[0], fhp);
                let score = 1000 + fc[0] * units[ctx.get_var(f[0], "kind")].cost / 100 - fc[1] * s.cost / 100;
                if fc[0] >= fhp { score += 600; }
                if score > best_score { best_score = score; best = [x, y, 1, f[0]]; }
            }
        }
        if can_capture(ctx, u, x, y) {
            let score = 1200;
            if terrain_at(ctx, x, y) == "hq" { score += 3000; }
            if x == ux && y == uy { score += 400; }
            if score > best_score { best_score = score; best = [x, y, 2, -1]; }
        }
        let near = 9999;
        for g in goals {
            let d = dist(x, y, g[0], g[1]);
            if d < near { near = d; }
        }
        let score = -near * 10 + def_stars(ctx, x, y);
        if score > best_score { best_score = score; best = [x, y, 0, -1]; }
    }
    best
}

/// What to build, `[x, y, kind]`, at the first free factory — the best unit
/// the funds buy — or `[]`.
fn ai_build(ctx, side) {
    let funds = ctx.get_global("funds_" + side).to_int();
    let pick = if funds >= 7000 { 3 } else if funds >= 6000 { 4 } else if funds >= 3000 { 1 } else if funds >= 1000 { 0 } else { -1 };
    if pick < 0 { return []; }
    for p in ctx.get_global("props") {
        if p[2] == "factory" && ctx.get_global("own_" + p[0] + "_" + p[1]) == side && unit_at(ctx, p[0], p[1]) < 0 {
            return [p[0], p[1], pick];
        }
    }
    []
}

// ── Drawing this commander's view, on its own turn ───────────────────────

fn on_update(id, ctx) {
    let side = my_side(ctx, id);
    if side == "" || ctx.get_global("side") != side || ctx.has_global("winner") { return; }
    if ctx.get_local("curtain") == side || ctx.get_controller(id) != "player" { return; }
    let mode = ui(ctx, "mode", "free");
    let cx = ui(ctx, "cx", 1);
    let cy = ui(ctx, "cy", 8);

    if ctx.get_global("busy") != true && (mode == "move" || mode == "act" || mode == "target") {
        let u = ctx.get_local("sel");
        if ctx.find_all_by_tag("unit").contains(u) {
            draw_selection(ctx, u, mode, cx, cy);
        }
    }
    let cursor = if mode == "target" { "#ff4040" } else { "White" };
    ctx.highlight_cell(cx, cy, cursor, 0.4);
    draw_panel(ctx, side, mode, cx, cy);
}

fn draw_selection(ctx, u, mode, cx, cy) {
    let r = reach(ctx, u);
    if mode == "move" {
        ctx.highlight_cells(r, "#3070ff", 0.45);
        // What it could hit from anywhere it can reach.
        let seen = [];
        for c in r {
            for t in targets_from(ctx, u, c[0], c[1], true) {
                if !seen.contains(t) { seen.push(t); ctx.highlight_cell(cell_x(ctx, t), cell_y(ctx, t), "#ff3030", 0.5); }
            }
        }
        if in_cells(r, cx, cy) {
            let p = ctx.move_path(cell_x(ctx, u), cell_y(ctx, u), cx, cy, stats(ctx, u).move, costs_for(ctx, u), move_opts(ctx, u));
            for c in p { ctx.draw_world(c[0], c[1], "*", "#ffe060", "Reset"); }
        }
    } else {
        let dx = ctx.get_local("dx");
        let dy = ctx.get_local("dy");
        let p = ctx.move_path(cell_x(ctx, u), cell_y(ctx, u), dx, dy, stats(ctx, u).move, costs_for(ctx, u), move_opts(ctx, u));
        for c in p { ctx.draw_world(c[0], c[1], "*", "#ffe060", "Reset"); }
        ctx.highlight_cell(dx, dy, "#3070ff", 0.6);
        if mode == "target" {
            for t in ctx.get_local("targets") { ctx.highlight_cell(cell_x(ctx, t), cell_y(ctx, t), "#ff3030", 0.5); }
        }
    }
}

fn terrain_name(t) {
    switch t {
        "plain" => "Plains", "road" => "Road", "bridge" => "Bridge", "forest" => "Forest",
        "mountain" => "Mountain", "river" => "River", "sea" => "Sea", "city" => "City",
        "factory" => "Factory", "hq" => "HQ", _ => "",
    }
}

fn draw_panel(ctx, side, mode, cx, cy) {
    let x = menu_x();
    let col = if side == "blue" { "#60a0ff" } else { "#ff6060" };
    // The cell under the cursor.
    let t = terrain_at(ctx, cx, cy);
    let stars = ctx.get_global("DEF")[t];
    let line = terrain_name(t);
    if stars != () { line += "  def " + stars; }
    let owner = ctx.get_global("own_" + cx + "_" + cy);
    if owner != () { line += "  (" + owner + ")"; }
    ctx.draw_hud(x, 2, line, "#c0c0c0", "Reset");
    let u = unit_at(ctx, cx, cy);
    if u >= 0 && ctx.is_in_fov(cx, cy) {
        let s = stats(ctx, u);
        let hp = shown(ctx.get_var(u, "hp").to_int());
        let ucol = if ctx.get_var(u, "side") == "blue" { "#60a0ff" } else { "#ff6060" };
        ctx.draw_hud(x, 3, s.name + "  HP " + hp + "  Move " + s.move, ucol, "Reset");
        if ctx.get_var(u, "moved") == true { ctx.draw_hud(x, 4, "(done this turn)", "#808080", "Reset"); }
    }

    if mode == "act" || mode == "build" || mode == "end" {
        let items = menu_items(ctx, side, mode);
        ctx.fill_rect(x - 1, menu_y() - 1, 24, items.len() + 2, " ", "White", "#10141c");
        ctx.draw_box(x - 1, menu_y() - 1, 24, items.len() + 2, col, "#10141c");
        ctx.draw_menu(x, menu_y(), 22, items, ui(ctx, "msel", 0), "#d0d0d0", "#10141c", "Black", col);
    }
    if mode == "target" {
        let a = ctx.get_local("sel");
        let targets = ctx.get_local("targets");
        let d = targets[ui(ctx, "tsel", 0)];
        let f = forecast(ctx, a, ctx.get_var(a, "hp").to_int(), ctx.get_local("dx"), ctx.get_local("dy"), d, ctx.get_var(d, "hp").to_int());
        ctx.draw_hud(x, menu_y(), "Damage   " + f[0] + "%", "#ffe060", "Reset");
        ctx.draw_hud(x, menu_y() + 1, "Counter  " + f[1] + "%", "#ff9090", "Reset");
    }
    let vh = ctx.get_viewport_height();
    ctx.draw_hud(x, vh - 2, "Arrows/mouse: cursor", "#707080", "Reset");
    ctx.draw_hud(x, vh - 1, "Enter: choose   Bksp: back", "#707080", "Reset");
}
