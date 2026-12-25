// scenes/pause.rhai — Escape during a match: Resume, Save, Title, Quit.
// A project that ships `scenes/pause.rhai` replaces the engine's built-in
// pause menu.
//
// Save writes ember_front.sav (the title's Continue loads it): the whole
// game — board, units, funds, whose turn, who's the computer. What's on
// this screen (the cursor, an open menu) is in locals, which a save never
// holds: a loaded game starts with a fresh cursor.

fn on_start(id, ctx) {
    ctx.set_var(id, "menu", ctx.menu_open(["Resume", "Save game", "Title screen", "Quit"], #{ title: "PAUSED" }));
}

fn on_update(id, ctx) {
    if !ctx.has_var(id, "menu") { return; }
    let m = ctx.get_var(id, "menu");
    if !ctx.menu_closed(m) { return; }
    let pick = ctx.menu_selection(m);
    ctx.menu_close(m);
    ctx.remove_var(id, "menu");
    ctx.pop_scene();
    if pick == 1 {
        ctx.save_game("ember_front.sav");
    } else if pick == 2 {
        ctx.load_level("title.level");
    } else if pick == 3 {
        ctx.quit_game();
    }
}
