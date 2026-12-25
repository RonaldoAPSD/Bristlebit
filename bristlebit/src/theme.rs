// theme.rs — UI chrome theme resource (7D-1, docs/bristlebit-master-plan.md
// §5.4): a fully-typed description of how the editor's OWN chrome (panels,
// menus, modals, inspector rows, text fields — never the tile grid/viewport/
// node graph canvas, which stay on the engine's renderer regardless of theme,
// per the 7C-9 decision gate, §7.1) should look. `Theme` itself only holds
// data and answers lookups; drawing panel/button/etc. chrome FROM a `Theme`
// is 7D-2's job (`draw_panel_chrome`) — this step doesn't touch any existing
// render call site.

use bristlebit_sim::color::Color;
use bristlebit_sim::math::Rect;
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::sync::OnceLock;

/// A themeable UI role — what a color is FOR, not a specific value, so a
/// theme file can restyle the whole editor by remapping roles instead of
/// every draw call site naming a raw `Color::Cyan` the way `bristlebit-editor`
/// still does today (that migration is 7D-2, not this step).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum PaletteRole {
    PanelBg,
    PanelBorder,
    TitleBg,
    TitleText,
    TextPrimary,
    TextDim,
    Accent,
    Danger,
    InputBg,
    InputText,
    Selection,
    TabActive,
    TabInactive,
    /// Something that went well: "ok" in front of a message.
    Good,
}

/// Which named 9-slice region of the chrome atlas draws a given widget kind.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum SliceRole {
    Panel,
    TitleBar,
    Button,
    ButtonHover,
    ButtonPressed,
    ButtonDisabled,
    Input,
    TabActive,
    TabInactive,
    Scrollbar,
    Checkbox,
    ResizeGrip,
}

/// One 9-slice region of a chrome atlas: `src` is the source rect in the
/// atlas texture's own pixels; `border` (left, top, right, bottom) is how
/// many of those pixels are the fixed, unstretched corner/edge width —
/// exactly the shape `Renderer::draw_nine_slice`/`nine_slice_quads`
/// (renderer/mod.rs) already take and already have quad-math tests for
/// (`renderer/tests.rs`, from Phase 7 Part 1's own chrome-primitive work) —
/// `NineSlice` is a named, serializable pairing of those same two values,
/// not a new drawing primitive.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct NineSlice {
    pub src: Rect,
    pub border: (f32, f32, f32, f32),
}

/// Which font a theme draws its own chrome text with — `Bitmap` is the
/// engine's built-in `font8x8` glyph atlas (no file to load), `Ttf` names a
/// file for `TtfFont` (Phase 7 Part 2) to rasterize. Independent of
/// `ui_font_from_env` (renderer/mod.rs) — that's a process-wide, env-var
/// override for development; a `Theme`'s own font choice is what a shipped
/// theme actually wants to look like.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum FontChoice {
    Bitmap,
    Ttf { path: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct FontSizes {
    pub small: f32,
    pub body: f32,
    pub heading: f32,
}

/// Layout constants a theme controls — spacing/border thickness/row height
/// in logical pixels, plus the minimum hit-target size (accessibility-style
/// "don't make buttons smaller than this, no matter how tight the theme's
/// own visual padding is").
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Metrics {
    pub padding: f32,
    pub border: f32,
    pub row_h: f32,
    pub min_target: f32,
}

/// The RON-shaped, on-disk form of a theme.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ThemeData {
    pub name: String,
    pub palette: BTreeMap<PaletteRole, Color>,
    /// The picture with the edges of boxes. Nothing draws with it since step 1-17, when
    /// the UI kit took over, so it is not loaded. Theme files may still name one.
    #[serde(default)]
    pub chrome_path: String,
    #[serde(default)]
    pub slices: BTreeMap<SliceRole, NineSlice>,
    pub font: FontChoice,
    /// The script editor's own monospace font (7D-3, docs/bristlebit-master-plan.md
    /// §5.4) — `None` (the default; every theme file from before this step)
    /// falls back to `font` itself (`theme_loader::load_theme_fonts`). Kept
    /// separate from `font` because a theme's body text can be proportional
    /// (Cascadia Code, `bristle-clean`'s own choice) while the script editor's
    /// column math (`ui/script_layout.rs`) specifically needs a MONOSPACE
    /// face — a fixed points-per-character pitch only holds together if
    /// every glyph really does advance the same amount.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub code_font: Option<FontChoice>,
    pub font_sizes: FontSizes,
    pub metrics: Metrics,
}

/// A ready-to-draw theme (7D-1, master plan §5.4): one from a `theme.ron`
/// (`Theme::load`), or the one that is built into the program (`Theme::standard`).
#[derive(Debug, Clone)]
pub struct Theme {
    pub name: String,
    pub palette: BTreeMap<PaletteRole, Color>,
    pub slices: BTreeMap<SliceRole, NineSlice>,
    pub font: FontChoice,
    /// See `ThemeData::code_font`'s own doc comment. Carried through
    /// unresolved (still a `FontChoice`, like `font`) — resolving either
    /// into a real `Box<dyn Font>` is `theme_loader::load_theme_fonts`'s
    /// job.
    pub code_font: Option<FontChoice>,
    pub font_sizes: FontSizes,
    pub metrics: Metrics,
}

/// `themes/bristle-clean`, as it was when the program was built. So the editor looks the
/// same without a single file beside it (step 1-21). Before, a theme that was missing
/// made everything magenta.
const STANDARD: &str = include_str!("../../themes/bristle-clean/theme.ron");

impl From<ThemeData> for Theme {
    fn from(data: ThemeData) -> Self {
        Theme {
            name: data.name,
            palette: data.palette,
            slices: data.slices,
            font: data.font,
            code_font: data.code_font,
            font_sizes: data.font_sizes,
            metrics: data.metrics,
        }
    }
}

impl Theme {
    /// The theme in the folder `dir`. `Err` says why it can't be read.
    pub fn load(dir: &str) -> Result<Theme, String> {
        let text = crate::files::read_text(format!("{dir}/theme.ron"))?;
        let text = bristlebit_sim::level_source::strip_bom(&text);
        ron::from_str::<ThemeData>(text).map(Theme::from).map_err(|e| e.to_string())
    }

    /// The theme that is built into the program.
    pub fn standard() -> Theme {
        Self::built_in().clone()
    }

    fn built_in() -> &'static Theme {
        static THEME: OnceLock<Theme> = OnceLock::new();
        THEME.get_or_init(|| {
            let data: ThemeData = ron::from_str(STANDARD).expect("a test reads the same text");
            data.into()
        })
    }

    /// `role`'s color. A theme that leaves one out has that of the standard theme.
    pub fn role_color(&self, role: PaletteRole) -> Color {
        let standard = &Self::built_in().palette;
        let found = self.palette.get(&role).or_else(|| standard.get(&role));
        found.copied().unwrap_or(Color::Rgb(217, 218, 224))
    }

    /// `role`'s 9-slice region, or `None` if this theme doesn't define it —
    /// since nothing would make sense in its place.
    pub fn slice(&self, role: SliceRole) -> Option<&NineSlice> {
        self.slices.get(&role)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_data() -> ThemeData {
        let mut palette = BTreeMap::new();
        palette.insert(PaletteRole::PanelBg, Color::Rgb(20, 20, 24));
        palette.insert(PaletteRole::Accent, Color::Cyan);

        let mut slices = BTreeMap::new();
        slices.insert(
            SliceRole::Panel,
            NineSlice { src: Rect::new(0.0, 0.0, 24.0, 24.0), border: (4.0, 4.0, 4.0, 4.0) },
        );

        ThemeData {
            name: "sample".to_string(),
            palette,
            chrome_path: "chrome.png".to_string(),
            slices,
            font: FontChoice::Ttf { path: "font.ttf".to_string() },
            code_font: Some(FontChoice::Ttf { path: "code.ttf".to_string() }),
            font_sizes: FontSizes { small: 10.0, body: 12.0, heading: 18.0 },
            metrics: Metrics { padding: 6.0, border: 2.0, row_h: 20.0, min_target: 24.0 },
        }
    }

    #[test]
    fn theme_data_round_trips_through_ron() {
        let data = sample_data();
        let serialized = ron::to_string(&data).expect("ThemeData must serialize to RON");
        let restored: ThemeData = ron::from_str(&serialized).expect("must parse back");

        assert_eq!(restored.name, data.name);
        assert_eq!(restored.palette, data.palette);
        assert_eq!(restored.chrome_path, data.chrome_path);
        assert_eq!(restored.slices, data.slices);
        assert_eq!(restored.font, data.font);
        assert_eq!(restored.code_font, data.code_font);
        assert_eq!(restored.font_sizes, data.font_sizes);
        assert_eq!(restored.metrics, data.metrics);
    }

    /// 7D-3 (docs/bristlebit-master-plan.md §5.4): `code_font` is new and
    /// `#[serde(default)]` — a `theme.ron` written before this step (no
    /// `code_font` key at all) must still parse, falling back to `None`.
    #[test]
    fn code_font_defaults_to_none_and_falls_back_to_font() {
        let ron_text = r#"(
            name: "sample",
            palette: {},
            chrome_path: "chrome.png",
            slices: {},
            font: Ttf(path: "font.ttf"),
            font_sizes: (small: 10.0, body: 12.0, heading: 18.0),
            metrics: (padding: 6.0, border: 2.0, row_h: 20.0, min_target: 24.0),
        )"#;
        let data: ThemeData =
            ron::from_str(ron_text).expect("a theme.ron with no code_font key must still parse");
        assert_eq!(data.code_font, None);
    }

    /// R76-adjacent (7D-3, docs/bristlebit-master-plan.md §5.4): `ui_scale`
    /// moved out of the theme format entirely (it's a user/display
    /// preference now, `bristlebit-editor/src/editor/prefs.rs`, not a theme
    /// property) — a `theme.ron` a user already has on disk from before
    /// this step still has a `ui_scale: N,` line in it, and must keep
    /// loading rather than erroring on an unrecognized field.
    #[test]
    fn a_legacy_theme_file_with_ui_scale_still_loads() {
        let ron_text = r#"(
            name: "sample",
            palette: {},
            chrome_path: "chrome.png",
            slices: {},
            font: Ttf(path: "font.ttf"),
            font_sizes: (small: 10.0, body: 12.0, heading: 18.0),
            metrics: (padding: 6.0, border: 2.0, row_h: 20.0, min_target: 24.0),
            ui_scale: 2,
        )"#;
        let data: ThemeData = ron::from_str(ron_text)
            .expect("a legacy theme.ron with a stray ui_scale field must still parse (serde ignores unknown fields by default)");
        assert_eq!(data.name, "sample");
    }

    fn folder(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir()
            .join(format!("bristlebit-theme-test-{}", std::process::id()))
            .join(name);
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
        dir
    }

    #[test]
    fn a_theme_file_is_read_and_one_that_cannot_be_says_why() {
        let dir = folder("read");
        let at = dir.to_string_lossy().into_owned();
        assert!(Theme::load(&at).is_err(), "there is no file");
        let text = ron::to_string(&sample_data()).unwrap();
        std::fs::write(dir.join("theme.ron"), &text).unwrap();
        assert_eq!(Theme::load(&at).unwrap().name, "sample");
        std::fs::write(dir.join("theme.ron"), &text[..text.len() / 2]).unwrap();
        assert!(Theme::load(&at).is_err(), "half a file");
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// `themes/bristle-clean/` is made by `examples/gen_bristle_clean_theme.rs`. What is
    /// in the program is the same file.
    #[test]
    fn the_standard_theme_is_built_in_and_is_the_one_in_the_repository() {
        let standard = Theme::standard();
        assert_eq!(standard.name, "bristle-clean");
        assert!(matches!(standard.font, FontChoice::Ttf { .. }));
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../themes/bristle-clean");
        let shipped = Theme::load(dir).unwrap();
        assert_eq!(standard.palette, shipped.palette);
        assert_eq!(standard.font_sizes, shipped.font_sizes);
        assert!(standard.slice(SliceRole::Panel).is_some());
    }

    #[test]
    fn a_colour_that_a_theme_leaves_out_is_the_standard_one_and_never_magenta() {
        let theme = Theme::from(sample_data());
        // PanelBg was defined; TitleBg was not, and the standard theme has no Good.
        assert_eq!(theme.role_color(PaletteRole::PanelBg), Color::Rgb(20, 20, 24));
        assert_eq!(theme.role_color(PaletteRole::TitleBg), Color::Rgb(38, 43, 51));
        assert_ne!(theme.role_color(PaletteRole::Good), Color::Rgb(255, 0, 255));
        assert!(theme.slice(SliceRole::Scrollbar).is_none());
    }
}
