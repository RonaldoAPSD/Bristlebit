// demos/roguelike/scripts/common.rhai — what more than one of the scripts here
// needs. They import this file.

/// Append `msgs` to the message log (persistent "log", newest last, the
/// last 60 kept). One write per pass: a second `say` in the same pass
/// would read the log as it was before the first (writes are deferred),
/// so callers collect their lines and say them once.
fn say(ctx, msgs) {
    if msgs.len() == 0 { return; }
    let log = if ctx.has_persistent("log") { ctx.get_persistent("log") } else { [] };
    for m in msgs { log.push(m); }
    while log.len() > 60 { log.remove(0); }
    ctx.set_persistent("log", log);
}

/// An equipment slot, or bare hands for a run that has none yet.
fn gear(ctx, slot) {
    if ctx.has_persistent(slot) { ctx.get_persistent(slot) } else { #{ kind: "none", name: "nothing", bonus: 0 } }
}
