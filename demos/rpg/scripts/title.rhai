// demos/rpg/scripts/title.rhai — the title screen (the project's start
// level, `title.level`). The level is just scenery and has no player.
// This script is on an object without a picture. It draws the title and offers
// New Game / Continue / Quit.
//
// New Game sets up the party, gold and potions (`party.rhai`). Continue loads
// `emberfall.sav`, which the pause menu's Save writes; with no save yet it says
// so.

import "scripts/party.rhai" as party;

fn open_menu(id, ctx) {
    ctx.set_var(id, "menu", ctx.menu_open(["New Game", "Continue", "Quit"], #{ title: "", y: 14 }));
}

fn on_start(id, ctx) {
    open_menu(id, ctx);
}

fn on_update(id, ctx) {
    ctx.draw_hud(24, 4, "                                ", "White", "#301810");
    ctx.draw_hud(24, 5, "       E M B E R F A L L        ", "Yellow", "#301810");
    ctx.draw_hud(24, 6, " a tiny RPG built in Bristlebit ", "White", "#301810");
    ctx.draw_hud(24, 7, "                                ", "White", "#301810");
    ctx.draw_hud(16, 21, " Up/Down to choose, Enter to start ", "Grey", "#202028");
    if ctx.has_global("tried_continue") {
        ctx.draw_hud(24, 20, " No save yet - start a New Game. ", "Black", "Yellow");
    }
    if !ctx.has_var(id, "menu") { return; }
    let m = ctx.get_var(id, "menu");
    if !ctx.menu_closed(m) { return; }
    let sel = ctx.menu_selection(m);
    ctx.menu_close(m);
    ctx.remove_var(id, "menu");
    if sel == 0 {
        party::new_game(ctx);
        ctx.load_level("town.level");
    } else if sel == 1 {
        // A missing save leaves us here; the next update reopens the menu.
        ctx.load_game("emberfall.sav");
        ctx.set_global("tried_continue", true);
        open_menu(id, ctx);
    } else if sel == 2 {
        ctx.quit_game();
    } else {
        open_menu(id, ctx);
    }
}
