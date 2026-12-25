// renderer/overlay.rs — a see-through fill over one world cell.
//
// Step 9.6-3 (docs/bristlebit-master-plan.md §5.8.6): what a tactics game's
// move and attack ranges are drawn with (`ctx.highlight_cell`). The
// pipeline already blends by alpha (`BlendState::ALPHA_BLENDING`) and the
// sprite path multiplies the texture by the instance colour, so a white
// texel tinted with an alpha below 1 is a translucent quad — it only needed
// a way to set that alpha. Its own file because `renderer/mod.rs` sits at
// the 750-line limit; a child module still reaches `Renderer`'s fields.

use super::color::Color;
use super::{screen_cell_to_pixel, uv_rect_for, Font, Renderer, TextRun, Texture};
use bristlebit_sim::math::{Rect, Vec2};

impl Renderer {
    /// `fill_rect_px` with `alpha` from 0 to 1 (kit/overlay.rs).
    pub fn fill_rect_faint_px(&mut self, rect: Rect, color: Color, alpha: f32) {
        self.fill_rect_px(rect, color);
        self.backend.set_last_alpha(alpha);
    }

    /// A text run turned a quarter to the right: what would go right goes
    /// down, and what would go down goes left.
    ///
    /// The shader turns a quad measured in cells, which are 8 by 16 pixels. So
    /// its two sides are swapped here in cells as well, or a turned letter
    /// would come out half as wide and twice as high.
    pub fn draw_text_turned(&mut self, font: &mut dyn Font, run: &TextRun) {
        // Puts the letters into the texture and uploads it.
        let hidden =
            TextRun { text: run.text, color: run.color, origin: Vec2::new(-1e4, -1e4), ..*run };
        self.draw_text_run(font, &hidden);
        let id = font.texture_id().0;
        let (tw, th) = font.texture_size();
        let atlas = Texture { id, width: tw, height: th, pixels: Vec::new() };
        let (cw, ch) = (super::CELL_W as f32, super::CELL_H as f32);
        let mut pen = 0.0;
        for letter in run.text.chars() {
            let Some(g) = font.glyph(letter, run.raster_px) else { continue };
            let k = run.texel_scale;
            let (w, h) = (g.size.x * k, g.size.y * k);
            if w > 0.0 && h > 0.0 {
                let along = pen + g.offset.x * k + w / 2.0;
                let down = g.offset.y * k + h / 2.0;
                // The left top corner of the turned letter, on a whole pixel.
                let x = (run.origin.x - down - h / 2.0).round() + h / 2.0;
                let y = (run.origin.y + along - w / 2.0).round() + w / 2.0;
                let size = [w / ch, h / cw];
                let uv = uv_rect_for(tw, th, g.atlas_rect);
                let (px, py) = (x - size[0] * cw / 2.0, y - size[1] * ch / 2.0);
                let quarter = std::f32::consts::FRAC_PI_2;
                self.backend.draw_texture(px, py, &atlas, size, quarter, run.color, Some(uv));
            }
            pen += g.advance * k;
        }
    }

    /// Fill world cell `world_pos` with `color` at `alpha` (0 to 1) — the
    /// cell exactly, at the camera's current zoom and world-cell size.
    pub fn fill_world_cell(
        &mut self,
        camera: &crate::camera::Camera,
        world_pos: Vec2,
        color: Color,
        alpha: f32,
    ) {
        let white = self.white_texture.clone();
        self.backend.upload_texture(&self.gpu.device, &self.gpu.queue, &white);
        let (px, py) = screen_cell_to_pixel(camera.world_to_screen(world_pos));
        let s = camera.cells_per_unit();
        self.backend.draw_texture(px as f32, py as f32, &white, [s.x, s.y], 0.0, color, None);
        self.backend.set_last_alpha(alpha);
    }

    /// `draw_char_world` with no background at all — what an overlay mark
    /// with a `Reset` background means. (`Reset` elsewhere draws the
    /// default background colour, opaque, as glyph cells always have.)
    pub fn draw_char_world_clear(
        &mut self,
        camera: &crate::camera::Camera,
        world_pos: Vec2,
        ch: char,
        fg: Color,
    ) {
        self.draw_char_world(camera, world_pos, ch, fg, Color::Reset);
        self.clear_last_bg();
    }

    pub(super) fn clear_last_bg(&mut self) {
        self.backend.clear_last_bg();
    }
}
