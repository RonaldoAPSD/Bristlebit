// kit/style.rs — the sizes and colours of every part.
//
// The sizes were measured in the agreed pictures (docs/ui/), which are 1440 by
// 900 and drawn at scale 1. One unit here is one pixel there. The interface
// scale is applied by `UiPainter`, so no part multiplies anything itself.

use crate::renderer::Color;
use crate::theme::{PaletteRole, Theme};

/// Height of the letters.
pub const FONT: f32 = 17.0;
/// A smaller size, for menus and notes on pictures.
pub const FONT_SMALL: f32 = 15.0;
/// One line of a list, a table or a form.
pub const ROW: f32 = 26.0;
/// A button, a title bar, a tab.
pub const BAR: f32 = 28.0;
/// Between two panels, and between two buttons.
pub const GAP: f32 = 8.0;
/// From the edge of a panel to its text.
pub const PAD: f32 = 10.0;
/// How far the rows under a folding title are moved in.
pub const INDENT: f32 = 20.0;
/// Outlines.
pub const LINE: f32 = 2.0;
/// Where letters stand in a row of `ROW` high, from its top.
const BASELINE: f32 = 19.0;

/// How far below the top of a `height`-high box its text stands, so that it
/// looks centred. The pictures place a row's text one way at every height.
pub fn baseline(height: f32) -> f32 {
    ((height - ROW) / 2.0).round() + BASELINE
}

/// The colours, by what they are for.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Style {
    /// Behind panels, and quiet buttons.
    pub back: Color,
    pub panel: Color,
    pub title: Color,
    /// Fields, sections and menus: a step darker than the panel.
    pub field: Color,
    pub text: Color,
    pub dim: Color,
    pub accent: Color,
    /// Text on the accent, danger and good colours.
    pub on_accent: Color,
    pub danger: Color,
    pub good: Color,
    /// A brighter green, for what starts the game: Play, the player, spawns.
    pub start: Color,
}

impl Default for Style {
    /// The colours in the pictures.
    fn default() -> Self {
        Style {
            back: Color::Rgb(52, 58, 69),
            panel: Color::Rgb(27, 30, 36),
            title: Color::Rgb(38, 43, 51),
            field: Color::Rgb(20, 23, 28),
            text: Color::Rgb(217, 218, 224),
            dim: Color::Rgb(149, 156, 170),
            accent: Color::Rgb(232, 163, 61),
            on_accent: Color::Rgb(20, 23, 28),
            danger: Color::Rgb(224, 97, 107),
            good: Color::Rgb(96, 206, 125),
            start: Color::Rgb(85, 232, 106),
        }
    }
}

impl Style {
    /// The colours of an editor theme. One that leaves a colour out gets the
    /// one from the pictures, and never the magenta that marks a hole.
    pub fn from_theme(theme: &Theme) -> Self {
        let d = Style::default();
        let get = |role, other| theme.palette.get(&role).copied().unwrap_or(other);
        Style {
            back: get(PaletteRole::PanelBorder, d.back),
            panel: get(PaletteRole::PanelBg, d.panel),
            title: get(PaletteRole::TitleBg, d.title),
            field: get(PaletteRole::InputBg, d.field),
            text: get(PaletteRole::TextPrimary, d.text),
            dim: get(PaletteRole::TextDim, d.dim),
            accent: get(PaletteRole::Accent, d.accent),
            on_accent: get(PaletteRole::InputBg, d.on_accent),
            danger: get(PaletteRole::Danger, d.danger),
            good: get(PaletteRole::Good, d.good),
            start: d.start,
        }
    }
}
