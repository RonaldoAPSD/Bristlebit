// editor/projects/about.rs — what the start screen says about a project: whether
// it is there, how it is played, how many levels it has, when it was saved last,
// and a picture. Reading one can take a moment, so it is done once per project
// (`start_screen`), and not while drawing.
//
// A project can be damaged in any way. What can still be read is shown, and
// `problem` says what cannot.

use std::path::Path;
use std::time::SystemTime;

use bristlebit::files::OnDisk;
use bristlebit::project::ProjectData;
use bristlebit::start_level::{find_level, first_line};
use bristlebit_sim::level::LevelData;

use super::picture::Preview;

pub struct About {
    pub is_there: bool,
    /// What is wrong with it, in a sentence.
    pub problem: Option<String>,
    pub settings: Option<ProjectData>,
    pub levels: usize,
    pub saved: Option<SystemTime>,
    pub picture: Option<Preview>,
}

impl About {
    pub fn read(folder: &str) -> Self {
        let mut about = About {
            is_there: Path::new(folder).is_dir(),
            problem: None,
            settings: None,
            levels: 0,
            saved: None,
            picture: None,
        };
        if !about.is_there {
            return about;
        }
        let found = look(Path::new(folder));
        (about.levels, about.saved) = (found.levels, found.newest);
        match ProjectData::load(folder) {
            Ok(settings) => about.settings = Some(settings),
            Err(e) if ProjectData::exists_in(folder) => {
                let why = e.to_string();
                about.problem = Some(format!("project.ron can't be read: {}.", first_line(&why)));
            }
            Err(_) => {} // a folder with only levels is a project too
        }
        match about.level_to_show(folder) {
            Ok(Some(level)) => {
                let settings = about.settings.as_ref().map(ProjectData::play_settings);
                let cell = settings.unwrap_or_default().world_cell_px();
                about.picture = Some(Preview::of_level(&level, folder, cell));
            }
            Ok(None) => {}
            Err(why) => {
                about.problem.get_or_insert(why);
            }
        }
        about
    }

    /// The level the game starts on, or when there is nothing to see in it, as in
    /// a title screen made by a script, the first one with something.
    fn level_to_show(&self, folder: &str) -> Result<Option<LevelData>, String> {
        /// In how many levels to look.
        const MOST: usize = 8;
        let start = self.settings.as_ref().and_then(|s| s.start_level.as_deref());
        if let Some(name) = start.filter(|name| Path::new(folder).join(name).is_file()) {
            // Found here and not by `find_level`, which would pass a damaged one over.
            LevelData::load(&format!("{folder}/{name}"))
                .map_err(|e| format!("{name} can't be read: {}.", first_line(&e)))?;
        }
        let Some(first) = find_level(folder, None)? else { return Ok(None) };
        if Preview::shows_something(&first.data) {
            return Ok(Some(first.data));
        }
        let others = ProjectData::all_levels_in(folder).into_iter().take(MOST);
        let other = others.filter_map(|path| LevelData::load(&path).ok());
        Ok(Some(other.into_iter().find(Preview::shows_something).unwrap_or(first.data)))
    }
}

#[derive(Default)]
struct Look {
    levels: usize,
    newest: Option<SystemTime>,
    entries: usize,
}

/// When something in the project was saved last. A game that was only played does
/// not count.
pub fn last_saved(folder: &Path) -> Option<SystemTime> {
    look(folder).newest
}

fn look(folder: &Path) -> Look {
    /// Deeper than any project goes. A link back up would never end.
    const DEEPEST: usize = 6;
    /// Somebody may have opened a whole drive.
    const MOST: usize = 20_000;
    fn go(folder: &Path, depth: usize, found: &mut Look) {
        let Ok(entries) = std::fs::read_dir(folder) else { return };
        for entry in entries.flatten() {
            found.entries += 1;
            let name = entry.file_name().to_string_lossy().into_owned();
            let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
            if found.entries > MOST || name.starts_with('.') || name.ends_with(".sav") {
                continue;
            }
            if is_dir {
                if depth < DEEPEST {
                    go(&entry.path(), depth + 1, found);
                }
                continue;
            }
            found.levels += usize::from(name.ends_with(".level"));
            let saved = entry.metadata().and_then(|m| m.modified()).ok();
            found.newest = found.newest.max(saved);
        }
    }
    let mut found = Look::default();
    go(folder, 0, &mut found);
    found
}

#[cfg(test)]
mod tests {
    use super::super::places::DEMOS;
    use super::super::{slashes, test_folder};
    use super::*;
    use bristlebit::project::GameplayLoop;

    #[test]
    fn every_demo_has_something_to_say_and_a_picture() {
        let demos = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("demos");
        for demo in DEMOS {
            let about = About::read(&slashes(demos.join(demo.folder)));
            assert!(about.is_there && about.problem.is_none(), "{:?}", about.problem);
            assert!(about.levels >= 2 && about.saved.is_some(), "{}", demo.name);
            assert!(about.picture.is_some_and(|p| !p.is_empty()), "{}", demo.name);
        }
    }

    /// Each kind of damage, one after the other in the same project. None of them
    /// may stop the start screen, and each is said.
    #[test]
    fn a_damaged_project_says_what_is_wrong() {
        let dir = slashes(test_folder("about_damaged"));
        assert!(!About::read(&format!("{dir}/gone")).is_there);
        let empty = About::read(&dir);
        assert!(empty.is_there && empty.problem.is_none() && empty.picture.is_none());

        ProjectData::new("Game", GameplayLoop::RealTime).save(&dir).unwrap();
        LevelData::empty(8, 8).save(&format!("{dir}/main.level")).unwrap();
        let about = About::read(&dir);
        assert!(about.problem.is_none() && about.picture.is_some_and(|p| p.is_empty()));

        let whole = std::fs::read_to_string(
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../demos/rpg/town.level"),
        )
        .unwrap();
        // Cut off, and with numbers that do not fit together.
        let few_cells = whole.replacen("cells: [", "cells: [9999, -1, ", 1);
        let odd = [
            whole[..whole.len() / 2].to_string(),
            String::new(),
            "\u{0}\u{1}".to_string(),
            few_cells,
            whole.replacen("version: 11", "version: 99", 1),
        ];
        for text in odd {
            std::fs::write(format!("{dir}/main.level"), text).unwrap();
            let about = About::read(&dir);
            assert!(about.problem.is_some_and(|why| why.contains("main.level")));
        }
        // These can be read, and show whatever there is.
        for (from, to) in [("width: ", "width: 9"), ("palette: [", "palette: [], old: [")] {
            std::fs::write(format!("{dir}/main.level"), whole.replace(from, to)).unwrap();
            About::read(&dir);
        }
        std::fs::write(format!("{dir}/project.ron"), "(name: 5").unwrap();
        let about = About::read(&dir);
        assert!(about.problem.is_some_and(|why| why.starts_with("project.ron can't be read")));
    }
}
