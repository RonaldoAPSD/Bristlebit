// editor/impl_state/export.rs — "Export Standalone Game" support.
//
// Split out of impl_state/mod.rs in Phase 7 Part 1f (docs/bristlebit-phase7-plan.md)
// to keep that file under CLAUDE.md's 600-line hard limit — this is a
// self-contained feature (one `EditorState` method plus its own private
// recursive-copy helper) with no behavioral change from being its own file.

use std::path::{Path, PathBuf};

use super::EditorState;
use bristlebit_sim::scripting::LogEntry;

impl EditorState {
    pub(in crate::editor) fn export_game(&mut self) {
        let Some(project_path) = self.project_folder.clone() else {
            self.console_log.push(LogEntry::error("Cannot export: No project folder open."));
            return;
        };
        let picked = rfd::FileDialog::new()
            .set_title("Export Standalone Game - Pick Destination Folder")
            .pick_folder();
        if let Some(out_dir) = picked {
            self.export_to(Path::new(&project_path), &out_dir);
        }
    }

    /// What is exported is what the files hold: ToolbarAction::Export asks about
    /// unsaved work first.
    ///
    /// Exports the project into `<out_dir>/<Project>_Export`: everything
    /// `export_game` does after the folder picker, so it can be tested.
    ///
    /// R133: the Console says SUCCESS only if every part worked. Otherwise
    /// it lists what went wrong, because the game may not run without it.
    pub(super) fn export_to(&mut self, project: &Path, out_dir: &Path) {
        self.show_console();
        let mut problems = Vec::new();

        #[cfg(debug_assertions)]
        self.console_log.push(LogEntry::warn(
            "Exporting a DEBUG build. For a release build run: cargo build --release, then export from target/release/bristlebit."
        ));

        let project_name = project
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "MyGame".to_string());
        let export_root = out_dir.join(format!("{project_name}_Export"));
        if let Err(e) = std::fs::create_dir_all(&export_root) {
            self.console_log.push(LogEntry::error(format!("Export failed (create dir): {e}")));
            return;
        }

        // 1. The program.
        let mut target_exe = export_root.join(&project_name);
        if cfg!(windows) {
            target_exe.set_extension("exe");
        }
        if let Err(e) = std::env::current_exe().and_then(|exe| std::fs::copy(exe, &target_exe)) {
            problems.push(format!("Failed to copy the program: {e}"));
        }

        // 2. The project's own files.
        let copied = copy_project_files(project, &export_root);
        problems.extend(copied.problems);

        // 3. The marker that makes the copy start as a game.
        if let Err(e) = std::fs::write(export_root.join(".standalone"), "") {
            problems.push(format!("Failed to create marker: {e}"));
        }

        if !copied.left_out.is_empty() {
            self.console_log.push(LogEntry::info(format!(
                "Left out: {} (not game files)",
                copied.left_out.join(", ")
            )));
        }
        if problems.is_empty() {
            self.console_log
                .push(LogEntry::info(format!("SUCCESS: Game exported to {export_root:?}")));
        } else {
            let n = problems.len();
            self.console_log.extend(problems.into_iter().map(LogEntry::error));
            self.console_log.push(LogEntry::error(format!(
                "Export NOT complete, {n} problem(s) above: {export_root:?}"
            )));
        }
    }
}

/// What `copy_project_files` has to say about a copy.
#[derive(Debug, Default)]
pub(crate) struct Copied {
    /// What should have been copied and was not.
    pub problems: Vec<String>,
    /// Files beside `project.ron` that do not look like the game's, by name.
    pub left_out: Vec<String>,
}

/// Copies everything an exported game needs from `project` into `out`:
///
/// - Every folder, whatever its name. There used to be a list of known ones,
///   so levels in `levels/` were skipped without a word (R133).
/// - Beside `project.ron`: the palette, the levels and the scripts (a node
///   graph's script sits next to its level). Any other file there is left
///   out, and named in the result so the developer can see it.
///
/// Never copied, at any depth: hidden files and folders such as `.git`, the
/// developer's own `.sav` files, and exported games, this one included.
pub(crate) fn copy_project_files(project: &Path, out: &Path) -> Copied {
    let this_export = std::fs::canonicalize(out).ok();
    let found = game_files(project, this_export.as_deref());
    let mut copied = Copied { problems: found.problems, left_out: found.left_out };
    // Carries on after a problem, so the developer sees all of them at once.
    let mut note = |what: &Path, done: std::io::Result<()>| {
        if let Err(e) = done {
            copied.problems.push(format!("Failed to copy {:?}: {e}", project.join(what)));
        }
    };
    for folder in &found.folders {
        note(folder, std::fs::create_dir_all(out.join(folder)));
    }
    for file in &found.files {
        note(file, std::fs::copy(project.join(file), out.join(file)).map(|_| ()));
    }
    copied
}

/// What of a project is the game, by the paths inside it. A folder comes before
/// what is in it.
#[derive(Debug, Default)]
pub(crate) struct GameFiles {
    pub folders: Vec<PathBuf>,
    pub files: Vec<PathBuf>,
    pub left_out: Vec<String>,
    pub problems: Vec<String>,
}

/// The rules are above, by `copy_project_files`. The start screen copies the demos
/// with them too.
pub(crate) fn game_files(project: &Path, this_export: Option<&Path>) -> GameFiles {
    let mut found = GameFiles::default();
    for entry in entries(project, &mut found.problems) {
        let name = entry.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let game_file = name == "project.ron"
            || name.ends_with(".level")
            || name.ends_with(".palette.ron")
            || name.ends_with(".rhai");
        if name.starts_with('.') {
            continue;
        } else if entry.is_dir() || game_file {
            look_into(&entry, Path::new(&name), this_export, &mut found);
        } else {
            found.left_out.push(name);
        }
    }
    found
}

/// Notes one file, or a folder and everything in it. `inside` is its path in the
/// project.
fn look_into(from: &Path, inside: &Path, this_export: Option<&Path>, found: &mut GameFiles) {
    let name = from.file_name().unwrap_or_default();
    if name.to_string_lossy().starts_with('.') || from.extension().is_some_and(|e| e == "sav") {
        return;
    }
    if !from.is_dir() {
        found.files.push(inside.to_path_buf());
        return;
    }
    // An export inside the project would otherwise copy itself for ever.
    let is_this_export =
        this_export.is_some() && std::fs::canonicalize(from).ok().as_deref() == this_export;
    if is_this_export || from.join(".standalone").exists() {
        return;
    }
    found.folders.push(inside.to_path_buf());
    for entry in entries(from, &mut found.problems) {
        let name = entry.file_name().unwrap_or_default().to_os_string();
        look_into(&entry, &inside.join(name), this_export, found);
    }
}

/// What is in `folder`, sorted by name so messages come in a steady order.
fn entries(folder: &Path, problems: &mut Vec<String>) -> Vec<PathBuf> {
    let listed: std::io::Result<Vec<PathBuf>> =
        std::fs::read_dir(folder).and_then(|dir| dir.map(|e| Ok(e?.path())).collect());
    let mut paths = listed.unwrap_or_else(|e| {
        problems.push(format!("Failed to read {folder:?}: {e}"));
        Vec::new()
    });
    paths.sort();
    paths
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod export_tests;
