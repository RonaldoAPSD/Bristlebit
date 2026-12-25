// editor/impl_state/export_tests.rs — what an exported game's folder holds,
// and when the editor may call the export a success.

use super::*;
use bristlebit::player_program::{player_file_name, STAMP};
use bristlebit::project::{GameplayLoop, ProjectData};
use bristlebit_sim::level::ObjectRecord;

use super::super::super::grid::LevelGrid;

/// A fresh folder per test, with an empty `proj` and `out` in it.
fn folders(name: &str) -> (PathBuf, PathBuf, PathBuf) {
    let base = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join(name);
    let _ = std::fs::remove_dir_all(&base);
    let (proj, out) = (base.join("proj"), base.join("out"));
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    (base, proj, out)
}

/// Writes each file, making its folders.
fn write(root: &Path, files: &[&str]) {
    for file in files {
        let path = root.join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
}

/// A player program that fits this editor, as far as Export can see, and the editor
/// beside it: what is in a download, with the folders that come along.
fn download(base: &Path) -> PathBuf {
    let dir = base.join("Bristlebit");
    write(
        &dir,
        &["bristlebit.exe", "demos/rpg/project.ron", "docs/tutorials/img/a.png", "themes/a.ron"],
    );
    std::fs::write(dir.join(player_file_name()), STAMP).unwrap();
    dir.join("bristlebit.exe")
}

/// Exports with the player of that download.
fn export(editor: &mut EditorState, proj: &Path, out: &Path) {
    let player = find_player(&download(out.parent().unwrap())).unwrap();
    editor.export_to(proj, out, &player);
}

/// An editor with a level in `proj`, saved, and the project's settings.
fn editor_in(proj: &Path) -> EditorState {
    ProjectData::new("Game", GameplayLoop::RealTime).save(&proj.to_string_lossy()).unwrap();
    let mut editor = EditorState::new(&proj.join("main.level").to_string_lossy());
    assert!(editor.save());
    editor
}

/// Every file in a folder, by its path in it.
fn all_files(dir: &Path) -> Vec<String> {
    other_files(dir, &[])
}

fn console(editor: &EditorState) -> String {
    editor.console_log.iter().map(|l| format!("{:?}: {}\n", l.level, l.text)).collect()
}

// ── Test: R113 (Step 9-6, docs/bristlebit-master-plan.md §5.8) — an exported
// game lost its scene scripts, loose art and node-graph sidecars. ─────────

#[test]
fn r113_export_copies_scenes_art_and_graph_sidecars() {
    let base = std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join("r113");
    let _ = std::fs::remove_dir_all(&base);
    let (proj, out) = (base.join("proj"), base.join("out"));
    for dir in ["scenes", "art", "scripts"] {
        std::fs::create_dir_all(proj.join(dir)).unwrap();
    }
    std::fs::create_dir_all(&out).unwrap();
    for file in [
        "scenes/pause.rhai",
        "art/coin.png",
        "scripts/player.rhai",
        "main.level",
        "main_graph_3_4_1.rhai",
        "project.ron",
        "notes.txt",
    ] {
        std::fs::write(proj.join(file), "x").unwrap();
    }
    let copied = copy_project_files(&proj, &out);
    assert!(copied.problems.is_empty(), "{copied:?}");
    for file in [
        "scenes/pause.rhai",
        "art/coin.png",
        "scripts/player.rhai",
        "main.level",
        "main_graph_3_4_1.rhai",
        "project.ron",
    ] {
        assert!(out.join(file).exists(), "{file} wasn't exported");
    }
    assert!(!out.join("notes.txt").exists(), "only game files are copied");
    assert_eq!(copied.left_out, ["notes.txt"], "and the developer is told");
    let _ = std::fs::remove_dir_all(&base);
}

// ── R133: export skipped folders it did not know and still said SUCCESS ──────

#[test]
fn r133_export_copies_every_folder_of_the_game() {
    let (base, proj, out) = folders("r133_folders");
    let game = ["project.ron", "levels/one.level", "data/items.ron", "sprites/hero/walk.png"];
    write(&proj, &game);
    // None of these belong to the game.
    write(&proj, &[".git/config", "data/.cache/x", "slot1.sav", "data/slot2.sav"]);
    write(&proj, &["Old_Export/.standalone", "Old_Export/project.ron"]);

    let copied = copy_project_files(&proj, &out);
    assert!(copied.problems.is_empty(), "{copied:?}");
    for file in game {
        assert!(out.join(file).is_file(), "{file} wasn't exported");
    }
    for not in [".git", "data/.cache", "slot1.sav", "data/slot2.sav", "Old_Export"] {
        assert!(!out.join(not).exists(), "{not} was exported");
    }
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn r133_an_export_inside_the_project_does_not_copy_itself() {
    let (base, proj, _) = folders("r133_inside");
    write(&proj, &["project.ron", "scripts/a.rhai"]);
    let out = proj.join("builds").join("proj_Export");
    std::fs::create_dir_all(&out).unwrap();
    let copied = copy_project_files(&proj, &out);
    assert!(copied.problems.is_empty(), "{copied:?}");
    assert!(out.join("scripts/a.rhai").is_file());
    assert!(!out.join("builds/proj_Export").exists());
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn r133_export_says_success_only_when_everything_was_copied() {
    let (base, proj, out) = folders("r133_success");
    write(&proj, &["notes.txt"]);
    std::fs::create_dir_all(proj.join("levels")).unwrap();
    level_with(&proj, "levels/one.level", |_| {});
    let mut editor = editor_in(&proj);

    export(&mut editor, &proj, &out);
    let said = console(&editor);
    assert!(said.contains("SUCCESS"), "{said}");
    assert!(said.contains("notes.txt"), "what was left out is named: {said}");
    let game = out.join("proj_Export");
    assert!(game.join("main.level").is_file(), "the saved level was copied");
    assert!(game.join(".standalone").is_file());

    // A folder where a file has to go: that one copy fails.
    std::fs::remove_file(game.join("levels/one.level")).unwrap();
    std::fs::create_dir(game.join("levels/one.level")).unwrap();
    editor.console_log.clear();
    export(&mut editor, &proj, &out);
    let said = console(&editor);
    assert!(!said.contains("SUCCESS"), "{said}");
    assert!(said.contains("one.level") && said.contains("NOT complete"), "{said}");
    let _ = std::fs::remove_dir_all(&base);
}

// ── Step 1-16: hidden and locked layers are the editor's only ────────────────

#[test]
fn an_exported_level_has_its_hidden_and_locked_layers() {
    use bristlebit::files::OnDisk;
    use bristlebit_sim::level::LevelData;
    let (base, proj, out) = folders("layers_export");
    let mut editor = editor_in(&proj);
    for layer in 0..3 {
        editor.active_layer = layer;
        editor.stamp_rect((2, 2), (4, 4));
    }
    editor.toggle_layer_shown(0);
    editor.toggle_layer_locked(1);
    editor.toggle_layer_shown(2);
    assert!(editor.save());
    export(&mut editor, &proj, &out);
    let level = out.join("proj_Export").join("main.level");
    let level = LevelData::load(&level.to_string_lossy()).unwrap();
    assert_eq!(level.all_tiles().len(), 27, "nine on each of the three layers");
    let _ = std::fs::remove_dir_all(&base);
}

// ── Step 1-12: a game has a program of its own ───────────────────────────────

#[test]
fn an_exported_game_holds_the_player_and_the_project_and_nothing_else() {
    let (base, proj, out) = folders("player_only");
    write(&proj, &["scripts/a.rhai", "notes.txt", "a.sav", "scripts/b.sav", ".git/config"]);
    let mut editor = editor_in(&proj);
    export(&mut editor, &proj, &out);
    let said = console(&editor);
    assert!(said.contains("SUCCESS") && !said.contains("Already in the folder"), "{said}");
    let game = out.join("proj_Export");
    let program = format!("proj{}", std::env::consts::EXE_SUFFIX);
    let mut expected = [MARKER, "main.level", "project.ron", "scripts/a.rhai", &program];
    expected.sort();
    assert_eq!(all_files(&game), expected);
    assert_eq!(std::fs::read(game.join(program)).unwrap(), STAMP, "the player, not the editor");
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn without_a_player_that_fits_nothing_is_written() {
    let (base, proj, out) = folders("no_player");
    let mut editor = editor_in(&proj);
    editor.program = download(&base);
    let player = editor.program.with_file_name(player_file_name());
    let whole = std::fs::read(&player).unwrap();
    let mut old = whole.clone();
    old[24..29].copy_from_slice(b"0.0.1");
    let mut other_format = whole.clone();
    other_format[40] = 200;
    // Each is said, with how to get one that fits.
    let cases = [
        (None, "is missing"),
        (Some(vec![]), "is not a game player"),
        (Some(b"MZ the editor itself, renamed".to_vec()), "is not a game player"),
        (Some(old), "version 0.0.1"),
        (Some(other_format), "level format 200"),
    ];
    for (bytes, why) in cases {
        let _ = std::fs::remove_file(&player);
        if let Some(bytes) = bytes {
            std::fs::write(&player, bytes).unwrap();
        }
        editor.console_log.clear();
        assert_eq!(editor.player_to_export(), None, "{why}");
        let said = console(&editor);
        assert!(said.contains("Nothing was exported") && said.contains(why), "{said}");
        assert!(said.contains("scripts/build."), "{said}");
        let last = &editor.console_log.last().unwrap().text;
        assert!(last.contains(why) && last.len() < 130, "the reason is at the end: {last}");
    }
    assert!(all_files(&out).is_empty());
    std::fs::write(&player, whole).unwrap();
    assert!(editor.player_to_export().is_some());
    let _ = std::fs::remove_dir_all(&base);
}

/// Only while developing: whatever extracts a download sets the times of its files.
#[test]
fn a_player_older_than_the_editor_is_used_with_a_warning() {
    use std::time::{Duration, SystemTime};
    let (base, ..) = folders("old_player");
    let warned = |editor: &Path| {
        let player = editor.with_file_name(player_file_name());
        std::fs::write(editor, "").unwrap();
        std::fs::write(&player, STAMP).unwrap();
        let file = std::fs::File::options().write(true).open(&player).unwrap();
        file.set_modified(SystemTime::now() - Duration::from_secs(3600)).unwrap();
        drop(file);
        let said = find_player(editor).unwrap().warnings.join(" ");
        std::fs::write(&player, STAMP).unwrap();
        assert!(!find_player(editor).unwrap().warnings.join(" ").contains("is older"));
        said.contains("is older than this editor") && said.contains("scripts/build.")
    };
    let built = base.join("target").join("release");
    std::fs::create_dir_all(&built).unwrap();
    assert!(warned(&built.join("bristlebit.exe")));
    assert!(!warned(&download(&base)));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn files_of_an_earlier_export_are_named_and_kept() {
    let (base, proj, out) = folders("leftovers");
    write(&proj, &["scripts/a.rhai", "levels/old.level"]);
    let mut editor = editor_in(&proj);
    export(&mut editor, &proj, &out);
    // The project goes on, and somebody played the game.
    std::fs::remove_dir_all(proj.join("levels")).unwrap();
    let game = out.join("proj_Export");
    write(&game, &["slot1.sav"]);
    editor.console_log.clear();
    export(&mut editor, &proj, &out);
    let said = console(&editor);
    assert!(said.contains("not part of the project: levels/old.level, slot1.sav."), "{said}");
    assert!(said.contains("SUCCESS"), "{said}");
    assert!(game.join("levels/old.level").is_file() && game.join("slot1.sav").is_file());
    let many: Vec<String> = (0..25).map(|n| n.to_string()).collect();
    assert!(some_of(&many).ends_with("19 and 5 more"));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn a_game_that_could_not_start_is_no_success() {
    let (base, proj, out) = folders("no_start");
    let mut editor = editor_in(&proj);
    for (file, text, why) in [
        ("main.level", "(version: 11, name:", "main.level can't be read"),
        ("project.ron", "(name: 5", "project.ron can't be read"),
    ] {
        let whole = std::fs::read(proj.join(file)).unwrap();
        std::fs::write(proj.join(file), text).unwrap();
        editor.console_log.clear();
        export(&mut editor, &proj, &out);
        let said = console(&editor);
        assert!(said.contains(why) && said.contains("NOT complete"), "{said}");
        assert!(!said.contains("SUCCESS"), "{said}");
        std::fs::write(proj.join(file), whole).unwrap();
    }
    let _ = std::fs::remove_dir_all(&base);
}

/// The end `.exe` used to take the place of what came after the last dot.
#[test]
fn a_dot_in_the_name_of_a_project_stays_in_the_name_of_the_game() {
    let (base, _, out) = folders("dots");
    let proj = base.join("game 1.5 & café");
    std::fs::create_dir_all(&proj).unwrap();
    let mut editor = editor_in(&proj);
    export(&mut editor, &proj, &out);
    let program = format!("game 1.5 & café{}", std::env::consts::EXE_SUFFIX);
    assert!(out.join("game 1.5 & café_Export").join(program).is_file(), "{}", console(&editor));
    let _ = std::fs::remove_dir_all(&base);
}

// ── R244: what is in the game has to work together ───────────────────────────

/// A level in `proj` with these objects, each made by its closure.
fn level_with(proj: &Path, name: &str, make: impl FnOnce(&mut ObjectRecord)) {
    let mut grid = LevelGrid::new(10, 8);
    let mut object = ObjectRecord::new(2.0, 3.0, 1);
    object.name = "Door".into();
    make(&mut object);
    grid.add_object(object);
    let path = proj.join(name).to_string_lossy().into_owned();
    bristlebit::files::OnDisk::save(&grid.to_level_data(), &path).unwrap();
}

#[test]
fn r244_export_names_every_broken_script_and_every_way_to_nowhere() {
    let (base, proj, out) = folders("r244");
    let mut editor = editor_in(&proj);
    std::fs::create_dir_all(proj.join("scripts")).unwrap();
    std::fs::create_dir_all(proj.join("caves")).unwrap();
    std::fs::write(proj.join("scripts/fine.rhai"), "fn on_start(id, ctx) { }").unwrap();
    std::fs::write(proj.join("scripts/broken.rhai"), "\nfn x(").unwrap();
    std::fs::write(proj.join("scripts/uses.rhai"), "import \"scripts/gone.rhai\" as g;").unwrap();
    // Two objects run the broken one, and it is one problem.
    for name in ["a.level", "b.level"] {
        level_with(&proj, name, |o| o.script = Some("scripts/broken.rhai".into()));
    }
    level_with(&proj, "c.level", |o| o.next_level = Some("nowhere.level".into()));
    level_with(&proj, "caves/d.level", |o| o.next_level = Some("main.level#cellar".into()));
    level_with(&proj, "e.level", |o| o.script = Some("scripts/lost.rhai".into()));
    level_with(&proj, "f.level", |o| {
        o.next_level = Some("caves/d.level".into());
        o.script = Some("scripts/fine.rhai".into());
        let mut graph = bristlebit_sim::graph::NodeGraph::default();
        let path = "away.level".to_string();
        graph.add_node(bristlebit_sim::graph::NodeKind::LoadLevel { path }, 0, 0);
        o.graph = Some(graph);
    });
    export(&mut editor, &proj, &out);
    let said = console(&editor);
    for problem in [
        "(broken.rhai, line 2)",
        "gone.rhai",
        "c.level: The exit of Door (2, 3) leads to nowhere.level, which is not there",
        "caves/d.level: The exit of Door (2, 3) leads to the spawn cellar in main.level",
        "e.level: Door (2, 3) runs the script scripts/lost.rhai, which is not there",
        "f.level: The graph of Door (2, 3) leads to away.level, which is not there",
        "Exported, but the game has 6 problem(s)",
    ] {
        assert_eq!(said.matches(problem).count(), 1, "{problem}:\n{said}");
    }
    assert!(!said.contains("SUCCESS"), "{said}");

    // Put right, one after the other, and it is a success.
    let (base, proj, out) = (base.join("2"), base.join("2/proj"), base.join("2/out"));
    std::fs::create_dir_all(&proj).unwrap();
    std::fs::create_dir_all(&out).unwrap();
    let mut editor = editor_in(&proj);
    level_with(&proj, "g.level", |o| o.next_level = Some("main.level#player".into()));
    export(&mut editor, &proj, &out);
    assert!(console(&editor).contains("SUCCESS"), "{}", console(&editor));
    let _ = std::fs::remove_dir_all(base.parent().unwrap());
}

/// The demos are whole, so nothing may be said about them.
#[test]
fn r244_nothing_is_wrong_with_the_demos() {
    for demo in ["rpg", "roguelike", "shooter", "tactics"] {
        let root = PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../demos")).join(demo);
        let files = game_files(&root, None).files;
        assert!(files.len() > 3, "{demo}");
        assert_eq!(wrong_in_game(&root, &files), [""; 0], "{demo}");
    }
}

/// R262: `"C:\\games\\my game"`, as only a programmer reads it.
#[test]
fn r262_export_writes_paths_as_people_do() {
    let (base, proj, out) = folders("r262");
    let mut editor = editor_in(&proj);
    export(&mut editor, &proj, &out);
    let place = out.join("proj_Export").display().to_string();
    assert!(console(&editor).contains(&format!("exported to {place}\n")), "{}", console(&editor));
    let _ = std::fs::remove_dir_all(&base);
}
