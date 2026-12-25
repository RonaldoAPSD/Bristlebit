// bristlebit-editor/tests/editor_demo_levels.rs — Step 9-8 (docs/bristlebit-
// master-plan.md §5.8): every shipped demo level is exactly what the editor
// would save. Each one is opened the way the editor opens a level
// (`LevelGrid::from_level_data`) and written back the way it saves one
// (`to_level_data`, which bakes the tilemap); the text must come out
// unchanged. That's what lets a demo's levels be authored, and edited, in
// the editor alone — no field the editor can't hold, no generator-only
// layout.

mod common;

use bristlebit::files::OnDisk;
use bristlebit_editor::editor::grid::LevelGrid;
use bristlebit_editor::editor::EditorState;
use bristlebit_sim::level::LevelData;

fn ron(level: &LevelData) -> String {
    let config = ron::ser::PrettyConfig::new().depth_limit(4).new_line("\n".to_string());
    ron::ser::to_string_pretty(level, config).expect("serialize")
}

#[test]
fn every_demo_level_round_trips_through_the_editor_unchanged() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos");
    let mut checked = 0;
    for demo in ["rpg", "roguelike", "shooter", "tactics"] {
        let dir = std::path::Path::new(root).join(demo);
        let mut files: Vec<_> = std::fs::read_dir(&dir)
            .unwrap()
            .flatten()
            .map(|e| e.path())
            .filter(|p| p.extension().is_some_and(|x| x == "level"))
            .collect();
        files.sort();
        for path in files {
            let loaded = LevelData::load(&path.to_string_lossy()).unwrap();
            let saved = LevelGrid::from_level_data(&loaded).to_level_data();
            assert_eq!(
                ron(&saved),
                ron(&loaded),
                "{} changes when the editor saves it",
                path.display()
            );
            checked += 1;
        }
    }
    // The RPG's four, the roguelike's title + generated dungeon (9.5-3),
    // the shooter's arena + stress level (9.5-5), the tactics skirmish
    // (9.6-4), title and Great War (9.6-5).
    assert!(checked >= 11, "every demo's levels were checked ({checked})");
}

/// Step 1-19: the demos are in the newest format on the disk, their objects have
/// names, and only the levels that somebody plays have a player.
#[test]
fn every_demo_level_is_in_the_newest_format_and_titles_have_no_player() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../demos");
    let mut checked = 0;
    for demo in ["rpg", "roguelike", "shooter", "tactics"] {
        for file in std::fs::read_dir(format!("{root}/{demo}")).unwrap().flatten() {
            let path = file.path().to_string_lossy().into_owned();
            if !path.ends_with(".level") {
                continue;
            }
            let text = std::fs::read_to_string(&path).unwrap();
            let version = format!("version: {},", bristlebit_sim::level::LEVEL_FORMAT_VERSION);
            assert!(text.contains(&version), "{path}");
            let level = LevelData::load(&path).unwrap();
            assert!(level.objects.iter().all(|o| !o.name.is_empty()), "{path}");
            assert_eq!(level.player().is_none(), path.contains("title.level"), "{path}");
            checked += 1;
        }
    }
    assert_eq!(checked, 11);
}

/// Step 1-19: opened in the editor and saved again, a level from before objects is
/// the level that the game reads from the old file, in the same order. Only the
/// names of its objects are new.
#[test]
fn an_old_level_saved_by_the_editor_is_the_one_the_game_reads() {
    let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../bristlebit/tests/fixtures/level_format_10");
    let mut objects = 0;
    for file in ["rpg/town", "rpg/field", "rpg/inn", "tactics/skirmish", "shooter/arena"] {
        let path = format!("{root}/{file}.level");
        let old = LevelData::load(&path).unwrap();
        let mut editor = EditorState::load(&path).unwrap();
        editor.open_project_folder(format!("{root}/{}", file.split('/').next().unwrap()));
        let mut h = common::EditorHarness::with_state(editor);
        h.frame();
        assert!(!h.state.unsaved(), "{file}: opening is no change");
        let mut saved = h.state.grid().to_level_data();
        for object in &mut saved.objects {
            assert!(!std::mem::take(&mut object.name).is_empty(), "{file}: each has a name");
            objects += 1;
        }
        assert_eq!(ron(&saved), ron(&old), "{file}");
    }
    assert!(objects > 20, "{objects}");
}
