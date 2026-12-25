// editor/project_settings.rs — File > Project Settings...: what is in the
// project's own `project.ron`, and what each setting can be.
//
// They are a document (documents/mod.rs): saved with Ctrl+S, with their own undo.
// The editor applies what it uses itself (the name in the title, the world cell
// for the canvas) immediately, and F5 plays with them as they are here
// (`files_to_play`). The page that shows them is
// impl_render/project_settings.rs.

use bristlebit::project::{GameplayLoop, ProjectData, Scaling, NEW_PROJECT_VIEW};
use bristlebit_sim::scheduler::TurnModel;
use bristlebit_sim::scripting::LogEntry;

use super::documents::DocId;
use super::{EditorMode, EditorState};

/// One thing on the page that can be changed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ProjectField {
    Name,
    StartLevel,
    /// Step 1-8: `view`, how much of the game a player sees.
    ViewW,
    ViewH,
    /// Step 1-21: `scaling`, how that fills the screen.
    Scaling,
    /// `world_cell`: how big a tile is on the screen.
    CellW,
    CellH,
    PixelsPerUnit,
    /// The two choices of `gameplay_loop`.
    RealTime,
    TurnBased,
    TurnModel,
    /// Step 9.5-3: `ai_turns_per_step`.
    AiTurns,
}

impl ProjectField {
    /// Of a number: what it is, and the least and the most it can be.
    pub fn number(self, p: &ProjectData) -> Option<(f64, f64, f64)> {
        Some(match self {
            // `is_view_size` says the same.
            ProjectField::ViewW => (p.view.0.into(), 160.0, 4096.0),
            ProjectField::ViewH => (p.view.1.into(), 96.0, 4096.0),
            ProjectField::CellW => (p.world_cell.0.into(), 1.0, 1024.0),
            ProjectField::CellH => (p.world_cell.1.into(), 1.0, 1024.0),
            ProjectField::PixelsPerUnit => (p.pixels_per_unit.into(), 0.01, 4096.0),
            ProjectField::AiTurns => (p.ai_turns_per_step.into(), 1.0, 1024.0),
            _ => return None,
        })
    }
}

/// The boxes of the page. More come with the steps that add what is in them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SettingsBox {
    Game,
    Screen,
    Turns,
}

impl SettingsBox {
    pub const ALL: [SettingsBox; 3] = [SettingsBox::Game, SettingsBox::Screen, SettingsBox::Turns];

    pub fn name(self) -> &'static str {
        match self {
            SettingsBox::Game => "Game",
            SettingsBox::Screen => "Screen",
            SettingsBox::Turns => "Turns",
        }
    }
    /// The field a click on its name goes to.
    pub fn first(self) -> ProjectField {
        match self {
            SettingsBox::Game => ProjectField::Name,
            SettingsBox::Screen => ProjectField::ViewW,
            SettingsBox::Turns => ProjectField::RealTime,
        }
    }
    fn words(self) -> &'static [&'static str] {
        match self {
            SettingsBox::Game => &["name", "starts on level"],
            SettingsBox::Screen => {
                &["view size", "scaling fill whole numbers", "tile size", "one unit pixels of art"]
            }
            SettingsBox::Turns => &["time real time turn-based", "order energy", "enemies"],
        }
    }
    /// How many rows it has.
    pub fn rows(self) -> usize {
        self.words().len()
    }
    /// Whether something in it is called like `find`.
    pub fn has(self, find: &str) -> bool {
        let find = find.trim().to_lowercase();
        self.name().to_lowercase().contains(&find) || self.words().iter().any(|w| w.contains(&find))
    }
}

/// The two kinds of time, as Project Settings and New Project call them.
pub const TIMES: [(GameplayLoop, &str); 2] =
    [(GameplayLoop::RealTime, "Real time"), (GameplayLoop::TurnBased, "Turn-based")];

/// The sizes of a tile that New Project offers. The first is that of a letter. Any
/// other one can be typed in Project Settings.
pub const TILES: [(u32, u32); 4] = [(8, 16), (16, 16), (32, 32), (48, 48)];

/// The views that New Project offers.
pub const VIEWS: [(u32, u32); 3] = [(320, 180), NEW_PROJECT_VIEW, (1280, 720)];

/// `16 x 16`.
pub fn size_name((w, h): (u32, u32)) -> String {
    format!("{w} x {h}")
}

/// What Project Settings and New Project say behind a view.
pub fn view_fits(view: (u32, u32), scaling: Scaling) -> &'static str {
    if fits_every_screen(view, scaling) {
        "fits every screen"
    } else {
        "bars on some screens"
    }
}

/// The two ways to fill a screen, in words.
pub const SCALINGS: [(Scaling, &str); 2] =
    [(Scaling::Fill, "Fill the screen"), (Scaling::WholeNumbers, "Whole numbers only")];

pub const TURN_MODELS: [TurnModel; 3] =
    [TurnModel::Alternating, TurnModel::Energy, TurnModel::ActionCost];

/// A turn order in words.
pub fn turn_model_name(model: TurnModel) -> &'static str {
    match model {
        TurnModel::Alternating => "Equal: everybody goes once",
        TurnModel::Energy => "Energy: fast units go more often",
        TurnModel::ActionCost => "Cost: big actions take longer",
    }
}

/// Whether a view fills the usual screens to their edges. All of them are 16 by 9, so a
/// game that is made as big as fits only needs that shape. One that is drawn a whole
/// number of times bigger has to go into each of them exactly.
pub fn fits_every_screen((w, h): (u32, u32), scaling: Scaling) -> bool {
    const SCREENS: [(u32, u32); 4] = [(1280, 720), (1920, 1080), (2560, 1440), (3840, 2160)];
    let fits = |(sw, sh): (u32, u32)| match scaling {
        Scaling::Fill => sw * h == sh * w,
        Scaling::WholeNumbers => sw % w == 0 && sh % h == 0 && sw / w == sh / h,
    };
    w > 0 && h > 0 && SCREENS.into_iter().all(fits)
}

/// Puts typed text in a field. A number outside its limits is moved inside them,
/// as everywhere in the kit. `Err` says what was wrong, and changes nothing.
pub fn set_project_field(
    p: &mut ProjectData,
    field: ProjectField,
    text: &str,
) -> Result<(), String> {
    let t = text.trim();
    if field == ProjectField::Name {
        if t.is_empty() {
            return Err("A project needs a name.".into());
        }
        p.name = t.to_string();
        return Ok(());
    }
    let Some((_, least, most)) = field.number(p) else { return Ok(()) };
    let new = t.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
    let new = new.ok_or_else(|| format!("'{t}' is not a number."))?.clamp(least, most);
    let whole = new.round() as u32;
    match field {
        ProjectField::ViewW => p.view.0 = whole,
        ProjectField::ViewH => p.view.1 = whole,
        ProjectField::CellW => p.world_cell.0 = whole,
        ProjectField::CellH => p.world_cell.1 = whole,
        ProjectField::AiTurns => p.ai_turns_per_step = whole,
        ProjectField::PixelsPerUnit => p.pixels_per_unit = new as f32,
        _ => {}
    }
    Ok(())
}

/// What File > New Scene writes into `scenes/<name>.rhai` — a scene that
/// runs as it is (a line of HUD, Escape closes it), commented with where
/// to go next.
pub fn scene_template(name: &str) -> String {
    format!(
        r#"// scenes/{name}.rhai — a scene. Open it from any script with
// ctx.push_scene("{name}"); while it's on top the level is paused, unless
// it was pushed with #{{ pauses_world: false }}. Close it with
// ctx.pop_scene(). See docs/bristlebit-scripting-api.md, "Scenes".

fn on_start(id, ctx) {{
    // Runs once, the step after the scene is pushed — open a menu or a
    // dialogue here (ctx.menu_open / ctx.draw_dialogue).
}}

fn on_input(id, ctx) {{
    if ctx.just_pressed("escape") {{
        ctx.pop_scene();
    }}
}}

fn on_update(id, ctx) {{
    ctx.draw_hud(2, 2, "{name}: press Escape to close", "White", "Reset");
}}
"#
    )
}

impl EditorState {
    /// Step 9-6: creates `rel` (a path inside the project, folders
    /// included) holding `contents`, opens it in the script editor and
    /// refreshes Files — what New Script and New Scene share. Never
    /// overwrites; says why when it can't.
    pub(super) fn create_project_file(&mut self, rel: &str, contents: &str) {
        let Some(folder) = self.project_folder.clone() else {
            self.console_log.push(LogEntry::warn("Open a project folder first".to_string()));
            return;
        };
        let path = std::path::Path::new(&folder).join(rel);
        if path.exists() {
            self.console_log.push(LogEntry::error(format!("'{rel}' already exists")));
            return;
        }
        let made = path
            .parent()
            .map(std::fs::create_dir_all)
            .unwrap_or(Ok(()))
            .and_then(|_| std::fs::write(&path, contents));
        match made {
            Ok(()) => {
                self.open_script(rel);
                self.refresh_project_files();
            }
            Err(e) => self.console_log.push(LogEntry::error(format!("Can't create '{rel}': {e}"))),
        }
    }

    /// File > Project Settings...: load the project's `project.ron` (or
    /// start from defaults named after the folder) and show the page.
    pub(super) fn open_project_settings(&mut self) {
        let Some(folder) = self.project_folder.clone() else {
            self.console_log
                .push(LogEntry::warn("Project Settings: open a project folder first".to_string()));
            return;
        };
        if self.settings.is_some() {
            self.refresh_doc(DocId::Settings);
        } else {
            match Self::read_settings(&folder) {
                Ok(settings) => self.settings = Some(settings),
                // Saving writes the whole file, so starting from the defaults
                // would wipe the one that is there (R153).
                Err(e) => {
                    self.console_log.push(LogEntry::error(format!(
                        "Project Settings: project.ron can't be read, so it was left alone: {e}"
                    )));
                    return;
                }
            }
        }
        self.mode = EditorMode::ProjectSettings;
    }

    /// The editor shows the settings as they are here, saved or not.
    pub(super) fn use_project_settings(&mut self) {
        let Some(project) = self.settings.as_ref().map(|s| &s.data) else { return };
        self.project_name = Some(project.name.clone());
        self.world_cell = project.play_settings().world_cell_px();
        self.clamp_scroll();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::project::{default_world_cell, is_view_size};

    fn project() -> ProjectData {
        ProjectData::new("Demo", GameplayLoop::RealTime)
    }

    #[test]
    fn typed_values_are_checked() {
        let mut p = project();
        set_project_field(&mut p, ProjectField::CellW, " 16 ").unwrap();
        assert_eq!(p.world_cell, (16, 16));
        set_project_field(&mut p, ProjectField::PixelsPerUnit, "12,5").unwrap();
        assert_eq!(p.pixels_per_unit, 12.5);
        let before = p.clone();
        for (field, text) in [
            (ProjectField::Name, "  "),
            (ProjectField::CellW, "wide"),
            (ProjectField::ViewW, ""),
            (ProjectField::AiTurns, "inf"),
        ] {
            assert!(set_project_field(&mut p, field, text).is_err(), "{field:?} {text}");
        }
        assert_eq!(p, before);
    }

    /// Whatever is typed, the game can be played with it.
    #[test]
    fn a_number_outside_its_limits_is_moved_inside() {
        for text in ["-5", "0", "99999999999"] {
            let mut p = project();
            for field in [
                ProjectField::ViewW,
                ProjectField::ViewH,
                ProjectField::CellW,
                ProjectField::CellH,
                ProjectField::PixelsPerUnit,
                ProjectField::AiTurns,
            ] {
                set_project_field(&mut p, field, text).unwrap();
            }
            assert!(is_view_size(p.view), "{:?}", p.view);
            assert!((1..=1024).contains(&p.world_cell.0) && (1..=1024).contains(&p.world_cell.1));
            assert!(p.pixels_per_unit > 0.0 && (1..=1024).contains(&p.ai_turns_per_step));
        }
    }

    #[test]
    fn the_view_of_new_projects_fits_every_screen_and_the_old_one_does_not() {
        use Scaling::{Fill, WholeNumbers};
        for scaling in [Fill, WholeNumbers] {
            assert!(fits_every_screen(bristlebit::project::NEW_PROJECT_VIEW, scaling));
            assert!(fits_every_screen((320, 180), scaling));
            assert!(!fits_every_screen((640, 384), scaling));
            assert!(!fits_every_screen((0, 0), scaling));
        }
        assert!(!fits_every_screen((1280, 720), WholeNumbers), "1.5 times on a 1080p screen");
        assert!(fits_every_screen((1280, 720), Fill));
        for view in VIEWS {
            assert_eq!(view_fits(view, Fill), "fits every screen", "what New Project offers");
        }
    }

    /// New Project offers nothing that Project Settings would not take.
    #[test]
    fn what_new_project_offers_can_be_set_in_project_settings_too() {
        let mut p = project();
        assert_eq!(TILES[0], default_world_cell());
        assert!(VIEWS.contains(&p.view));
        for view in VIEWS {
            assert!(is_view_size(view));
            set_project_field(&mut p, ProjectField::ViewW, &view.0.to_string()).unwrap();
            set_project_field(&mut p, ProjectField::ViewH, &view.1.to_string()).unwrap();
            assert_eq!(p.view, view);
        }
        for tile in TILES {
            set_project_field(&mut p, ProjectField::CellW, &tile.0.to_string()).unwrap();
            set_project_field(&mut p, ProjectField::CellH, &tile.1.to_string()).unwrap();
            assert_eq!(p.world_cell, tile);
        }
    }

    #[test]
    fn a_setting_is_found_by_its_own_name_and_by_its_box() {
        let found = |find: &str| -> Vec<&str> {
            SettingsBox::ALL.into_iter().filter(|b| b.has(find)).map(|b| b.name()).collect()
        };
        assert_eq!(found(""), ["Game", "Screen", "Turns"]);
        assert_eq!(found("View"), ["Screen"]);
        assert_eq!(found("scaling"), ["Screen"]);
        assert_eq!(found("enem"), ["Turns"]);
        assert!(found("gravity").is_empty());
    }
}
