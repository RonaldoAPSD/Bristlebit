// editor/impl_render/tileset_inspector.rs — the Inspector on the page of the
// tilesets: the picture that is picked, and how the sheet is cut. As at the right
// of docs/ui/11-tilesets.png. "When placed" comes with step 3-2; until then the
// tile editor has it.

use bristlebit::kit::style::{BAR, GAP, ROW};
use bristlebit::kit::{Icon, Id, Look, Picture, Style, Ui};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;
use bristlebit_sim::tileset::valid_name;

use super::super::panel::PanelId;
use super::super::tileset_doc::{NewName, TilesetDoc, TilesetField};
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::{EditorState, Typed};
use super::tileset_page::grid_of;

const PREVIEW: f32 = 96.0;
/// The most a cell, a margin or a gap can be, in pixels.
const MOST_PIXELS: f64 = 4096.0;

struct Form {
    n: u32,
    typing: Option<(Id, Typed)>,
    asked: Option<ToolbarAction>,
    problem: Option<String>,
    places: Vec<(WidgetId, Rect)>,
}

impl EditorState {
    pub(super) fn draw_tileset_inspector(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Inspector);
        let style = Style::from_theme(&self.theme);
        let front = self.tileset.front();
        let doc = &mut *self.tileset;
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "inspector", area);
        ui.fill(area, style.panel);
        let mut form = Form {
            n: front.unwrap_or_default(),
            typing: None,
            asked: None,
            problem: None,
            places: Vec::new(),
        };
        if front.is_some() {
            let name = doc.picked_at().map(|at| doc.content.pictures[at].name.to_uppercase());
            let place = doc.picked.as_ref().map(|p| format!("({},{})", p.block.col, p.block.row));
            let headline = match (&name, &place) {
                (Some(name), _) => name.clone(),
                (None, Some(_)) => "NO NAME YET".to_string(),
                (None, None) => doc.content.name.to_uppercase(),
            };
            ui.headline(&headline, &place.unwrap_or_default());
            let list = ui.rest();
            // Each picture's fields have names of their own, so that text typed for
            // one can never end up in the next.
            let block = doc.picked.as_ref().map(|p| p.block);
            ui.named(format!("{} {block:?}", form.n), |ui| {
                ui.scrolled("fields", list, |ui| form.show(ui, doc));
            });
        }
        painter.clip(None);
        let Form { typing, asked, problem, places, .. } = form;
        self.note_places(area, places);
        self.typing = typing;
        if let Some(why) = problem {
            self.say(why);
        }
        self.asked = asked.or(self.asked.take());
    }
}

impl Form {
    fn show(&mut self, ui: &mut Ui, doc: &mut TilesetDoc) {
        ui.space(6.0);
        if doc.picked.is_some() {
            ui.section("Picture", "", true, |ui| self.picture(ui, doc));
        }
        ui.section("Sheet", "", true, |ui| self.sheet(ui, doc));
        if let Some(why) = &doc.error {
            let danger = ui.style.danger;
            ui.padded(|ui| ui.paragraph(why, danger));
        }
        ui.space(6.0);
        let has_picture = doc.picked_at().is_some();
        ui.padded(|ui| {
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                if ui.primary("Save") {
                    self.asked = Some(ToolbarAction::Save);
                }
                self.places.push((WidgetId::TilesetSave, ui.last()));
                if ui.enabled(has_picture, |ui| ui.button_as("Add to palette", Look::Quiet)).clicked
                {
                    self.asked = Some(ToolbarAction::AddPictures { all: false });
                }
                self.places.push((WidgetId::TilesetAdd, ui.last()));
            });
        });
    }

    /// Before a field is placed: `label` is what the kit calls it.
    fn before(&mut self, ui: &mut Ui, doc: &mut TilesetDoc, label: &str, field: TilesetField) {
        let id = ui.id(label);
        if doc.wanted.take_if(|wanted| *wanted == field).is_some() {
            ui.give_keyboard(id);
        }
        if ui.has_keyboard(id) {
            self.typing = Some((id, Typed::Tileset(self.n, field)));
        }
    }

    fn picture(&mut self, ui: &mut Ui, doc: &mut TilesetDoc) {
        let Some(picked) = doc.picked.clone() else { return };
        let b = picked.block;
        let src = grid_of(doc).source(b.col, b.row, b.w, b.h);
        ui.space(4.0);
        ui.row(PREVIEW, |ui| {
            let icon = Icon::Picture(Picture { texture: &doc.texture, src });
            ui.image(PREVIEW, PREVIEW, icon, Color::Black);
        });
        ui.space(GAP);
        let at = doc.picked_at();
        let name = at.map(|at| doc.content.pictures[at].name.clone());
        ui.line("name", |ui| {
            self.before(ui, doc, "picture", TilesetField::Picture);
            let typed = ui.text_field("picture", name.as_deref().unwrap_or_default(), 17);
            self.places.push((WidgetId::TilesetField(TilesetField::Picture), ui.last()));
            if let Some(to) = typed.map(|t| t.trim().to_string()).filter(|t| !t.is_empty()) {
                let new = NewName { n: self.n, block: b, from: name.clone(), to };
                self.asked = Some(ToolbarAction::NamePicture(new));
            }
        });
        ui.line("size", |ui| {
            let (mut w, mut h) = (f64::from(b.w), f64::from(b.h));
            let side = |form: &mut Self, ui: &mut Ui, name: &str, field, value: &mut f64| {
                let new = ui.number(name, *value, (1.0, MOST_PIXELS), 1.0, 0);
                form.places.push((WidgetId::TilesetField(field), ui.last()));
                *value = new.unwrap_or(*value);
                new.is_some()
            };
            let a = side(self, ui, "w", TilesetField::Wide, &mut w);
            ui.label(" x ");
            let c = side(self, ui, "h", TilesetField::High, &mut h);
            ui.label(" cells");
            if a || c {
                doc.set_size(w as u32, h as u32);
            }
        });
        if at.is_some() {
            if ui.link("Take the name away") {
                self.asked = Some(ToolbarAction::RemovePicture);
            }
            self.places.push((WidgetId::TilesetRemove, ui.last()));
        }
    }

    fn sheet(&mut self, ui: &mut Ui, doc: &mut TilesetDoc) {
        if doc.disk.is_none() {
            // Only now: see impl_state/tileset_edit.rs.
            ui.line("name", |ui| {
                self.before(ui, doc, "tileset", TilesetField::Name);
                let name = doc.content.name.clone();
                if let Some(new) = ui.text_field("tileset", &name, 17) {
                    self.problem = set_tileset_name(doc, &new).err();
                }
                self.places.push((WidgetId::TilesetField(TilesetField::Name), ui.last()));
            });
        }
        let file = doc.source.file_name().map(|n| n.to_string_lossy().into_owned());
        ui.line("file", |ui| ui.label(&file.unwrap_or_default()));
        let (w, h) = (doc.texture.width, doc.texture.height);
        ui.line("image", |ui| ui.label(&format!("{w} x {h}")));
        ui.line("cell", |ui| {
            self.number(ui, doc, TilesetField::CellW, 1.0);
            ui.label(" x ");
            self.number(ui, doc, TilesetField::CellH, 1.0);
        });
        ui.line("margin", |ui| self.number(ui, doc, TilesetField::Margin, 0.0));
        ui.line("spacing", |ui| self.number(ui, doc, TilesetField::Spacing, 0.0));
        let (across, down) = doc.grid();
        ui.line("grid", |ui| ui.label(&format!("{across} x {down}")));
        ui.space(ROW - 22.0);
    }

    fn number(&mut self, ui: &mut Ui, doc: &mut TilesetDoc, field: TilesetField, least: f64) {
        let c = &mut doc.content;
        let value = match field {
            TilesetField::CellW => &mut c.cell.0,
            TilesetField::CellH => &mut c.cell.1,
            TilesetField::Margin => &mut c.margin,
            _ => &mut c.spacing,
        };
        let name = format!("{field:?}");
        if let Some(new) = ui.number(&name, f64::from(*value), (least, MOST_PIXELS), 1.0, 0) {
            *value = new.round() as u32;
            doc.error = None;
        }
        self.places.push((WidgetId::TilesetField(field), ui.last()));
        let id = ui.id(&name);
        if ui.has_keyboard(id) {
            self.typing = Some((id, Typed::Tileset(self.n, field)));
        }
    }
}

/// The name of a tileset that has no file yet.
pub(in crate::editor) fn set_tileset_name(doc: &mut TilesetDoc, text: &str) -> Result<(), String> {
    let name = text.trim();
    if !valid_name(name) {
        return Err("Only letters, digits, _ and - can be used in a name.".to_string());
    }
    doc.content.name = name.to_string();
    doc.error = None;
    Ok(())
}

/// A number that was being typed when something else happened.
pub(in crate::editor) fn set_tileset_number(doc: &mut TilesetDoc, field: TilesetField, text: &str) {
    let Ok(new) = text.trim().parse::<u32>() else { return };
    let new = new.min(MOST_PIXELS as u32);
    let c = &mut doc.content;
    match field {
        TilesetField::CellW => c.cell.0 = new.max(1),
        TilesetField::CellH => c.cell.1 = new.max(1),
        TilesetField::Margin => c.margin = new,
        TilesetField::Spacing => c.spacing = new,
        _ => {}
    }
}
