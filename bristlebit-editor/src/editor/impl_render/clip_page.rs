// editor/impl_render/clip_page.rs — the page of the animation clips, as in
// docs/ui/12-clips.png: the clips of the project at the left, the sheet their
// pictures come from in the middle, and the frames of the clip that is shown under
// it. The Inspector with the preview is in `clip_inspector.rs`.
//
// A frame is a picture that is SAVED in a tileset, because the game finds it there
// by its name. What is new on the page of the tilesets does not count yet, and the
// page says so.

use bristlebit::kit::style::{BAR, GAP, INDENT, PAD, ROW};
use bristlebit::kit::{Grid, Item, Look, Picture, Row, Style, Ui};
use bristlebit::renderer::{Texture, UiPainter};
use bristlebit_sim::math::Rect;
use bristlebit_sim::tileset::{SpriteRef, TilesetData};

use super::super::clip_editor::ClipEditor;
use super::super::panel::PanelId;
use super::super::sprites::{LoadedTileset, SpriteAssets};
use super::super::tileset_doc::pictures_at;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::EditorState;
use super::lists::find_room;
use super::map_strips::tab_strip;
use super::tileset_page::{sheet_size, SHEET_SIDE};

/// One frame in the strip, as measured in the picture: how wide and how high, how
/// much of that is its picture, and how far it is to the next one.
const FRAME: (f32, f32) = (80.0, 108.0);
const FRAME_STEP: (f32, f32) = (90.0, 118.0);
/// The mark around one, which lies outside it.
const MARK: f32 = 3.0;

/// A button under the frames: its name, whether it works now, and what it does.
type Act = (&'static str, WidgetId, bool, fn(&mut ClipEditor));

/// The pictures of a tileset as they are in its file.
fn saved_grid(data: &TilesetData, texture: &Texture) -> Grid {
    let TilesetData { cell_w, cell_h, margin, spacing, .. } = *data;
    let (w, h) = (texture.width, texture.height);
    let (across, down) = TilesetData::grid_size(w, h, cell_w, cell_h, margin, spacing);
    Grid {
        across,
        down,
        cell: (cell_w as f32, cell_h as f32),
        margin: margin as f32,
        spacing: spacing as f32,
    }
}

/// The picture of a frame. `None`: there is none of that name any more.
pub(super) fn frame_picture<'t>(
    sprites: &'t SpriteAssets,
    clip: &ClipEditor,
    n: usize,
) -> Option<Picture<'t>> {
    let (tileset, name) = (clip.content.tileset.as_ref()?, clip.content.frames.get(n)?);
    let (texture, src) = sprites.resolve(&SpriteRef::new(tileset.as_str(), name.as_str()))?;
    Some(Picture { texture, src })
}

/// In place of a picture that is gone: its name, and that it is missing.
pub(super) fn missing_in(ui: &mut Ui, place: Rect, name: &str) {
    let s = ui.style;
    let top = place.y + place.h / 2.0 - ROW;
    let line = |n: f32| Rect::new(place.x + 2.0, top + ROW * n, place.w - 4.0, ROW);
    ui.text_middle(line(0.0), name, s.text);
    ui.text_middle(line(1.0), "missing", s.danger);
}

impl EditorState {
    /// Every clip of the project, and the new ones.
    pub(super) fn draw_clip_list(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let rows = self.clip_rows();
        self.enter_zone(PanelId::Hierarchy);
        let style = Style::from_theme(&self.theme);
        let find = &mut self.clip_find;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "clips", area);
        ui.fill(area, style.panel);
        let (mut asked, mut places, mut around) = (None, Vec::new(), Vec::new());
        ui.space(6.0);
        ui.padded(|ui| {
            let room = find_room(ui, area.w);
            ui.search("Find", find, room);
            let at = ui.last();
            around.push((WidgetId::ClipFind, Rect::new(at.x, at.y, area.w - 2.0 * PAD, at.h)));
        });
        let wanted = find.to_lowercase();
        let found: Vec<usize> =
            (0..rows.len()).filter(|n| rows[*n].name.to_lowercase().contains(&wanted)).collect();
        if found.is_empty() && !rows.is_empty() {
            ui.padded(|ui| ui.note("None is called that."));
        }
        // As high as its lines, and the button right under them. With more than fit
        // the button stays where it can be seen, and the lines scroll (R203).
        let rest = ui.rest();
        let room = (rest.h - BAR - 2.0 * GAP).max(ROW);
        let list = Rect::new(rest.x, rest.y, rest.w, (ROW * found.len() as f32).min(room));
        ui.scrolled("list", list, |ui| {
            for n in found {
                let row = &rows[n];
                let text = format!("{}{}", row.name, if row.is_unsaved { " *" } else { "" });
                let shown = Row { text: &text, indent: INDENT, ..Row::default() };
                let r =
                    ui.named(n.to_le_bytes(), |ui| ui.pick_row("row", shown, row.is_front, ROW));
                if r.clicked && !row.is_front {
                    asked = Some(match row.open {
                        Some(n) => ToolbarAction::ShowOpenClip(n),
                        None => ToolbarAction::ShowClip(row.name.clone()),
                    });
                }
                places.push((WidgetId::ClipListRow(n), r.rect));
            }
        });
        ui.space(list.h + GAP);
        ui.padded(|ui| {
            if ui.button_as("+ New clip", Look::Quiet).clicked {
                asked = Some(ToolbarAction::NewClip);
            }
            around.push((WidgetId::ClipNew, ui.last()));
        });
        painter.clip(None);
        self.note_places(list, places);
        self.note_places(area, around);
        self.asked = asked.or(self.asked.take());
    }

    /// Which tilesets have something new that cannot be a frame yet.
    fn unsaved_tilesets(&self) -> Vec<&str> {
        let changed = self.tileset.iter().filter(|(_, doc)| doc.is_unsaved());
        changed.map(|(_, doc)| doc.content.name.as_str()).collect()
    }

    /// A tab for each tileset, and the sheet of the one the clip is made from.
    pub(super) fn draw_clip_page(&mut self, painter: &mut UiPainter) {
        let work = self.panels.viewport();
        let (all, area) = (self.kit_rect(work.rect), self.kit_rect(work.content_rect()));
        let now = self.clip.content.tileset.clone();
        let changed = self.unsaved_tilesets();
        let names: Vec<String> = self.sprites.tilesets.keys().cloned().collect();
        let tabs: Vec<(u32, String, bool)> = (0..)
            .zip(&names)
            .map(|(n, name)| {
                let star = if changed.contains(&name.as_str()) { " *" } else { "" };
                (n, format!("{name}{star}"), now.as_ref() == Some(name))
            })
            .collect();
        let news = match changed.as_slice() {
            [] => None,
            [one] => Some(format!("{one} has changes that are not saved.")),
            more => Some(format!("{} have changes that are not saved.", more.join(", "))),
        };
        self.enter_zone(PanelId::Viewport);
        let style = Style::from_theme(&self.theme);
        let clip = &mut *self.clip;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "clip", all);
        ui.fill(all, style.panel);
        let strip = Rect::new(all.x, all.y, all.w, BAR.min(all.h));
        let (chosen, _, tab_places) = tab_strip(&mut ui, strip, &tabs, None);
        if let Some(name) = chosen.and_then(|n| names.get(n as usize)) {
            clip.use_tileset(name);
        }

        let tileset = clip.content.tileset.clone();
        let loaded = tileset.as_ref().and_then(|name| self.sprites.tilesets.get(name));
        let mut places = Vec::new();
        ui.inside(area, |ui| {
            // Written below, when it is known what the mouse is on.
            let line = ui.place(None, ROW);
            let line = Rect::new(line.x + PAD, line.y, line.w - 2.0 * PAD, line.h);
            if let Some(news) = news {
                ui.padded(|ui| {
                    let news = format!("{news} Only saved pictures can be frames.");
                    ui.paragraph(&news, style.accent);
                });
            }
            let mut hint = "Click pictures in order to add frames.".to_string();
            match loaded {
                Some(LoadedTileset { data, texture: Some(texture) }) => {
                    let grid = saved_grid(data, texture);
                    let rest = ui.rest();
                    let (w, h) = sheet_size(&grid, (rest.w - 2.0 * SHEET_SIDE).max(1.0));
                    ui.scrolled("sheet", rest, |ui| {
                        let at = ui.rest();
                        let place = Rect::new(at.x + SHEET_SIDE, at.y, w, h);
                        if let Some(news) = sheet(ui, clip, data, texture, &grid, place) {
                            hint = news;
                        }
                        places.push((WidgetId::ClipSheet, place));
                        ui.space(h + GAP);
                    });
                }
                other => {
                    let why = match (other, &tileset) {
                        (Some(tileset), _) => {
                            format!("Its picture, {}, cannot be read.", tileset.data.image)
                        }
                        (None, Some(name)) => {
                            format!("This clip is made from {name}, and there is no such tileset.")
                        }
                        (None, None) if names.is_empty() => {
                            "This project has no tileset yet. File > Import Tileset makes one from \
                             a picture that has many small ones in it."
                                .to_string()
                        }
                        (None, None) => "Pick a tileset above.".to_string(),
                    };
                    hint.clear();
                    ui.padded(|ui| ui.paragraph(&why, style.dim));
                }
            }
            match &clip.refused {
                Some(why) => ui.text(line, why, style.accent),
                None => ui.text(line, &hint, style.dim),
            };
        });
        painter.clip(None);
        let tab_places = tab_places.into_iter().map(|(n, r)| (WidgetId::ClipTileset(n), r));
        self.note_places(strip, tab_places.collect());
        // Not cut off: a test finds a cell by its place in the whole sheet.
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
    }

    /// The frames in their order, and what can be done with the marked one.
    pub(super) fn draw_clip_frames(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Palette);
        let style = Style::from_theme(&self.theme);
        let (clip, sprites) = (&mut *self.clip, &self.sprites);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "frames", area);
        ui.fill(area, style.panel);
        let below = BAR + SHEET_SIDE;
        let strip = Rect::new(area.x, area.y, area.w, (area.h - below - GAP).max(0.0));
        let mut places = Vec::new();
        ui.scrolled("strip", strip, |ui| frames(ui, clip, sprites, &mut places));

        let bar = Rect::new(
            area.x + SHEET_SIDE,
            area.y + area.h - below,
            (area.w - 2.0 * SHEET_SIDE).max(0.0),
            BAR,
        );
        let mut buttons = Vec::new();
        ui.inside(bar, |ui| {
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                let is_any = clip.selected.is_some();
                let act: [Act; 4] = [
                    ("<", WidgetId::ClipMoveLeft, clip.can_move(-1), |c| c.move_selected(-1)),
                    (">", WidgetId::ClipMoveRight, clip.can_move(1), |c| c.move_selected(1)),
                    ("Copy", WidgetId::ClipCopyFrame, is_any, ClipEditor::copy_selected),
                    ("Delete", WidgetId::ClipDeleteFrame, is_any, ClipEditor::remove_selected),
                ];
                for (label, id, works, act) in act {
                    if ui.enabled(works, |ui| ui.button(label)) {
                        act(clip);
                    }
                    buttons.push((id, ui.last()));
                }
                ui.space(PAD);
                if let Some(n) = clip.selected {
                    let place = format!("Frame {} of {}", n + 1, clip.content.frames.len());
                    match frame_picture(sprites, clip, n) {
                        Some(_) => ui.note(&place),
                        None => {
                            let name = &clip.content.frames[n];
                            ui.label_as(&format!("{place}: {name} is missing"), style.danger);
                        }
                    }
                }
            });
        });
        painter.clip(None);
        self.note_places(strip, places);
        self.note_places(area, buttons);
    }
}

/// The sheet with a frame around each picture that can be clicked, and the marked
/// frame's in amber. Returns what to say about the cell the mouse is on.
fn sheet(
    ui: &mut Ui,
    clip: &mut ClipEditor,
    data: &TilesetData,
    texture: &Texture,
    grid: &Grid,
    place: Rect,
) -> Option<String> {
    let style = ui.style;
    let marked = clip.selected.and_then(|n| clip.content.frames.get(n));
    let mut marks = Vec::new();
    for on in [false, true] {
        // The amber one last, or a green one over the same cells would hide it.
        let color = if on { style.accent } else { style.good };
        let of = data.regions.iter().filter(|p| (Some(&p.name) == marked) == on);
        marks.extend(of.map(|p| (p.col, p.row, p.w, p.h, color)));
    }
    let (over, r) = ui.sheet("cells", place, texture, grid, &marks);
    let here = pictures_at(&data.regions, over?);
    let name = |n: &usize| data.regions[*n].name.as_str();
    if r.pressed {
        match here.first() {
            Some(n) => clip.add_frame(name(n)),
            None => {
                let why = "This has no name yet. File > Tilesets is where it gets one.";
                clip.refused = Some(why.to_string());
            }
        }
    }
    // Of several pictures a click takes the smallest. The others are in the list.
    let (first, others) = here.split_first()?;
    let others: Vec<&str> = others.iter().map(name).collect();
    (!others.is_empty())
        .then(|| format!("Click: {}. [ + ] below also has {}.", name(first), others.join(", ")))
}

/// The frames in rows, with a `[ + ]` after the last one.
fn frames(
    ui: &mut Ui,
    clip: &mut ClipEditor,
    sprites: &SpriteAssets,
    places: &mut Vec<(WidgetId, Rect)>,
) {
    let style = ui.style;
    let at = ui.rest();
    let count = clip.content.frames.len();
    // The last 10 are not needed after a row, and the scroll bar is 6 wide.
    let across = ((at.w - 2.0 * SHEET_SIDE + 4.0) / FRAME_STEP.0).max(1.0) as usize;
    let slot = |n: usize| {
        let (x, y) = ((n % across) as f32, (n / across) as f32);
        let (x, y) = (at.x + SHEET_SIDE + FRAME_STEP.0 * x, at.y + SHEET_SIDE + FRAME_STEP.1 * y);
        Rect::new(x, y, FRAME.0, FRAME.1)
    };
    // While it plays, the frame that shows is marked too, more quietly.
    let shows = clip.preview_frame().filter(|_| clip.is_playing());
    let mut pressed = None;
    for n in 0..count {
        let place = slot(n);
        places.push((WidgetId::ClipFrame(n), place));
        let around =
            Rect::new(place.x - MARK, place.y - MARK, place.w + 2.0 * MARK, place.h + 2.0 * MARK);
        if !ui.is_shown(around) {
            continue;
        }
        let id = ui.id(n.to_le_bytes());
        // It takes no keyboard: comma and full stop go from frame to frame.
        let r = ui.touch(id, place, false);
        if r.pressed {
            pressed = Some(n);
        }
        let on = clip.selected == Some(n);
        let image = Rect::new(place.x, place.y, FRAME.0, FRAME.0);
        ui.fill(place, style.field);
        match frame_picture(sprites, clip, n) {
            Some(picture) => ui.picture_in(image, &picture),
            None => missing_in(ui, image, &clip.content.frames[n]),
        }
        let word = Rect::new(place.x, place.y + FRAME.0, FRAME.0, BAR);
        if on {
            ui.fill(Rect::new(word.x, word.y + 4.0, word.w, word.h - 4.0), style.accent);
        }
        let text = Rect::new(word.x + PAD, word.y + 2.0, word.w - PAD, word.h);
        ui.text(text, &(n + 1).to_string(), if on { style.on_accent } else { style.dim });
        if on || r.hover || shows == Some(n) {
            let color = if on { style.accent } else { style.back };
            let color = if shows == Some(n) && !on { style.dim } else { color };
            for grow in [0.0, 1.0] {
                let (x, y) = (around.x + grow, around.y + grow);
                ui.outline(Rect::new(x, y, around.w - 2.0 * grow, around.h - 2.0 * grow), color);
            }
        }
        // The whole of a name that is too long for its place.
        ui.help(r, &clip.content.frames[n]);
    }
    if let Some(n) = pressed {
        clip.select(n);
    }

    // Every picture by its name: also those that lie under a smaller one.
    let place = slot(count);
    let tileset = clip.content.tileset.as_ref().and_then(|name| sprites.tilesets.get(name));
    let mut names: Vec<(&str, String)> = tileset
        .iter()
        .flat_map(|t| &t.data.regions)
        .map(|p| {
            let is_big = p.w > 1 || p.h > 1;
            (p.name.as_str(), if is_big { format!("{} x {}", p.w, p.h) } else { String::new() })
        })
        .collect();
    names.sort();
    ui.fill(place, style.field);
    let items: Vec<Item> = names.iter().map(|(name, size)| Item::new(*name).key(size)).collect();
    let chosen = ui.enabled(!items.is_empty(), |ui| ui.list_in(place, "[ + ]", &items));
    if let Some((name, _)) = chosen.and_then(|n| names.get(n)) {
        clip.add_frame(name);
    }
    places.push((WidgetId::ClipAddFrame, place));
    ui.space(SHEET_SIDE + FRAME_STEP.1 * (count / across) as f32 + FRAME.1 + MARK);
}
