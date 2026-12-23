# Step 1-0: rename Ember2D to Bristlebit

Work through this list, then **delete this file** in the same commit, and take its
link out of the 1-0 row in the roadmap. It is the
only file that should still hold the old name while the work is going on.

Counted on this branch: 284 files, about 2,740 lines, four crate folders, and
11 more files with the old name in their file names.

## Names

| Old | New | Where |
| --- | --- | --- |
| `Ember2D` | `Bristlebit` | Anything a person reads |
| `EMBER2D` | `BRISTLEBIT` | Titles in the editor |
| `ember2d` | `bristlebit` | Crates, folders, imports, paths, temp files |
| `ember2d-sim`, `-editor`, `-app` | `bristlebit-sim`, `-editor`, `-app` | Crates and folders |
| `ember2d.exe` | `bristlebit.exe` | The program |
| `ember-clean`, `ember-pixel`, `gen_ember_clean_theme` | `bristle-clean`, `bristle-pixel`, `gen_bristle_clean_theme` | Editor themes |

Write "Bristlebit" for the engine. "Bristlebit Engine" is fine where the word
engine helps, such as a store page. It never has "2D" on the end.

**Leave alone:** the demo games Emberfall, Depths of Ember and Ember Assault.
Those are names of games, not of the engine. The license stays in the name of
RonaldoAPSD.

## Pichu does these

1. **Before the code changes:** on GitHub, open the repository's Settings and
   rename it from `Ember2D` to `Bristlebit`. GitHub forwards the old address.
2. **After the step is pushed:** close the editor, the terminal and Claude Code,
   rename `C:\dev\ember2d` to `C:\dev\bristlebit`, and open the new folder in
   Claude Code. Start 1-1 there in a new chat. Older chats stay listed under the
   old folder.

## Claude Code does these, in order

1. Check that the tree is clean and the tests pass. Write down the test count.
2. Point `origin` at the new GitHub address and fetch, to prove that it works.
3. Rename folders and files with `git mv`, so that their history stays attached.
   Include `docs/archive/`, because code comments point at those files by name.
4. Replace the text in every tracked file except this one. **Use Git Bash and
   `sed`, not PowerShell's `Set-Content`:** Windows PowerShell can save files in
   another encoding and break the dashes and box characters in the comments.
5. `Cargo.toml` in the root and in each crate, `Cargo.lock`, `rustfmt.toml`,
   `.gitignore`, `.github/workflows/`, `scripts/`, and the `repository` links.
6. `themes/ember-clean/theme.ron` holds the font's path, `ember2d/assets/fonts/`.
   If it is missed, the editor may not find its font.
7. Settings on Pichu's PC live in `%APPDATA%\Ember2D\editor_prefs.ron`: the theme
   and the UI size. Copy that file to `%APPDATA%\Bristlebit\`, and change the
   theme name inside to `bristle-clean`. No code is needed to read the old
   folder, because nobody else has one.
8. `.claude/settings.json` is a list of old permissions for `c:\dev\ember2d`, and
   it shows the Windows user name in a public repository. Show it to Pichu and
   ask whether to clear it. Do not change it without a yes.
9. Look in `Projects/` for the old name. It is not in git, so ask before changing it.
10. Do **not** run `cargo fmt` in this step. The longer name changes how lines
    wrap, and 1-1 formats everything once.

## Done when

Run the three searches just before deleting this file.

- [ ] `git grep -iE "ember[ _-]?2d"` finds this file and nothing else.
- [ ] `git ls-files` shows no path with the old name.
- [ ] `git grep -iE "ember[-_](clean|pixel)"` finds this file and nothing else.
- [ ] `cargo build --workspace --bins --examples` works from a clean build.
- [ ] `cargo test --workspace` passes, with the same number of tests as before.
- [ ] `scripts/check.ps1` passes. No file is over 750 lines.
- [ ] The editor opens with Pichu's theme and UI size, and its title bar, start
      screen and shortcuts window all say Bristlebit.
- [ ] A level opens, plays and saves, and an exported demo runs.

A trial on a scratch copy (Linux, themes included) left no trace of the old name,
built, and gave the same test result as before it: 694 passed, 1 failed, 1 ignored.
The failure is R150, which happens only on Linux, so Windows should show none.
Opening the editor and exporting a game after the rename are still to be tried.
