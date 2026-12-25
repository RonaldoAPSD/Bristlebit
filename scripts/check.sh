#!/usr/bin/env bash
# scripts/check.sh - bash twin of check.ps1 (created 7A-6,
# docs/bristlebit-master-plan.md §5.1 / §6.5) for the Linux CI runner 7A-7
# adds. Keep both scripts' checks in sync by hand - see check.ps1's own
# header for what each check does and does not try to catch, and why.

set -uo pipefail
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
failures=()

# --- 1. File size: no .rs over 750 lines (CLAUDE.md) ---
while IFS= read -r -d '' file; do
    lines=$(wc -l < "$file")
    if [ "$lines" -gt 750 ]; then
        rel="${file#"$root"/}"
        failures+=("$rel: $lines lines (limit 750)")
    fi
done < <(find "$root/bristlebit-sim" "$root/bristlebit" "$root/bristlebit-editor" "$root/bristlebit-app" "$root/bristlebit-player" -name '*.rs' -print0)

# --- 2. bristlebit-sim determinism rules (CLAUDE.md's Determinism section) ---
# Scoped to bristlebit-sim/src only (not examples/) - bench_sim.rs is a dev
# benchmarking tool that legitimately uses Instant/eprintln!/fs to report
# perf numbers to stdout; it never ships as part of the simulation a game
# actually runs. Test files (name contains "test") are exempt for the
# same reason: fixtures writing/reading temp files, or a PartialOrd trait
# impl used only in test-adjacent code, aren't that hazard either.
mapfile -d '' sim_files < <(find "$root/bristlebit-sim/src" -name '*.rs' ! -name '*test*' -print0)

is_comment_line() {
    # $1 = line text. True if the trimmed line starts with //.
    [[ "$(echo "$1" | sed 's/^[[:space:]]*//')" == //* ]]
}

check_pattern() {
    local pattern="$1" label="$2"; shift 2
    local -a allowlist=("$@")
    for file in "${sim_files[@]}"; do
        base="$(basename "$file")"
        skip=0
        for a in "${allowlist[@]:-}"; do
            [ "$base" = "$a" ] && skip=1 && break
        done
        [ "$skip" -eq 1 ] && continue
        while IFS=: read -r lineno line; do
            is_comment_line "$line" && continue
            failures+=("$base:$lineno: $label")
        done < <(grep -nE "$pattern" "$file" 2>/dev/null)
    done
}

# 2a. eprintln! - R41 fixed at 7.5-9 (docs/bristlebit-master-plan.md §5.6):
# world.rs now records a Diagnostic (World::diagnostics) instead of
# eprintln!-ing directly. No allowlist needed anymore - scan every file.
check_pattern 'eprintln!\(' "new eprintln! in bristlebit-sim (forbidden - CLAUDE.md Determinism)"

# 2b. Files, folders and clocks - see check.ps1 section 2b. No file is exempt.
check_pattern '\bfs::|\bFile::|OpenOptions|\.exists\(\)|\.is_file\(\)|\.is_dir\(\)|canonicalize|\benv::|SystemTime|Instant\b' "file or clock access in bristlebit-sim (forbidden - go through LevelSource, or count ticks)"

# 2d. partial_cmp(..).unwrap_or(..) sort anti-pattern.
check_pattern 'partial_cmp\([^)]*\)[[:space:]]*\.unwrap_or' "partial_cmp(..).unwrap_or(..) sort in bristlebit-sim - use f32::total_cmp instead"

# --- 3. cargo tree -p bristlebit-sim --depth 1: exactly serde/ron/rhai/rand ---
cd "$root" || exit 1
tree_output="$(cargo tree -p bristlebit-sim --depth 1 2>&1)"
while IFS= read -r line; do
    dep="$(echo "$line" | grep -oE '[A-Za-z][A-Za-z0-9_-]* v[0-9]' | sed -E 's/ v[0-9]$//')"
    [ -z "$dep" ] && continue
    [ "$dep" = "bristlebit-sim" ] && continue
    case "$dep" in
        serde|ron|rhai|rand) ;;
        *) failures+=("cargo tree -p bristlebit-sim --depth 1 shows unexpected dependency '$dep' (allowed: serde, ron, rhai, rand - master plan §4.2)") ;;
    esac
done <<< "$tree_output"

# --- 3b. The program in every exported game has nothing of the editor in it ---
# See check.ps1 section 3b.
player_tree="$(cargo tree -p bristlebit-player --features program -e normal --prefix none 2>&1)"
grep -q '^bristlebit v' <<< "$player_tree" \
    || failures+=("cargo tree could not say what bristlebit-player is built from")
for name in bristlebit-editor bristlebit-app arboard chrono dirs; do
    if grep -q "^$name v" <<< "$player_tree"; then
        failures+=("bristlebit-player depends on $name (forbidden - see bristlebit-player/Cargo.toml)")
    fi
done
if grep -qE '^[[:space:]]*panic[[:space:]]*=[[:space:]]*"abort"' "$root/Cargo.toml"; then
    failures+=("Cargo.toml turns off catching a crash, which Rhai's sort needs")
fi
if ! grep -q '^required-features = \["program"\]' "$root/bristlebit-player/Cargo.toml" \
    || grep -q '^default *=' "$root/bristlebit-player/Cargo.toml"; then
    failures+=("a build of the whole workspace would build bristlebit-player too (see check.ps1 section 3b)")
fi

# --- 4. Doc numbers (7A-6, docs/bristlebit-master-plan.md §5.1) ---
# No bash port of doc-check.ps1 yet - PowerShell-only for now (Windows is
# this project's primary dev platform; add a doc-check.sh alongside this
# file once CI actually needs one, 7A-7).

# --- 5. cargo fmt --check (R53) ---
# See check.ps1 section 6 for why this is here as well as in CI.
if ! cargo fmt --all --check >/dev/null; then
    failures+=("the code is not formatted - run: cargo fmt --all")
fi

if [ "${#failures[@]}" -gt 0 ]; then
    echo "check.sh FAILED:"
    for f in "${failures[@]}"; do echo "  - $f"; done
    exit 1
fi

echo "check.sh: all checks passed (note: doc-number check is PowerShell-only for now, see section 4 above)."
exit 0
