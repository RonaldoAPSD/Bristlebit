// play/unseen_tests.rs — R231: an object without a picture draws nothing in a running
// game, until a script gives it one.

use super::*;
use crate::files::OnDisk;
use bristlebit_sim::world::EntityId;

/// The commands for what looks like nothing: a space without a colour behind it.
fn blanks(play: &PlayState) -> Vec<(EntityId, Vec2)> {
    let list = DrawList::from_world(&play.state().world);
    let blank = |source: &SpriteSource| matches!(source, SpriteSource::Glyph { ch, bg } if ch.is_whitespace() && *bg == Color::Reset);
    list.commands.iter().filter(|c| blank(c.source)).map(|c| (c.id, c.world_pos)).collect()
}

fn started(mut data: LevelData, path: &str) -> PlayState {
    data.path = path.to_string();
    let mut play = PlayState::from_level(data, BTreeMap::new());
    play.set_files(crate::level_source::ProjectFiles::of_level(path));
    play.on_start(&mut EventBus::new(), 80, 24);
    play
}

/// The title of Emberfall, and both maps of Ember Front with their two commanders
/// and the director. Each level has at least one such object.
#[test]
fn r231_the_objects_without_a_picture_of_the_demos_are_not_drawn() {
    for level in
        ["rpg/title", "tactics/title", "tactics/skirmish", "tactics/great_war", "roguelike/title"]
    {
        let path = format!("{}/../demos/{level}.level", env!("CARGO_MANIFEST_DIR"));
        let data = LevelData::load(&path).unwrap();
        assert!(data.objects.iter().any(|o| !o.can_be_seen()), "{level}");
        assert_eq!(blanks(&started(data, &path)), [], "{level}");
    }
}

/// A character, a colour behind it, a picture or a clip: each is enough, whichever
/// comes first, and taking it away again is enough too.
#[test]
fn r231_a_script_can_give_an_object_a_look() {
    let dir =
        std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join("r231_script");
    std::fs::create_dir_all(&dir).unwrap();
    for (n, (gives, takes)) in [
        (r#"ctx.set_glyph(id, "@");"#, r#"ctx.set_glyph(id, " ");"#),
        (r##"ctx.set_tint(id, "White", "#204060");"##, r#"ctx.set_tint(id, "White", "Reset");"#),
        (r#"ctx.set_texture(id, "a.png");"#, ""),
        (r#"ctx.register_clip("c", "ab", 4.0, true); ctx.play_clip(id, "c");"#, ""),
    ]
    .into_iter()
    .enumerate()
    {
        let script = format!(
            "fn on_update(id, ctx) {{ ctx.add_global(\"n\", 1);\n\
             let n = ctx.get_global(\"n\");\n\
             if n == 3 {{ {gives} }}\n if n == 6 {{ {takes} }} }}"
        );
        std::fs::write(dir.join(format!("{n}.rhai")), script).unwrap();
        let mut data = LevelData::with_player(10, 10);
        let object = data.player_mut().unwrap();
        (object.glyph, object.bg) = (' ', Color::Reset);
        object.script = Some(format!("{n}.rhai"));
        let mut play = started(data, &dir.join("main.level").to_string_lossy());
        let drawn = |play: &PlayState| DrawList::from_world(&play.state().world).commands.len();
        assert_eq!(drawn(&play), 0, "{n}: nothing at first");
        for _ in 0..4 {
            tests::tick(&mut play, (80, 24));
        }
        assert_eq!(drawn(&play), 1, "{n}: {gives}");
        for _ in 0..4 {
            tests::tick(&mut play, (80, 24));
        }
        assert_eq!(drawn(&play), usize::from(takes.is_empty()), "{n}: {takes}");
    }
}
