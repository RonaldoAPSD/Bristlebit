// editor/projects/nesting.rs — no project inside another one (R232). A level belongs
// to the nearest `project.ron` above it, so a second one in between would take
// levels, scripts and saves away from the project around it.
//
// Only a `project.ron` makes a folder count here. One stray level in Documents must
// not make a project of everything in it.
//
// Projects that are inside another one already can still be opened.

use std::collections::VecDeque;
use std::path::{Path, PathBuf};

use bristlebit::project::ProjectData;

use super::slashes;

/// The real path of a folder, also of one that does not exist yet.
fn real(path: &Path) -> PathBuf {
    let there = path.ancestors().find_map(|dir| Some((dir, std::fs::canonicalize(dir).ok()?)));
    let Some((dir, found)) = there else { return path.to_path_buf() };
    path.strip_prefix(dir).map_or(found.clone(), |rest| found.join(rest))
}

/// Whether `folder` is `dir` or somewhere in it.
pub fn is_in(dir: &Path, folder: &Path) -> bool {
    real(folder).starts_with(real(dir))
}

/// The nearest project that `folder` is in. Not `folder` itself.
pub fn project_around(folder: &Path) -> Option<String> {
    let above = |path: &Path| {
        let mut above = path.ancestors().skip(1).filter(|dir| !dir.as_os_str().is_empty());
        above.find(|dir| dir.join("project.ron").is_file()).map(slashes)
    };
    // As it was picked, or else through the links in it.
    above(folder).or_else(|| above(&real(folder)))
}

/// The projects somewhere in `folder`, by their folders, those higher up first.
pub fn projects_within(folder: &Path) -> Vec<String> {
    /// Deeper, or in more folders than this, nobody means to find a project.
    const DEEPEST: usize = 4;
    const MOST: usize = 10_000;
    let mut found = Vec::new();
    let mut waiting = VecDeque::from([(folder.to_path_buf(), 0)]);
    let mut looked_at = 0;
    while let Some((dir, depth)) = waiting.pop_front() {
        let Ok(entries) = std::fs::read_dir(&dir) else { continue };
        let mut inside: Vec<PathBuf> = Vec::new();
        for entry in entries.flatten() {
            looked_at += 1;
            let hidden = entry.file_name().to_string_lossy().starts_with('.');
            // `file_type` does not follow links, so a link cannot loop.
            if !hidden && entry.file_type().is_ok_and(|t| t.is_dir()) {
                inside.push(entry.path());
            }
        }
        inside.sort();
        for dir in inside {
            if dir.join("project.ron").is_file() {
                found.push(slashes(&dir));
            } else if depth + 1 < DEEPEST {
                waiting.push_back((dir, depth + 1));
            }
        }
        if looked_at > MOST {
            break;
        }
    }
    found
}

/// Why no project can be made somewhere in `place`, in a sentence or two. `demos` is
/// the folder of the samples.
pub fn why_not_in(place: &Path, demos: Option<&Path>) -> Option<String> {
    if demos.is_some_and(|demos| is_in(demos, place)) {
        return Some("That is the folder of the samples, and they stay as they are.".to_string());
    }
    // `place` itself may be the project.
    let project = project_around(&place.join("new"))?;
    let name = ProjectData::name_for(&project);
    Some(format!("That place is in the project {name}. A project can't be inside another one."))
}

/// Why `folder` cannot become a project itself.
pub fn why_not_here(folder: &Path, demos: Option<&Path>) -> Option<String> {
    if let Some(why) = why_not_in(folder, demos) {
        return Some(why);
    }
    let inside = projects_within(folder);
    let names: Vec<String> = inside.iter().take(3).map(|p| ProjectData::name_for(p)).collect();
    let more = match inside.len().saturating_sub(names.len()) {
        0 => String::new(),
        n => format!(" and {n} more"),
    };
    (!inside.is_empty()).then(|| {
        format!(
            "There are projects in that folder, so it can't become one: {}{more}. Open one of \
             them.",
            names.join(", ")
        )
    })
}

#[cfg(test)]
mod tests {
    use super::super::test_folder;
    use super::*;
    use bristlebit::project::GameplayLoop;

    fn project(folder: &Path, name: &str) {
        std::fs::create_dir_all(folder).unwrap();
        ProjectData::new(name, GameplayLoop::RealTime).save(&slashes(folder)).unwrap();
    }

    #[test]
    fn r232_what_is_inside_what() {
        let dir = test_folder("nesting");
        project(&dir.join("games/outer"), "Outer");
        project(&dir.join("games/outer/a/inner"), "Inner");
        std::fs::create_dir_all(dir.join("games/outer/scripts")).unwrap();
        let around = |p: &str| project_around(&dir.join(p)).map(|p| ProjectData::name_for(&p));
        assert_eq!(around("games/outer/scripts").as_deref(), Some("Outer"));
        assert_eq!(around("games/outer/not/there/yet").as_deref(), Some("Outer"));
        assert_eq!(around("games/outer/a/inner").as_deref(), Some("Outer"));
        assert_eq!(around("games/outer/a/inner/x").as_deref(), Some("Inner"), "the nearest");
        assert_eq!(around("games/outer"), None, "it is not in itself");
        assert_eq!(around("games/outer_2/x"), None);
        assert_eq!(projects_within(&dir), [slashes(dir.join("games/outer"))]);
        assert!(why_not_in(&dir.join("games"), None).is_none(), "beside it is fine");
        assert!(why_not_in(&dir.join("games/outer"), None).is_some());
        assert!(why_not_here(&dir.join("games"), None).unwrap().contains("Outer"));
        // A stray level makes no project of what is around it.
        std::fs::write(dir.join("stray.level"), "").unwrap();
        assert!(why_not_in(&dir.join("elsewhere"), None).is_none());
        // Of two folders that begin alike only one is that of the samples.
        let demos = dir.join("demos");
        std::fs::create_dir_all(demos.join("rpg")).unwrap();
        assert!(why_not_in(&demos.join("rpg/new"), Some(&demos)).is_some());
        assert!(why_not_in(&dir.join("demos_of_mine"), Some(&demos)).is_none());
    }
}
