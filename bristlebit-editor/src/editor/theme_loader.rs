// editor/theme_loader.rs — loads the editor's own chrome theme (7D-2,
// docs/bristlebit-master-plan.md §5.4) and, as of 7D-4, lists and reloads it
// at runtime for View > Theme switching. Split out of `editor/mod.rs`
// purely to keep that file under CLAUDE.md's 750-line hard limit — no
// behavioral change from when this lived there directly.
//
// 7D-3 (master plan §5.4) additions: fonts are now built at a specific
// PHYSICAL raster scale (`ui_scale`, the same S `UiSpace` uses) rather than
// their theme-authored point size directly, with the printable-ASCII range
// pre-warmed at load/rebuild time (mitigates R75 — the first real draw at a
// new scale no longer re-uploads the whole glyph atlas once per never-seen
// character); a theme's optional `code_font` is resolved alongside `font`,
// falling back to a SEPARATE instance of `font`'s own choice when unset;
// and preferences (`EditorPrefs`/`PrefsStore`) are loaded/saved alongside
// the theme they name.

use super::prefs::{EditorPrefs, PrefsStore, UiScaleChoice};
use super::projects::places::with_the_program;
use super::projects::recent::{full, RecentStore};
use super::EditorState;
use bristlebit::renderer::font::BUNDLED_FONT;
use bristlebit::renderer::{glyph_atlas_side_for, BitmapFont, DrawSurface, Font, TtfFont};
use bristlebit::theme::{FontChoice, FontSizes, Theme};
use bristlebit_sim::scripting::LogEntry;

/// The theme every fresh `EditorState` starts on. It is built into the program, so it is
/// there without a single file (step 1-21).
pub(super) const DEFAULT_THEME: &str = "bristle-clean";

/// The printable ASCII range (space through `~`) pre-warmed into a TTF
/// theme font's atlas at load/rebuild time (7D-3, master plan §5.4,
/// mitigating R75) — every character a theme's own chrome text realistically
/// draws (labels, titles, file names, script source) is Latin/ASCII; a
/// script buffer's rarer characters still rasterize on first use exactly as
/// before, just without the guaranteed-common case paying that cost too.
const ASCII_PREWARM: std::ops::RangeInclusive<u8> = 0x20..=0x7E;

/// Builds one `Font` from a theme's `FontChoice` at the real PHYSICAL
/// raster scale (`ui_scale`, ×`sizes`' three point sizes) — the atlas is
/// sized once via `glyph_atlas_side_for` for the LARGEST size this theme
/// will ever ask of it, then the whole ASCII prewarm set is rasterized
/// immediately at all three sizes so the atlas is fully populated before
/// this font ever draws a live frame.
fn build_font(choice: &FontChoice, ui_scale: f32, sizes: &FontSizes) -> Box<dyn Font> {
    match choice {
        FontChoice::Bitmap => Box::new(BitmapFont::new()),
        FontChoice::Ttf { path } => ttf_font(path, ui_scale, sizes)
            .map(|mut font| {
                for &pt in &[sizes.small, sizes.body, sizes.heading] {
                    let raster_px = pt * ui_scale;
                    for byte in ASCII_PREWARM {
                        font.glyph(byte as char, raster_px);
                    }
                }
                Box::new(font) as Box<dyn Font>
            })
            .unwrap_or_else(|| Box::new(BitmapFont::new())),
    }
}

/// The font a theme names, by a path from where the themes are (`with_the_program`).
/// When it is not there, or is no font, it is the one that is built into the program:
/// the letters are never the blocky ones of a game only because a file is missing
/// (R170).
fn ttf_font(path: &str, ui_scale: f32, sizes: &FontSizes) -> Option<TtfFont> {
    let side = glyph_atlas_side_for(sizes.small.max(sizes.body).max(sizes.heading) * ui_scale);
    let make = |bytes: &[u8]| TtfFont::with_atlas_size(bytes, 0, side, side).ok();
    let own = with_the_program(path).and_then(|path| std::fs::read(path).ok());
    own.and_then(|bytes| make(&bytes)).or_else(|| make(BUNDLED_FONT))
}

/// `(font, code_font)` for `theme`, both built at `ui_scale` — `code_font`
/// resolves `theme.code_font` if the theme names one, otherwise a SEPARATE
/// instance of `theme.font`'s own choice (see `EditorState::code_font`'s
/// own doc comment for why a second instance, not a shared reference).
pub(super) fn load_theme_fonts(theme: &Theme, ui_scale: f32) -> (Box<dyn Font>, Box<dyn Font>) {
    let font = build_font(&theme.font, ui_scale, &theme.font_sizes);
    let code_choice = theme.code_font.as_ref().unwrap_or(&theme.font);
    let code_font = build_font(code_choice, ui_scale, &theme.font_sizes);
    (font, code_font)
}

/// A theme with its fonts.
pub(super) struct Loaded {
    pub theme: Theme,
    pub font: Box<dyn Font>,
    pub code_font: Box<dyn Font>,
    /// Why it is the standard theme and not the one that was asked for.
    pub problem: Option<String>,
}

/// The editor's theme, loaded once per switch: its colours and its fonts. One that
/// can't be read is replaced by the standard one, and `problem` says so.
///
/// `ui_scale` (7D-3, master plan §5.4; `f32` since the 7D-4 follow-up added
/// a `1.5x` menu entry) — the physical raster scale to build `font`/
/// `code_font` at — see `build_font`'s own doc comment. Callers
/// before a real `UiSpace` exists (`EditorState::new`, before any window)
/// pass `1.0`; `EditorState::rebuild_fonts_if_scale_changed` re-derives fonts
/// ALONE (via `load_theme_fonts`, not this whole function) once the real
/// scale is known, without re-reading the theme file.
pub(super) fn load_editor_theme_named(name: &str, ui_scale: f32) -> Loaded {
    let (theme, problem) = match with_the_program(&format!("themes/{name}")) {
        // Its file is only needed to change it.
        None if name == DEFAULT_THEME => (Theme::standard(), None),
        folder => {
            let folder = folder.unwrap_or_else(|| format!("themes/{name}").into());
            match Theme::load(&folder.to_string_lossy()) {
                Ok(theme) => (theme, None),
                Err(why) => (Theme::standard(), Some(cannot_read(name, &why))),
            }
        }
    };
    let (font, code_font) = load_theme_fonts(&theme, ui_scale);
    Loaded { theme, font, code_font, problem }
}

fn cannot_read(name: &str, why: &str) -> String {
    format!("The theme '{name}' can't be read, so the standard one is used: {why}")
}

/// Every subdirectory of `themes/` that actually has a `theme.ron` in it —
/// what the Theme menu lists (`ui::menu_entries`). Sorted for
/// a stable menu order across runs (directory read order isn't guaranteed).
/// `DEFAULT_THEME` is always one of them, because it is in the program.
pub(super) fn list_available_themes() -> Vec<String> {
    let mut names = Vec::new();
    let folder = with_the_program("themes").unwrap_or("themes".into());
    if let Ok(read_dir) = std::fs::read_dir(folder) {
        for entry in read_dir.flatten() {
            if entry.path().join("theme.ron").is_file() {
                if let Ok(name) = entry.file_name().into_string() {
                    names.push(name);
                }
            }
        }
    }
    if !names.iter().any(|name| name == DEFAULT_THEME) {
        names.push(DEFAULT_THEME.to_string());
    }
    names.sort();
    names
}

impl EditorState {
    /// Reloads `theme`/`font`/`code_font` from
    /// `themes/<name>/` without restarting the editor (7D-4, master plan
    /// §5.4), at whatever raster scale this state's fonts are already
    /// built at. Does NOT persist the choice — see `switch_theme` below,
    /// the real entry point for a user-initiated switch.
    fn apply_theme(&mut self, name: &str) {
        let loaded = load_editor_theme_named(name, self.font_raster_scale);
        self.theme = loaded.theme;
        self.font = loaded.font;
        self.code_font = loaded.code_font;
        self.say_theme_problem(loaded.problem);
    }

    /// In the Console, where it stays, and in the file for such things.
    pub(super) fn say_theme_problem(&mut self, problem: Option<String>) {
        if let Some(problem) = problem {
            bristlebit::report::note(&problem);
            self.console_log.push(LogEntry::warn(problem));
        }
    }

    /// `apply_theme` plus persisting the choice to `self.prefs`/
    /// `self.prefs_store` (7D-3, master plan §5.4 — was a bare
    /// `apply_theme` call before preferences existed) — the Theme
    /// menu's `ToolbarAction::SetTheme` (`impl_state/actions.rs`)
    /// is the one caller.
    pub(super) fn switch_theme(&mut self, name: &str) {
        self.apply_theme(name);
        self.prefs.theme = name.to_string();
        self.prefs_store.save(&self.prefs);
    }

    /// Loads `store`'s persisted preferences onto this already-constructed
    /// `EditorState` (7D-3, master plan §5.4) — applying the saved theme
    /// (if it's still one of `available_themes`) WITHOUT re-saving what was
    /// just read back. Called exactly once, right after construction, by
    /// `bristlebit-app/src/app.rs`'s `run_editor_app` (the only caller of
    /// `PrefsStore::user()`); every `EditorState` built directly via `new`/
    /// `load`/`new_from_result`, including every test's, stays on
    /// `PrefsStore::InMemory(EditorPrefs::default())` unless it opts in
    /// here — which is what keeps tests off the real prefs file.
    pub fn with_prefs(mut self, store: PrefsStore) -> Self {
        let prefs = store.load();
        if prefs.theme != DEFAULT_THEME {
            // One whose folder is gone too: the user chose it, and sees another.
            self.apply_theme(&prefs.theme);
        }
        if let Some(layout) = prefs.layouts.get(self.page.word()) {
            self.panels.restore(layout);
        }
        self.prefs = prefs;
        self.prefs_store = store;
        self
    }

    /// The list of projects in which the open level is noted. Like `with_prefs`, only
    /// `bristlebit-app` gives it the user's.
    pub fn with_recent(mut self, store: RecentStore) -> Self {
        self.recent = store;
        self.remember_level();
        self
    }

    /// Notes which level is open, so that the project opens on it next time. At once,
    /// and not when the editor closes, for the same reason as below.
    pub(super) fn remember_level(&mut self) {
        let path = self.level.disk.path();
        if path == self.level_noted {
            return;
        }
        // One that was never saved has nothing to come back to yet.
        let Some(folder) = self.project_folder.as_deref() else { return };
        if !std::path::Path::new(path).is_file() {
            return;
        }
        self.level_noted = path.to_string();
        let (path, folder) = (full(path), full(folder));
        let inside = path.strip_prefix(&folder).and_then(|rest| rest.strip_prefix('/'));
        let Some(level) = inside else { return };
        if let Err(why) = self.recent.change(|list| list.is_on_level(&folder, level)) {
            bristlebit::report::note(&format!("[projects] couldn't note the open level ({why})"));
        }
    }

    /// Saves where the panels are, when that changed (R159). After every step,
    /// and not only when the editor closes: a crash must not lose it either.
    pub(super) fn remember_layout(&mut self) {
        if self.panels.take_changed() {
            self.prefs.layouts.insert(self.page.word().to_string(), self.panels.saved());
            self.prefs_store.save(&self.prefs);
        }
    }

    /// Sets and persists a new UI-scale preference (7D-3, master plan §5.4)
    /// — called live by the `Theme > UI Scale` menu entries
    /// (`ToolbarAction::SetUiScale`, `impl_state/actions.rs`).
    /// Sanitizes (`UiScaleChoice::sanitized`) before storing, so a corrupt/
    /// hand-edited prefs file can never persist an out-of-range `Fixed`
    /// value forward.
    pub(super) fn set_ui_scale(&mut self, choice: UiScaleChoice) {
        self.prefs.ui_scale = choice.sanitized();
        self.prefs_store.save(&self.prefs);
    }

    /// The UI scale actually in effect this frame, given the display's real
    /// `DisplayScale` (7D-3, master plan §5.4). Was **pinned** to
    /// `display.render_scale` through checkpoints 2-6 of this step — a
    /// deliberate mid-step gate so no checkpoint before this one (the
    /// step's final "live UI scale" checkpoint) ever shipped a half-wired
    /// preference the menu couldn't actually reach yet, since every draw-
    /// and input-side caller already read this method, never
    /// `self.prefs.ui_scale` directly, and could be migrated one file at a
    /// time without ui_scale/render_scale ever actually diverging under
    /// them. Now reads the real preference.
    pub(super) fn effective_ui_scale(&self, surface: &dyn DrawSurface) -> f32 {
        self.prefs.ui_scale.on_screen(surface)
    }

    /// Rebuilds `font`/`code_font` at `ui_scale` if it differs from what
    /// they're currently built at (7D-3, master plan §5.4) — called once
    /// per real draw (`impl_render.rs`'s `draw`, before any mode dispatch)
    /// so a DPI change (a monitor move, today; a live scale-preference
    /// change once un-pinned) takes effect on the very next frame without
    /// needing a restart or a manual re-open of the theme. A no-op re-read
    /// of the theme file isn't needed here — `load_theme_fonts` only touches
    /// the already-loaded `self.theme`, not disk.
    pub(super) fn rebuild_fonts_if_scale_changed(&mut self, ui_scale: f32) {
        if ui_scale == self.font_raster_scale {
            return;
        }
        let (font, code_font) = load_theme_fonts(&self.theme, ui_scale);
        self.font = font;
        self.code_font = code_font;
        self.font_raster_scale = ui_scale;
    }

    // ── Read-only accessors — see `mod.rs`'s own header comment on this
    // pattern (7C-5, master plan §5.3): `pub`, not `pub(super)`, so the
    // genuinely external `EditorHarness` (an integration-test crate) can
    // read them; nothing here is mutable from outside.

    /// The currently active chrome theme — tests assert on `.name` after a
    /// `View > Theme` switch.
    pub fn theme(&self) -> &Theme {
        &self.theme
    }

    /// Every `themes/*` entry the `View > Theme` menu lists — what a test
    /// picks a name from to exercise `ToolbarAction::SetTheme`.
    pub fn available_themes(&self) -> &[String] {
        &self.available_themes
    }

    /// The active `code_font` — `&mut`, unlike every other accessor here,
    /// since `ScriptLayout::compute`/`Font::measure` need mutable access
    /// to rasterize/cache a glyph the first time it's measured. A test
    /// building its own oracle `ScriptLayout` (the script editor's own
    /// regression tests, `tests/editor_script.rs`) is the only real caller
    /// — production code always reaches `self.code_font` directly, being
    /// `pub(super)` within this same crate.
    pub fn code_font(&mut self) -> &mut dyn Font {
        self.code_font.as_mut()
    }

    /// This state's own persisted preferences (7D-3, master plan §5.4) —
    /// what a test asserts changed after `switch_theme`/`set_ui_scale`.
    pub fn prefs(&self) -> &EditorPrefs {
        &self.prefs
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one CWD-mutating test in this file — deliberately the only one,
    /// so there's no cross-test race over a shared process-wide CWD to
    /// worry about (every OTHER theme-loading test either doesn't touch
    /// CWD, or — like `bristlebit-editor/tests/editor_theme.rs`'s integration
    /// tests — always sets it to the same repo-root target, which is safe
    /// to race on since every racer converges on the same value; a
    /// "missing directory" case like this one does NOT converge with
    /// those, so it gets its own isolated temp dir instead of touching the
    /// real `themes/` at all).
    #[test]
    fn without_themes_the_editor_has_the_standard_one_and_says_nothing() {
        let dir =
            std::env::temp_dir().join(format!("bristlebit-{}-no-themes-dir", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).expect("test temp dir must be creatable");
        let original = std::env::current_dir().expect("must have a CWD to restore");
        std::env::set_current_dir(&dir).expect("must be able to cd into the empty temp dir");

        let names = list_available_themes();
        // The program of a test lies in the repository's `target`, so its themes would be
        // found. One that is nowhere stands for a download without the folder.
        let other = load_editor_theme_named("no such theme", 1.0);

        std::env::set_current_dir(&original).expect("must restore CWD before this test returns");
        assert_eq!(
            names,
            vec![DEFAULT_THEME.to_string()],
            "a directory with no themes/ subdirectory at all must still return one selectable name"
        );
        let standard = Theme::standard();
        assert_eq!(other.theme.palette, standard.palette);
        let said = other.problem.expect("it says that another one was asked for");
        assert!(said.starts_with("The theme 'no such theme' can't be read"), "{said}");
    }
}
