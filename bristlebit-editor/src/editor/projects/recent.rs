// editor/projects/recent.rs — the projects the user made or opened, newest first.
//
// They are in `recent_projects.ron`, beside the editor's own settings
// (`prefs.rs`) and not in the same file: an open editor writes its settings back
// as it knows them, and would take away what another one has added here.
//
// For the same reason every change reads the file, changes it and writes it at
// once (`RecentStore::change`).

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use bristlebit::files::{file_key, write_file};
use bristlebit::project::ProjectData;
use serde::{Deserialize, Serialize};

use super::super::prefs::user_prefs_path;
use super::slashes;

/// How many are kept. The oldest go first.
const MOST: usize = 200;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentProject {
    /// The whole path, with `/`.
    pub folder: String,
    /// What it was called last, for when the folder is gone.
    pub name: String,
    /// When it was made or opened last, in seconds since 1970.
    pub opened: u64,
    /// The level that was open last, as the project names it.
    pub level: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct RecentList {
    pub projects: Vec<RecentProject>,
    /// Old `Projects` folders whose projects have been put in the list. Once is
    /// enough: what the user takes away must stay away.
    pub looked_in: Vec<String>,
}

/// One spelling for each folder, also for one that is gone.
fn key(folder: &str) -> String {
    let key = slashes(file_key(folder)).trim_end_matches('/').to_string();
    if cfg!(windows) {
        key.to_lowercase()
    } else {
        key
    }
}

pub fn seconds(at: SystemTime) -> u64 {
    at.duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

impl RecentList {
    fn position(&self, folder: &str) -> Option<usize> {
        let key_of = key(folder);
        self.projects.iter().position(|p| key(&p.folder) == key_of)
    }
    pub fn find(&self, folder: &str) -> Option<&RecentProject> {
        self.position(folder).map(|n| &self.projects[n])
    }

    /// A project was made or opened. It goes to the top, once.
    pub fn opened(&mut self, folder: &str, name: &str, when: u64) {
        let mut project = match self.position(folder) {
            Some(n) => self.projects.remove(n),
            None => RecentProject { folder: full(folder), ..Default::default() },
        };
        project.name = name.to_string();
        project.opened = when;
        self.projects.insert(0, project);
        self.projects.truncate(MOST);
    }

    /// Takes it off the list. The folder is not touched.
    pub fn remove(&mut self, folder: &str) {
        if let Some(n) = self.position(folder) {
            self.projects.remove(n);
        }
    }

    /// Which level of a project is open now. Not for one that is not listed.
    pub fn is_on_level(&mut self, folder: &str, level: &str) {
        if let Some(n) = self.position(folder) {
            self.projects[n].level = Some(level.to_string());
        }
    }

    /// Adds what is in a folder where the editor used to put projects, dated by
    /// when each was saved last. Does nothing the second time. The projects stay
    /// where they are.
    pub fn look_in_old(&mut self, dir: &Path) {
        let there = full(&dir.to_string_lossy());
        if !dir.is_dir() || self.looked_in.iter().any(|d| key(d) == key(&there)) {
            return;
        }
        for name in ProjectData::find_projects(&there) {
            let folder = format!("{there}/{name}");
            if self.position(&folder).is_none() {
                let opened = super::about::last_saved(Path::new(&folder)).map_or(0, seconds);
                let name = ProjectData::name_for(&folder);
                self.projects.push(RecentProject { folder, name, opened, level: None });
            }
        }
        self.looked_in.push(there);
        // Newest first. A stable sort, so equal ones stay in the order of their names.
        self.projects.sort_by_key(|p| std::cmp::Reverse(p.opened));
    }
}

/// The whole path of a folder, however it was named.
pub fn full(folder: &str) -> String {
    let path = std::path::absolute(folder).unwrap_or_else(|_| PathBuf::from(folder));
    let text = slashes(path);
    let short = text.trim_end_matches('/');
    // `C:` alone is not a folder, and neither is nothing.
    if short.is_empty() || short.ends_with(':') {
        text
    } else {
        short.to_string()
    }
}

/// Where the list is kept.
pub enum RecentStore {
    /// Nowhere: for tests, and for a computer with no place for settings.
    InMemory(RecentList),
    File(PathBuf),
}

impl Default for RecentStore {
    fn default() -> Self {
        RecentStore::InMemory(RecentList::default())
    }
}

impl RecentStore {
    /// The user's own list. Only `bristlebit-app` asks for it.
    pub fn user() -> Self {
        user_prefs_path()
            .map(|prefs| RecentStore::File(prefs.with_file_name("recent_projects.ron")))
            .unwrap_or_default()
    }

    /// The list as it is now. One that cannot be read is empty.
    pub fn load(&self) -> RecentList {
        match self {
            RecentStore::InMemory(list) => list.clone(),
            RecentStore::File(path) => read(path).unwrap_or_default(),
        }
    }

    /// A project was opened without the start screen, by the path of a level. The
    /// demos are not listed: the start screen only makes copies of them.
    pub fn note_project(&mut self, folder: &str, demos: Option<&Path>) -> Result<(), String> {
        let whole = full(folder);
        let is_demo = demos.is_some_and(|dir| key(&whole).starts_with(&(key(&slashes(dir)) + "/")));
        if is_demo || !ProjectData::exists_in(&whole) {
            return Ok(());
        }
        let name = ProjectData::name_for(&whole);
        self.change(|list| list.opened(&whole, &name, seconds(SystemTime::now())))
    }

    /// Changes the list and keeps it. `Err` says why it could not be kept.
    pub fn change(&mut self, change: impl FnOnce(&mut RecentList)) -> Result<(), String> {
        let path = match self {
            RecentStore::InMemory(list) => {
                change(list);
                return Ok(());
            }
            RecentStore::File(path) => path,
        };
        let mut list = match read(path) {
            Ok(list) => list,
            Err(why) => {
                // Somebody may still get their list out of it by hand.
                let aside = path.with_extension("ron.damaged");
                std::fs::rename(&*path, aside)
                    .map_err(|e| format!("the list can't be read ({why}) or put aside: {e}"))?;
                RecentList::default()
            }
        };
        let before = list.clone();
        change(&mut list);
        if list == before {
            return Ok(());
        }
        if let Some(folder) = path.parent() {
            std::fs::create_dir_all(folder).map_err(|e| e.to_string())?;
        }
        let text = ron::ser::to_string_pretty(&list, ron::ser::PrettyConfig::default())
            .map_err(|e| e.to_string())?;
        write_file(&*path, text).map_err(|e| e.to_string())
    }
}

/// `Ok` with an empty list when there is no file yet.
fn read(path: &Path) -> Result<RecentList, String> {
    match std::fs::read_to_string(path) {
        Ok(text) => ron::from_str(&text).map_err(|e| e.to_string()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(RecentList::default()),
        Err(e) => Err(e.to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::super::test_folder;
    use super::*;
    use bristlebit::project::GameplayLoop;

    fn folders(list: &RecentList) -> Vec<&str> {
        list.projects.iter().map(|p| p.name.as_str()).collect()
    }

    #[test]
    fn a_folder_is_listed_once_however_it_is_named() {
        let dir = test_folder("once");
        std::fs::create_dir_all(dir.join("game")).unwrap();
        std::fs::create_dir_all(dir.join("other")).unwrap();
        let at = |p: PathBuf| p.to_string_lossy().into_owned();
        let mut list = RecentList::default();
        list.opened(&at(dir.join("game")), "Game", 1);
        list.opened(&at(dir.join("other")), "Other", 2);
        list.opened(&format!("{}/", at(dir.join("other/../game"))), "Game", 3);
        assert_eq!(folders(&list), ["Game", "Other"], "and the newest is first");
        list.is_on_level(&at(dir.join("game")), "town.level");
        list.opened(&at(dir.join("game")), "Game 2", 4);
        assert_eq!(list.projects[0].level.as_deref(), Some("town.level"), "kept");
        // Also when the folder is gone.
        std::fs::remove_dir(dir.join("game")).unwrap();
        list.opened(&at(dir.join("game")), "Game 3", 5);
        assert_eq!(folders(&list), ["Game 3", "Other"]);
        list.remove(&at(dir.join("game")));
        assert_eq!(folders(&list), ["Other"]);
    }

    #[test]
    fn a_project_opened_by_a_path_is_listed_and_a_demo_is_not() {
        let dir = test_folder("by_path");
        for name in ["demos/rpg", "game", "loose"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            if name != "loose" {
                let folder = dir.join(name).to_string_lossy().into_owned();
                ProjectData::new(name, GameplayLoop::RealTime).save(&folder).unwrap();
            }
        }
        let mut store = RecentStore::default();
        for name in ["demos/rpg", "game", "loose", "game"] {
            let folder = dir.join(name).to_string_lossy().into_owned();
            store.note_project(&folder, Some(&dir.join("demos"))).unwrap();
        }
        assert_eq!(folders(&store.load()), ["game"], "and a single level is no project");
    }

    #[test]
    fn two_editors_do_not_take_away_what_the_other_added() {
        let file = test_folder("two").join("settings/recent_projects.ron");
        let mut one = RecentStore::File(file.clone());
        let mut two = RecentStore::File(file);
        one.change(|l| l.opened("a", "A", 1)).unwrap();
        two.change(|l| l.opened("b", "B", 2)).unwrap();
        one.change(|l| l.is_on_level("a", "x.level")).unwrap();
        assert_eq!(folders(&two.load()), ["B", "A"]);
    }

    #[test]
    fn a_damaged_list_is_put_aside_and_never_written_over() {
        let dir = test_folder("damaged");
        let file = dir.join("recent_projects.ron");
        std::fs::write(&file, "(projects: [(folder: \"C:/mine\"").unwrap();
        let mut store = RecentStore::File(file.clone());
        assert_eq!(store.load(), RecentList::default());
        store.change(|l| l.opened("a", "A", 1)).unwrap();
        assert_eq!(folders(&store.load()), ["A"]);
        let aside = std::fs::read_to_string(dir.join("recent_projects.ron.damaged")).unwrap();
        assert!(aside.contains("C:/mine"));
    }

    #[test]
    fn projects_in_the_old_folder_are_listed_once_and_stay_there() {
        let dir = test_folder("old").join("Projects");
        for name in ["front", "qatest"] {
            std::fs::create_dir_all(dir.join(name)).unwrap();
            ProjectData::new(name, GameplayLoop::RealTime)
                .save(&dir.join(name).to_string_lossy())
                .unwrap();
        }
        std::fs::create_dir_all(dir.join("notes")).unwrap();
        let mut list = RecentList::default();
        list.look_in_old(&dir);
        let mut names = folders(&list);
        names.sort_unstable();
        assert_eq!(names, ["front", "qatest"], "and not a folder without a project");
        assert!(list.projects.iter().all(|p| p.opened > 0));
        list.remove(&dir.join("front").to_string_lossy());
        list.look_in_old(&dir);
        assert_eq!(folders(&list), ["qatest"], "what was taken away stays away");
        assert!(dir.join("front/project.ron").exists());
    }
}
