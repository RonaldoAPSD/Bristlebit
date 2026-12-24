// editor/impl_render/tile_inspector.rs — the Inspector on the page of the tile
// editor: what a tile looks like, what it is called, and what it is when it is
// placed. As at the right of docs/ui/13-tile-and-colours.png.

use bristlebit::kit::style::{BAR, GAP, PAD, ROW};
use bristlebit::kit::{Icon, Item, Look, Picture, Style, Ui};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;
use bristlebit_sim::tileset::SpriteRef;

use super::super::palette::TileDefinition;
use super::super::panel::PanelId;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::{EditorState, PaletteField, Typed};

/// The two pictures of the tile, without the word under them.
const PREVIEW_HIGH: f32 = 96.0;

/// A dropdown with "none" on top. Returns what was picked.
#[allow(clippy::option_option)]
fn pick(
    ui: &mut Ui,
    label: &str,
    now: Option<&str>,
    all: &[String],
    room: usize,
) -> Option<Option<String>> {
    let mut names: Vec<Option<&str>> = vec![None];
    names.extend(all.iter().map(|n| Some(n.as_str())));
    if !names.contains(&now) {
        // A picture that is gone, say. It stays until something else is picked.
        names.push(now);
    }
    let items: Vec<Item> = names.iter().map(|n| Item::new(n.unwrap_or("none"))).collect();
    let at = names.iter().position(|n| *n == now);
    let picked = ui.dropdown(label, now.unwrap_or(""), room, &items, at)?;
    Some(names[picked].map(str::to_string))
}

impl EditorState {
    pub(super) fn draw_tile_inspector(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Inspector);
        let style = Style::from_theme(&self.theme);
        let shown = self.tile_on_page();
        let n = self.palette.selected;
        let before = self.palette.current().clone();
        let mut tile = before.clone();
        let groups = self.palette.groups();
        let sprites: Vec<String> = self
            .sprites
            .tilesets
            .iter()
            .flat_map(|(set, t)| t.data.regions.iter().map(move |r| format!("{set}:{}", r.name)))
            .collect();
        let clips: Vec<String> = self.sprites.clips.keys().cloned().collect();
        let clip = shown.clip.as_ref().and_then(|c| self.sprites.clip_frame(c, self.anim_time));
        let still = || shown.sprite.as_ref().and_then(|s| self.sprites.resolve(s));
        let picture = clip.or_else(still).map(|(texture, src)| Picture { texture, src });
        let is_last = self.palette.len() < 2;

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "inspector", area);
        ui.fill(area, style.panel);
        let (mut typing, mut asked) = (None, None);
        let mut places: Vec<(PaletteField, Rect)> = Vec::new();
        let mut buttons = Vec::new();
        ui.headline(&shown.name.to_uppercase(), "tile");
        let list = ui.rest();
        // The fields of each tile have names of their own, so that text typed for
        // one can never end up in the next.
        ui.named(format!("tile {n}"), |ui| {
            ui.scrolled("fields", list, |ui| {
                ui.space(PAD);
                ui.padded(|ui| previews(ui, &shown, picture));
                ui.space(PAD);
                ui.section("Tile", "", true, |ui| {
                    ui.line("name", |ui| {
                        note_typing(ui, "name", n, PaletteField::Name, &mut typing);
                        if let Some(new) = ui.text_field("name", &tile.name, 17) {
                            set_tile_text(&mut tile, PaletteField::Name, &new);
                        }
                        places.push((PaletteField::Name, ui.last()));
                    });
                    ui.line("group", |ui| {
                        let now = (!tile.group.is_empty()).then_some(tile.group.as_str());
                        if let Some(new) = pick(ui, "group", now, &groups, 15) {
                            tile.group = new.unwrap_or_default();
                        }
                        places.push((PaletteField::Group, ui.last()));
                    });
                    ui.line("glyph", |ui| {
                        if let Some(new) = ui.letter_field("glyph", tile.glyph) {
                            tile.glyph = new;
                        }
                        places.push((PaletteField::Glyph, ui.last()));
                    });
                    ui.line("sprite", |ui| {
                        let now =
                            tile.sprite.as_ref().map(|s| format!("{}:{}", s.tileset, s.region));
                        if let Some(new) = pick(ui, "sprite", now.as_deref(), &sprites, 15) {
                            tile.sprite = new.and_then(|s| {
                                s.split_once(':').map(|(set, region)| SpriteRef::new(set, region))
                            });
                        }
                        places.push((PaletteField::Sprite, ui.last()));
                    });
                    ui.line("clip", |ui| {
                        if let Some(new) = pick(ui, "clip", tile.clip.as_deref(), &clips, 15) {
                            tile.clip = new;
                        }
                        places.push((PaletteField::Clip, ui.last()));
                    });
                });
                ui.section("When placed", "", true, |ui| {
                    ui.row(ROW, |ui| {
                        ui.checkbox("Solid", &mut tile.solid);
                        places.push((PaletteField::Solid, ui.last()));
                        let second = ui.letters(15);
                        ui.at_x(second);
                        ui.checkbox("Trigger", &mut tile.trigger);
                        places.push((PaletteField::Trigger, ui.last()));
                    });
                    ui.line("tag", |ui| {
                        note_typing(ui, "tag", n, PaletteField::Tag, &mut typing);
                        if let Some(new) = ui.text_field("tag", &tile.tag, 17) {
                            set_tile_text(&mut tile, PaletteField::Tag, &new);
                        }
                        places.push((PaletteField::Tag, ui.last()));
                    });
                });
                // Counting them, and changing them too, waits for step 3-2: until
                // then which tiles came from this entry is only a guess.
                ui.section("Used", "", true, |ui| {
                    let dim = ui.style.dim;
                    ui.paragraph("Tiles already placed keep their old look.", dim);
                });
                ui.space(PAD - 4.0);
                ui.padded(|ui| {
                    ui.row(BAR, |ui| {
                        ui.gap(GAP);
                        for (label, look, action, works) in [
                            ("Save", Look::Primary, ToolbarAction::Save, true),
                            ("Copy", Look::Quiet, ToolbarAction::CopyTile, true),
                            ("Delete", Look::Danger, ToolbarAction::DeleteTile, !is_last),
                        ] {
                            if ui.enabled(works, |ui| ui.tight_button(label, look)).clicked {
                                asked = Some(action.clone());
                            }
                            buttons.push((action, ui.last()));
                        }
                    });
                });
            });
        });
        painter.clip(None);

        self.ui_frame.clip(Some(self.to_ui_rect(list)));
        for (field, rect) in places {
            let (id, rect) = self.tile_place(field, rect);
            self.ui_frame.push(id, rect);
        }
        for (action, rect) in buttons {
            let id = match action {
                ToolbarAction::Save => WidgetId::TileSave,
                ToolbarAction::CopyTile => WidgetId::TileCopy,
                _ => WidgetId::TileDelete,
            };
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        self.typing = typing;
        if tile != before {
            if let Some(entry) = self.palette.tiles.get_mut(n) {
                *entry = tile;
            }
        }
        self.asked = asked.or(self.asked.take());
    }
}

/// As a character and as a picture, side by side.
fn previews(ui: &mut Ui, tile: &TileDefinition, picture: Option<Picture>) {
    let s = ui.style;
    let wide = ((ui.rest().w - GAP) / 2.0).floor();
    let back = if tile.bg == Color::Reset { Color::Black } else { tile.bg };
    ui.row(PREVIEW_HIGH + ROW, |ui| {
        ui.gap(GAP);
        for (name, icon) in [
            ("ASCII", Icon::Letter(tile.glyph, tile.fg)),
            ("Sprite", picture.map_or(Icon::None, Icon::Picture)),
        ] {
            let all = ui.place(Some(wide), PREVIEW_HIGH + ROW);
            let word = Rect::new(all.x, all.y + PREVIEW_HIGH, all.w, ROW);
            let is_empty = matches!(icon, Icon::None);
            let image = Rect::new(all.x, all.y, all.w, PREVIEW_HIGH);
            ui.fill(image, if is_empty { s.field } else { back });
            ui.icon_at(image, icon);
            if is_empty {
                ui.text_middle(image, "none", s.dim);
            }
            ui.fill(word, s.field);
            ui.text_middle(word, name, s.dim);
        }
    });
}

fn note_typing(
    ui: &Ui,
    label: &str,
    n: usize,
    field: PaletteField,
    typing: &mut Option<(bristlebit::kit::Id, Typed)>,
) {
    let id = ui.id(label);
    if ui.has_keyboard(id) {
        *typing = Some((id, Typed::Tile(n, field)));
    }
}

/// Puts typed text in a field of a tile. A tile without a name could not be found
/// again, so an empty one changes nothing.
pub(in crate::editor) fn set_tile_text(tile: &mut TileDefinition, field: PaletteField, text: &str) {
    let text = text.trim().to_string();
    match field {
        PaletteField::Name if !text.is_empty() => tile.name = text,
        PaletteField::Tag => tile.tag = text,
        _ => {}
    }
}
