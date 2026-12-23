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
use super::{screen_cell_to_pixel, Renderer};
use bristlebit_sim::math::Vec2;

impl Renderer {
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
        self.backend.upload_texture(&self.device, &self.queue, &white);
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
        self.backend.clear_last_bg();
    }
}
