# The demos in level format 10

Frozen on 24 December 2026 at commit `166417a`, before step 1-19 changed the level
format. **Nothing in this folder is ever changed or made again.** It proves that a
level and a saved game from then still play exactly as they did
(`bristlebit/tests/recordings.rs`).

- `roguelike`, `rpg`, `shooter`, `tactics`: the levels, scripts, tilesets and clips of the
  four demos, without pictures and sound. The demos in `demos/` go their own way.
- `saved_game.ron`: a game saved in each demo. `{folder}` stands for the folder it was
  in, and `saved_game.name` is the file the demo's script asks for. The shooter has no
  title screen, so `continue.level` was added to open its save.
- `runs/`: what was pressed in every tick, and a fingerprint of the whole game after it.
  `bristlebit/tests/recorded/mod.rs` describes the file. The runs were made by small
  programs that looked at the game and pressed keys, played by the engine of that commit.

## When a recording fails

The message names the first tick that differs and a file with the whole game after it.

1. Check out the first commit of step 1-19 (`1-19 (1/8)`), which still has the old engine,
   in a worktree. Run the same test there with `BRISTLEBIT_WRITE_TICK` set to that tick. It
   writes the game as it was then.
2. Compare the two files. The first difference is what changed.
3. If the engine now plays differently, that is a bug: fix the engine, or convert the old
   level so that it keeps what it had.
4. If only a new value was added to `SimState` and the game plays the same, name it in
   `ADDED_SINCE` (`tests/recorded/fingerprint.rs`).
