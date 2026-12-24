// editor/impl_render/tileset_page.rs — the page of the tilesets, as in
// docs/ui/11-tilesets.png: the tilesets of the project and the pictures of one of
// them at the left, and its sheet in the middle, where cells are picked and named.
// The Inspector beside it is in `tileset_inspector.rs`. The autotile box under the
// sheet comes with step 5-5.

use bristlebit::kit::style::{BAR, GAP, INDENT, PAD, ROW};
use bristlebit::kit::{Grid, Icon, Look, Picture, Row, Style, Ui, PICTURE_ROW};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::panel::PanelId;
use super::super::tileset_doc::{Block, TilesetDoc};
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::EditorState;
use super::lists::find_room;
use super::map_strips::tab_strip;

/// Around the sheet, as in the picture.
pub(super) const SHEET_SIDE: f32 = 12.0;
/// The most one cell is enlarged to. A small sheet does not fill the page.
const BIGGEST_CELL: f32 = 64.0;

/// How a sheet is cut, for the kit.
pub(super) fn grid_of(doc: &TilesetDoc) -> Grid {
    let (across, down) = doc.grid();
    let c = &doc.content;
    Grid {
        across,
        down,
        cell: (c.cell.0 as f32, c.cell.1 as f32),
        margin: c.margin as f32,
        spacing: c.spacing as f32,
    }
}

/// How big a sheet is drawn in a space `wide`: its cells no bigger than in the
/// picture.
pub(super) fn sheet_size(grid: &Grid, wide: f32) -> (f32, f32) {
    let (w, h) = grid.cell;
    let (across, down) = (grid.across.max(1) as f32, grid.down.max(1) as f32);
    let scale = (wide / (across * w.max(1.0))).min(BIGGEST_CELL / w.max(h).max(1.0));
    // Whole pixels for one cell, or the grid would not lie on the picture.
    let cell = ((w * scale).floor().max(1.0), (h * scale).floor().max(1.0));
    (cell.0 * across, cell.1 * down)
}

impl EditorState {
    /// The upper list: every tileset, with how many pictures it has.
    pub(super) fn draw_tileset_list(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let rows = self.tileset_rows();
        self.enter_zone(PanelId::Hierarchy);
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "tilesets", area);
        ui.fill(area, style.panel);
        let (mut asked, mut places) = (None, Vec::new());
        ui.scrolled("list", area, |ui| {
            ui.space(6.0);
            for (n, row) in rows.iter().enumerate() {
                let star = if row.is_unsaved { " *" } else { "" };
                let (text, count) = (format!("{}{star}", row.name), row.pictures.to_string());
                let shown = Row { text: &text, detail: &count, indent: INDENT, ..Row::default() };
                let r =
                    ui.named(n.to_le_bytes(), |ui| ui.pick_row("row", shown, row.is_front, ROW));
                if r.clicked && !row.is_front {
                    asked = Some(match row.open {
                        Some(n) => ToolbarAction::ShowOpenTileset(n),
                        None => ToolbarAction::ShowTileset(row.name.clone()),
                    });
                }
                places.push((WidgetId::TilesetRow(n), r.rect));
            }
            ui.space(6.0);
            ui.padded(|ui| {
                if ui.button_as("+ Import", Look::Quiet).clicked {
                    asked = Some(ToolbarAction::ImportTileset);
                }
                places.push((WidgetId::TilesetImport, ui.last()));
            });
            ui.space(GAP);
        });
        painter.clip(None);
        self.note_places(area, places);
        self.asked = asked.or(self.asked.take());
    }

    /// The lower list: the pictures of the tileset in front.
    pub(super) fn draw_picture_list(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Palette);
        let style = Style::from_theme(&self.theme);
        let is_open = self.tileset.front().is_some();
        let doc = &mut *self.tileset;
        let find = &mut self.picture_find;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "pictures", area);
        ui.fill(area, style.panel);
        ui.space(6.0);
        let (mut asked, mut places, mut picked) = (None, Vec::new(), None);
        ui.padded(|ui| {
            let room = find_room(ui, area.w);
            ui.search("Find", find, room);
        });
        let wanted = find.to_lowercase();
        let found: Vec<usize> = (0..doc.content.pictures.len())
            .filter(|n| doc.content.pictures[*n].name.to_lowercase().contains(&wanted))
            .collect();
        let now = doc.picked_at();
        let mut at = found.iter().position(|n| Some(*n) == now);
        let before = at;
        let rest = ui.rest();
        let high = (rest.h - BAR - 2.0 * GAP).max(PICTURE_ROW);
        let list = Rect::new(rest.x, rest.y, rest.w, high);
        if found.is_empty() {
            ui.padded(|ui| {
                ui.note(match (is_open, wanted.is_empty()) {
                    (false, _) => "",
                    (true, true) => "None has a name yet.",
                    (true, false) => "None is called that.",
                });
            });
        } else {
            let (grid, texture) = (grid_of(doc), &doc.texture);
            let pictures = &doc.content.pictures;
            ui.inside(list, |ui| {
                ui.list("names", high, PICTURE_ROW, found.len(), &mut at, |n| {
                    let p = &pictures[found[n]];
                    let src = grid.source(p.col, p.row, p.w, p.h);
                    let icon = Icon::Picture(Picture { texture, src });
                    Row { icon, text: &p.name, ..Row::default() }
                });
            });
            if at != before {
                picked = at.map(|n| found[n]);
            }
            // For tests, while the list is at its top. The kit itself knows where its
            // rows are.
            for (n, picture) in found.iter().enumerate() {
                let y = list.y + PICTURE_ROW * n as f32;
                let row = Rect::new(list.x, y, list.w, PICTURE_ROW);
                places.push((WidgetId::PictureRow(*picture), row));
            }
        }
        let foot = Rect::new(rest.x + PAD, rest.y + rest.h - BAR - GAP, rest.w - 2.0 * PAD, BAR);
        let has_any = !doc.content.pictures.is_empty();
        let mut all = None;
        ui.inside(foot, |ui| {
            if ui.enabled(has_any, |ui| ui.button("Add all to palette")) {
                asked = Some(ToolbarAction::AddPictures { all: true });
            }
            all = Some((WidgetId::PicturesAddAll, ui.last()));
        });
        painter.clip(None);
        if let Some(at) = picked {
            doc.pick(at);
        }
        self.note_places(list, places);
        self.note_places(area, all.into_iter().collect());
        self.asked = asked.or(self.asked.take());
    }

    /// The tabs of the open tilesets, and the sheet of the one in front.
    pub(super) fn draw_tileset_page(&mut self, painter: &mut UiPainter) {
        let work = self.panels.viewport();
        let (all, area) = (self.kit_rect(work.rect), self.kit_rect(work.content_rect()));
        let front = self.tileset.front();
        let tabs: Vec<(u32, String, bool)> = self
            .tileset
            .iter()
            .map(|(n, doc)| {
                let star = if doc.is_unsaved() { " *" } else { "" };
                (n, format!("{}{star}", doc.content.name), Some(n) == front)
            })
            .collect();
        self.enter_zone(PanelId::Viewport);
        let style = Style::from_theme(&self.theme);
        let doc = &mut *self.tileset;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "sheet", all);
        ui.fill(all, style.panel);
        let strip = Rect::new(all.x, all.y, all.w, BAR.min(all.h));
        let (shown, plus, tab_places) = tab_strip(&mut ui, strip, &tabs, Some("Import a picture"));
        let mut asked = shown.map(ToolbarAction::ShowOpenTileset);
        if plus.clicked {
            asked = Some(ToolbarAction::ImportTileset);
        }

        let mut places = Vec::new();
        let grid = grid_of(doc);
        if front.is_none() {
            let inner = Rect::new(area.x, area.y + GAP, area.w, area.h - GAP);
            ui.inside(inner, |ui| {
                ui.padded(|ui| {
                    ui.paragraph(
                        "No tileset is open. Import a picture that has many small ones in it, \
                         and give them names here.",
                        style.dim,
                    );
                })
            });
        } else {
            let (w, h) = sheet_size(&grid, (area.w - 2.0 * SHEET_SIDE).max(1.0));
            ui.scrolled("sheet", area, |ui| {
                let at = ui.rest();
                let place = Rect::new(at.x + SHEET_SIDE, at.y + GAP, w, h);
                sheet(ui, doc, &grid, place);
                places.push((WidgetId::TilesetSheet, place));
                ui.space(h + 2.0 * GAP);
            });
        }
        painter.clip(None);
        let tab_places = tab_places.into_iter().map(|(n, r)| (WidgetId::TilesetTab(n), r));
        self.note_places(strip, tab_places.collect());
        // Not cut off: a test finds a cell by its place in the whole sheet.
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.asked = asked.or(self.asked.take());
    }

    /// Notes where things are, as far as they are inside `area`.
    pub(super) fn note_places(&mut self, area: Rect, places: Vec<(WidgetId, Rect)>) {
        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
    }
}

/// The sheet with a frame around each picture that has a name. A click picks one,
/// and a drag picks several cells.
fn sheet(ui: &mut Ui, doc: &mut TilesetDoc, grid: &Grid, place: Rect) {
    if grid.across == 0 || grid.down == 0 {
        ui.note("No cell of this size fits on the picture.");
        return;
    }
    let style = ui.style;
    let mut marks: Vec<(u32, u32, u32, u32, Color)> =
        doc.content.pictures.iter().map(|p| (p.col, p.row, p.w, p.h, style.good)).collect();
    if let Some(picked) = &doc.picked {
        let Block { col, row, w, h } = picked.block;
        marks.push((col, row, w, h, style.accent));
    }
    let (over, r) = ui.sheet("cells", place, &doc.texture, grid, &marks);
    if r.pressed {
        doc.drag_from = over;
    }
    let Some(from) = doc.drag_from else { return };
    let to = over.unwrap_or(from);
    let block = Block::between(from, to);
    // `clicked` is the frame in which the button came up over the sheet.
    if r.held && !r.clicked {
        if from != to {
            // What it would be, while the button is down.
            let Block { col, row, w, h } = block;
            ui.sheet_mark(place, grid, (col, row, w, h, style.text));
        }
        return;
    }
    doc.drag_from = None;
    if from == to {
        doc.click(from);
    } else {
        doc.pick_cells(block);
    }
}
