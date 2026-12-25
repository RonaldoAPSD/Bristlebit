// play/camera_ctl.rs — the camera that is drawn, and the size of the view.
//
// Where the game's camera is, what it follows and where it may go are the
// simulation's business (`simulation/camera.rs` in `bristlebit-sim`), because
// scripts can read it. This one goes after the same goal by the same rule, and
// differs in two ways. A turn-based game moves it once per drawn frame, so that
// a glide is smooth on a fast screen. And it goes where this player's own
// `on_input` looks. Nothing in the rules ever reads it back.

use bristlebit_sim::math::Vec2;
use bristlebit_sim::simulation::camera::glide;

use super::PlayState;
use crate::mouse::MouseState;
use crate::project::{view_in_cells, PlaySettings};
use crate::renderer::{CELL_H, CELL_W};

impl PlayState {
    /// Moves the drawn camera on by `dt` seconds, and takes over the zoom.
    pub(super) fn follow_camera(&mut self, dt: f32) {
        let settings = self.sim.screen_camera();
        let goal = self.sim.camera_goal(&settings);
        self.camera.position = if self.camera_placed {
            glide(Some(self.camera.position), goal, settings.speed, dt)
        } else {
            self.first_camera_place()
        };
        self.camera.zoom = settings.zoom;
    }

    /// Where the camera starts: where the game's is, which after loading a
    /// save is not always at its goal.
    pub(super) fn first_camera_place(&self) -> Vec2 {
        let settings = self.sim.screen_camera();
        let of_the_game =
            self.sim.state.camera_position.filter(|_| settings == self.sim.state.camera);
        of_the_game.unwrap_or_else(|| glide(None, self.sim.camera_goal(&settings), 0.0, 0.0))
    }

    /// The point in the world under the mouse, as the player sees it. From the
    /// pixel and not the text cell: the view and the camera can both begin in
    /// the middle of a cell.
    pub(super) fn mouse_in_world(&self, mouse: &MouseState) -> (f32, f32) {
        let on_screen = Vec2::new(mouse.pixel_x / CELL_W as f32, mouse.pixel_y / CELL_H as f32);
        let at = self.camera.screen_to_world(on_screen);
        (at.x, at.y)
    }

    /// The project's view size in pixels (step 1-8): how much of the world a
    /// player sees, in any window.
    pub fn set_view(&mut self, pixels: (u32, u32)) {
        self.view.size = pixels;
        let cells = view_in_cells(pixels);
        self.sim.set_view_size(cells);
        (self.camera.viewport_width, self.camera.viewport_height) = cells;
    }

    /// Step 9-5 (docs/bristlebit-master-plan.md §5.8): the project's world
    /// cell. The camera stretches the world by it, and the simulation needs it
    /// to know how much of the world is in view.
    pub fn set_world_cell(&mut self, settings: &PlaySettings) {
        let (kx, ky) = settings.cell_scale();
        self.camera.cell_scale = Vec2::new(kx, ky);
        self.sim.set_world_cell_scale((kx, ky));
    }
}
