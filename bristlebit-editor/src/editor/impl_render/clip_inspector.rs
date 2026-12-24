// editor/impl_render/clip_inspector.rs — the Inspector on the page of the clips:
// the preview, and the clip's name and speed. As at the right of
// docs/ui/12-clips.png. A sound on a frame and "Used by" come with step 5-11.

use bristlebit::kit::style::{BAR, GAP, ROW};
use bristlebit::kit::{tidy, Icon, Id, Look, Style, Ui};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::clip_asset::MAX_FPS;
use bristlebit_sim::math::Rect;

use super::super::clip_editor::{ClipEditor, ClipField, MIN_FPS};
use super::super::panel::PanelId;
use super::super::sprites::SpriteAssets;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::{EditorState, Typed};
use super::clip_page::{frame_picture, missing_in};

/// The grass the preview stands on, and the most its picture takes of it.
const GRASS: Color = Color::Rgb(134, 198, 108);
const PREVIEW_HIGH: f32 = 176.0;
const PREVIEW_SIDE: f32 = 16.0;

struct Form {
    n: u32,
    typing: Option<(Id, Typed)>,
    asked: Option<ToolbarAction>,
    problem: Option<String>,
    places: Vec<(WidgetId, Rect)>,
}

/// A number of the clip as the fields have it: 8.3, and not 8.300000190734863.
fn exact(v: f32) -> f64 {
    v.to_string().parse().unwrap_or(f64::from(v))
}

impl EditorState {
    pub(super) fn draw_clip_inspector(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Inspector);
        let style = Style::from_theme(&self.theme);
        let front = self.clip.front();
        let (clip, sprites) = (&mut *self.clip, &self.sprites);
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
            ui.headline(&clip.content.name.to_uppercase(), "");
            let list = ui.rest();
            // The fields of each clip have names of their own, so that text typed for
            // one can never end up in the next.
            ui.named(form.n.to_le_bytes(), |ui| {
                ui.scrolled("fields", list, |ui| form.show(ui, clip, sprites));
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
    fn show(&mut self, ui: &mut Ui, clip: &mut ClipEditor, sprites: &SpriteAssets) {
        let danger = ui.style.danger;
        ui.space(6.0);
        preview(ui, clip, sprites);
        ui.space(6.0);
        ui.padded(|ui| {
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                let is_any = !clip.content.frames.is_empty();
                let label = if clip.is_playing() { "Pause" } else { "Play" };
                if ui.enabled(is_any, |ui| ui.primary(label)) {
                    clip.toggle_play();
                }
                self.places.push((WidgetId::ClipPlay, ui.last()));
                if ui.enabled(is_any, |ui| ui.button("Step")) {
                    clip.step(1);
                }
                self.places.push((WidgetId::ClipStep, ui.last()));
            });
        });
        ui.space(GAP);
        if clip.wanted.is_some() {
            ui.unfold("Clip"); // or the field that gets the keyboard would not be there
        }
        ui.section("Clip", "", true, |ui| self.clip(ui, clip));

        let mut gone: Vec<&str> = Vec::new();
        for (n, name) in clip.content.frames.iter().enumerate() {
            if frame_picture(sprites, clip, n).is_none() && !gone.contains(&name.as_str()) {
                gone.push(name);
            }
        }
        if !gone.is_empty() {
            let from = clip.content.tileset.as_deref().unwrap_or_default();
            let why = format!(
                "Missing in {from}: {}. The game cannot play this clip until this is put \
                 right.",
                gone.join(", ")
            );
            ui.padded(|ui| ui.paragraph(&why, danger));
        }
        if let Some(why) = clip.error() {
            let why = format!("Not saved: {why}.");
            ui.padded(|ui| ui.paragraph(&why, danger));
        }
        ui.space(6.0);
        ui.padded(|ui| {
            ui.row(BAR, |ui| {
                ui.gap(GAP);
                if ui.primary("Save") {
                    self.asked = Some(ToolbarAction::Save);
                }
                self.places.push((WidgetId::ClipSave, ui.last()));
                if ui.button_as("Add to palette", Look::Quiet).clicked {
                    self.asked = Some(ToolbarAction::AddClipToPalette);
                }
                self.places.push((WidgetId::ClipAddToPalette, ui.last()));
            });
        });
        ui.space(6.0);
    }

    /// Before a field is placed: `label` is what the kit calls it.
    fn before(&mut self, ui: &mut Ui, clip: &mut ClipEditor, label: &str, field: ClipField) {
        let id = ui.id(label);
        if clip.wanted.take_if(|wanted| *wanted == field).is_some() {
            ui.give_keyboard(id);
        }
        if ui.has_keyboard(id) {
            self.typing = Some((id, Typed::Clip(self.n, field)));
        }
    }

    fn clip(&mut self, ui: &mut Ui, clip: &mut ClipEditor) {
        ui.line("name", |ui| {
            if clip.disk.is_some() {
                // No brackets: it is not typed any more (`ClipEditor::mark_saved`).
                return ui.label(&clip.content.name);
            }
            self.before(ui, clip, "clip", ClipField::Name);
            if let Some(new) = ui.text_field("clip", &clip.content.name, 17) {
                self.problem = clip.set_name(&new).err();
            }
            self.places.push((WidgetId::ClipField(ClipField::Name), ui.last()));
        });
        ui.line("speed", |ui| {
            let fps = clip.content.fps;
            if ui.enabled(fps > 1.0, |ui| ui.small(" - ")) {
                clip.set_fps((fps - 1.0).max(1.0));
            }
            self.places.push((WidgetId::ClipSlower, ui.last()));
            self.before(ui, clip, "fps", ClipField::Speed);
            let limits = (exact(MIN_FPS), exact(MAX_FPS));
            if let Some(new) = ui.number("fps", exact(fps), limits, 1.0, 3) {
                clip.set_fps(new as f32);
            }
            self.places.push((WidgetId::ClipField(ClipField::Speed), ui.last()));
            if ui.enabled(fps < MAX_FPS, |ui| ui.small(" + ")) {
                clip.set_fps(fps + 1.0);
            }
            self.places.push((WidgetId::ClipFaster, ui.last()));
        });
        ui.checkbox("Loop", &mut clip.content.looping);
        self.places.push((WidgetId::ClipLoop, ui.last()));
        ui.line("length", |ui| {
            let long = tidy((f64::from(clip.seconds()) * 100.0).round() / 100.0);
            let s = if long == "1" { "" } else { "s" };
            ui.label(&format!("{long} second{s}"));
        });
        ui.space(ROW - 22.0);
    }
}

/// The clip as it plays, as big as fits in whole pixels.
fn preview(ui: &mut Ui, clip: &ClipEditor, sprites: &SpriteAssets) {
    let place = ui.place(None, PREVIEW_HIGH);
    ui.fill(place, GRASS);
    let Some(n) = clip.preview_frame() else {
        let on_grass = ui.style.on_accent;
        return ui.text_middle(place, "No frames yet", on_grass);
    };
    let Some(picture) = frame_picture(sprites, clip, n) else {
        let field = ui.style.field;
        ui.fill(place, field);
        return missing_in(ui, place, &clip.content.frames[n]);
    };
    let (w, h) = (picture.src.w.max(1.0), picture.src.h.max(1.0));
    let most = (place.w - 2.0 * PREVIEW_SIDE, place.h - 2.0 * PREVIEW_SIDE);
    let k = (most.0 / w).min(most.1 / h);
    let k = if k >= 1.0 { k.floor() } else { k };
    let (w, h) = (w * k, h * k);
    let x = place.x + ((place.w - w) / 2.0).round();
    let y = place.y + ((place.h - h) / 2.0).round();
    ui.icon_at(Rect::new(x, y, w, h), Icon::Picture(picture));
}
