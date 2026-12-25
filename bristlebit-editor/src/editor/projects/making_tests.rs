// editor/projects/making_tests.rs — making a project works completely, or leaves
// everything as it was.

use super::super::test_folder;
use super::*;
use bristlebit::files::OnDisk;

fn empty() -> StartFrom {
    StartFrom::Empty { gameplay_loop: GameplayLoop::TurnBased, tile: (16, 16), view: (320, 180) }
}
fn demos() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).parent().unwrap().join("demos")
}

/// Every file and folder below `dir`, with what is in it.
fn all_in(dir: &Path) -> Vec<(String, Vec<u8>)> {
    let mut found = Vec::new();
    let mut folders = vec![dir.to_path_buf()];
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).unwrap().flatten() {
            let path = entry.path();
            let name = slashes(path.strip_prefix(dir).unwrap());
            if path.is_dir() {
                found.push((format!("{name}/"), Vec::new()));
                folders.push(path);
            } else {
                found.push((name, std::fs::read(&path).unwrap()));
            }
        }
    }
    found.sort();
    found
}
fn names(dir: &Path) -> Vec<String> {
    all_in(dir).into_iter().map(|(name, _)| name).collect()
}

#[test]
fn an_empty_project_has_its_settings_and_a_level_with_nothing_in_it() {
    let dir = test_folder("make_empty");
    let folder = dir.join("Bristlebit/lantern_run");
    let made = make("Lantern Run", &empty(), &folder).unwrap();
    assert_eq!(names(&folder), ["main.level", "project.ron"], "and nothing else");
    let project = ProjectData::load(&made.project_folder).unwrap();
    assert_eq!(project.name, "Lantern Run");
    assert_eq!(project.gameplay_loop, GameplayLoop::TurnBased);
    assert_eq!((project.world_cell, project.pixels_per_unit), ((16, 16), 16.0));
    assert_eq!(project.view, (320, 180));
    assert_eq!(project.start_level.as_deref(), Some("main.level"));
    let level = LevelData::load(&made.level_path).unwrap();
    assert_eq!(level.name, "Lantern Run", "until it gets one of its own");
    assert!(level.objects.is_empty() && level.all_tiles().is_empty() && level.player().is_none());
}

#[test]
fn a_folder_with_something_in_it_is_never_written_in() {
    let folder = test_folder("make_used").join("game");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("diary.txt"), "mine").unwrap();
    let before = all_in(&folder);
    for from in [empty(), StartFrom::CopyOf(demos().join("rpg"))] {
        assert!(make("Game", &from, &folder).is_err());
        assert_eq!(all_in(&folder), before);
    }
    // An empty one is as good as none.
    std::fs::remove_file(folder.join("diary.txt")).unwrap();
    make("Game", &empty(), &folder).unwrap();
}

#[test]
fn every_demo_is_copied_whole_with_the_new_name_and_no_saves() {
    let dir = test_folder("make_copies");
    for demo in super::super::places::DEMOS {
        // With a save in it, as after playing.
        let original = dir.join("demos").join(demo.folder);
        make("Original", &StartFrom::CopyOf(demos().join(demo.folder)), &original).unwrap();
        std::fs::write(original.join("game.sav"), "x").unwrap();
        std::fs::write(original.join("scripts/deep.sav"), "x").unwrap();
        let before = all_in(&original);
        let copy = dir.join("copies").join(demo.folder);
        let made = make("My Own", &StartFrom::CopyOf(original.clone()), &copy).unwrap();
        assert_eq!(all_in(&original), before, "the demo is only read");
        assert_eq!(ProjectData::name_for(&made.project_folder), "My Own");
        let mut expected = names(&original);
        expected.retain(|name| !name.ends_with(".sav"));
        assert_eq!(names(&copy), expected, "{}", demo.name);
        // Everything but the name is the same.
        let mut a = ProjectData::load(&slashes(&original)).unwrap();
        let b = ProjectData::load(&made.project_folder).unwrap();
        a.name = b.name.clone();
        assert_eq!(a, b);
        assert!(made.level_path.starts_with(&slashes(&copy)), "{}", made.level_path);
    }
}

/// A file that nobody can read just now stands for whatever goes wrong halfway.
#[test]
fn an_attempt_that_fails_halfway_leaves_only_what_was_there_before() {
    let dir = test_folder("make_fails");
    let demo = dir.join("demo");
    make("Demo", &StartFrom::CopyOf(demos().join("rpg")), &demo).unwrap();
    let last = demo.join("title.level");
    #[cfg(windows)]
    let lock = {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::File::options().read(true).share_mode(0).open(&last).unwrap()
    };
    #[cfg(unix)]
    {
        // A link to nowhere: also `root` cannot read it.
        std::fs::remove_file(&last).unwrap();
        std::os::unix::fs::symlink("/nowhere", &last).unwrap();
    }
    let documents = dir.join("Documents");
    std::fs::create_dir(&documents).unwrap();
    std::fs::write(documents.join("letter.txt"), "mine").unwrap();
    let before = all_in(&documents);
    let copy = documents.join("Bristlebit/my_game");
    let why = make("My Game", &StartFrom::CopyOf(demo.clone()), &copy).unwrap_err();
    assert!(why.contains("title.level"), "{why}");
    assert_eq!(all_in(&documents), before, "not even the folder Bristlebit is left");
    // Folders that were there before stay, also empty ones.
    std::fs::create_dir_all(&copy).unwrap();
    make("My Game", &StartFrom::CopyOf(demo), &copy).unwrap_err();
    assert!(copy.is_dir() && names(&copy).is_empty());
    #[cfg(windows)]
    drop(lock);
}

#[test]
fn undoing_leaves_what_somebody_else_put_there() {
    let dir = test_folder("make_undo");
    let mut making = Making::default();
    making.folder(&dir.join("a/b")).unwrap();
    making.file(&dir.join("a/b/x"), b"x").unwrap();
    std::fs::write(dir.join("a/other.txt"), "mine").unwrap();
    assert!(making.file(&dir.join("a/other.txt"), b"y").is_err(), "never written over");
    let why = making.undo("No.".to_string());
    assert_eq!(names(&dir), ["a/", "a/other.txt"]);
    assert!(why.starts_with("No.") && why.contains("a."), "{why}");
}

#[test]
fn a_folder_with_other_files_gets_only_what_a_project_needs() {
    let folder = test_folder("make_in").join("My Notes");
    std::fs::create_dir(&folder).unwrap();
    std::fs::write(folder.join("notes.txt"), "mine").unwrap();
    let made = make_in(&folder).unwrap();
    assert_eq!(made.project_name, "My Notes");
    assert_eq!(names(&folder), ["main.level", "notes.txt", "project.ron"]);
    // With a level there already, that is the start.
    std::fs::remove_file(folder.join("project.ron")).unwrap();
    std::fs::rename(folder.join("main.level"), folder.join("town.level")).unwrap();
    let made = make_in(&folder).unwrap();
    assert!(made.level_path.ends_with("town.level"));
    assert_eq!(names(&folder), ["notes.txt", "project.ron", "town.level"]);
    let project = ProjectData::load(&made.project_folder).unwrap();
    assert_eq!(project.start_level.as_deref(), Some("town.level"));
}
