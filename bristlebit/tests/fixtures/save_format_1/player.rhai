// The script of the game in save.ron, which step 1-6's engine wrote (save
// format 1). Player 0 has a menu open and a dialogue box over it; player 1 has
// a commander of their own, made with set_controller.
fn on_start(id, ctx) {
    let other = ctx.spawn_entity("B", 9.0, 5.0, "blue");
    ctx.make_actor(other, 100);
    ctx.set_controller(other, "player", 1);
    ctx.set_global("menu", ctx.menu_open(["Attack", "Item", "Run"], #{ title: "Battle" }));
    ctx.set_global("talk", ctx.draw_dialogue("Good evening.", "Old man"));
}
fn on_update(id, ctx) {
    ctx.set_global("closed", ctx.menu_closed(ctx.get_global("menu")));
    ctx.set_global("read", ctx.dialogue_done(ctx.get_global("talk")));
    ctx.set_global("chosen", ctx.menu_selection(ctx.get_global("menu")));
}
