// editor/ui/metrics.rs — ChromeMetrics: the theme-derived layout constants
// that replace every `CELL_W`/`CELL_H`-based chrome constant (7D-3,
// docs/bristlebit-master-plan.md §5.4). Panels, bars, and dock tabs no longer
// size themselves off the engine's fixed 8×16 glyph cell — they size off
// the active theme's own `Metrics` (`row_h`/`border`/`padding`), so a
// theme with a taller row height gets a taller title/status/menu bar too.
//
// All values here are in POINTS (7D-3's own new coordinate space,
// `bristlebit::renderer::UiSpace`) — during this step's own "S pinned to R"
// era (every checkpoint before the live UI-scale menu lands) a point is
// numerically identical to a logical pixel, so nothing here needs its own
// scale-conversion logic; `UiPainter`/`UiSpace` are what apply `ui_scale`
// when it's finally live.
//
// The panels around the map are not in here: their sizes are the UI kit's
// (`panel/arrange.rs`, step 1-13).

use bristlebit::theme::Theme;
use bristlebit_sim::math::Rect;

pub struct ChromeMetrics {
    /// Title bar, menu bar, status bar, and dock-tab-strip height.
    pub bar_h: f32,
    /// Generic content row height (list rows, form fields).
    pub row_h: f32,
    /// 9-slice border width and content inset.
    pub border: f32,
    pub padding: f32,
}

impl ChromeMetrics {
    pub fn from_theme(theme: &Theme) -> Self {
        let bar_h = theme.metrics.row_h;
        let border = theme.metrics.border;
        ChromeMetrics { bar_h, row_h: theme.metrics.row_h, border, padding: theme.metrics.padding }
    }

    /// Where the canvas/docked-panel area starts, vertically — below the
    /// title bar and the menu bar (`2 * bar_h`, was `2 * CELL_H`).
    pub fn chrome_top(&self) -> f32 {
        2.0 * self.bar_h
    }

    /// Where the canvas/docked-panel area ends, vertically — above the
    /// status bar (`screen_h - bar_h`, was `screen_h - CELL_H`).
    pub fn chrome_bottom(&self, screen_h: f32) -> f32 {
        screen_h - self.bar_h
    }

    /// The fullscreen script editor's own content area — one `bar_h`-tall
    /// title bar reserved above it, one status bar below (`impl_render.rs`'s
    /// `render_script_mode`). Shared with `input/script_editor.rs`'s own
    /// fullscreen click/scroll handling (7D-3 checkpoint 5, §3 R67) so the
    /// two can never independently recompute — and disagree on — where the
    /// text area actually starts and ends.
    pub fn script_fullscreen_rect(&self, screen_w: f32, screen_h: f32) -> Rect {
        Rect::new(0.0, self.bar_h, screen_w, (screen_h - 2.0 * self.bar_h).max(0.0))
    }
}
