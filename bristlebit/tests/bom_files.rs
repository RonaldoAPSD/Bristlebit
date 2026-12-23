// tests/bom_files.rs — R121 (docs/bristlebit-master-plan.md §3.2): a script, a
// level or a project.ron saved with a UTF-8 byte-order mark (as some
// Windows editors and PowerShell's `Set-Content -Encoding utf8` write it)
// loads like the same file without one. Found during Step 9.6-3's live
// check, when an edited script failed to compile with an error pointing at
// nothing visible.

mod common;

use bristlebit::level_source::FsLevelSource;
use bristlebit::prelude::*;
use bristlebit::project::ProjectData;
use bristlebit_sim::scripting::LogLevel;
use bristlebit_sim::simulation::Simulation;
use std::collections::BTreeMap;

const BOM: &str = "\u{feff}";

#[test]
fn r121_a_script_level_and_project_saved_with_a_bom_all_load() {
    let dir = common::test_temp_dir().join("r121_bom");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();

    // A level written by the engine, then re-saved with a BOM.
    let mut data = LevelData::empty(10, 5);
    data.tiles.clear();
    data.player.script = Some("p.rhai".to_string());
    let level_path = dir.join("main.level");
    data.save(level_path.to_str().unwrap()).unwrap();
    let text = std::fs::read_to_string(&level_path).unwrap();
    std::fs::write(&level_path, format!("{BOM}{text}")).unwrap();

    std::fs::write(
        dir.join("p.rhai"),
        format!("{BOM}fn on_start(id, ctx) {{ ctx.set_global(\"ran\", true); }}\n"),
    )
    .unwrap();
    std::fs::write(
        dir.join("project.ron"),
        format!("{BOM}(name: \"Bom\", gameplay_loop: TurnBased)"),
    )
    .unwrap();

    let loaded = LevelData::load(level_path.to_str().unwrap()).expect("a level with a BOM loads");
    let project = ProjectData::load(dir.to_str().unwrap()).expect("a project.ron with a BOM loads");
    assert_eq!(project.name, "Bom");

    let mut sim = Simulation::new(loaded);
    sim.set_level_source(Box::new(FsLevelSource));
    let mut world = World::new();
    let mut persistent = BTreeMap::new();
    let logs = sim.on_start(&mut world, 40, 20, &mut persistent);
    let errors: Vec<_> = logs.iter().filter(|l| l.level == LogLevel::Error).collect();
    assert!(errors.is_empty(), "the script with a BOM compiles: {errors:#?}");
    assert!(sim.globals().contains_key("ran"), "and runs");
}

#[test]
fn r121_strip_bom_only_removes_a_leading_mark() {
    use bristlebit_sim::level_source::strip_bom;
    assert_eq!(strip_bom("\u{feff}abc"), "abc");
    assert_eq!(strip_bom("abc"), "abc");
    assert_eq!(strip_bom("a\u{feff}bc"), "a\u{feff}bc");
    assert_eq!(strip_bom(""), "");
}
