// play/overlay_draw.rs — drawing the world-space overlays scripts asked for
// this frame (`ctx.highlight_cell`, `highlight_cells`, `draw_world`).
//
// Step 9.6-3 (docs/bristlebit-master-plan.md §5.8.6). `PlayState::render`
// calls this once, at the point in its sorted draw list where `OVERLAY_Z`
// falls — after the Background and Main terrain, before the units — so a
// move range tints the ground a unit stands on without covering the unit.
// Its own file because play.rs sits near the 750-line limit.

use super::*;
use bristlebit_sim::scripting::WorldOverlay;

/// Every overlay in `overlays`, through `camera`. Cells off screen are left
/// to the renderer's own clipping — an overlay list is a few hundred cells
/// at most, so culling them first would cost more than it saves.
pub(super) fn draw_world_overlays(
    renderer: &mut crate::renderer::Renderer,
    camera: &Camera,
    behind: &mut Behind,
    overlays: &[WorldOverlay],
) {
    for o in overlays {
        match *o {
            WorldOverlay::Tint { x, y, color, alpha } => {
                renderer.fill_world_cell(camera, Vec2::new(x as f32, y as f32), color, alpha);
                behind.tint(x as i32, y as i32, color, alpha);
            }
            // A `Reset` background is none at all here, so a mark sits on
            // a highlight without blotting it out.
            WorldOverlay::Mark { x, y, ch, fg, bg: Color::Reset } => {
                renderer.draw_char_world_clear(camera, Vec2::new(x as f32, y as f32), ch, fg);
            }
            WorldOverlay::Mark { x, y, ch, fg, bg } => {
                let at = Vec2::new(x as f32, y as f32);
                renderer.draw_char_over(camera, behind, at, ch, (fg, bg));
            }
        }
    }
}
