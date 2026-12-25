// demos/rpg/scripts/party.rhai — what a new game starts with. Used by
// `title.rhai` and `player.rhai`, which import this file.

/// The two heroes, some gold and potions, and a story that has not begun.
fn new_game(ctx) {
    ctx.set_persistent("party", [
        #{ name: "Ash", hp: 24, max: 24, atk: 5, def: 1, mag: 0 },
        #{ name: "Lyra", hp: 16, max: 16, atk: 2, def: 0, mag: 6 },
    ]);
    ctx.set_persistent("gold", 20);
    ctx.set_persistent("potions", 2);
    ctx.set_persistent("quest", "");
    ctx.set_persistent("boss_done", false);
}
