// start_level.rs — which level of a project comes first.
//
// Everything that starts a saved game asks here: Play on the start screen, and an
// exported game on a player's computer (`bristlebit-player`). So both begin with the
// same level. The editor asks too, with the level that was open last.

use std::path::Path;

use bristlebit_sim::level::LevelData;

use crate::files::OnDisk;
use crate::project::ProjectData;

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

/// Why a saved game cannot be started.
#[derive(Debug, Clone, PartialEq)]
pub enum CannotPlay {
    /// There is no level at all, or the folder is not there.
    NoLevel,
    /// The level it starts on is damaged. In a sentence, with the level's name.
    Damaged(String),
}

/// The level that the game in `folder` starts on. If that one is damaged it is not
/// replaced by another, because that would not be the game.
pub fn level_to_play(folder: &str) -> Result<LevelData, CannotPlay> {
    match find_level(folder, None) {
        Ok(Some(Found { data, passed_over: None, .. })) => Ok(data),
        Ok(Some(Found { passed_over: Some(why), .. })) | Err(why) => Err(CannotPlay::Damaged(why)),
        Ok(None) => Err(CannotPlay::NoLevel),
    }
}

/// The same for a game that is exported: also `Damaged` when its settings cannot be read.
/// Without them it would start on some other level, and with the wrong rules.
pub fn exported_level(folder: &str) -> Result<LevelData, CannotPlay> {
    if ProjectData::exists_in(folder) {
        ProjectData::load(folder).map_err(|e| {
            let why = e.to_string();
            CannotPlay::Damaged(format!("project.ron can't be read: {}.", first_line(&why)))
        })?;
    }
    level_to_play(folder)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::GameplayLoop;

    /// A project of its own for each test, with the levels named.
    fn project(name: &str, levels: &[&str], start: Option<&str>) -> String {
        let dir = std::env::temp_dir()
            .join(format!("bristlebit-{}", std::process::id()))
            .join(format!("start_{name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let dir = dir.to_string_lossy().replace('\\', "/");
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
    fn plays(folder: &str) -> String {
        let path = level_to_play(folder).unwrap().path;
        path.strip_prefix(folder).unwrap().trim_start_matches('/').to_string()
    }

    #[test]
    fn a_game_starts_on_its_start_level_also_in_a_subfolder() {
        let levels = ["a.level", "acts/one.level", "title.level"];
        assert_eq!(plays(&project("named", &levels, Some("title.level"))), "title.level");
        assert_eq!(plays(&project("below", &levels, Some("acts/one.level"))), "acts/one.level");
        // Written on Windows, by hand.
        assert_eq!(plays(&project("slash", &levels, Some("acts\\one.level"))), "acts/one.level");
    }

    #[test]
    fn without_a_start_level_it_is_the_first_by_name() {
        assert_eq!(plays(&project("none", &["b.level", "a.level"], None)), "a.level");
        assert_eq!(plays(&project("gone", &["b.level"], Some("main.level"))), "b.level");
        assert_eq!(
            plays(&project("deep", &["act2/x.level", "act1/x.level"], None)),
            "act1/x.level"
        );
        // A folder with only levels is a project too.
        let bare = project("bare", &["b.level", "a.level"], None);
        std::fs::remove_file(format!("{bare}/project.ron")).unwrap();
        assert_eq!(plays(&bare), "a.level");
    }

    #[test]
    fn a_damaged_start_level_is_not_replaced_by_another() {
        let dir = project("damaged", &["a.level", "title.level"], Some("title.level"));
        std::fs::write(format!("{dir}/title.level"), "(version: 11, name: \"T").unwrap();
        let Err(CannotPlay::Damaged(why)) = level_to_play(&dir) else { panic!("it played") };
        assert!(why.starts_with("title.level can't be read"), "{why}");
    }

    #[test]
    fn a_folder_without_levels_has_nothing_to_play() {
        let dir = project("empty", &[], Some("main.level"));
        assert_eq!(level_to_play(&dir).err(), Some(CannotPlay::NoLevel));
        assert_eq!(level_to_play(&format!("{dir}/gone")).err(), Some(CannotPlay::NoLevel));
    }
}
