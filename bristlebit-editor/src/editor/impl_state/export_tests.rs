// editor/impl_state/export_tests.rs — what an exported game's folder holds,
// and when the editor may call the export a success.

use super::*;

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
    write(&proj, &["project.ron", "levels/one.level", "notes.txt"]);
    let mut editor = EditorState::new(&proj.join("main.level").to_string_lossy());
    assert!(editor.save());

    editor.export_to(&proj, &out);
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
    editor.export_to(&proj, &out);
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
    write(&proj, &["project.ron"]);
    let mut editor = EditorState::new(&proj.join("main.level").to_string_lossy());
    for layer in 0..3 {
        editor.active_layer = layer;
        editor.stamp_rect((2, 2), (4, 4));
    }
    editor.toggle_layer_shown(0);
    editor.toggle_layer_locked(1);
    editor.toggle_layer_shown(2);
    assert!(editor.save());
    editor.export_to(&proj, &out);
    let level = out.join("proj_Export").join("main.level");
    let level = LevelData::load(&level.to_string_lossy()).unwrap();
    assert_eq!(level.all_tiles().len(), 27, "nine on each of the three layers");
    let _ = std::fs::remove_dir_all(&base);
}
