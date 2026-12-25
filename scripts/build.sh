#!/usr/bin/env bash
# scripts/build.sh - bash twin of build.ps1: builds the two programs a download
# needs, the editor and the player that Export puts in every game.
#
#   bash scripts/build.sh          a release
#   bash scripts/build.sh --dev    while developing
#
# See build.ps1 for why it is two commands.

set -euo pipefail
cd "$(dirname "${BASH_SOURCE[0]}")/.."
kind=release
how=(--release)
if [ "${1:-}" = "--dev" ]; then
    kind=debug
    how=()
fi
cargo build "${how[@]}" -p bristlebit-app
cargo build "${how[@]}" -p bristlebit-player --features program

programs="${CARGO_TARGET_DIR:-target}/$kind"
# So that Export does not call it older than the editor when nothing in it changed.
touch "$programs/bristlebit-player"
ls -lh "$programs/bristlebit" "$programs/bristlebit-player"
