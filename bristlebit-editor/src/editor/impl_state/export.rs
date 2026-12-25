// editor/impl_state/export.rs — "Export Standalone Game" support.
//
// Split out of impl_state/mod.rs in Phase 7 Part 1f (docs/bristlebit-phase7-plan.md)
// to keep that file under CLAUDE.md's 600-line hard limit — this is a
// self-contained feature (one `EditorState` method plus its own private
// recursive-copy helper) with no behavioral change from being its own file.

use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use bristlebit::files::OnDisk;
use bristlebit::level_source::FsLevelSource;
use bristlebit::play::short_message;
use bristlebit::start_level::{first_line, level_to_play, CannotPlay};
use bristlebit_sim::level::LevelData;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::simulation::check::{check_level, check_scripts};

use super::find_player::{find_player, PlayerProgram};
use super::EditorState;

impl EditorState {
    /// The player program, which has to be there before anything is written, and before
    /// the user is asked anything. If it is not, the Console says why.
    pub(in crate::editor) fn player_to_export(&mut self) -> Option<PlayerProgram> {
        let found = find_player(&self.program);
        if let Err(none) = &found {
            self.show_console();
            self.console_log.push(LogEntry::info(&none.help));
            self.console_log.push(LogEntry::error(format!("Nothing was exported. {}", none.why)));
        }
        found.ok()
    }

    pub(in crate::editor) fn export_game(&mut self) {
        let Some(project_path) = self.project_folder.clone() else {
            self.console_log.push(LogEntry::error("Cannot export: No project folder open."));
            return;
        };
        let Some(player) = self.player_to_export() else { return };
        let picked = rfd::FileDialog::new()
            .set_title("Export Standalone Game - Pick Destination Folder")
            .pick_folder();
        if let Some(out_dir) = picked {
            self.export_to(Path::new(&project_path), &out_dir, &player);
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
    pub(super) fn export_to(&mut self, project: &Path, out_dir: &Path, player: &PlayerProgram) {
        self.show_console();
        let mut problems = Vec::new();
        self.console_log.extend(player.warnings.iter().map(LogEntry::warn));

        let project_name = project
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "MyGame".to_string());
        let export_root = out_dir.join(format!("{project_name}_Export"));
        if let Err(e) = std::fs::create_dir_all(&export_root) {
            self.console_log.push(LogEntry::error(format!("Export failed (create dir): {e}")));
            return;
        }

        // 1. The program. The end is added to the name and does not replace a part of
        // it, or a project called "game 1.5" would become "game 1.exe".
        let program = format!("{project_name}{}", std::env::consts::EXE_SUFFIX);
        if let Err(e) = std::fs::copy(&player.path, export_root.join(&program)) {
            problems.push(format!("Failed to copy the program: {e}"));
        }

        // 2. The project's own files.
        let copied = copy_project_files(project, &export_root);
        problems.extend(copied.problems);

        // 3. The marker, by which an export inside a project is known (`look_into`).
        if let Err(e) = std::fs::write(export_root.join(MARKER), "") {
            problems.push(format!("Failed to create marker: {e}"));
        }

        // 4. Whether it has a level to start on, asked as the player asks it.
        match level_to_play(&export_root.to_string_lossy()) {
            Ok(_) => {}
            Err(CannotPlay::NoLevel) => {
                problems.push("The game can't start: there is no level in it.".to_string());
            }
            Err(CannotPlay::Damaged(why)) => problems.push(format!("The game can't start: {why}")),
        }
        let is_whole = problems.is_empty();

        // 5. Whether what is in it works together (R244).
        problems.extend(wrong_in_game(&export_root, &copied.files));

        if !copied.left_out.is_empty() {
            self.console_log.push(LogEntry::info(format!(
                "Left out: {} (not game files)",
                copied.left_out.join(", ")
            )));
        }
        let mut belongs = copied.files;
        belongs.extend([PathBuf::from(program), PathBuf::from(MARKER)]);
        let others = other_files(&export_root, &belongs);
        if !others.is_empty() {
            self.console_log.push(LogEntry::warn(format!(
                "Already in the folder, and not part of the project: {}. Nothing was deleted. \
                 Remove what the game does not need before you give it away.",
                some_of(&others)
            )));
        }
        let place = export_root.display();
        if problems.is_empty() {
            self.console_log.push(LogEntry::info(format!("SUCCESS: Game exported to {place}")));
        } else {
            let n = problems.len();
            self.console_log.extend(problems.into_iter().map(LogEntry::error));
            self.console_log.push(LogEntry::error(match is_whole {
                true => format!("Exported, but the game has {n} problem(s), above: {place}"),
                false => format!("Export NOT complete, {n} problem(s) above: {place}"),
            }));
        }
    }
}

/// Every script that does not compile, every script that is not there and every way to
/// a level that is not there, in the exported game at `root`. Each only once, however
/// many objects have it.
fn wrong_in_game(root: &Path, files: &[PathBuf]) -> Vec<String> {
    let folder = root.to_string_lossy().replace('\\', "/");
    let ending = |end: &str| -> Vec<String> {
        let names = files.iter().map(|f| f.to_string_lossy().replace('\\', "/"));
        names.filter(|name| name.ends_with(end)).collect()
    };
    let full = |name: &String| format!("{folder}/{name}");
    let mut found = Vec::new();
    let mut note = |text: &str| {
        let text = short_message(text, &folder).unwrap_or_default();
        if !text.is_empty() && !found.contains(&text) {
            found.push(text);
        }
    };
    let scripts: Vec<String> = ending(".rhai").iter().map(full).collect();
    for text in check_scripts(&scripts, &full(&"any.level".into()), Box::new(FsLevelSource)) {
        note(&text);
    }
    for name in ending(".level") {
        match LevelData::load(&full(&name)) {
            Ok(level) => {
                for text in check_level(level, Box::new(FsLevelSource)) {
                    // Those about a script say which one, and are the same everywhere.
                    let is_script = text.starts_with("Compile");
                    note(&if is_script { text } else { format!("{name}: {text}") });
                }
            }
            Err(why) => note(&format!("{name} can't be read: {}", first_line(&why))),
        }
    }
    found
}

/// The empty file that says a folder holds an exported game.
const MARKER: &str = ".standalone";

/// The files in an exported game that are not in `belongs`, by their paths inside it:
/// from an earlier export, or a saved game of somebody who tried it. Links are not
/// followed.
fn other_files(root: &Path, belongs: &[PathBuf]) -> Vec<String> {
    // Windows keeps the old spelling of a name when a file is written over.
    let same = |path: &Path| {
        let name = path.to_string_lossy().replace('\\', "/");
        if cfg!(windows) {
            name.to_lowercase()
        } else {
            name
        }
    };
    let belongs: BTreeSet<String> = belongs.iter().map(|path| same(path)).collect();
    let mut found = Vec::new();
    let mut folders = vec![PathBuf::new()];
    while let Some(folder) = folders.pop() {
        let Ok(entries) = std::fs::read_dir(root.join(&folder)) else { continue };
        for entry in entries.flatten() {
            let path = folder.join(entry.file_name());
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                folders.push(path);
            } else if !belongs.contains(&same(&path)) {
                found.push(path.to_string_lossy().replace('\\', "/"));
            }
        }
    }
    found.sort();
    found
}

/// The names in one sentence, or as many as somebody can still read.
fn some_of(names: &[String]) -> String {
    const MOST: usize = 20;
    let shown = names[..names.len().min(MOST)].join(", ");
    match names.len().saturating_sub(MOST) {
        0 => shown,
        more => format!("{shown} and {more} more"),
    }
}

/// What `copy_project_files` has to say about a copy.
#[derive(Debug, Default)]
pub(crate) struct Copied {
    /// What should have been copied and was not.
    pub problems: Vec<String>,
    /// Files beside `project.ron` that do not look like the game's, by name.
    pub left_out: Vec<String>,
    /// The game's own files, by their paths inside it.
    pub files: Vec<PathBuf>,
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
    let mut copied =
        Copied { problems: found.problems, left_out: found.left_out, files: found.files };
    // Carries on after a problem, so the developer sees all of them at once.
    let problems = &mut copied.problems;
    let mut note = |what: &Path, done: std::io::Result<()>| {
        if let Err(e) = done {
            problems.push(format!("Failed to copy {}: {e}", project.join(what).display()));
        }
    };
    for folder in &found.folders {
        note(folder, std::fs::create_dir_all(out.join(folder)));
    }
    for file in &copied.files {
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
    if is_this_export || from.join(MARKER).exists() {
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
        problems.push(format!("Failed to read {}: {e}", folder.display()));
        Vec::new()
    });
    paths.sort();
    paths
}

#[cfg(test)]
#[path = "export_tests.rs"]
mod export_tests;
