// editor/ui/metrics.rs — how high things are.
//
// The bars at the top and bottom are part of the pictures (docs/ui/01-map.png),
// so their heights are in the UI kit's units, as those of the panels are
// (`panel/arrange.rs`). `ChromeMetrics` is for the screens that still have the
// old look, in points, until step 1-17.

use bristlebit::kit::style::BAR;
use bristlebit::theme::Theme;

/// The menus and page tabs, under the title bar.
pub const MENU_BAR: f32 = 32.0;
/// The title bar and the menus together.
pub const TOP_BARS: f32 = BAR + MENU_BAR;
/// The tools, above the map.
pub const TOOL_STRIP: f32 = 32.0;
/// The level tabs and the tools together: what the map's own place gives up.
pub const MAP_STRIPS: f32 = BAR + TOOL_STRIP;
/// The strip at the bottom that says what the keys do.
pub const STATUS_BAR: f32 = 30.0;

pub struct ChromeMetrics {
    /// One row of a list or a form.
    pub row_h: f32,
}

impl ChromeMetrics {
    pub fn from_theme(theme: &Theme) -> Self {
        ChromeMetrics { row_h: theme.metrics.row_h }
    }
}
