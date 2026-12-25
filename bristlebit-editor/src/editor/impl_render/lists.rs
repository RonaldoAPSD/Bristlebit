// editor/impl_render/lists.rs — the insides of the Hierarchy and the Palette: a
// search, and rows in groups that fold. As in docs/ui/01-map.png and
// 10-ascii-map.png.

use bristlebit::kit::style::{BAR, GAP, INDENT, PAD, ROW};
use bristlebit::kit::{Icon, Look, Picture, Row, Style, TreeRow, Ui, PICTURE_ROW};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::assets::AssetRef;
use super::super::pages::PageId;
use super::super::palette::{PaletteRow, TileDefinition};
use super::super::panel::PanelId;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::EditorState;

/// Around a picture in its row.
const PICTURE_ROW_GAP: f32 = 4.0;

/// How many letters fit in the search of a panel this wide.
pub(super) fn find_room(ui: &mut Ui, wide: f32) -> usize {
    let letter = ui.letters(1).max(1.0);
    // "Find: " and the brackets take eight.
    (((wide - 2.0 * PAD) / letter) as usize).saturating_sub(8).clamp(4, 14)
}

/// The colour of a tile's character on a dark ground.
fn on_dark(color: Color, text: Color) -> Color {
    if matches!(color, Color::Reset | Color::Black | Color::White) {
        text
    } else {
        color
    }
}

impl EditorState {
    pub(super) fn draw_hierarchy(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        let branches = self.hierarchy();
        let is_graph = self.page == PageId::Graph;
        let marked = if is_graph { self.graph_in_hierarchy() } else { self.selected_thing() };
        let finding = !self.hierarchy_find.is_empty();
        self.enter_zone(PanelId::Hierarchy);
        let style = Style::from_theme(&self.theme);
        let mut rows = Vec::new();
        let mut meant = Vec::new();
        for branch in &branches {
            // What is found is shown, also in a group that is folded.
            let open = finding || !self.hierarchy_folded.contains(&branch.name);
            rows.push(TreeRow::Branch { name: &branch.name, count: branch.things.len(), open });
            meant.push(None);
            for thing in branch.things.iter().filter(|_| open) {
                let icon = Icon::Letter(thing.glyph, on_dark(thing.color, style.accent));
                let row = Row { icon, text: &thing.name, indent: INDENT, ..Row::default() };
                rows.push(TreeRow::Leaf { row, high: ROW });
                meant.push(Some(thing.what));
            }
        }
        let at = meant.iter().position(|m| m.is_some() && *m == marked);

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let find = &mut self.hierarchy_find;
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "hierarchy", area);
        ui.fill(area, style.panel);
        ui.space(4.0);
        ui.padded(|ui| {
            let room = find_room(ui, area.w);
            ui.search("Find", find, room);
        });
        let list = ui.rest();
        let answer = ui.tree("objects", list, area, &rows, at);
        painter.clip(None);

        let toggled = answer.toggled.filter(|_| !finding).and_then(|n| match rows[n] {
            TreeRow::Branch { name, .. } => Some(name.to_string()),
            TreeRow::Leaf { .. } => None,
        });
        let picked = answer.picked.and_then(|n| meant[n]);
        self.ui_frame.clip(Some(self.to_ui_rect(list)));
        for (n, rect) in answer.shown {
            let id = match (meant[n], rows[n]) {
                (Some(what), _) => WidgetId::HierarchyRow(what),
                (None, _) => WidgetId::HierarchyBranch(n),
            };
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        if let Some(name) = toggled {
            if !self.hierarchy_folded.remove(&name) {
                self.hierarchy_folded.insert(name);
            }
        }
        match picked {
            Some(what) if is_graph => self.show_graph_of(what),
            Some(what) => self.select_in_hierarchy(what),
            None => {}
        }
    }

    pub(super) fn draw_palette(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Palette);
        let style = Style::from_theme(&self.theme);
        let layout = self.palette.build_layout();
        let finding = !self.palette.search.is_empty();
        let (selected, collapsed) = (self.palette.selected, &self.palette.collapsed);
        let tiles = &self.palette.tiles;
        let (sprites, time) = (&self.sprites, self.anim_time);
        let picture = |tile: &TileDefinition| {
            let clip = tile.clip.as_ref().and_then(|c| sprites.clip_frame(c, time));
            let image = clip.or_else(|| tile.sprite.as_ref().and_then(|s| sprites.resolve(s)));
            image.map(|(texture, src)| Picture { texture, src })
        };
        let icon = |tile: &TileDefinition| match picture(tile) {
            Some(picture) => Icon::Picture(picture),
            None => {
                let back = if tile.bg == Color::Reset { Color::Black } else { tile.bg };
                Icon::Boxed(tile.glyph, tile.fg, back)
            }
        };
        let leads: Vec<String> = tiles.iter().map(|t| format!("[{}]", t.glyph)).collect();
        let open = |name: &String| finding || !collapsed.contains(name);
        let rows: Vec<TreeRow> = layout
            .iter()
            .map(|row| match row {
                PaletteRow::Header(name, count) => {
                    TreeRow::Branch { name, count: *count, open: open(name) }
                }
                PaletteRow::Item(n) => {
                    let tile = &tiles[*n];
                    // The character in front only where the picture hides it.
                    let lead =
                        picture(tile).map(|_| (leads[*n].as_str(), on_dark(tile.fg, style.text)));
                    let row = Row { lead, icon: icon(tile), text: &tile.name, ..Row::default() };
                    TreeRow::Leaf { row, high: PICTURE_ROW }
                }
            })
            .collect();
        let at = layout.iter().position(|r| matches!(r, PaletteRow::Item(n) if *n == selected));

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut find = self.palette.search.clone();
        // On the page of the tile editor it is the list of what can be edited.
        let is_page = self.page == PageId::Tiles;
        let mut pictures = self.palette_pictures && !is_page;
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "palette", area);
        ui.fill(area, style.panel);
        ui.space(6.0);
        let mut places = Vec::new();
        ui.padded(|ui| {
            if !is_page {
                ui.row(ROW, |ui| {
                    let letter = ui.letters(1);
                    if ui.pill("List", !pictures) {
                        pictures = false;
                    }
                    places.push((WidgetId::PaletteList, ui.last()));
                    ui.space(letter);
                    if ui.pill("Pictures", pictures) {
                        pictures = true;
                    }
                    places.push((WidgetId::PalettePictures, ui.last()));
                });
                ui.space(2.0);
            }
            let room = find_room(ui, area.w);
            ui.search("Find", &mut find, room);
            places.push((WidgetId::PaletteSearchBar, ui.last()));
        });
        let rest = ui.rest();
        // The buttons stand under the list, whatever is scrolled.
        let foot = BAR + 2.0 * GAP;
        let list = Rect::new(rest.x, rest.y, rest.w, (rest.h - foot).max(0.0));
        let (mut picked, mut toggled) = (None, None);
        let mut shown = Vec::new();
        let mut pressed = None;
        if pictures {
            ui.scrolled_by("pictures", list, area, |ui| {
                let across = (((area.w - 2.0 * PAD) / PICTURE_ROW) as usize).max(1);
                let mut n = 0;
                while n < rows.len() {
                    if let TreeRow::Branch { name, count, open } = rows[n] {
                        if ui.named("group", |ui| ui.branch_line(name, count, open)) {
                            toggled = Some(n);
                        }
                        shown.push((n, ui.last()));
                        n += 1;
                        continue;
                    }
                    let is_leaf = |r: &&TreeRow| matches!(r, TreeRow::Leaf { .. });
                    let line = rows[n..].iter().take_while(is_leaf).take(across).count();
                    ui.row(PICTURE_ROW, |ui| {
                        ui.space(PAD);
                        for (n, row) in rows.iter().enumerate().skip(n).take(line) {
                            let TreeRow::Leaf { row, .. } = row else { continue };
                            let cell = ui.place(Some(PICTURE_ROW), PICTURE_ROW);
                            let id = ui.id(format!("tile {n}"));
                            let r = ui.touch(id, cell, false);
                            if r.pressed {
                                pressed = Some(n);
                                picked = Some(n);
                            }
                            if at == Some(n) || r.hover {
                                ui.fill(
                                    cell,
                                    if at == Some(n) { style.accent } else { style.title },
                                );
                            }
                            let side = PICTURE_ROW - 2.0 * PICTURE_ROW_GAP;
                            let inner = Rect::new(
                                cell.x + PICTURE_ROW_GAP,
                                cell.y + PICTURE_ROW_GAP,
                                side,
                                side,
                            );
                            ui.icon_at(inner, row.icon);
                            ui.help(r, row.text);
                            shown.push((n, cell));
                        }
                    });
                    n += line;
                }
            });
        } else {
            let answer = ui.tree("tiles", list, area, &rows, at);
            (picked, toggled, shown) = (answer.picked, answer.toggled, answer.shown);
            pressed = answer.pressed;
        }
        let buttons = Rect::new(rest.x + PAD, rest.y + rest.h - BAR - GAP, rest.w - 2.0 * PAD, BAR);
        let (mut new, mut edit, mut group) = (false, false, false);
        ui.inside(buttons, |ui| {
            ui.row(BAR, |ui| {
                new = ui.button_as("+ Tile", Look::Quiet).clicked;
                places.push((WidgetId::PaletteNewBtn, ui.last()));
                ui.space(GAP);
                if is_page {
                    group = ui.button_as("+ Group", Look::Quiet).clicked;
                    places.push((WidgetId::PaletteGroupBtn, ui.last()));
                } else {
                    edit = ui.button_as("Edit", Look::Quiet).clicked;
                    places.push((WidgetId::PaletteEditBtn, ui.last()));
                }
            });
        });
        painter.clip(None);

        let picked = picked.and_then(|n| match layout[n] {
            PaletteRow::Item(tile) => Some(tile),
            PaletteRow::Header(..) => None,
        });
        let toggled = toggled.filter(|_| !finding).and_then(|n| match &layout[n] {
            PaletteRow::Header(name, _) => Some(name.clone()),
            PaletteRow::Item(_) => None,
        });
        // Nothing can be clicked outside the panel, however narrow it is (R162).
        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (id, place) in places {
            self.ui_frame.push(id, self.to_ui_rect(place));
        }
        self.ui_frame.clip(Some(self.to_ui_rect(list)));
        for (n, rect) in shown {
            self.ui_frame.push(WidgetId::PaletteRow(n), self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);

        self.palette.search = find;
        if !is_page {
            self.palette_pictures = pictures;
        }
        if let Some(name) = toggled {
            if !self.palette.collapsed.remove(&name) {
                self.palette.collapsed.insert(name);
            }
        }
        if let Some(tile) = picked {
            self.palette.select(tile);
        }
        // It may be dragged onto the map (`impl_state/asset_drop.rs`).
        if let (Some(PaletteRow::Item(n)), Some(at)) =
            (pressed.filter(|_| !is_page).map(|n| &layout[n]), self.kit.mouse())
        {
            let entry = AssetRef::Entry(*n, self.palette.tiles[*n].name.clone());
            let unit = self.kit_unit();
            self.begin_asset_drag(entry, at.0 * unit, at.1 * unit, false);
        }
        if new {
            self.add_palette_tile();
        }
        if edit {
            self.asked = Some(ToolbarAction::EditTile(self.palette.selected));
        }
        if group {
            self.asked = Some(ToolbarAction::NewGroup);
        }
    }

    /// `[ + Tile ]`: a new entry at the end, in the group of the one in use, and
    /// picked.
    fn add_palette_tile(&mut self) {
        let group = self.palette.current().group.clone();
        self.palette.search.clear();
        self.palette.tiles.push(TileDefinition {
            name: "New Item".into(),
            glyph: '?',
            fg: Color::White,
            bg: Color::Reset,
            solid: false,
            trigger: false,
            tag: String::new(),
            sprite: None,
            clip: None,
            group,
        });
        self.palette.selected = self.palette.tiles.len() - 1;
        self.say("Added new palette item.");
    }
}
