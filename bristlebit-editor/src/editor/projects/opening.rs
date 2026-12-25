// editor/projects/opening.rs — which level a project opens on: the one that was
// open last, else the one the game starts on, else the first. One that is gone
// or cannot be read is passed over, and the editor says so.

use std::path::Path;

use bristlebit::files::OnDisk;
use bristlebit::project::{ProjectData, StartResult};
use bristlebit_sim::level::LevelData;

use super::slashes;

/// Whether a folder holds a project: it has settings, or at least a level.
pub fn is_project(folder: &str) -> bool {
    ProjectData::exists_in(folder) || !ProjectData::levels_in(folder).is_empty()
}

/// A level that was found.
pub struct Found {
    /// As the project names it.
    pub name: String,
    pub data: LevelData,
    /// Why the one that should have come first could not be read, in a sentence.
    pub passed_over: Option<String>,
}

/// The names of a project's levels, in the order in which to try them.
fn in_order(folder: &str, last: Option<&str>) -> Vec<String> {
    let levels: Vec<String> = ProjectData::all_levels_in(folder)
        .iter()
        .map(|path| path.strip_prefix(&format!("{folder}/")).unwrap_or(path).to_string())
        .collect();
    let is_there = |name: &str| {
        // A list and a settings file can be changed by hand: nothing outside.
        let is_inside = !name.split(['/', '\\']).any(|part| part == "..");
        is_inside && !Path::new(name).is_absolute() && Path::new(folder).join(name).is_file()
    };
    // Written with other capitals it is the same level on Windows only, and a
    // project may come from there.
    let find = |name: &str| {
        let same = || levels.iter().find(|l| l.eq_ignore_ascii_case(name)).cloned();
        if is_there(name) {
            Some(name.replace('\\', "/"))
        } else {
            same()
        }
    };
    let start = ProjectData::load(folder).ok().and_then(|p| p.start_level);
    let mut order: Vec<String> = Vec::new();
    for name in
        [last, start.as_deref()].into_iter().flatten().filter_map(find).chain(levels.clone())
    {
        if !order.contains(&name) {
            order.push(name);
        }
    }
    order
}

/// The first level that can be read. `Ok(None)` is a project without any.
pub fn find_level(folder: &str, last: Option<&str>) -> Result<Option<Found>, String> {
    let mut problem: Option<String> = None;
    for name in in_order(folder, last) {
        match LevelData::load(&format!("{folder}/{name}")) {
            Ok(data) => {
                return Ok(Some(Found { name, data, passed_over: problem }));
            }
            Err(e) => {
                problem.get_or_insert_with(|| format!("{name} can't be read: {}.", first_line(&e)));
            }
        }
    }
    problem.map_or(Ok(None), Err)
}

/// Enough of a message for one place on the screen.
pub fn first_line(why: &str) -> &str {
    why.lines().next().unwrap_or_default().trim_end_matches('.')
}

/// What the editor needs to open the project in `folder`. Reads only.
pub fn open(folder: &str, last: Option<&str>) -> Result<StartResult, String> {
    if !Path::new(folder).is_dir() {
        return Err(format!("The folder {} is not there.", slashes(folder)));
    }
    let found = find_level(folder, last)?;
    // A project without a level opens with an empty one, which has no file until
    // it is saved.
    let name = found.as_ref().map_or("main.level", |f| &f.name);
    Ok(StartResult {
        level_path: format!("{folder}/{name}"),
        project_folder: folder.to_string(),
        project_name: ProjectData::name_for(folder),
        note: found
            .and_then(|f| f.passed_over.map(|why| format!("{why} {} was opened instead.", f.name))),
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_folder;
    use super::*;
    use bristlebit::project::GameplayLoop;

    fn project(name: &str, levels: &[&str], start: Option<&str>) -> String {
        let dir = slashes(test_folder(&format!("open_{name}")));
        let mut settings = ProjectData::new(name, GameplayLoop::RealTime);
        settings.start_level = start.map(str::to_string);
        settings.save(&dir).unwrap();
        for level in levels {
            let path = Path::new(&dir).join(level);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            LevelData::empty(8, 8).save(&path.to_string_lossy()).unwrap();
        }
        dir
    }
    fn opens(folder: &str, last: Option<&str>) -> String {
        let path = open(folder, last).unwrap().level_path;
        path.strip_prefix(folder).unwrap().trim_start_matches('/').to_string()
    }

    #[test]
    fn a_project_opens_on_the_last_level_or_the_start_or_the_first() {
        let dir = project("order", &["a.level", "b.level", "c.level"], Some("b.level"));
        assert_eq!(opens(&dir, Some("c.level")), "c.level");
        assert_eq!(opens(&dir, Some("gone.level")), "b.level");
        assert_eq!(opens(&dir, None), "b.level");
        assert_eq!(opens(&dir, Some("../open_order/c.level")), "b.level", "nothing outside");
        assert_eq!(opens(&dir, Some("C.LEVEL")).to_lowercase(), "c.level");
        std::fs::remove_file(Path::new(&dir).join("b.level")).unwrap();
        assert_eq!(opens(&dir, None), "a.level");
    }

    #[test]
    fn levels_in_subfolders_are_found() {
        let dir = project("deep", &["act2/town.level", "act1/town.level"], None);
        assert_eq!(opens(&dir, None), "act1/town.level");
        assert_eq!(opens(&dir, Some("act2/town.level")), "act2/town.level");
    }

    #[test]
    fn a_level_that_cannot_be_read_is_passed_over_and_named() {
        let dir = project("damaged", &["a.level", "b.level"], Some("b.level"));
        std::fs::write(format!("{dir}/b.level"), "(version: 11, name: \"B").unwrap();
        let result = open(&dir, None).unwrap();
        assert!(result.level_path.ends_with("a.level"));
        let note = result.note.unwrap();
        assert!(note.contains("b.level can't be read") && note.contains("a.level"), "{note}");
        std::fs::write(format!("{dir}/a.level"), "").unwrap();
        assert!(open(&dir, None).unwrap_err().contains("b.level can't be read"));
    }

    #[test]
    fn a_project_without_levels_opens_and_nothing_is_written() {
        let dir = project("none", &[], None);
        let before = std::fs::read_dir(&dir).unwrap().count();
        let result = open(&dir, None).unwrap();
        assert!(result.level_path.ends_with("main.level"));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), before);
        assert!(open(&format!("{dir}/gone"), None).unwrap_err().contains("not there"));
    }
}
