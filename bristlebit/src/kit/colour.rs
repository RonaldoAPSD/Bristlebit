// kit/colour.rs — picking a colour, and picking a character.

use crate::renderer::Color;
use bristlebit_sim::math::Rect;

use super::input::KitKey;
use super::style::{LINE, ROW};
use super::ui::{Response, Ui};

/// A colour as hue (0 to 360), strength and brightness (0 to 1). Kept by the
/// caller while picking: black has no hue, so it cannot be worked out again
/// from the colour itself.
pub type Hsv = (f32, f32, f32);

impl Ui<'_, '_> {
    /// A small square of colour in a line of a form.
    pub fn swatch(&mut self, name: &str, color: Color) -> Response {
        let all = self.place(Some(18.0), ROW);
        let rect = Rect::new(all.x, all.y + 3.0, 18.0, 18.0);
        let id = self.id(name);
        let r = self.press(id, rect);
        self.colour_in(rect, color);
        if r.hover || r.focused {
            let s = self.style;
            let edge = Rect::new(rect.x - LINE, rect.y - LINE, 22.0, 22.0);
            self.outline(edge, if r.focused && self.state.ring { s.text } else { s.accent });
        }
        r
    }

    /// `Reset` means no colour. It shows as a box with a line through it.
    fn colour_in(&mut self, rect: Rect, color: Color) {
        let s = self.style;
        if color != Color::Reset {
            self.fill(rect, color);
            // One as dark as the panel could not be seen.
            let rgb = color.to_rgb(0);
            if [rgb >> 16, rgb >> 8, rgb].iter().all(|c| c & 0xff < 48) {
                self.fill_edge(rect, s.back);
            }
            return;
        }
        self.fill_edge(rect, s.dim);
        let steps = 6;
        let d = rect.w / steps as f32;
        for n in 0..steps {
            let at = d * n as f32;
            self.fill(Rect::new(rect.x + at, rect.y + rect.h - at - d, d, d), s.dim);
        }
    }
    fn fill_edge(&mut self, r: Rect, color: Color) {
        for side in [
            Rect::new(r.x, r.y, r.w, 1.0),
            Rect::new(r.x, r.y + r.h - 1.0, r.w, 1.0),
            Rect::new(r.x, r.y, 1.0, r.h),
            Rect::new(r.x + r.w - 1.0, r.y, 1.0, r.h),
        ] {
            self.fill(side, color);
        }
    }

    /// A line of colours to choose from. Returns the one that was chosen.
    pub fn swatches(&mut self, name: &str, colors: &[Color], now: Color) -> Option<Color> {
        const SIZE: f32 = 34.0;
        let mut picked = None;
        self.row(SIZE + 2.0 * LINE, |ui| {
            ui.gap(6.0);
            ui.named(name, |ui| {
                for (n, &color) in colors.iter().enumerate() {
                    if ui.rest().w < SIZE {
                        break;
                    }
                    let all = ui.place(Some(SIZE), SIZE);
                    let rect = Rect::new(all.x, all.y + LINE, SIZE, SIZE);
                    let id = ui.id((n as u32).to_le_bytes());
                    let r = ui.press(id, rect);
                    ui.colour_in(rect, color);
                    let edge = Rect::new(rect.x - LINE, rect.y - LINE, SIZE + 4.0, SIZE + 4.0);
                    let s = ui.style;
                    if r.focused && ui.state.ring {
                        ui.outline(edge, s.text);
                    } else if color == now {
                        ui.outline(edge, s.accent);
                    }
                    if r.clicked {
                        picked = Some(color);
                    }
                }
            });
        });
        picked
    }

    /// A field of every strength and brightness, and a bar of hues. Drag in
    /// either, or use the arrows. Returns whether it changed.
    pub fn colour_picker(&mut self, name: &str, hsv: &mut Hsv) -> bool {
        const FIELD: (f32, f32) = (300.0, 130.0);
        const HUES: f32 = 26.0;
        let before = *hsv;
        let all = self.place(Some(FIELD.0 + 14.0 + HUES), FIELD.1);
        let field = Rect::new(all.x, all.y, FIELD.0, FIELD.1);
        let hues = Rect::new(all.x + FIELD.0 + 14.0, all.y, HUES, FIELD.1);
        let id = self.id(name);

        let part = |v: f32, from: f32, size: f32| ((v - from) / size).clamp(0.0, 1.0);
        let r = self.touch(id.with("field"), field, true);
        if let (true, Some((x, y))) = (r.held, self.mouse_anywhere()) {
            hsv.1 = part(x, field.x, field.w);
            hsv.2 = 1.0 - part(y, field.y, field.h);
        }
        if r.focused {
            for (key, s, v) in [
                (KitKey::Left, -0.02, 0.0),
                (KitKey::Right, 0.02, 0.0),
                (KitKey::Up, 0.0, 0.02),
                (KitKey::Down, 0.0, -0.02),
            ] {
                if self.state.input.take_key(key) {
                    hsv.1 = (hsv.1 + s).clamp(0.0, 1.0);
                    hsv.2 = (hsv.2 + v).clamp(0.0, 1.0);
                }
            }
        }
        let b = self.touch(id.with("hues"), hues, true);
        if let (true, Some((_, y))) = (b.held, self.mouse_anywhere()) {
            hsv.0 = part(y, hues.y, hues.h) * 359.0;
        }
        if b.focused {
            for (key, by) in [(KitKey::Up, -5.0), (KitKey::Down, 5.0)] {
                if self.state.input.take_key(key) {
                    hsv.0 = (hsv.0 + by).rem_euclid(360.0);
                }
            }
        }

        const STEP: f32 = 10.0;
        let (columns, rows) = ((FIELD.0 / STEP) as usize, (FIELD.1 / STEP * 2.0) as usize);
        for y in 0..rows {
            for x in 0..columns {
                let color = Color::from_hsv(
                    hsv.0,
                    (x as f32 + 0.5) / columns as f32,
                    1.0 - (y as f32 + 0.5) / rows as f32,
                );
                let at = Rect::new(
                    field.x + STEP * x as f32,
                    field.y + STEP / 2.0 * y as f32,
                    STEP,
                    STEP / 2.0,
                );
                self.fill(at, color);
            }
        }
        for n in 0..65 {
            let color = Color::from_hsv(n as f32 / 65.0 * 360.0, 1.0, 1.0);
            self.fill(Rect::new(hues.x, hues.y + 2.0 * n as f32, HUES, 2.0), color);
        }
        let (x, y) = (field.x + hsv.1 * field.w, field.y + (1.0 - hsv.2) * field.h);
        self.outline(Rect::new(x - 7.0, y - 7.0, 14.0, 14.0), Color::White);
        let y = hues.y + hsv.0 / 360.0 * hues.h;
        self.outline(Rect::new(hues.x - 2.0, y - 4.0, HUES + 4.0, 8.0), Color::White);
        if r.focused {
            self.ring(field);
        } else if b.focused {
            self.ring(hues);
        }
        *hsv != before
    }

    /// Characters to choose from, as many side by side as fit.
    pub fn letters_to_pick(&mut self, name: &str, letters: &[char], now: char) -> Option<char> {
        const SIZE: f32 = 30.0;
        const STEP: f32 = 33.0;
        let across = ((self.rest().w + 3.0) / STEP).max(1.0) as usize;
        let mut picked = None;
        self.named(name, |ui| {
            for line in letters.chunks(across) {
                ui.row(STEP, |ui| {
                    ui.gap(STEP - SIZE);
                    for &ch in line {
                        let rect = ui.place(Some(SIZE), SIZE);
                        let id = ui.id((ch as u32).to_le_bytes());
                        let r = ui.press(id, rect);
                        let s = ui.style;
                        let on = ch == now;
                        let back = [s.field, s.back, s.accent][if on { 2 } else { r.hover.into() }];
                        ui.fill(rect, back);
                        ui.text_middle(
                            rect,
                            &ch.to_string(),
                            if on { s.on_accent } else { s.text },
                        );
                        if r.focused {
                            ui.ring_inside(rect);
                        }
                        if r.clicked {
                            picked = Some(ch);
                        }
                    }
                });
            }
        });
        picked
    }
}
