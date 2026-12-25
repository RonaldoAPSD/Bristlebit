# scripts/build.ps1 - builds the two programs a download needs: the editor
# (bristlebit) and the player that Export puts in every game
# (bristlebit-player). From the root of the repository:
#
#   powershell -ExecutionPolicy Bypass -File scripts/build.ps1         a release
#   powershell -ExecutionPolicy Bypass -File scripts/build.ps1 -Dev    while developing
#
# Two commands, on purpose. Built in one, Cargo would give the libraries they
# share the features of both, and the editor's could end up in every game. Cargo
# leaves the player out of a build of everything for the same reason (see
# bristlebit-player/Cargo.toml).
#
# scripts/build.sh is the same for Linux. Plain ASCII, as in check.ps1.

param([switch]$Dev)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$kind = if ($Dev) { "debug" } else { "release" }
# The outer @( ) keeps it a list. A single text would be passed on letter by letter.
$how = @(if (-not $Dev) { "--release" })

Push-Location $root
try {
    & cargo build @how -p bristlebit-app
    if ($LASTEXITCODE -ne 0) { Write-Host "The editor was not built." -ForegroundColor Red; exit 1 }
    & cargo build @how -p bristlebit-player --features program
    if ($LASTEXITCODE -ne 0) { Write-Host "The player was not built." -ForegroundColor Red; exit 1 }

    $target = if ($env:CARGO_TARGET_DIR) { $env:CARGO_TARGET_DIR } else { Join-Path $root "target" }
    $player = Join-Path $target "$kind/bristlebit-player.exe"
    # Cargo leaves a program alone when nothing in it changed. Export warns about a
    # player that is older than the editor, and this one was looked at just now.
    (Get-Item $player).LastWriteTime = Get-Date
    foreach ($name in @("bristlebit.exe", "bristlebit-player.exe")) {
        $file = Get-Item (Join-Path $target "$kind/$name")
        Write-Host ("{0}  {1:N1} MB" -f $file.FullName, ($file.Length / 1MB))
    }
} finally {
    Pop-Location
}
exit 0
