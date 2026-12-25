// editor/impl_render/tile_page.rs — the tile and colour editor, as in
// docs/ui/13-tile-and-colours.png: which character a tile is and in which colours.
// Its name and the rest of it are in the Inspector (`tile_inspector.rs`), and which
// tile it is about is picked in the Palette, at the left.
//
// Everything is about `palette.selected`. A change is one step to undo, and
// nothing is saved until the user saves.

use bristlebit::kit::style::{BAR, GAP, PAD, ROW};
use bristlebit::kit::{Hsv, Style, Ui};
use bristlebit::renderer::color::{Color, DEFAULT_BG, DEFAULT_FG};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::palette::TileDefinition;
use super::super::panel::PanelId;
use super::super::ui::{UiRect, WidgetId, OFFERED};
use super::super::{EditorState, PaletteField};

/// The characters in the order of the picture: the signs that maps are made of,
/// the rest of the keyboard, and the blocks and lines. Any other one can be typed.
const LETTERS: &str = "@&%$#*+=-~.,:;'\"^/\\|_<>()[]{}!?0123456789\
    ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz\
    ░▒▓█▀▄│─┌┐└┘╔╗╚╝═║○●■▲►▼◄`";

/// How high the character box is in the picture, in a window as high as that.
const LETTERS_HIGH: f32 = 296.0;
/// The height of one row of characters (`letters_to_pick`).
const LETTER_ROW: f32 = 33.0;
/// The colour box, down to the end of the picker.
const COLOURS_HIGH: f32 = 372.0;
/// Where the numbers stand beside the picker, and the project's colours beside
/// them.
const NUMBERS_X: f32 = 364.0;
const USED_X: f32 = 552.0;
const USED_SIZE: f32 = 26.0;
const USED_STEP: f32 = 32.0;
/// How many of the project's own colours are offered.
const MOST_USED: usize = 24;

/// What the colour picker remembers.
pub(in crate::editor) struct ColourMemory {
    /// It is about the colour in front, and not the one behind.
    pub front: bool,
    hsv: Hsv,
    /// The colour `hsv` was made from. Black and grey have no hue of their own, so
    /// it is not worked out again while the colour stays the same.
    of: Color,
    /// Chosen by a drag that is not over yet. It becomes one step to undo.
    draft: Option<Color>,
}

impl Default for ColourMemory {
    fn default() -> Self {
        ColourMemory { front: true, hsv: (0.0, 0.0, 1.0), of: Color::Reset, draft: None }
    }
}

/// The colours of the project's tiles that are not among those offered anyway.
fn used_colours(tiles: &[TileDefinition]) -> Vec<Color> {
    let offered: Vec<u32> = OFFERED.iter().map(|c| c.to_rgb(0)).collect();
    let mut used: Vec<Color> = Vec::new();
    for color in tiles.iter().flat_map(|t| [t.fg, t.bg]).filter(|c| *c != Color::Reset) {
        let rgb = color.to_rgb(0);
        let is_new = !offered.contains(&rgb) && !used.iter().any(|u| u.to_rgb(0) == rgb);
        if is_new && used.len() < MOST_USED {
            used.push(color);
        }
    }
    used
}

fn with_numbers([r, g, b]: [u8; 3]) -> Color {
    Color::Rgb(r, g, b)
}
fn numbers(color: Color, or: u32) -> [u8; 3] {
    let rgb = color.to_rgb(or);
    [(rgb >> 16) as u8, (rgb >> 8) as u8, rgb as u8]
}

impl EditorState {
    /// The tile the page is about, as it looks right now: with the colour that is
    /// being dragged.
    pub(super) fn tile_on_page(&self) -> TileDefinition {
        let mut tile = self.palette.current().clone();
        if let Some(draft) = self.tile_colour.draft {
            *(if self.tile_colour.front { &mut tile.fg } else { &mut tile.bg }) = draft;
        }
        tile
    }

    pub(super) fn draw_tile_page(&mut self, painter: &mut UiPainter) {
        let area = self.kit_rect(self.panels.viewport().content_rect());
        self.enter_zone(PanelId::Viewport);
        let style = Style::from_theme(&self.theme);
        let used = used_colours(&self.palette.tiles);
        let before = self.palette.current().clone();
        let mut tile = before.clone();
        let mut letters: Vec<char> = LETTERS.chars().collect();
        if !letters.contains(&tile.glyph) {
            letters.push(tile.glyph);
        }
        let memory = &mut self.tile_colour;
        let mut problem = None;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "tile", area);
        let mut places = Vec::new();

        let across = ((area.w - 2.0 * PAD + 3.0) / LETTER_ROW).max(1.0) as usize;
        let rows = letters.len().div_ceil(across) as f32;
        let needed = BAR + GAP + rows * LETTER_ROW + GAP;
        // As in the picture when there is room for it, and else no higher than the
        // characters are.
        let letters_high = if area.h >= LETTERS_HIGH + GAP + COLOURS_HIGH {
            needed.max(LETTERS_HIGH)
        } else {
            needed
        };
        let colours_high = (area.h - letters_high - GAP).max(COLOURS_HIGH);
        ui.scrolled("page", area, |ui| {
            let at = ui.rest();
            let upper = Rect::new(at.x, at.y, area.w, letters_high);
            ui.panel(upper, "Character", false, |ui| {
                ui.space(GAP);
                ui.padded(|ui| {
                    places.push((WidgetId::TileLetters, ui.rest()));
                    if let Some(ch) = ui.letters_to_pick("letters", &letters, tile.glyph) {
                        tile.glyph = ch;
                    }
                });
            });
            let lower = Rect::new(at.x, at.y + letters_high + GAP, area.w, colours_high);
            ui.panel(lower, "Colour", false, |ui| {
                ui.padded(|ui| {
                    problem = colours(ui, &mut tile, memory, &used, &mut places);
                });
            });
            ui.space(letters_high + GAP + colours_high);
        });
        painter.clip(None);

        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        if let Some(why) = problem {
            self.say(why);
        }
        if tile != before {
            let n = self.palette.selected;
            if let Some(entry) = self.palette.tiles.get_mut(n) {
                *entry = tile;
            }
        }
    }

    pub(super) fn tile_place(&self, field: PaletteField, rect: Rect) -> (WidgetId, UiRect) {
        (WidgetId::TileField(field), self.to_ui_rect(rect))
    }
}

/// The inside of the colour box. Returns what was wrong with something typed.
fn colours(
    ui: &mut Ui,
    tile: &mut TileDefinition,
    memory: &mut ColourMemory,
    used: &[Color],
    places: &mut Vec<(WidgetId, Rect)>,
) -> Option<String> {
    // The last one is "no colour": the game's own.
    let offered: Vec<Color> = OFFERED.iter().copied().chain([Color::Reset]).collect();
    for (front, name) in [(true, "In front"), (false, "Behind")] {
        ui.heading(name);
        let at = ui.rest();
        for n in 0..offered.len() {
            let place = Rect::new(at.x + 40.0 * n as f32, at.y + 2.0, 34.0, 34.0);
            places.push((WidgetId::TileSwatch { front, n }, place));
        }
        let now = if front { tile.fg } else { tile.bg };
        if let Some(picked) = ui.swatches(name, &offered, now) {
            *(if front { &mut tile.fg } else { &mut tile.bg }) = picked;
            (memory.front, memory.draft) = (front, None);
        }
        ui.space(8.0);
    }

    ui.row(ROW, |ui| {
        let accent = ui.style.accent;
        ui.label_as("Your own colour", accent);
        let letters = ui.letters(3);
        ui.space(letters);
        for (front, name) in [(true, "in front"), (false, "behind")] {
            if ui.radio(name, memory.front == front) {
                (memory.front, memory.draft) = (front, None);
            }
            places.push((WidgetId::TileOwnColour { front }, ui.last()));
            ui.space(letters);
        }
    });
    ui.space(6.0);
    let default = if memory.front { DEFAULT_FG } else { DEFAULT_BG };
    let slot = if memory.front { &mut tile.fg } else { &mut tile.bg };
    if memory.draft.is_none() && memory.of != *slot {
        memory.hsv = slot.to_hsv(default);
        memory.of = *slot;
    }
    let shown = memory.draft.unwrap_or(*slot);
    let at = ui.rest();
    let mut picked = None;
    let mut problem = None;
    if ui.colour_picker("own", &mut memory.hsv) {
        memory.draft = Some(Color::from_hsv(memory.hsv.0, memory.hsv.1, memory.hsv.2));
    }
    places.push((WidgetId::TilePicker, Rect::new(at.x, at.y, 300.0, 130.0)));
    places.push((WidgetId::TileHues, Rect::new(at.x + 314.0, at.y, 26.0, 130.0)));

    let beside = Rect::new(at.x + NUMBERS_X, at.y, USED_X - NUMBERS_X - PAD, 4.0 * ROW);
    ui.inside(beside, |ui| {
        ui.name_letters(Some(6));
        ui.line("code", |ui| {
            let code = match shown {
                Color::Reset => "none".to_string(),
                color => format!("#{:06X}", color.to_rgb(default)),
            };
            if let Some(text) = ui.text_field("code", &code, 7) {
                match crate::editor::input::parse_colour_input(&text) {
                    Some(color) => picked = Some(color),
                    None => problem = Some(format!("'{text}' is not a colour.")),
                }
            }
            places.push((WidgetId::TileField(PaletteField::Code), ui.last()));
        });
        let mut rgb = numbers(shown, default);
        for (n, name) in ["red", "green", "blue"].into_iter().enumerate() {
            ui.line(name, |ui| {
                if let Some(v) = ui.number(name, rgb[n].into(), (0.0, 255.0), 1.0, 3) {
                    rgb[n] = v.round() as u8;
                    picked = Some(with_numbers(rgb));
                }
            });
        }
        ui.name_letters(None);
    });

    if !used.is_empty() {
        // Beside the numbers, or under them where the window is narrow.
        let wide = at.w - USED_X;
        let place = if wide >= USED_STEP * 4.0 {
            Rect::new(at.x + USED_X, at.y, wide, 200.0)
        } else {
            ui.space(GAP);
            Rect::new(at.x, ui.rest().y, at.w, 200.0)
        };
        ui.inside(place, |ui| {
            ui.note("Used in this project");
            let across = ((place.w + USED_STEP - USED_SIZE) / USED_STEP).max(1.0) as usize;
            for (line, colors) in used.chunks(across).enumerate() {
                ui.row(USED_STEP, |ui| {
                    for (n, color) in colors.iter().enumerate() {
                        let cell = ui.place(Some(USED_STEP), USED_STEP);
                        let square = Rect::new(cell.x, cell.y + 3.0, USED_SIZE, USED_SIZE);
                        let id = ui.id(format!("used {}", line * across + n));
                        let r = ui.press(id, square);
                        ui.fill(square, *color);
                        if r.hover || r.focused {
                            let accent = ui.style.accent;
                            ui.outline(square, accent);
                        }
                        places.push((WidgetId::TileUsed(line * across + n), square));
                        if r.clicked {
                            picked = Some(*color);
                        }
                    }
                });
            }
        });
    }

    // A drag is one change, made when it ends.
    if !ui.is_dragging() {
        if let Some(draft) = memory.draft.take() {
            memory.of = draft;
            *slot = draft;
        }
    }
    if let Some(color) = picked {
        *slot = color;
        memory.draft = None;
    }
    problem
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::renderer::font::glyphs;

    /// R247: some were offered that the map and the game drew as a hollow box.
    #[test]
    fn r247_every_sign_on_offer_is_in_the_games_font() {
        let missing: Vec<char> = LETTERS.chars().filter(|c| !glyphs::has(*c)).collect();
        assert!(missing.is_empty(), "{missing:?}");
    }

    #[test]
    fn every_character_is_offered_once() {
        let letters: Vec<char> = LETTERS.chars().collect();
        for (n, ch) in letters.iter().enumerate() {
            assert!(!letters[..n].contains(ch), "{ch} twice");
        }
        assert!(('!'..='~').all(|ch| letters.contains(&ch)), "the whole keyboard");
    }

    #[test]
    fn the_projects_own_colours_are_named_once_and_without_the_offered_ones() {
        let mut tiles = crate::editor::palette::TilePalette::default_palette().tiles;
        for tile in &mut tiles {
            (tile.fg, tile.bg) = (OFFERED[3], Color::Reset);
        }
        assert!(used_colours(&tiles).is_empty());
        tiles[0].fg = Color::Rgb(1, 2, 3);
        tiles[4].bg = Color::Rgb(1, 2, 3);
        tiles[5].fg = Color::Rgb(9, 9, 9);
        assert_eq!(used_colours(&tiles), [Color::Rgb(1, 2, 3), Color::Rgb(9, 9, 9)]);
    }
}
