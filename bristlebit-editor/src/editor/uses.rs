// editor/uses.rs — where a picture of a tileset is used: in levels, the palette,
// clips and scripts. For the question before it is renamed or its name is taken
// away.
//
// What is open counts as it is on the screen, saved or not, and the rest as its
// file says. A script is only searched for the name in quotes. It can also put a
// name together from parts (`side + "_" + kind`), and no search finds that. So the
// question says that some uses may be missing, and changes nothing by itself. Step
// 5-11 adds "rename and update everywhere", and Where Is It Used.

use bristlebit::files::{file_key, OnDisk};
use bristlebit_sim::level::LevelData;
use bristlebit_sim::tileset::SpriteRef;

use super::EditorState;

/// The lines of a script that name the picture, from 1. `"tileset:picture"`
/// always counts, and `"picture"` alone only when the tileset is named somewhere in
/// the same script: a tag may well have the same name.
fn lines_with(text: &str, tileset: &str, picture: &str) -> Vec<usize> {
    let (both, alone) = (format!("\"{tileset}:{picture}\""), format!("\"{picture}\""));
    let is_comment = |line: &str| line.trim_start().starts_with("//");
    let code = || text.lines().enumerate().filter(|(_, line)| !is_comment(line));
    let names_it = code().any(|(_, line)| line.contains(&format!("\"{tileset}\"")));
    code()
        .filter(|(_, line)| line.contains(&both) || names_it && line.contains(&alone))
        .map(|(n, _)| n + 1)
        .collect()
}

fn counted(name: &str, tiles: usize) -> String {
    match tiles {
        1 => format!("{name}: 1 tile"),
        n => format!("{name}: {n} tiles"),
    }
}

impl EditorState {
    /// Each place on a line of its own, such as `Town: 14 tiles`.
    pub(super) fn uses_of_picture(&mut self, tileset: &str, picture: &str) -> Vec<String> {
        // There may be new files, from another program.
        self.refresh_project_files();
        let wanted = SpriteRef::new(tileset, picture);
        let root = self.project_folder.clone().unwrap_or_default();
        let key = |file: &str| file_key(format!("{root}/{file}"));
        let mut uses = Vec::new();

        for (_, level) in self.level.iter() {
            let sprites = level.grid.tiles.values().map(|t| &t.sprite);
            let sprites = sprites.chain(level.grid.objects.values().map(|o| &o.sprite));
            let count = sprites.filter(|s| s.as_ref() == Some(&wanted)).count();
            if count > 0 {
                uses.push(counted(&level.label(), count));
            }
        }
        for file in &self.project_levels {
            let is_open = self.level.find(|d| d.disk.is_at(&key(file))).is_some();
            let level = (!is_open).then(|| LevelData::load(&format!("{root}/{file}")));
            let Some(Ok(level)) = level else { continue };
            let tiles = level.all_tiles();
            let sprites = tiles.iter().map(|t| &t.sprite);
            let sprites = sprites.chain(level.objects.iter().map(|o| &o.sprite));
            let count = sprites.filter(|s| s.as_ref() == Some(&wanted)).count();
            if count > 0 {
                uses.push(counted(file.strip_suffix(".level").unwrap_or(file), count));
            }
        }

        let entries = self.palette.tiles.iter().filter(|t| t.sprite.as_ref() == Some(&wanted));
        uses.extend(entries.map(|t| format!("Palette: {}", t.name)));

        for (_, clip) in self.clip.iter() {
            let clip = &clip.content;
            if clip.tileset.as_deref() == Some(tileset) && clip.frames.iter().any(|f| f == picture)
            {
                uses.push(format!("{} clip", clip.name));
            }
        }
        for (name, clip) in &self.sprites.clips {
            let path = file_key(super::sprites::SpriteAssets::clip_path(&root, name));
            let is_open =
                self.clip.find(|c| c.disk.as_ref().is_some_and(|d| d.is_at(&path))).is_some();
            if !is_open && clip.tileset == tileset && clip.frames.iter().any(|f| f == picture) {
                uses.push(format!("{name} clip"));
            }
        }

        let mut scripts: Vec<(String, String)> = Vec::new();
        for (_, script) in self.script.iter() {
            if let Some(name) = &script.name {
                scripts.push((name.clone(), script.text()));
            }
        }
        for file in &self.project_scripts {
            if self.script.find(|d| d.disk.is_at(&key(file))).is_none() {
                let text = bristlebit::files::read_text(format!("{root}/{file}"));
                scripts.extend(text.ok().map(|text| (file.clone(), text)));
            }
        }
        for (name, text) in scripts {
            let lines = lines_with(&text, tileset, picture);
            uses.extend(lines.first().map(|first| match lines.len() {
                1 => format!("{name}, line {first}"),
                n => format!("{name}, line {first} and {} more", n - 1),
            }));
        }
        uses
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_script_uses_a_picture_when_it_names_it() {
        let text = r#"
// ctx.set_sprite(id, "town", "wall");
ctx.set_sprite(id, "town", "door");
ctx.set_tag(id, "wall");
let tile = #{ sprite: "town:wall" };"#;
        assert_eq!(lines_with(text, "town", "door"), [3]);
        assert_eq!(lines_with(text, "town", "wall"), [4, 5], "once too often, and never too few");
        assert_eq!(lines_with(text, "dungeon", "wall"), [0; 0], "that tileset is not in it");
        assert!(lines_with(text, "town", "wal").is_empty());
    }
}
