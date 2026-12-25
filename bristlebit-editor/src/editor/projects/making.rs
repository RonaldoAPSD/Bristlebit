// editor/projects/making.rs — making a project: an empty one, a copy of a demo,
// or one in a folder that is there already.
//
// It either works completely or leaves nothing behind. `Making` notes every file
// and folder it makes, and takes exactly those away again when something fails. It
// never writes over a file, and never removes a folder with something in it, so
// whatever another program put there meanwhile stays.
//
// `project.ron` comes last. If the computer stops halfway, what is left does not
// look like a project.

use std::io::Write;
use std::path::{Path, PathBuf};

use bristlebit::project::{GameplayLoop, ProjectData, StartResult};
use bristlebit_sim::level::LevelData;

use super::super::grid::LevelGrid;
use super::super::impl_state::game_files;
use super::super::{DEFAULT_LEVEL_H, DEFAULT_LEVEL_W};
use super::names::is_free;
use super::nesting::{why_not_here, why_not_in};
use super::slashes;

/// The first level of an empty project.
const FIRST_LEVEL: &str = "main.level";

/// What a new project begins with.
#[derive(Debug, Clone, PartialEq)]
pub enum StartFrom {
    Empty {
        gameplay_loop: GameplayLoop,
        tile: (u32, u32),
        view: (u32, u32),
    },
    /// A copy of the project in this folder. It brings its own settings.
    CopyOf(PathBuf),
}

/// The settings of an empty project.
fn settings(name: &str, gameplay_loop: GameplayLoop, tile: (u32, u32)) -> ProjectData {
    let mut project = ProjectData::new(name, gameplay_loop);
    project.world_cell = tile;
    // A picture as wide as a tile then covers one cell.
    project.pixels_per_unit = tile.0 as f32;
    project
}

/// Makes a project called `name` in `folder`, which must be free (`is_free`). On
/// `Err` everything is as it was.
pub fn make(name: &str, from: &StartFrom, folder: &Path) -> Result<StartResult, String> {
    if !is_free(folder) {
        return Err(format!("{} has something in it by now.", slashes(folder)));
    }
    if let Some(why) = why_not_in(folder, None) {
        return Err(why);
    }
    let mut making = Making::default();
    let made = match from {
        StartFrom::Empty { gameplay_loop, tile, view } => {
            let project = ProjectData { view: *view, ..settings(name, *gameplay_loop, *tile) };
            making.folder(folder).and_then(|()| making.start(folder, &project))
        }
        StartFrom::CopyOf(demo) => making.copy_of(demo, folder, name),
    };
    made.map(|level| result(folder, name, &level)).map_err(|why| making.undo(why))
}

/// Makes a project of a folder that has something else in it. Only what is missing
/// is written: `project.ron`, and a first level if there is none.
pub fn make_in(folder: &Path) -> Result<StartResult, String> {
    if let Some(why) = why_not_here(folder, None) {
        return Err(why);
    }
    let name = folder.file_name().map_or("Project".into(), |n| n.to_string_lossy().into_owned());
    let project =
        settings(&name, GameplayLoop::RealTime, bristlebit::project::default_world_cell());
    let mut making = Making::default();
    making
        .start(folder, &project)
        .map(|level| result(folder, &name, &level))
        .map_err(|why| making.undo(why))
}

fn result(folder: &Path, name: &str, level: &str) -> StartResult {
    let folder = slashes(folder);
    StartResult {
        level_path: format!("{folder}/{level}"),
        project_folder: folder,
        project_name: name.to_string(),
        note: None,
    }
}

/// Everything one attempt has made so far.
#[derive(Default)]
struct Making {
    files: Vec<PathBuf>,
    folders: Vec<PathBuf>,
}

impl Making {
    /// Makes `folder`, and those above it that are missing.
    fn folder(&mut self, folder: &Path) -> Result<(), String> {
        let missing: Vec<&Path> = folder
            .ancestors()
            .take_while(|dir| !dir.as_os_str().is_empty() && !dir.is_dir())
            .collect();
        for dir in missing.into_iter().rev() {
            match std::fs::create_dir(dir) {
                Ok(()) => self.folders.push(dir.to_path_buf()),
                // Somebody else made it just now, so it is not ours to remove.
                Err(_) if dir.is_dir() => {}
                Err(e) => return Err(format!("The folder {} can't be made: {e}.", slashes(dir))),
            }
        }
        Ok(())
    }

    /// Writes a file that is not there yet.
    fn file(&mut self, path: &Path, contents: &[u8]) -> Result<(), String> {
        let why = |e: std::io::Error| format!("{} can't be written: {e}.", slashes(path));
        let mut file =
            std::fs::File::options().write(true).create_new(true).open(path).map_err(why)?;
        self.files.push(path.to_path_buf());
        file.write_all(contents).and_then(|()| file.sync_all()).map_err(why)
    }

    /// The first level, if there is none, and the settings with it as the start
    /// level. Returns its name.
    fn start(&mut self, folder: &Path, project: &ProjectData) -> Result<String, String> {
        let mut project = project.clone();
        // It has no `project.ron`, so levels in its subfolders do not count yet.
        let there = ProjectData::levels_in(&slashes(folder));
        let level = there.first().and_then(|path| path.rsplit('/').next()).map(str::to_string);
        let level = match level {
            Some(level) => level,
            None => {
                let mut grid = LevelGrid::new(DEFAULT_LEVEL_W, DEFAULT_LEVEL_H);
                grid.name = project.name.clone();
                let text = LevelData::to_ron(&grid.to_level_data())?;
                self.file(&folder.join(FIRST_LEVEL), text.as_bytes())?;
                FIRST_LEVEL.to_string()
            }
        };
        project.start_level = Some(level.clone());
        self.settings(folder, &project)?;
        Ok(level)
    }

    fn settings(&mut self, folder: &Path, project: &ProjectData) -> Result<(), String> {
        let text = project.to_ron().map_err(|e| format!("The settings can't be written: {e}."))?;
        self.file(&folder.join("project.ron"), text.as_bytes())
    }

    /// A demo without its saved games, under another name. Returns the level it
    /// opens on.
    fn copy_of(&mut self, demo: &Path, folder: &Path, name: &str) -> Result<String, String> {
        let from = slashes(demo);
        let mut project = ProjectData::load(&from)
            .map_err(|e| format!("The settings of the demo can't be read: {e}."))?;
        project.name = name.to_string();
        let found = game_files(demo, None);
        if let Some(why) = found.problems.first() {
            return Err(format!("{why}."));
        }
        self.folder(folder)?;
        for dir in &found.folders {
            self.folder(&folder.join(dir))?;
        }
        for file in found.files.iter().filter(|f| *f != Path::new("project.ron")) {
            // Not `fs::copy`: a demo in a folder for programs is read-only, and the
            // copy would be too.
            let contents = std::fs::read(demo.join(file))
                .map_err(|e| format!("{} can't be read: {e}.", slashes(demo.join(file))))?;
            self.file(&folder.join(file), &contents)?;
        }
        self.settings(folder, &project)?;
        let level = bristlebit::start_level::find_level(&slashes(folder), None)?;
        level.map(|found| found.name).ok_or_else(|| "There is no level in the demo.".to_string())
    }

    /// Takes away what this attempt made. Adds to `why` what could not be.
    fn undo(self, why: String) -> String {
        let mut left = Vec::new();
        for file in self.files.iter().rev() {
            if std::fs::remove_file(file).is_err() && file.exists() {
                left.push(slashes(file));
            }
        }
        for folder in self.folders.iter().rev() {
            // Refuses a folder that has something in it.
            if std::fs::remove_dir(folder).is_err() && folder.exists() {
                left.push(slashes(folder));
            }
        }
        if left.is_empty() {
            why
        } else {
            format!("{why} This could not be removed again: {}.", left.join(", "))
        }
    }
}

#[cfg(test)]
#[path = "making_tests.rs"]
mod making_tests;
