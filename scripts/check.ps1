# scripts/check.ps1 - the phase-gate lint/hygiene gate (created 7A-6,
# docs/bristlebit-master-plan.md par.5.1; extended as later phases add rules -
# see par.6.5). Run from anywhere; resolves paths relative to the repo root.
#
# What this does NOT try to be: a full clippy-lint replacement. Several
# checks below are deliberately coarse greps, not real static analysis -
# see each section's own comment for its specific blind spots. 7.5-9 is
# where real disallowed_types/disallowed_methods clippy config takes over
# the fs/Instant/eprintln!/HashMap-iteration checks; until then this is
# what CLAUDE.md's Determinism rules actually get enforced by.
#
# NOTE ON ENCODING: this file is plain ASCII on purpose - Windows
# PowerShell 5.1 does not reliably auto-detect UTF-8 without a BOM, and a
# stray em-dash or curly quote turns into mojibake that breaks parsing.

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$failures = @()

function Get-RsFiles($subpath) {
    Get-ChildItem -Path (Join-Path $root $subpath) -Recurse -Filter "*.rs"
}

# --- 1. File size: no .rs over 750 lines (CLAUDE.md) ---
$allRsFiles = @()
foreach ($crate in @("bristlebit-sim", "bristlebit", "bristlebit-editor", "bristlebit-app", "bristlebit-player")) {
    $allRsFiles += Get-RsFiles $crate
}
foreach ($file in $allRsFiles) {
    # R76 (docs/bristlebit-master-plan.md par.3.2): `Get-Content | Measure-Object
    # -Line` silently drops blank lines from the count (an empty string
    # counts as 0 lines to Measure-Object, not 1), undercounting every file
    # that has any - `.Count` on the raw line array counts every element
    # Get-Content produced, blank or not, matching check.sh's plain `wc -l`.
    $lineCount = (Get-Content $file.FullName).Count
    if ($lineCount -gt 750) {
        $rel = $file.FullName.Substring($root.Length + 1)
        $failures += "$rel : $lineCount lines (limit 750)"
    }
}

# --- 2. bristlebit-sim determinism rules (CLAUDE.md's Determinism section) ---
# Scoped to bristlebit-sim/src only (not examples/) - bench_sim.rs is a dev
# benchmarking tool that legitimately uses Instant/eprintln!/fs to report
# perf numbers to stdout; it never ships as part of the simulation a game
# actually runs, so it isn't the "ambient I/O in game logic" hazard these
# rules exist for. Test files (name contains "test") are exempt for the
# same reason: fixtures writing/reading temp files, or a PartialOrd trait
# impl used only in test-adjacent code, aren't that hazard either.
$simRsFiles = (Get-RsFiles "bristlebit-sim/src") | Where-Object { $_.Name -notmatch "test" }

# Matches CLAUDE.md's own convention: a comment discussing why a pattern
# is forbidden (illustrating it as prose, e.g. "Instant::now() would be a
# determinism violation") is not a real occurrence of that pattern. Only
# checks the START of the trimmed line - good enough for this codebase's
# own comment style (a `//`/`///` line, not code with a trailing comment),
# and simpler/more predictable than trying to strip trailing comments from
# a code line without a real Rust tokenizer.
function Test-IsCommentLine($line) {
    return $line.TrimStart().StartsWith("//")
}

# 2a. eprintln! - real call sites only (eprintln! followed by an open
# paren, not a doc comment discussing the rule). R41 fixed at 7.5-9
# (docs/bristlebit-master-plan.md section 5.6): world.rs now records a
# Diagnostic (World::diagnostics) instead of eprintln!-ing directly - no
# allowlist needed anymore, scan every file.
foreach ($file in $simRsFiles) {
    $hits = Select-String -Path $file.FullName -Pattern "eprintln!\("
    foreach ($hit in $hits) {
        if (Test-IsCommentLine $hit.Line) { continue }
        $failures += "$($file.Name):$($hit.LineNumber): new eprintln! in bristlebit-sim (forbidden - CLAUDE.md Determinism)"
    }
}

# 2b. Files, folders and clocks. The simulation reaches files only through its
# LevelSource, and time only by counting ticks. No file is exempt (R141, step
# 1-9): level.rs and save.rs turn text into data and back, and the disk half is
# bristlebit/src/files.rs. The pattern takes `fs::` with or without `std::`,
# because `use std::fs;` is how script loading once went unnoticed here.
foreach ($file in $simRsFiles) {
    $hits = Select-String -CaseSensitive -Path $file.FullName -Pattern '\bfs::|\bFile::|OpenOptions|\.exists\(\)|\.is_file\(\)|\.is_dir\(\)|canonicalize|\benv::|SystemTime|Instant\b'
    foreach ($hit in $hits) {
        if (Test-IsCommentLine $hit.Line) { continue }
        $failures += "$($file.Name):$($hit.LineNumber): file or clock access in bristlebit-sim (forbidden - go through LevelSource, or count ticks)"
    }
}

# 2d. partial_cmp(..).unwrap_or(..) sort anti-pattern - the specific
# pattern CLAUDE.md forbids, not every "fn partial_cmp" (a correct
# PartialOrd trait impl delegating to a real total order, like
# api_spatial.rs's own, is fine and common - flagging bare partial_cmp
# would false-positive on it).
foreach ($file in $simRsFiles) {
    $hits = Select-String -Path $file.FullName -Pattern "partial_cmp\([^)]*\)\s*\.unwrap_or"
    foreach ($hit in $hits) {
        if (Test-IsCommentLine $hit.Line) { continue }
        $failures += "$($file.Name):$($hit.LineNumber): partial_cmp(..).unwrap_or(..) sort in bristlebit-sim - use f32::total_cmp instead"
    }
}

# --- 3. cargo tree -p bristlebit-sim --depth 1: exactly serde/ron/rhai/rand ---
Push-Location $root
try {
    $treeOutput = & cargo tree -p bristlebit-sim --depth 1 2>&1
    $depNames = @()
    foreach ($line in $treeOutput) {
        if ($line -match '([A-Za-z][A-Za-z0-9_-]*) v\d') {
            $depNames += $matches[1]
        }
    }
    $depNames = $depNames | Where-Object { $_ -ne "bristlebit-sim" } | Select-Object -Unique
    $allowedDeps = @("serde", "ron", "rhai", "rand")
    foreach ($dep in $depNames) {
        if ($allowedDeps -notcontains $dep) {
            $failures += "cargo tree -p bristlebit-sim --depth 1 shows unexpected dependency '$dep' (allowed: serde, ron, rhai, rand - master plan section 4.2)"
        }
    }
} finally {
    Pop-Location
}

# --- 3b. The program in every exported game has nothing of the editor in it ---
# Everything it is built from, not only what it names itself. `arboard`, `chrono` and
# `dirs` are the editor's own crates: one of them here means that something of the
# editor moved into a crate that games have.
Push-Location $root
try {
    $playerTree = & cargo tree -p bristlebit-player --features program -e normal --prefix none
    if ($LASTEXITCODE -ne 0 -or -not ($playerTree -match '^bristlebit v')) {
        $failures += "cargo tree could not say what bristlebit-player is built from"
    }
    foreach ($name in @("bristlebit-editor", "bristlebit-app", "arboard", "chrono", "dirs")) {
        if ($playerTree -match "^$name v") {
            $failures += "bristlebit-player depends on $name (forbidden - see bristlebit-player/Cargo.toml)"
        }
    }
    # A script's mistake must not close the game: see the end of Cargo.toml.
    if (Select-String -Path (Join-Path $root "Cargo.toml") -Pattern '^\s*panic\s*=\s*"abort"') {
        $failures += "Cargo.toml turns off catching a crash, which Rhai's sort needs"
    }
    # Built together with the editor, the player could get the editor's features. So
    # its program must be left out of a build of everything (scripts/build.ps1).
    $metadata = & cargo metadata --no-deps --format-version 1 | ConvertFrom-Json
    $player = $metadata.packages | Where-Object { $_.name -eq "bristlebit-player" }
    $program = $player.targets | Where-Object { $_.kind -contains "bin" }
    if (-not $program -or $program."required-features" -notcontains "program" -or $player.features.default) {
        $failures += "a build of the whole workspace would build bristlebit-player too (its program needs required-features = [""program""], which nothing may turn on by default)"
    }
} finally {
    Pop-Location
}

# --- 4. No file of the editor uses CELL_W/CELL_H, the 8 by 16 pixels of a letter ---
# Everything in the editor is made of the UI kit, or drawn in its units, so that it
# has the size the user chose (R79, R80). The exception: the map is drawn in cells
# of the game (ui/canvas.rs).
# Lines that are only a comment do not count.
$chromeCellAllowlist = @(
    "ui\canvas.rs"
)
$editorRoot = Join-Path $root "bristlebit-editor\src\editor"
$chromeFiles = Get-ChildItem -Path $editorRoot -Recurse -Filter "*.rs"
foreach ($file in $chromeFiles) {
    $rel = $file.FullName.Substring($editorRoot.Length + 1)
    if ($chromeCellAllowlist -contains $rel) { continue }
    # -CaseSensitive (Step 8-2): the rule is about the CELL_W/CELL_H
    # constants; Select-String's case-insensitive default also flagged any
    # ordinary `cell_w`/`cell_h` field (e.g. a tileset's cell size).
    $hits = Select-String -CaseSensitive -Path $file.FullName -Pattern "CELL_W|CELL_H"
    foreach ($hit in $hits) {
        if (Test-IsCommentLine $hit.Line) { continue }
        $failures += "editor\$rel`:$($hit.LineNumber): CELL_W/CELL_H in the editor (forbidden - use the sizes of the UI kit, bristlebit/src/kit/style.rs)"
    }
}

# --- 5. Doc numbers (7A-6, docs/bristlebit-master-plan.md par.5.1) ---
& (Join-Path $PSScriptRoot "doc-check.ps1")
if ($LASTEXITCODE -ne 0) {
    $failures += "scripts/doc-check.ps1 failed (see its own output above)"
}

# --- 6. cargo fmt --check (R53) ---
# Checked here as well as in CI, because CI is off until step 1-14.
# rust-toolchain.toml pins the Rust version, so the answer is the same on
# every machine. To fix a failure: cargo fmt --all
Push-Location $root
try {
    cargo fmt --all --check | Out-Null
    if ($LASTEXITCODE -ne 0) {
        $failures += "the code is not formatted - run: cargo fmt --all"
    }
} finally {
    Pop-Location
}

if ($failures.Count -gt 0) {
    Write-Host "check.ps1 FAILED:" -ForegroundColor Red
    foreach ($f in $failures) { Write-Host "  - $f" -ForegroundColor Red }
    exit 1
}

Write-Host "check.ps1: all checks passed." -ForegroundColor Green
exit 0
