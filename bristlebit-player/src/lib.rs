// lib.rs — which game an exported program plays, and what it says when it cannot.
//
// Whoever sees these messages plays a game and has never heard of Bristlebit. So each
// one says what to do, and only then, for the people who made the game, what is wrong.

use std::path::{Path, PathBuf};

use bristlebit::project::ProjectData;
use bristlebit::start_level::{level_to_play, CannotPlay};
use bristlebit_sim::level::LevelData;

/// Why the game does not start, or had to stop.
#[derive(Debug, Clone, PartialEq)]
pub enum Trouble {
    /// There is no game in the program's folder, which is this one.
    NoGame(String),
    /// A file of the game cannot be read. In a sentence.
    Damaged(String),
    /// The engine could not start or go on.
    Stopped(String),
}

impl Trouble {
    pub fn for_the_player(&self) -> String {
        match self {
            Trouble::NoGame(folder) => format!(
                "The files of the game are not here.\n\n\
                 This program has to stay in one folder with all the files it came with. If you \
                 opened it inside a ZIP file, extract the whole ZIP file first, and start the \
                 game from there.\n\n\
                 It looked in: {folder}"
            ),
            Trouble::Damaged(why) => format!(
                "The game can't start, because one of its files is damaged.\n\n\
                 Extract or download the game again. If that does not help, send this to the \
                 people who made it:\n\n{why}"
            ),
            Trouble::Stopped(why) => format!(
                "The game had to stop.\n\n\
                 Start it again. If that does not help, send this to the people who made \
                 it:\n\n{why}"
            ),
        }
    }
}

/// The level that the game beside the program `exe` starts on.
///
/// It is the one Play on the start screen begins with (`start_level.rs`), and it is
/// never replaced by another when it is damaged.
pub fn find_game(exe: &Path) -> Result<LevelData, Trouble> {
    let folder = exe.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
    if folder.is_empty() {
        return Err(Trouble::NoGame("(unknown)".to_string()));
    }
    level_to_play(&folder).map_err(|why| match why {
        CannotPlay::NoLevel => Trouble::NoGame(folder.clone()),
        CannotPlay::Damaged(why) => Trouble::Damaged(why),
    })
}

/// What to call the game in the title of a message: what its settings say, or else
/// the name of the program, which Export took from the project.
pub fn game_name(exe: &Path) -> String {
    let folder = exe.parent().unwrap_or(Path::new("")).to_string_lossy().into_owned();
    ProjectData::load(&folder).map(|project| project.name).unwrap_or_else(|_| {
        exe.file_stem().map_or("Game".to_string(), |name| name.to_string_lossy().into_owned())
    })
}

/// Where the game writes what went wrong, and only then: beside the program, or where
/// that is not allowed, in the system's folder for files that nobody keeps.
pub fn problem_files(exe: &Path, temp: &Path) -> Vec<PathBuf> {
    let name = exe.file_stem().map_or("game".into(), |name| name.to_string_lossy());
    let beside = exe.parent().map(|folder| folder.join("problems.log"));
    beside.into_iter().chain([temp.join(format!("{name} problems.log"))]).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::files::OnDisk;
    use bristlebit::project::GameplayLoop;
    use std::path::PathBuf;

    /// The program's place in an empty folder, whose path is not a simple one.
    fn game(name: &str) -> (PathBuf, PathBuf) {
        let dir = std::env::temp_dir()
            .join(format!("bristlebit-{}", std::process::id()))
            .join(format!("player & café {name}"));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        (dir.join("My Game.exe"), dir)
    }
    fn settings(dir: &Path, start: &str) {
        let mut project = ProjectData::new("Lantern Run", GameplayLoop::RealTime);
        project.start_level = Some(start.to_string());
        project.save(&dir.to_string_lossy()).unwrap();
    }
    fn level(dir: &Path, name: &str) {
        std::fs::create_dir_all(dir.join(name).parent().unwrap()).unwrap();
        LevelData::empty(8, 8).save(&dir.join(name).to_string_lossy()).unwrap();
    }

    #[test]
    fn r120_an_exported_game_starts_on_its_start_level() {
        let (exe, dir) = game("start");
        settings(&dir, "acts/title.level");
        level(&dir, "a.level");
        level(&dir, "acts/title.level");
        let found = find_game(&exe).unwrap();
        assert!(Path::new(&found.path).ends_with("acts/title.level"), "{}", found.path);
        assert!(Path::new(&found.path).is_file(), "a full path, wherever it is started from");
        assert_eq!(game_name(&exe), "Lantern Run");
    }

    #[test]
    fn r120_without_a_start_level_the_first_level_by_name() {
        let (exe, dir) = game("first");
        level(&dir, "b.level");
        level(&dir, "a.level");
        assert!(find_game(&exe).unwrap().path.ends_with("a.level"));
        assert_eq!(game_name(&exe), "My Game", "without settings it is the program's");
    }

    #[test]
    fn a_program_without_a_game_says_what_to_do() {
        let (exe, dir) = game("nothing");
        let trouble = find_game(&exe).unwrap_err();
        assert!(matches!(trouble, Trouble::NoGame(_)));
        let said = trouble.for_the_player();
        assert!(said.contains("extract the whole ZIP") && said.contains("café"), "{said}");
        // Settings, and no level at all.
        settings(&dir, "main.level");
        assert!(matches!(find_game(&exe), Err(Trouble::NoGame(_))));
        assert!(matches!(find_game(Path::new("")), Err(Trouble::NoGame(_))));
    }

    #[test]
    fn what_went_wrong_is_written_beside_the_game_or_in_the_folder_for_such_files() {
        let files = problem_files(Path::new("/games/My Game.exe"), Path::new("/tmp"));
        let wanted = ["/games/problems.log", "/tmp/My Game problems.log"];
        assert_eq!(files, wanted.map(PathBuf::from));
    }

    #[test]
    fn a_damaged_game_never_starts_somewhere_else() {
        let (exe, dir) = game("damaged");
        settings(&dir, "title.level");
        level(&dir, "a.level");
        level(&dir, "title.level");
        let whole = std::fs::read_to_string(dir.join("title.level")).unwrap();
        for text in ["", &whole[..whole.len() / 2], "\u{0}\u{1}"] {
            std::fs::write(dir.join("title.level"), text).unwrap();
            let Err(Trouble::Damaged(why)) = find_game(&exe) else { panic!("it started") };
            assert!(why.contains("title.level"), "{why}");
        }
        std::fs::write(dir.join("title.level"), whole).unwrap();
        assert!(find_game(&exe).is_ok());
        std::fs::write(dir.join("project.ron"), "(name: 5").unwrap();
        let Err(Trouble::Damaged(why)) = find_game(&exe) else { panic!("it started") };
        assert!(why.starts_with("project.ron can't be read"), "{why}");
    }
}
