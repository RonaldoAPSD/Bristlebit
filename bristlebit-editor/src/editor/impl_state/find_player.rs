// editor/impl_state/find_player.rs — the program that Export puts in a game.
//
// It is `bristlebit-player`, beside the editor: in a download, and in the same folder
// of `target` during development. Export asks here before it writes anything. It never
// uses another program in its place, and never one that does not fit without a word.

use std::path::{Path, PathBuf};
use std::time::SystemTime;

use bristlebit::player_program::{player_file_name, read_stamp, Build};

/// How to build both programs, from the root of the repository.
const HOW_RELEASE: &str = if cfg!(windows) {
    "powershell -ExecutionPolicy Bypass -File scripts/build.ps1"
} else {
    "bash scripts/build.sh"
};
const HOW_DEV: &str = if cfg!(windows) {
    "powershell -ExecutionPolicy Bypass -File scripts/build.ps1 -Dev"
} else {
    "bash scripts/build.sh --dev"
};

/// A player that fits this editor.
#[derive(Debug, Clone, PartialEq)]
pub(in crate::editor) struct PlayerProgram {
    pub path: PathBuf,
    /// What the developer should know about it all the same.
    pub warnings: Vec<String>,
}

/// Why there is no player to export with.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct NoPlayer {
    /// Short: the Console is a small panel that shows the last lines.
    pub why: String,
    /// Where it was looked for, and how to get one that fits.
    pub help: String,
}

/// The player for the editor program at `editor`, or why there is none to use.
pub(super) fn find_player(editor: &Path) -> Result<PlayerProgram, NoPlayer> {
    let folder = editor.parent().unwrap_or(Path::new(""));
    let path = folder.join(player_file_name());
    let is_developing = folder.ancestors().any(|d| d.file_name().is_some_and(|n| n == "target"));
    // The one that ends up beside this editor.
    let how = if folder.ends_with("debug") { HOW_DEV } else { HOW_RELEASE };
    let get = if is_developing {
        format!("Build it with: {how}")
    } else {
        format!(
            "It comes with Bristlebit, so extract the download again. If you built Bristlebit \
             yourself, build both programs with: {how}"
        )
    };
    let name = player_file_name();
    let refuse = |why: String| {
        let help = format!("Export needs the game player, {name}, in {}. {get}", folder.display());
        NoPlayer { why, help }
    };
    if !path.is_file() {
        return Err(refuse(format!("{name} is missing.")));
    }
    let bytes = std::fs::read(&path).map_err(|e| refuse(format!("{name} can't be read: {e}.")))?;
    let Some(build) = read_stamp(&bytes) else {
        return Err(refuse(format!("{name} is not a game player.")));
    };
    let differences = build.differences(&Build::of_this_program());
    if !differences.is_empty() {
        return Err(refuse(format!(
            "{name} does not fit this editor: it has {}.",
            differences.join(", ")
        )));
    }

    let mut warnings = Vec::new();
    let written = |file: &Path| -> Option<SystemTime> { file.metadata().ok()?.modified().ok() };
    // In a download the times say nothing: whatever extracts it sets them.
    if is_developing
        && written(&path).zip(written(editor)).is_some_and(|(player, editor)| player < editor)
    {
        warnings.push(format!(
            "{name} is older than this editor, so the game may lack your latest changes to the \
             engine. {get}"
        ));
    }
    if build.is_debug {
        warnings.push(format!(
            "{name} is a debug build, so the game will run slowly. For one to give away, build a \
             release with: {HOW_RELEASE} and export from there."
        ));
    }
    Ok(PlayerProgram { path, warnings })
}
