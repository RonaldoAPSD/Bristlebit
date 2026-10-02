// scripts/title.rhai — Ember Front's title screen (the project's start
// level, `title.level`: the Twin Bridges map as scenery, no armies).
//
// Picks how to play and hands it to the match as persistent values the
// director reads when the map loads (scripts/game.rhai's `on_start`):
//   "mode" — "hotseat" (two players at one screen), "cpu" (you are blue,
//            the computer red) or "watch" (two computers);
//   "map"  — the level to load;
//   "fog"  — fog of war on or off;
//   "days" — the day limit (0: none); after it, the army holding more
//            buildings wins (scripts/game.rhai's `decide`).
// Fog and the day limit are also kept in ember_front_options.sav, so
// they're remembered next time.
// Continue loads ember_front.sav, which the pause menu's Save writes.

fn maps() { [["Twin Bridges", "skirmish.level"], ["Great War", "great_war.level"]] }

/// The day limits the title cycles through (0: none).
fn limits() { [30, 50, 20, 0] }

fn items(ctx) {
    let m = maps()[ctx.get_global("map_i")];
    let fog = if ctx.get_global("fog") { "On" } else { "Off" };
    let d = ctx.get_global("days");
    let days = if d == 0 { "Off" } else { d.to_string() };
    ["Hot seat (2 players)", "Versus computer", "Watch the computer", "Map: " + m[0],
     "Fog of war: " + fog, "Day limit: " + days, "Continue", "Quit"]
}

fn save_options(ctx) {
    ctx.save_data("ember_front_options.sav", #{ fog: ctx.get_global("fog"), days: ctx.get_global("days") });
}

fn open_menu(id, ctx, selected) {
    ctx.set_var(id, "menu", ctx.menu_open(items(ctx), #{ title: "", y: 11, selected: selected }));
}

fn on_start(id, ctx) {
    ctx.set_visible(id, false);
    // Nobody plays on the title: the level's Player stays out of sight.
    ctx.set_visible(ctx.find_by_tag("player"), false);
    let saved = ctx.load_data("ember_front_options.sav");
    if type_of(saved) != "map" { saved = #{}; }
    ctx.set_global("fog", if saved.contains("fog") { saved.fog } else { true });
    ctx.set_global("days", if saved.contains("days") { saved.days.to_int() } else { limits()[0] });
    ctx.set_global("map_i", 0);
    // The scenery under the HUD row, as the director places a match's map.
    ctx.set_camera_bounds(0, -1, ctx.get_level_width(), ctx.get_level_height() + 1);
    // `items` reads the globals, which land after this pass: open next frame.
    ctx.set_var(id, "reopen", 0);
}

fn start(ctx, mode) {
    ctx.set_persistent("mode", mode);
    ctx.set_persistent("fog", ctx.get_global("fog"));
    ctx.set_persistent("days", ctx.get_global("days"));
    let file = maps()[ctx.get_global("map_i")][1];
    ctx.set_persistent("map", file);
    ctx.load_level(file);
}

fn on_update(id, ctx) {
    let vw = ctx.get_viewport_width();
    let x = vw / 2 - 16;
    ctx.fill_rect(x, 3, 32, 5, " ", "White", "#18100c");
    ctx.draw_box(x, 3, 32, 5, "#e0a040", "#18100c");
    ctx.draw_hud(x + 9, 4, "E M B E R   F R O N T", "#ffd060", "#18100c");
    ctx.draw_hud(x + 4, 6, "a tactics game for two armies", "#d0c0b0", "#18100c");
    ctx.draw_hud(x + 2, 22, "Up/Down to choose, Enter to start", "#a0a0b0", "#101018");
    if ctx.has_global("tried_continue") {
        ctx.draw_hud(x + 1, 20, " No saved game yet - start one. ", "Black", "Yellow");
    }
    if ctx.has_var(id, "save") {
        ctx.remove_var(id, "save");
        save_options(ctx);
    }
    if ctx.has_var(id, "reopen") {
        let sel = ctx.get_var(id, "reopen");
        ctx.remove_var(id, "reopen");
        open_menu(id, ctx, sel);
        return;
    }
    if !ctx.has_var(id, "menu") { return; }
    let m = ctx.get_var(id, "menu");
    if !ctx.menu_closed(m) { return; }
    let sel = ctx.menu_selection(m);
    ctx.menu_close(m);
    ctx.remove_var(id, "menu");
    if sel == 0 {
        start(ctx, "hotseat");
    } else if sel == 1 {
        start(ctx, "cpu");
    } else if sel == 2 {
        start(ctx, "watch");
    } else if sel == 3 {
        ctx.set_global("map_i", (ctx.get_global("map_i") + 1) % maps().len());
        ctx.set_var(id, "reopen", 3);
    } else if sel == 4 {
        let fog = !ctx.get_global("fog");
        ctx.set_global("fog", fog);
        ctx.set_var(id, "reopen", 4);
        // The globals land after this pass: save next frame.
        ctx.set_var(id, "save", true);
    } else if sel == 5 {
        let l = limits();
        let i = l.index_of(ctx.get_global("days"));
        ctx.set_global("days", l[(i + 1) % l.len()]);
        ctx.set_var(id, "reopen", 5);
        ctx.set_var(id, "save", true);
    } else if sel == 6 {
        // A missing save leaves us here; the menu comes back.
        ctx.load_game("ember_front.sav");
        ctx.set_global("tried_continue", true);
        ctx.set_var(id, "reopen", 6);
    } else if sel == 7 {
        ctx.quit_game();
    } else {
        ctx.set_var(id, "reopen", 0);
    }
}
