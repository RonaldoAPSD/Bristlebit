// editor/projects/places.rs — where projects go, and where the demos are.

use std::path::{Path, PathBuf};

use super::slashes;

/// A game that comes with Bristlebit. It is only ever copied.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Demo {
    /// Its folder in `demos/`.
    pub folder: &'static str,
    pub name: &'static str,
    /// What kind of game it is, for the samples on the start screen.
    pub kind: &'static str,
    /// What is in it, in a few words.
    pub has: &'static str,
    pub about: &'static str,
    /// What a small part of its `preview.png` shows: the pixel in the middle of it.
    pub look_at: (f32, f32),
}

pub const DEMOS: [Demo; 4] = [
    Demo {
        folder: "rpg",
        name: "Emberfall",
        kind: "RPG, sprites",
        has: "town, talk, battles",
        about: "A small town, a hero, people to talk to and battles in turns.",
        look_at: (395.0, 95.0),
    },
    Demo {
        folder: "roguelike",
        name: "Depths of Ember",
        kind: "Roguelike, ASCII",
        has: "random dungeon, turns",
        about: "Twenty floors that are different every time, monsters and items.",
        look_at: (180.0, 165.0),
    },
    Demo {
        folder: "tactics",
        name: "Ember Front",
        kind: "Tactics, sprites",
        has: "grid, two teams",
        about: "Two armies on a map, for two players or against the computer.",
        look_at: (100.0, 130.0),
    },
    Demo {
        folder: "shooter",
        name: "Ember Assault",
        kind: "Shooter, ASCII",
        has: "waves and a score",
        about: "An arena, waves of enemies, a boss and a best score.",
        look_at: (323.0, 185.0),
    },
];

/// The folders the start screen works with. Tests make their own.
#[derive(Debug, Clone, Default)]
pub struct Places {
    /// The user's Documents, as the system says. OneDrive can move it.
    pub documents: Option<PathBuf>,
    /// The folder with the demos in it, if they are there.
    pub demos: Option<PathBuf>,
    /// The folder with the pictures of the guides.
    pub guides: Option<PathBuf>,
    /// Where the editor put projects until step 1-18.
    pub old_projects: Vec<PathBuf>,
}

impl Places {
    /// Those of the user. Only `bristlebit-app` asks for them.
    pub fn of_this_computer() -> Self {
        let exe = std::env::current_exe().unwrap_or_default();
        let current = std::env::current_dir().unwrap_or_default();
        let near = near_program(&exe);
        let found = |inside: &str, proof: &str| {
            near.iter().map(|dir| dir.join(inside)).find(|dir| dir.join(proof).exists())
        };
        let mut old_projects = vec![current.join("Projects")];
        old_projects.extend(near.iter().map(|dir| dir.join("Projects")));
        Places {
            documents: documents(),
            demos: found("demos", "rpg/project.ron"),
            guides: found("docs/tutorials", "img"),
            old_projects,
        }
    }

    /// Where new projects go, unless the user picks another folder. `Err` says
    /// why there is no such place.
    pub fn for_new_projects(&self) -> Result<PathBuf, String> {
        let Some(documents) = &self.documents else {
            return Err("This computer does not say where your Documents are.".to_string());
        };
        if !documents.is_dir() {
            return Err(format!("Your Documents, {}, can't be opened.", slashes(documents)));
        }
        let folder = documents.join("Bristlebit");
        if folder.exists() && !folder.is_dir() {
            return Err(format!("{} is a file, not a folder.", self.short(&folder)));
        }
        Ok(folder)
    }

    /// A path as the user knows it: `Documents/Bristlebit/emberfall`.
    pub fn short(&self, path: &Path) -> String {
        let whole = slashes(path);
        let documents = self.documents.as_deref().and_then(|d| Some((d, d.file_name()?)));
        let inside = documents.and_then(|(d, name)| {
            let rest = whole.strip_prefix(&slashes(d))?;
            (rest.is_empty() || rest.starts_with('/'))
                .then(|| format!("{}{rest}", name.to_string_lossy()))
        });
        inside.unwrap_or(whole)
    }

    /// The demos that are there, each with its folder.
    pub fn found_demos(&self) -> Vec<(Demo, PathBuf)> {
        let Some(dir) = &self.demos else { return Vec::new() };
        DEMOS
            .into_iter()
            .map(|demo| (demo, dir.join(demo.folder)))
            .filter(|(_, folder)| folder.join("project.ron").is_file())
            .collect()
    }
}

/// Asks the system. A build for developers can be told another folder with
/// `BRISTLEBIT_DOCUMENTS`, to try New Project by hand without filling one's own.
fn documents() -> Option<PathBuf> {
    let other = cfg!(debug_assertions).then(|| std::env::var_os("BRISTLEBIT_DOCUMENTS"));
    other.flatten().map(PathBuf::from).or_else(dirs::document_dir)
}

/// Where something that comes with the program is, such as `themes/bristle-clean`:
/// beside it or in the repository, or else in the folder it was started from, which was
/// the only place once (R170).
pub fn with_the_program(inside: &str) -> Option<PathBuf> {
    let exe = std::env::current_exe().unwrap_or_default();
    find_near(&exe, inside)
}
fn find_near(exe: &Path, inside: &str) -> Option<PathBuf> {
    let mut near = near_program(exe);
    near.push(PathBuf::new());
    near.into_iter().map(|dir| dir.join(inside)).find(|path| path.exists())
}

/// The folder of the program, and while it is being developed also that of the
/// repository, which has `target/debug/bristlebit.exe` in it.
fn near_program(exe: &Path) -> Vec<PathBuf> {
    let Some(dir) = exe.parent() else { return Vec::new() };
    let mut near = vec![dir.to_path_buf()];
    let target = dir.ancestors().find(|d| d.file_name().is_some_and(|name| name == "target"));
    near.extend(target.and_then(Path::parent).map(Path::to_path_buf));
    near
}

#[cfg(test)]
mod tests {
    use super::super::test_folder;
    use super::*;

    #[test]
    fn the_demos_are_beside_the_program_or_in_the_repository() {
        let near = |exe: &str| near_program(Path::new(exe));
        assert_eq!(near("/apps/bristlebit/bristlebit"), [Path::new("/apps/bristlebit")]);
        assert_eq!(
            near("/dev/repo/target/debug/bristlebit"),
            [Path::new("/dev/repo/target/debug"), Path::new("/dev/repo")]
        );
        let repo = Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap();
        let places = Places { demos: Some(repo.join("demos")), ..Places::default() };
        assert_eq!(places.found_demos().len(), DEMOS.len(), "each of them exists");
        for (demo, folder) in places.found_demos() {
            let name = bristlebit::project::ProjectData::name_for(&slashes(&folder));
            assert_eq!(name, demo.name);
        }
        assert!(Places::default().found_demos().is_empty());
    }

    /// R170: wherever the program is started from.
    #[test]
    fn r170_what_comes_with_the_program_is_found_beside_it_and_in_the_repository() {
        let base = test_folder("with_program");
        for dir in ["download/themes/a", "repo/themes/a", "repo/target/debug"] {
            std::fs::create_dir_all(base.join(dir)).unwrap();
        }
        let find = |exe: &str, inside: &str| find_near(&base.join(exe), inside);
        assert_eq!(find("download/bristlebit", "themes/a"), Some(base.join("download/themes/a")));
        assert_eq!(
            find("repo/target/debug/bristlebit", "themes/a"),
            Some(base.join("repo/themes/a"))
        );
        assert_eq!(find("download/bristlebit", "themes/none"), None);
    }

    #[test]
    fn a_path_in_documents_is_shown_short() {
        let places = Places { documents: Some("/home/rin/Documents".into()), ..Places::default() };
        let short = |p: &str| places.short(Path::new(p));
        assert_eq!(short("/home/rin/Documents/Bristlebit/a"), "Documents/Bristlebit/a");
        assert_eq!(short("/home/rin/Documents"), "Documents");
        assert_eq!(short("/home/rin/Documents2/a"), "/home/rin/Documents2/a");
        assert_eq!(short("/games/a"), "/games/a");
    }

    #[test]
    fn without_a_documents_folder_it_says_so() {
        let dir = test_folder("documents");
        let with = |documents: Option<PathBuf>| Places { documents, ..Places::default() };
        assert!(with(None).for_new_projects().is_err());
        assert!(with(Some(dir.join("gone"))).for_new_projects().unwrap_err().contains("gone"));
        assert_eq!(with(Some(dir.clone())).for_new_projects(), Ok(dir.join("Bristlebit")));
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 0, "asking makes nothing");
        std::fs::write(dir.join("Bristlebit"), "").unwrap();
        assert!(with(Some(dir)).for_new_projects().unwrap_err().contains("is a file"));
    }
}
