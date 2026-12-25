// editor/uses.rs — where something is used: a picture of a tileset, or a whole
// file. For the question before it is renamed or deleted, or its name is taken
// away.
//
// What is open counts as it is on the screen, saved or not, and the rest as its
// file says. A script is only searched for names in quotes. It can also put a
// name together from parts (`side + "_" + kind`), and no search finds that. So the
// question says that some uses may be missing, and changes nothing by itself. Step
// 5-11 adds "rename and update everywhere", and Where Is It Used.
//
// A level can name another file in more than one way: from the project's folder,
// or from its own (`resolve_exit_path` in bristlebit-sim tries both). `meant` does
// the same with the list of files the editor has.

use bristlebit::files::{file_key, OnDisk};
use bristlebit::project::ProjectData;
use bristlebit_sim::graph::NodeKind;
use bristlebit_sim::level::{split_spawn_target, LevelData, ObjectRecord, TileRecord};
use bristlebit_sim::tileset::SpriteRef;

use super::assets::{asset_prefix, classify, AssetRef};
use super::EditorState;

/// The lines of a script that name the picture, from 1. `"tileset:picture"`
/// always counts, and `"picture"` alone only when the tileset is named somewhere in
/// the same script: a tag may well have the same name.
fn lines_with(text: &str, tileset: &str, picture: &str) -> Vec<usize> {
    let both = format!("{tileset}:{picture}");
    let names_it = lines_naming(text, |_, name| name == tileset);
    lines_naming(text, |_, name| name == both || !names_it.is_empty() && name == picture)
}

/// The lines of a script, from 1, with something in quotes that `is_it` says yes to.
/// It gets the whole line too. Comments do not count.
fn lines_naming(text: &str, is_it: impl Fn(&str, &str) -> bool) -> Vec<usize> {
    let lines = text.lines().enumerate();
    lines.filter(|(_, l)| quoted(l).iter().any(|q| is_it(l, q))).map(|(n, _)| n + 1).collect()
}

/// What stands in quotes in a line of a script, up to where a comment begins.
fn quoted(line: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut inside: Option<(char, String)> = None;
    let mut letters = line.chars().peekable();
    while let Some(c) = letters.next() {
        inside = match (inside.take(), c) {
            (Some((quote, text)), c) if c == quote => {
                found.push(text);
                None
            }
            (Some((quote, mut text)), c) => {
                // `\\` is one backslash, and `\"` does not end it.
                let c = if c == '\\' { letters.next().unwrap_or(c) } else { c };
                text.push(c);
                Some((quote, text))
            }
            (None, '"' | '`') => Some((c, String::new())),
            (None, '/') if letters.peek() == Some(&'/') => break,
            (None, _) => None,
        };
    }
    found
}

/// Which of `files` a level or a script means by `named`: from the folder it is
/// in, `folder`, then the one above, up to the project's own.
pub(super) fn meant<'a>(named: &str, folder: &str, files: &'a [String]) -> Option<&'a String> {
    let named = named.replace('\\', "/");
    let named = named.trim_start_matches("./");
    let mut folder = Some(folder);
    while let Some(inside) = folder {
        let path = if inside.is_empty() { named.to_string() } else { format!("{inside}/{named}") };
        // Other capitals are the same file on Windows, and would break the exit
        // elsewhere, so they count.
        if let Some(file) = files.iter().find(|f| f.eq_ignore_ascii_case(&path)) {
            return Some(file);
        }
        folder = (!inside.is_empty()).then(|| inside.rsplit_once('/').map_or("", |(up, _)| up));
    }
    None
}

/// The folder a file of the project is in, or nothing for the project's own.
fn folder_of(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(folder, _)| folder)
}

/// Whether something in quotes in a script means `file`. A script does not say
/// which level runs it, so a name without its folder counts as well.
fn text_means(named: &str, file: &str, files: &[String]) -> bool {
    let named = named.replace('\\', "/").to_lowercase();
    let named = split_spawn_target(named.trim_start_matches("./")).0;
    if named.is_empty() {
        return false;
    }
    let file = file.to_lowercase();
    let exactly = files.iter().any(|f| f.to_lowercase() == named);
    named == file
        || !exactly
            && (file.ends_with(&format!("/{named}")) || named.ends_with(&format!("/{file}")))
}

fn counted(name: &str, n: usize, what: &str) -> String {
    match n {
        1 => format!("{name}: 1 {what}"),
        n => format!("{name}: {n} {what}s"),
    }
}

fn at_lines(name: &str, lines: &[usize]) -> Option<String> {
    let first = lines.first()?;
    Some(match lines.len() {
        1 => format!("{name}, line {first}"),
        n => format!("{name}, line {first} and {} more", n - 1),
    })
}

/// A level of the project, as it is on the screen or in its file.
struct Level {
    label: String,
    /// As the project names it. Empty for one that is outside.
    file: String,
    tiles: Vec<TileRecord>,
    objects: Vec<ObjectRecord>,
}

struct Clip {
    label: String,
    tileset: String,
    frames: Vec<String>,
}

impl EditorState {
    /// `path` as the project names it: from its folder on, with `/`.
    pub(super) fn as_in_project(&self, path: &str) -> Option<String> {
        let root = file_key(self.project_folder.as_deref()?);
        let key = file_key(path);
        key.strip_prefix(&format!("{}/", root.trim_end_matches('/'))).map(str::to_string)
    }

    /// Whether a level in front names a file that is not in the project. `files` is
    /// the list of that kind.
    pub(super) fn is_gone(&self, named: &str, files: &[String]) -> bool {
        // Without a project there is no list, and a full path is not looked for.
        let Some(level) = self.as_in_project(self.level.disk.path()) else { return false };
        let is_full = std::path::Path::new(named).is_absolute();
        !named.is_empty() && !is_full && meant(named, folder_of(&level), files).is_none()
    }

    fn all_levels(&self) -> Vec<Level> {
        let root = self.project_folder.clone().unwrap_or_default();
        let open = self.level.iter().map(|(_, doc)| Level {
            label: doc.label(),
            file: self.as_in_project(doc.disk.path()).unwrap_or_default(),
            tiles: doc.grid.tiles.values().cloned().collect(),
            objects: doc.grid.objects.values().cloned().collect(),
        });
        let mut levels: Vec<Level> = open.collect();
        for file in &self.project_levels {
            let path = format!("{root}/{file}");
            let key = file_key(&path);
            if self.level.find(|d| d.disk.is_at(&key)).is_some() {
                continue;
            }
            if let Ok(level) = LevelData::load(&path) {
                levels.push(Level {
                    label: file.strip_suffix(".level").unwrap_or(file).to_string(),
                    file: file.clone(),
                    tiles: level.all_tiles(),
                    objects: level.objects,
                });
            }
        }
        levels
    }

    fn all_clips(&self) -> Vec<Clip> {
        let root = self.project_folder.clone().unwrap_or_default();
        let label = |name: &str| format!("{name} clip");
        let open = self.clip.iter().map(|(_, doc)| Clip {
            label: label(&doc.content.name),
            tileset: doc.content.tileset.clone().unwrap_or_default(),
            frames: doc.content.frames.clone(),
        });
        let mut clips: Vec<Clip> = open.collect();
        for (name, clip) in &self.sprites.clips {
            let path = file_key(super::sprites::SpriteAssets::clip_path(&root, name));
            let is_open = |c: &super::clip_editor::ClipEditor| {
                c.disk.as_ref().is_some_and(|d| d.is_at(&path))
            };
            if self.clip.find(is_open).is_none() {
                clips.push(Clip {
                    label: label(name),
                    tileset: clip.tileset.clone(),
                    frames: clip.frames.clone(),
                });
            }
        }
        clips
    }

    /// Every script with its text.
    fn all_scripts(&self) -> Vec<(String, String)> {
        let root = self.project_folder.clone().unwrap_or_default();
        let open = self.script.iter().filter_map(|(_, s)| Some((s.name.clone()?, s.text())));
        let mut scripts: Vec<(String, String)> = open.collect();
        for file in &self.project_scripts {
            let path = format!("{root}/{file}");
            let key = file_key(&path);
            if self.script.find(|d| d.disk.is_at(&key)).is_none() {
                let text = bristlebit::files::read_text(&path);
                scripts.extend(text.ok().map(|text| (file.clone(), text)));
            }
        }
        scripts
    }

    /// Each script in which something in quotes is what `is_it` looks for.
    fn scripts_naming(&self, is_it: impl Fn(&str, &str) -> bool) -> Vec<String> {
        let scripts = self.all_scripts();
        let named = scripts.iter().map(|(name, text)| at_lines(name, &lines_naming(text, &is_it)));
        named.flatten().collect()
    }

    /// Each level with tiles or objects that look like this, and how many.
    fn levels_showing(
        &self,
        tile: impl Fn(&TileRecord) -> bool,
        object: impl Fn(&ObjectRecord) -> bool,
    ) -> Vec<String> {
        let count = |level: Level| {
            let tiles = level.tiles.iter().filter(|t| tile(t)).count();
            let n = tiles + level.objects.iter().filter(|o| object(o)).count();
            (n > 0).then(|| counted(&level.label, n, "tile"))
        };
        self.all_levels().into_iter().filter_map(count).collect()
    }

    /// Each place on a line of its own, such as `Town: 14 tiles`.
    pub(super) fn uses_of_picture(&mut self, tileset: &str, picture: &str) -> Vec<String> {
        // There may be new files, from another program.
        self.refresh_project_files();
        let wanted = Some(SpriteRef::new(tileset, picture));
        let mut uses = self.levels_showing(|t| t.sprite == wanted, |o| o.sprite == wanted);
        let entries = self.palette.tiles.iter().filter(|t| t.sprite == wanted);
        uses.extend(entries.map(|t| format!("Palette: {}", t.name)));
        for clip in self.all_clips() {
            if clip.tileset == tileset && clip.frames.iter().any(|f| f == picture) {
                uses.push(clip.label);
            }
        }
        for (name, text) in self.all_scripts() {
            uses.extend(at_lines(&name, &lines_with(&text, tileset, picture)));
        }
        uses
    }

    /// The same for the file at `path`: a level, a script, a tileset, a clip or a
    /// picture (R235, R245). Nothing for other kinds, and for one outside.
    pub(super) fn uses_of_file(&mut self, path: &str) -> Vec<String> {
        self.refresh_project_files();
        let Some(file) = self.as_in_project(path) else { return Vec::new() };
        if file.ends_with(".level") {
            return self.uses_of_level(&file);
        }
        if file.ends_with(".rhai") {
            return self.uses_of_script(&file);
        }
        let (folder, name) = file.rsplit_once('/').unwrap_or((".", &file));
        let row = asset_prefix(folder, name).map(|kind| format!("{kind}{name}"));
        match row.and_then(|row| classify(folder, &row)) {
            Some(AssetRef::Tileset(name)) => self.uses_of_tileset(&name),
            Some(AssetRef::Clip(name)) => self.uses_of_clip(&name),
            Some(AssetRef::Image(file)) => self.uses_of_image(&file),
            _ => Vec::new(),
        }
    }

    fn uses_of_level(&self, file: &str) -> Vec<String> {
        let mut files = self.project_levels.clone();
        if !files.iter().any(|f| f == file) {
            files.push(file.to_string()); // it was never saved
        }
        let mut uses = Vec::new();
        // The settings on the screen come before those in the file.
        let root = self.project_folder.clone().unwrap_or_default();
        let settings = self.settings.as_ref().map(|s| s.data.clone());
        let settings = settings.or_else(|| ProjectData::load(&root).ok());
        let start = settings.and_then(|s| s.start_level).unwrap_or_default();
        if meant(&start, "", &files).map(String::as_str) == Some(file) {
            uses.push("Project Settings: the game starts here".to_string());
        }
        for level in self.all_levels() {
            let is_it = |named: &str| {
                let named = split_spawn_target(named).0;
                meant(named, folder_of(&level.file), &files).map(String::as_str) == Some(file)
            };
            for object in &level.objects {
                if object.next_level.as_deref().is_some_and(is_it) {
                    uses.push(format!("{}: the exit of {}", level.label, called(object)));
                }
                let nodes = object.graph.iter().flat_map(|g| &g.nodes);
                let mut kinds = nodes.map(|n| &n.kind);
                if kinds.any(|k| matches!(k, NodeKind::LoadLevel { path } if is_it(path))) {
                    uses.push(format!("{}: the graph of {}", level.label, called(object)));
                }
            }
        }
        uses.extend(self.scripts_naming(|_, name| text_means(name, file, &files)));
        uses
    }

    fn uses_of_script(&self, file: &str) -> Vec<String> {
        let files = &self.project_scripts;
        let mut uses = Vec::new();
        for level in self.all_levels() {
            let is_it = |o: &&ObjectRecord| {
                let named = o.script.as_deref().unwrap_or_default();
                meant(named, folder_of(&level.file), files).map(String::as_str) == Some(file)
            };
            let users: Vec<String> = level.objects.iter().filter(is_it).map(called).collect();
            uses.extend(match users.as_slice() {
                [] => None,
                [one] => Some(format!("{}: {one}", level.label)),
                [first, rest @ ..] => {
                    Some(format!("{}: {first} and {} more", level.label, rest.len()))
                }
            });
        }
        // `push_scene("shop")` means scenes/shop.rhai, and Escape the pause screen.
        let scene = file.strip_prefix("scenes/").and_then(|f| f.strip_suffix(".rhai"));
        if scene == Some("pause") {
            uses.push("Escape: this is the game's own pause screen".to_string());
        }
        uses.extend(self.scripts_naming(|line, name| {
            text_means(name, file, files) || Some(name) == scene && line.contains("push_scene")
        }));
        uses
    }

    fn uses_of_tileset(&self, name: &str) -> Vec<String> {
        let is_it = |s: &Option<SpriteRef>| s.as_ref().is_some_and(|s| s.tileset == name);
        let mut uses = self.levels_showing(|t| is_it(&t.sprite), |o| is_it(&o.sprite));
        let entries = self.palette.tiles.iter().filter(|t| is_it(&t.sprite)).count();
        if entries > 0 {
            uses.push(counted("Palette", entries, "tile"));
        }
        let clips = self.all_clips().into_iter().filter(|c| c.tileset == name);
        uses.extend(clips.map(|c| c.label));
        let start = format!("{name}:");
        uses.extend(self.scripts_naming(|_, q| q == name || q.starts_with(&start)));
        uses
    }

    fn uses_of_clip(&self, name: &str) -> Vec<String> {
        let is_it = |clip: &Option<String>| clip.as_deref() == Some(name);
        let mut uses = self.levels_showing(|t| is_it(&t.clip), |o| is_it(&o.clip));
        let entries = self.palette.tiles.iter().filter(|t| is_it(&t.clip));
        uses.extend(entries.map(|t| format!("Palette: {}", t.name)));
        // A tag can have the same name, so the line has to be about a clip.
        uses.extend(self.scripts_naming(|line, q| q == name && line.contains("clip")));
        uses
    }

    fn uses_of_image(&self, file: &str) -> Vec<String> {
        let files = [file.to_string()];
        let is_it = |named: &Option<String>| {
            named.as_deref().is_some_and(|named| text_means(named, file, &files))
        };
        let mut uses = self.levels_showing(|_| false, |o| is_it(&o.texture));
        for (name, tileset) in &self.sprites.tilesets {
            let image = format!("{}/{}", bristlebit_sim::tileset::TILESET_DIR, tileset.data.image);
            if image.eq_ignore_ascii_case(file) {
                uses.push(format!("{name} tileset"));
            }
        }
        uses.extend(self.scripts_naming(|_, q| text_means(q, file, &files)));
        uses
    }
}

/// What a question calls an object.
fn called(object: &ObjectRecord) -> String {
    match (object.name.trim(), object.tag.trim()) {
        ("", "") => format!("the object at ({},{})", object.x, object.y),
        ("", tag) => tag.to_string(),
        (name, _) => name.to_string(),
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

    #[test]
    fn what_stands_in_quotes_is_found_and_a_comment_is_not() {
        assert_eq!(quoted(r#"f("a", `b`); // "c""#), ["a", "b"]);
        assert_eq!(quoted(r#"f("say \"hi\"", "a\\b")"#), [r#"say "hi""#, r"a\b"]);
        assert_eq!(quoted(r#"play("http://x")"#), ["http://x"], "that is no comment");
        assert!(quoted("it's").is_empty());
    }

    #[test]
    fn a_name_means_the_file_nearest_to_who_uses_it() {
        let files = ["caves/b.level", "caves/deep/a.level", "town.level"].map(String::from);
        let find = |named, folder| meant(named, folder, &files).map(String::as_str);
        assert_eq!(find("b.level", "caves/deep"), Some("caves/b.level"));
        assert_eq!(find("Town.level", "caves/deep"), Some("town.level"));
        assert_eq!(find("caves\\b.level", ""), Some("caves/b.level"));
        assert_eq!(find("b.level", ""), None, "it is not in that folder");
        assert_eq!(find("own.level", ""), None);
        // A script does not say from where.
        assert!(text_means("b.level#door", "caves/b.level", &files));
        assert!(text_means("game/town.level", "town.level", &files));
        assert!(!text_means("wn.level", "town.level", &files));
        let twins = ["a.level", "caves/a.level"].map(String::from);
        assert!(!text_means("a.level", "caves/a.level", &twins), "that is the other one");
    }
}
