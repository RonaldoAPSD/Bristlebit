// editor/impl_state/export.rs — "Export Standalone Game" support.
//
// Split out of impl_state/mod.rs in Phase 7 Part 1f (docs/bristlebit-phase7-plan.md)
// to keep that file under CLAUDE.md's 600-line hard limit — this is a
// self-contained feature (one `EditorState` method plus its own private
// recursive-copy helper) with no behavioral change from being its own file.

use std::path::{Path, PathBuf};

use super::super::panel::PanelId;
use super::EditorState;
use bristlebit_sim::scripting::LogEntry;

impl EditorState {
    pub(super) fn export_game(&mut self) {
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

    /// Exports the project into `<out_dir>/<Project>_Export`: everything
    /// `export_game` does after the folder picker, so it can be tested.
    ///
    /// R133: the Console says SUCCESS only if every part worked. Otherwise
    /// it lists what went wrong, because the game may not run without it.
    pub(super) fn export_to(&mut self, project: &Path, out_dir: &Path) {
        self.panels.show(PanelId::Console);
        let mut problems = Vec::new();

        // The export copies the files on disk, so save the open level first.
        if !self.save() {
            problems.push("The open level could not be saved; its old version was used".into());
        }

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
    let mut copied = Copied::default();
    let this_export = std::fs::canonicalize(out).ok();
    for entry in entries(project, &mut copied.problems) {
        let name = entry.file_name().unwrap_or_default().to_string_lossy().into_owned();
        let game_file = name == "project.ron"
            || name.ends_with(".level")
            || name.ends_with(".palette.ron")
            || name.ends_with(".rhai");
        if name.starts_with('.') {
            continue;
        } else if entry.is_dir() || game_file {
            copy_into(&entry, out, this_export.as_deref(), &mut copied.problems);
        } else {
            copied.left_out.push(name);
        }
    }
    copied
}

/// Copies one file, or a folder and everything in it, into the folder `to`.
/// Carries on after a problem, so the developer sees all of them at once.
fn copy_into(from: &Path, to: &Path, this_export: Option<&Path>, problems: &mut Vec<String>) {
    let name = from.file_name().unwrap_or_default();
    let target = to.join(name);
    let mut failed = |e: std::io::Error| problems.push(format!("Failed to copy {from:?}: {e}"));

    if name.to_string_lossy().starts_with('.') || from.extension().is_some_and(|e| e == "sav") {
        return;
    }
    if !from.is_dir() {
        if let Err(e) = std::fs::copy(from, &target) {
            failed(e);
        }
        return;
    }
    // An export inside the project would otherwise copy itself for ever.
    let is_this_export =
        this_export.is_some() && std::fs::canonicalize(from).ok().as_deref() == this_export;
    if is_this_export || from.join(".standalone").exists() {
        return;
    }
    if let Err(e) = std::fs::create_dir_all(&target) {
        return failed(e);
    }
    for entry in entries(from, problems) {
        copy_into(&entry, &target, this_export, problems);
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
