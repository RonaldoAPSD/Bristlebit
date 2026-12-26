// project.rs — Bristlebit project folder format.
//
// ── WHAT IS A PROJECT? ────────────────────────────────────────────────────────
//
// A project is simply a folder on disk that holds level files:
//
//   my_game/
//     project.ron     ← optional metadata file (name, future settings)
//     main.level      ← a level file in RON format
//     dungeon.level   ← another level
//     ...
//
// `project.ron` is OPTIONAL. If it's missing, the folder itself is still a
// valid project and its folder name is used as the project name.
// This means you can open any folder containing .level files as a project.
//
// ── WHY A SEPARATE project.ron? ──────────────────────────────────────────────
//
// The project file exists so we can store project-level metadata (name, author,
// version, etc.) separately from any individual level. Currently it only stores
// `name`, but it's structured as a proper struct so more fields can be added
// without breaking existing projects.
//
// ── HOW THE START SCREEN USES THIS ───────────────────────────────────────────
//
// When the user clicks "Open Project" in the start screen, `find_projects(".")`
// scans the current directory for project subfolders and returns their names.
// The user picks one, and `levels_in(folder)` returns all .level files inside it.

use serde::{Deserialize, Serialize};
use std::fs;

// ── ProjectData ───────────────────────────────────────────────────────────────

// There is no "visual style" setting (ASCII vs sprites) any more: a level
// mixes glyphs and sprites freely, so the choice never selected anything —
// all it did was pick a new project's starting `world_cell`. It was removed
// after Step 9.5-5 (the New Project wizard's style step, the Project
// Settings row and this field with it). A `project.ron` that still has a
// `visual_style:` line loads fine: serde skips a key the struct doesn't
// have (`an_old_project_ron_with_visual_style_still_loads`). A sprite game
// sets its square cell in Project Settings (World cell, Pixels per unit).

/// Whether the game is real-time or turn-based. The rules need to know, so it
/// is defined in the simulation.
pub use bristlebit_sim::scheduler::GameplayLoop;

/// How a game fills the window.
pub use crate::renderer::Scaling;

/// Metadata stored in a project's `project.ron` file.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ProjectData {
    /// Human-readable project name (e.g. "My Platformer").
    pub name: String,

    /// Whether the game is real-time or turn-based.
    #[serde(default = "default_gameplay_loop")]
    pub gameplay_loop: GameplayLoop,

    /// The default level to load when opening this project.
    #[serde(
        default = "default_start_level",
        deserialize_with = "bristlebit_sim::level_source::read_path_if_any"
    )]
    pub start_level: Option<String>,

    /// Source-texture pixels per world unit, for a `Sprite` whose `size` is
    /// `None` ("natural size" — Phase 3, docs/bristlebit-refactor-plan.md).
    /// Defaults to 8 (the font atlas's cell width in pixels), so an 8x8
    /// pixel-art sprite sized to match the ASCII grid occupies exactly one
    /// world unit — the same footprint a glyph would.
    #[serde(default = "default_pixels_per_unit")]
    pub pixels_per_unit: f32,

    /// Step 7.5-7 (docs/bristlebit-master-plan.md §5.6): which `TurnModel`
    /// `Simulation::run_actor_turn`'s cost fallback uses when a script
    /// doesn't call `ctx.act(cost)` itself — see that type's own doc
    /// comment (`bristlebit_sim::scheduler`). `#[serde(default)]` (not a named
    /// default fn — `TurnModel` derives its own `Default`, `Alternating`)
    /// reads `Alternating` for every pre-7.5-7 `project.ron`, matching the
    /// only behavior that ever existed before this step.
    #[serde(default)]
    pub turn_model: bristlebit_sim::scheduler::TurnModel,

    /// Step 9-5 (docs/bristlebit-master-plan.md §5.8): the size of one WORLD
    /// cell in logical pixels, (width, height). Defaults to the glyph cell
    /// (8×16), which is every project before this step — so an ASCII
    /// project changes nothing. A sprite project whose art is square sets
    /// it square (the RPG demo: 16×16), and its tiles, sprites and world
    /// glyphs then draw square. Only the world stretches: the HUD, menus,
    /// dialogue and every script screen coordinate stay on the 8×16 glyph
    /// grid. Each axis should be a whole multiple of the glyph cell's
    /// (8 and 16) for crisp glyphs; `cell_scale` accepts anything positive.
    #[serde(default = "default_world_cell")]
    pub world_cell: (u32, u32),

    /// Step 1-8: how many pixels of the game a player sees, (width, height).
    /// It is drawn as big as the window has room for (`scaling`), so
    /// a bigger screen shows a bigger picture and never more of the world.
    /// New projects have 640×360, which fills 720p, 1080p, 1440p and 4K
    /// screens exactly. A project without the setting has 640×384, what its
    /// window opened with before.
    #[serde(default = "default_view")]
    pub view: (u32, u32),

    /// Step 1-21: whether that fills the screen, or is only ever a whole number of
    /// times bigger. A project without the setting fills it.
    #[serde(default)]
    pub scaling: Scaling,

    /// Step 9.5-3: how many turns one simulation step may resolve while
    /// the next actor due is an AI one (`Simulation::
    /// set_ai_turns_per_step`). 1 — every project before this step — is one
    /// actor per step; a turn-based game with many monsters sets it high
    /// (the roguelike: 256) so they all answer the player's move at once.
    #[serde(default = "default_ai_turns_per_step")]
    pub ai_turns_per_step: u32,
}

fn default_ai_turns_per_step() -> u32 {
    1
}

/// Play-mode settings a project carries, bundled — Step 9-5: these used to
/// travel as separate arguments (loop, pixels per unit, turn model) through
/// every launch path in `bristlebit-app`, and `world_cell` would have made a
/// fourth. `Default` is what a level with no `project.ron` gets.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaySettings {
    pub gameplay_loop: GameplayLoop,
    pub pixels_per_unit: f32,
    pub turn_model: bristlebit_sim::scheduler::TurnModel,
    pub world_cell: (u32, u32),
    pub view: (u32, u32), // Step 1-8
    pub scaling: Scaling,
    pub ai_turns_per_step: u32, // Step 9.5-3
}

impl Default for PlaySettings {
    fn default() -> Self {
        PlaySettings {
            gameplay_loop: GameplayLoop::RealTime,
            pixels_per_unit: default_pixels_per_unit(),
            turn_model: Default::default(),
            world_cell: default_world_cell(),
            view: default_view(),
            scaling: Scaling::default(),
            ai_turns_per_step: default_ai_turns_per_step(),
        }
    }
}

impl PlaySettings {
    /// Screen (glyph) cells one world unit spans at zoom 1, per axis —
    /// `world_cell / (CELL_W, CELL_H)`. A zero or absurd size falls back to
    /// the glyph cell rather than dividing by zero or vanishing.
    pub fn cell_scale(&self) -> (f32, f32) {
        let axis = |v: u32, glyph: usize| -> f32 {
            if v == 0 || v > 1024 {
                1.0
            } else {
                v as f32 / glyph as f32
            }
        };
        (
            axis(self.world_cell.0, crate::renderer::CELL_W),
            axis(self.world_cell.1, crate::renderer::CELL_H),
        )
    }

    /// The view size to play with. One that nobody can have meant, typed into
    /// `project.ron` by hand, is replaced by the default.
    pub fn view_size(&self) -> (u32, u32) {
        if is_view_size(self.view) {
            self.view
        } else {
            default_view()
        }
    }

    /// The world cell in logical pixels after `cell_scale`'s validation —
    /// what the editor canvas sizes a level cell with.
    pub fn world_cell_px(&self) -> (f32, f32) {
        let (kx, ky) = self.cell_scale();
        (kx * crate::renderer::CELL_W as f32, ky * crate::renderer::CELL_H as f32)
    }
}

fn default_gameplay_loop() -> GameplayLoop {
    GameplayLoop::RealTime
}
fn default_start_level() -> Option<String> {
    Some("main.level".to_string())
}
// pub so both PlayState (play.rs, same crate) and main.rs (the binary
// crate) can use this exact constant as their own fallback default, instead
// of a second hardcoded "8.0" drifting from this one.
pub fn default_pixels_per_unit() -> f32 {
    8.0
}
/// The glyph cell, 8×16 — see `ProjectData::world_cell`.
pub fn default_world_cell() -> (u32, u32) {
    (crate::renderer::CELL_W as u32, crate::renderer::CELL_H as u32)
}

/// 80 by 24 text cells — see `ProjectData::view`.
pub fn default_view() -> (u32, u32) {
    (640, 384)
}
/// What new projects start with.
pub const NEW_PROJECT_VIEW: (u32, u32) = (640, 360);

/// Whether a game can have a view this big. The smallest is 20 by 6 text
/// cells, the smallest window the engine draws in.
pub fn is_view_size((w, h): (u32, u32)) -> bool {
    (160..=4096).contains(&w) && (96..=4096).contains(&h)
}

/// A size in pixels, in text cells.
pub fn view_in_cells((w, h): (u32, u32)) -> (f32, f32) {
    (w as f32 / crate::renderer::CELL_W as f32, h as f32 / crate::renderer::CELL_H as f32)
}

/// The project the start screen has opened or made, for the editor to show.
#[derive(Debug, Clone)]
pub struct StartResult {
    pub project_folder: String,
    pub project_name: String,
    /// The level to show. If it has no file, the editor starts an empty one.
    pub level_path: String,
    /// Something the user should know, such as a level that could not be read.
    pub note: Option<String>,
}

impl ProjectData {
    /// Create a new ProjectData with the given settings. Every new project
    /// starts on the glyph cell (8x16) and 8 pixels per unit; a sprite game
    /// whose art is square sets both in Project Settings (16x16 and 16 for
    /// 16 px tiles — the RPG tutorial's first step).
    pub fn new(name: impl Into<String>, gameplay_loop: GameplayLoop) -> Self {
        ProjectData {
            name: name.into(),
            gameplay_loop,
            start_level: Some("main.level".to_string()),
            pixels_per_unit: default_pixels_per_unit(),
            turn_model: bristlebit_sim::scheduler::TurnModel::default(),
            world_cell: default_world_cell(),
            view: NEW_PROJECT_VIEW,
            scaling: Scaling::default(),
            // A new turn-based game answers the player's move with every
            // monster at once (Step 9.5-3); a `project.ron` without the key
            // keeps 1, one actor per step, as it always ran.
            ai_turns_per_step: match gameplay_loop {
                GameplayLoop::TurnBased => 256,
                GameplayLoop::RealTime => default_ai_turns_per_step(),
            },
        }
    }

    /// This project's play-mode settings (Step 9-5).
    pub fn play_settings(&self) -> PlaySettings {
        PlaySettings {
            gameplay_loop: self.gameplay_loop,
            pixels_per_unit: self.pixels_per_unit,
            turn_model: self.turn_model,
            world_cell: self.world_cell,
            view: self.view,
            scaling: self.scaling,
            ai_turns_per_step: self.ai_turns_per_step,
        }
    }

    /// Write a `project.ron` file into the given folder.
    ///
    /// Creates (or overwrites) `<folder>/project.ron` with the serialized data.
    /// Returns an error if the folder doesn't exist or can't be written.
    pub fn save(&self, folder: &str) -> Result<(), Box<dyn std::error::Error>> {
        crate::files::write_file(Self::path_in(folder), self.to_ron()?)?;
        Ok(())
    }

    /// The settings as the text of a `project.ron`.
    pub fn to_ron(&self) -> Result<String, ron::Error> {
        let config = ron::ser::PrettyConfig::new().depth_limit(2).new_line("\n".to_string());
        ron::ser::to_string_pretty(self, config)
    }

    /// The settings in the text of a `project.ron`.
    pub fn from_ron(text: &str) -> Result<Self, ron::error::SpannedError> {
        // R121: a byte-order mark some editors write isn't RON.
        ron::de::from_str(bristlebit_sim::level_source::strip_bom(text))
    }

    /// Where the project in `folder` keeps its settings.
    pub fn path_in(folder: &str) -> String {
        format!("{folder}/project.ron")
    }

    /// Read and parse `<folder>/project.ron`.
    ///
    /// Returns Err if the file is missing or malformed. The caller can then
    /// fall back to using the folder name (see `name_for()` below).
    pub fn load(folder: &str) -> Result<Self, Box<dyn std::error::Error>> {
        Ok(Self::from_ron(&fs::read_to_string(Self::path_in(folder))?)?)
    }

    /// Get the display name for a project folder.
    ///
    /// Tries to read `project.ron` first. If that fails (file missing, malformed,
    /// permissions error), falls back to the folder's own name.
    ///
    /// This is the "safe" way to get a project name — always returns something
    /// human-readable even for folders without a `project.ron`.
    pub fn name_for(folder: &str) -> String {
        ProjectData::load(folder).map(|p| p.name).unwrap_or_else(|_| {
            // Extract just the final path component (the folder's own name).
            std::path::Path::new(folder)
                .file_name()
                .map(|n| n.to_string_lossy().to_string())
                .unwrap_or_else(|| folder.to_string())
        })
    }

    /// List all `.level` files inside `folder`, returned as sorted full paths.
    ///
    /// Example: for `my_game/`, returns `["my_game/dungeon.level", "my_game/main.level"]`
    ///
    /// Returns an empty Vec if the folder doesn't exist or can't be read.
    pub fn levels_in(folder: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(folder) else { return Vec::new() };
        let mut files: Vec<String> = entries
            .filter_map(|e| e.ok())
            .filter_map(|e| {
                let name = e.file_name().to_string_lossy().to_string();
                if name.ends_with(".level") {
                    // Build the full relative path: folder/filename.level
                    Some(format!("{}/{}", folder, name))
                } else {
                    None
                }
            })
            .collect();
        files.sort();
        files
    }

    /// The project's levels wherever they are: the ones beside `project.ron`
    /// or, when there are none, the ones in its subfolders (R153). Full
    /// paths, sorted.
    ///
    /// Only a folder that has a `project.ron` is searched below its top, so
    /// that picking a whole drive by mistake does not read all of it.
    pub fn all_levels_in(folder: &str) -> Vec<String> {
        /// How many folders deep a level can be.
        const DEEPEST: usize = 6;
        fn search(folder: &str, depth: usize, found: &mut Vec<String>) {
            found.extend(ProjectData::levels_in(folder));
            let Ok(entries) = fs::read_dir(folder) else { return };
            for entry in entries.filter_map(|e| e.ok()) {
                let name = entry.file_name().to_string_lossy().into_owned();
                // `file_type` does not follow links, so a link cannot loop.
                let is_dir = entry.file_type().is_ok_and(|t| t.is_dir());
                if is_dir && depth < DEEPEST && !name.starts_with('.') {
                    search(&format!("{folder}/{name}"), depth + 1, found);
                }
            }
        }
        let mut levels = ProjectData::levels_in(folder);
        if levels.is_empty() && ProjectData::exists_in(folder) {
            search(folder, 0, &mut levels);
            levels.sort();
        }
        levels
    }

    /// The project folder a level belongs to: the nearest folder with a
    /// `project.ron`, starting from the level's own and going up, else the
    /// level's own folder.
    ///
    /// R138: a level named without a folder (`bristlebit main.level`, typed
    /// inside the project) belongs to the current folder, `"."`. It used to
    /// be looked for in a folder with an empty name, so its `project.ron`
    /// was ignored; so was the one above a level kept in `levels/`.
    pub fn folder_of(level_path: &str) -> String {
        Self::folder_of_from(level_path, &std::env::current_dir().unwrap_or_default())
    }

    /// `folder_of`, with the current folder given.
    fn folder_of_from(level_path: &str, current: &std::path::Path) -> String {
        /// How many folders up to look; as deep as `all_levels_in` goes down.
        const FARTHEST: usize = 6;
        let named = |p: &std::path::Path| match p.to_string_lossy() {
            name if name.is_empty() => ".".to_string(),
            name => name.into_owned(),
        };
        let level = std::path::Path::new(level_path);
        let full = current.join(level);
        // The folders as the caller wrote them come first, so that a
        // relative path stays one; then those above the current folder.
        let written = level.ancestors().skip(1);
        let above = full.ancestors().skip(1 + written.clone().count());
        written
            .chain(above)
            .take(FARTHEST + 1)
            .find(|folder| current.join(folder).join("project.ron").is_file())
            .or(level.parent())
            .map(named)
            .unwrap_or_else(|| ".".to_string())
    }

    /// Whether `folder` has a `project.ron`, readable or not.
    pub fn exists_in(folder: &str) -> bool {
        std::path::Path::new(folder).join("project.ron").exists()
    }

    /// Scan `dir` for subdirectories that look like Bristlebit projects.
    ///
    /// A directory qualifies if it contains either:
    ///   - a `project.ron` file, OR
    ///   - at least one `.level` file
    ///
    /// Returns sorted folder names (not full paths). For example, scanning "."
    /// might return `["my_game", "space_shooter", "test_level"]`.
    ///
    /// Hidden directories (starting with `.`) are automatically excluded because
    /// `fs::read_dir` returns them and we don't filter by name here — be aware.
    pub fn find_projects(dir: &str) -> Vec<String> {
        let Ok(entries) = fs::read_dir(dir) else { return Vec::new() };
        let mut folders: Vec<String> = entries
            .filter_map(|e| e.ok())
            // Only consider subdirectories, not files.
            .filter(|e| e.file_type().map(|t| t.is_dir()).unwrap_or(false))
            .filter(|e| {
                let path = e.path();
                // Qualify: has project.ron OR has at least one .level file.
                let has_ron = path.join("project.ron").exists();
                let has_level = fs::read_dir(&path)
                    .map(|rd| {
                        rd.filter_map(|x| x.ok())
                            .any(|x| x.file_name().to_string_lossy().ends_with(".level"))
                    })
                    .unwrap_or(false);
                has_ron || has_level
            })
            // Return just the folder name, not the full path.
            .map(|e| e.file_name().to_string_lossy().to_string())
            .collect();
        folders.sort();
        folders
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Step 9-5: a `project.ron` written before `world_cell` existed loads
    /// with the glyph cell, so every existing project draws as before.
    #[test]
    fn an_old_project_ron_gets_the_glyph_world_cell() {
        let p: ProjectData = ron::de::from_str(
            "(name: \"Old\", visual_style: ClassicASCII, gameplay_loop: TurnBased)",
        )
        .expect("an old project.ron parses");
        assert_eq!(p.world_cell, (8, 16));
        assert_eq!(p.play_settings().cell_scale(), (1.0, 1.0));
        assert_eq!(p.play_settings().gameplay_loop, GameplayLoop::TurnBased);
    }

    #[test]
    fn r138_a_level_finds_its_project_from_inside_and_from_above() {
        let base =
            std::env::temp_dir().join(format!("bristlebit-{}", std::process::id())).join("r138");
        let _ = fs::remove_dir_all(&base);
        let game = base.join("game");
        fs::create_dir_all(game.join("levels")).unwrap();
        fs::create_dir_all(base.join("loose")).unwrap();
        fs::write(game.join("project.ron"), "").unwrap();
        let folder = |level: &str, current: &std::path::Path| {
            ProjectData::folder_of_from(level, current).replace('\\', "/")
        };
        // Typed inside the project, as in the defect.
        assert_eq!(folder("main.level", &game), ".");
        assert_eq!(folder("levels/one.level", &game), ".");
        // Typed from the folder above.
        assert_eq!(folder("game/main.level", &base), "game");
        assert_eq!(folder("game/levels/one.level", &base), "game");
        // Typed inside the levels folder, below the project.
        let whole = |p: &std::path::Path| p.to_string_lossy().replace('\\', "/");
        assert_eq!(folder("one.level", &game.join("levels")), whole(&game));
        // A full path, and levels with no project at all.
        assert_eq!(folder(&whole(&game.join("levels/one.level")), &base), whole(&game));
        assert_eq!(folder("loose/x.level", &base), "loose");
        assert_eq!(folder("x.level", &base.join("loose")), ".");
        assert_eq!(folder("", &base), ".");
        let _ = fs::remove_dir_all(&base);
    }

    /// The name goes to everything that asks for it, the start screen and the settings
    /// page too, so it is set right where the file is read.
    #[test]
    fn r264_a_start_level_may_be_written_with_backslashes() {
        let read = |line: &str| ProjectData::from_ron(&format!("(name: \"Old\"{line})")).unwrap();
        let named = read(r#", start_level: Some("acts\\one.level")"#);
        assert_eq!(named.start_level.as_deref(), Some("acts/one.level"));
        assert_eq!(read(", start_level: None").start_level, None);
        assert_eq!(read("").start_level.as_deref(), Some("main.level"), "as before");
    }

    #[test]
    fn a_square_world_cell_scales_the_world_two_to_one() {
        let s = PlaySettings { world_cell: (16, 16), ..Default::default() };
        assert_eq!(s.cell_scale(), (2.0, 1.0));
        let s = PlaySettings { world_cell: (32, 32), ..Default::default() };
        assert_eq!(s.cell_scale(), (4.0, 2.0));
    }

    /// Step 1-8: a project from before the setting goes on showing what its
    /// window opened with. A new one gets a size that fills common screens.
    #[test]
    fn an_old_project_keeps_its_view_and_a_new_one_fits_common_screens() {
        let old: ProjectData = ron::de::from_str("(name: \"Old\")").unwrap();
        assert_eq!(old.play_settings().view_size(), (640, 384));
        assert_eq!(view_in_cells((640, 384)), (80.0, 24.0));
        let new = ProjectData::new("New", GameplayLoop::RealTime);
        assert_eq!(new.play_settings().view_size(), (640, 360));
        assert_eq!(view_in_cells((640, 360)), (80.0, 22.5));
        for view in [(0, 360), (640, 5), (100_000, 360)] {
            let s = PlaySettings { view, ..Default::default() };
            assert_eq!(s.view_size(), (640, 384), "{view:?}");
        }
    }

    /// Step 1-21: every project from before fills the screen, and the other choice is
    /// kept in the file.
    #[test]
    fn a_project_without_the_scaling_setting_fills_the_screen() {
        let old: ProjectData = ron::de::from_str("(name: \"Old\", view: (640, 360))").unwrap();
        assert_eq!(old.play_settings().scaling, Scaling::Fill);
        let mut new = ProjectData::new("New", GameplayLoop::RealTime);
        assert_eq!(new.scaling, Scaling::Fill);
        new.scaling = Scaling::WholeNumbers;
        let read = ProjectData::from_ron(&new.to_ron().unwrap()).unwrap();
        assert_eq!(read.play_settings().scaling, Scaling::WholeNumbers);
    }

    #[test]
    fn a_zero_or_absurd_world_cell_falls_back_to_the_glyph_cell() {
        let s = PlaySettings { world_cell: (0, 5000), ..Default::default() };
        assert_eq!(s.cell_scale(), (1.0, 1.0));
    }

    /// A new project starts on the glyph cell, whatever its loop; a
    /// turn-based one answers the player with every monster at once.
    #[test]
    fn a_new_project_starts_on_the_glyph_cell() {
        let p = ProjectData::new("A", GameplayLoop::RealTime);
        assert_eq!(p.world_cell, (8, 16));
        assert_eq!(p.pixels_per_unit, 8.0);
        assert_eq!(p.ai_turns_per_step, 1);
        let p = ProjectData::new("T", GameplayLoop::TurnBased);
        assert_eq!(p.world_cell, (8, 16));
        assert_eq!(p.ai_turns_per_step, 256);
    }

    /// The visual-style option's removal: a `project.ron` written while it
    /// existed (every demo's, and every project made before) still loads,
    /// keeping what it set — the stale `visual_style` key is just skipped.
    #[test]
    fn an_old_project_ron_with_visual_style_still_loads() {
        let p: ProjectData = ron::de::from_str(
            "(name: \"Sq\", visual_style: Sprites2D, gameplay_loop: TurnBased, world_cell: (16, 16), pixels_per_unit: 16.0)",
        )
        .expect("a project.ron with visual_style parses");
        assert_eq!(p.name, "Sq");
        assert_eq!(p.world_cell, (16, 16));
        assert_eq!(p.pixels_per_unit, 16.0);
        assert_eq!(p.gameplay_loop, GameplayLoop::TurnBased);
    }
}
