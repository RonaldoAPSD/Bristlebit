# Ember2D work log

What each chat did, newest first. It is for whoever picks up next, so keep an
entry under about 15 lines. Plans go in [roadmap.md](roadmap.md) and bugs in
[defects.md](defects.md), not here.

When this file passes 20 entries, move the oldest into
`docs/archive/log-<version>.md`.

## Template

```
## 1-2 Lost work and crashes, 2026-12-23, done (or: stopped partway)

- **Changed:** what works now that did not before.
- **Decided:** any choice made, and why.
- **Checked:** what was run, and the result.
- **Try by hand:** what Pichu should test when the phase ends.
- **Not done:** what is left, and exactly where it stopped. "Nothing" is fine.
- **Next chat should know:** surprises, traps, half-true comments.
```

## Entries

### Planning docs merged with Phase 9.6, 2026-12-23

- **Changed:** docs only. The planning docs were written from `842701f` and did not know
  about Phase 9.6 (the Ember Front tactics demo, 13 commits not yet on GitHub). Put back
  its checklist section, its rows in `CLAUDE.md`, the function count (268) and the full
  archived plan.
- **Decided:** the review's R121 and R122 are now R164 and R165, because code and tests
  already use the old numbers for two fixed Phase 9.6 defects.
- **Not done:** the roadmap has not been compared with Phase 9.6. Phase 4 (Tactics) lists
  terrain costs, enemy decisions and a tactics sample as not started, and 9.6 built at
  least some of each.
- **Next chat should know:** make that comparison with Pichu before starting step 1-0.
  Confirm each defect against today's code before fixing it.

### Planning, 2026-12-22

- **Changed:** new roadmap, design notes, defect list and screens. No engine code.
- **Decided:** seven phases replace the old plan. Look and layout follow the 31
  screens in `docs/ui`. Each game's developer picks how players connect online: a
  player hosts, the developer's own server (invite codes, a game list or both), or
  both.
- **Checked:** `scripts/check.sh` passes. `scripts/check.ps1` passes under PowerShell on
  Linux once its folder paths are read the Windows way; it has not been run on Windows.
  Tests: 694 passed, 1 failed (R150, Linux only), 1 ignored.
- **Also decided:** the Decisions table in the roadmap, 15 rows. The engine's new name is
  Bristlebit, because other 2D engines already use the old one. Do not ask again.
- **Not done:** nothing. Step 1-0, the rename, is next.
- **Next chat should know:** `branding/` holds the finished logo, and its README says
  which file is for what. Putting it on the program is part of 1-1. Today an exported
  game is a copy of the running program, so a Windows icon built into it shows on games
  too, until 1-12 splits them. Until 1-2 lands, New Project can overwrite an existing
  project of the same name (R152).
