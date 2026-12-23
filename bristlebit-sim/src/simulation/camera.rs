// simulation/camera.rs — where the game's camera is, and how big a view it has.
//
// Scripts can read the camera, so where it is can change what happens in a
// game. It used to be worked out by the window, at the speed of the screen,
// from the size of the window. Two computers could then read two different
// numbers. Since step 1-8 it is moved here, once a tick, over a view that has
// the size the project says.
//
// There are two cameras, and they are usually in the same place:
//
//   - The GAME's camera, in `SimState`. Every computer in a match has the same
//     one, a save keeps it, and it is the one scripts read.
//   - The camera that is DRAWN, in `PlayState`. It may be a fraction further
//     along, on a screen faster than 60 frames a second. And while a player's
//     `on_input` makes camera calls, it goes where that player looks, which is
//     nobody else's business (`screen_camera`).

use crate::math::{Rect, Vec2};
use crate::scripting::{CameraSettings, CameraTarget};

use super::{Simulation, SIM_DT};

/// The view a game has until it is told otherwise, in text cells of 8 by 16
/// pixels: 640 by 384 pixels.
pub const DEFAULT_VIEW: (f32, f32) = (80.0, 24.0);

/// Where the camera's centre may sit so a view of half-size
/// `(half_w, half_h)` stays inside `bounds`. When the bounds are smaller
/// than the view on an axis, the view's top/left edge sits on the bounds'
/// top/left edge: a level smaller than the view is anchored, not centred.
fn clamp_center(target: Vec2, half: Vec2, bounds: Rect) -> Vec2 {
    let min_x = bounds.x + half.x;
    let max_x = (bounds.x + bounds.w - half.x).max(min_x);
    let min_y = bounds.y + half.y;
    let max_y = (bounds.y + bounds.h - half.y).max(min_y);
    Vec2::new(target.x.clamp(min_x, max_x), target.y.clamp(min_y, max_y))
}

/// How much of the way to its target a camera of this `speed` goes in `dt`
/// seconds, from 0 to 1.
///
/// This is `1 - exp(-speed * dt)`, so many short frames come to the same as a
/// few long ones. `exp` itself may differ in its last digit from one computer
/// to the next, so it is worked out with multiplication, which never does:
/// `exp(-x)` is `(1 - x/64)` to the power 64, near enough.
fn follow_fraction(speed: f32, dt: f32) -> f32 {
    let x = speed * dt;
    if speed <= 0.0 || x >= 64.0 {
        return 1.0;
    }
    let mut left = 1.0 - x / 64.0;
    for _ in 0..6 {
        left *= left; // to the power 2, 4, 8, 16, 32, 64
    }
    1.0 - left
}

/// The next place on the way from `from` to `to`. `None` is a camera that has
/// not been put anywhere yet, which starts at its target.
pub fn glide(from: Option<Vec2>, to: Vec2, speed: f32, dt: f32) -> Vec2 {
    match from {
        // An object can be moved to not-a-number by a broken script. Looking
        // there would lose the camera for good, so it stays where it is.
        Some(at) if !(to.x.is_finite() && to.y.is_finite()) => at,
        Some(at) => at + (to - at) * follow_fraction(speed, dt),
        None if !(to.x.is_finite() && to.y.is_finite()) => Vec2::ZERO,
        None => to,
    }
}

impl Simulation {
    /// How much a player sees, in text cells of 8 by 16 pixels: the project's
    /// view size (`PlaySettings::view_cells`). It need not be a whole number:
    /// 360 pixels are 22.5 rows. It is a setting like `set_turn_model`, and
    /// has nothing to do with the window. Nonsense is ignored.
    pub fn set_view_size(&mut self, cells: (f32, f32)) {
        let ok = |v: f32| v.is_finite() && v >= 1.0;
        if ok(cells.0) && ok(cells.1) {
            self.view = cells;
        }
    }

    /// The whole text cells in the view: `get_viewport_width` and `_height`.
    pub(super) fn view_cells(&self) -> (usize, usize) {
        (self.view.0 as usize, self.view.1 as usize)
    }

    /// Half of what the view shows, in world units.
    fn half_view(&self, zoom: f32) -> Vec2 {
        let (kx, ky) = self.world_cell_scale;
        Vec2::new(self.view.0 / 2.0 / (zoom * kx), self.view.1 / 2.0 / (zoom * ky))
    }

    /// Where a camera with these settings wants its centre to be.
    pub fn camera_goal(&self, settings: &CameraSettings) -> Vec2 {
        let world = &self.state.world;
        let of = |id| world.transforms.contains_key(&id).then(|| world.get_global_position(id));
        let follow = || self.state.camera_entity.and_then(of).unwrap_or(Vec2::ZERO);
        let target = match settings.target {
            CameraTarget::Default => follow(),
            CameraTarget::Entity(id) => of(id).unwrap_or_else(follow),
            CameraTarget::Point(p) => p,
        };
        let level = &self.level;
        let bounds = settings
            .bounds
            .unwrap_or_else(|| Rect::new(0.0, 0.0, level.width as f32, level.height as f32));
        clamp_center(target, self.half_view(settings.zoom), bounds)
    }

    /// The top-left corner of the game's view: `get_camera_x` and `_y`. Before
    /// the first tick it is where the camera is about to start.
    pub(super) fn camera_top_left(&self) -> Vec2 {
        let settings = &self.state.camera;
        let centre = self.state.camera_position.unwrap_or_else(|| self.camera_goal(settings));
        centre - self.half_view(settings.zoom)
    }

    /// Moves the game's camera on by one tick. Near the end of a tick, when
    /// everything it could follow is where it is going to be. Also while the
    /// game is paused, because scenes move the camera too.
    pub(super) fn move_camera(&mut self) {
        let settings = self.state.camera;
        let goal = self.camera_goal(&settings);
        self.state.camera_position =
            Some(glide(self.state.camera_position, goal, settings.speed, SIM_DT));
    }

    /// The camera this screen should show: the game's, with whatever the
    /// player's `on_input` is asking for on top. Never read by the rules.
    pub fn screen_camera(&self) -> CameraSettings {
        let mut settings = self.state.camera;
        self.screen_camera.apply_to(&mut settings);
        settings
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::level::LevelData;

    fn clamp(x: f32, y: f32, half: (f32, f32), bounds: Rect) -> Vec2 {
        clamp_center(Vec2::new(x, y), Vec2::new(half.0, half.1), bounds)
    }

    #[test]
    fn a_target_inside_the_bounds_is_left_alone() {
        let b = Rect::new(0.0, 0.0, 100.0, 50.0);
        assert_eq!(clamp(50.0, 25.0, (10.0, 5.0), b), Vec2::new(50.0, 25.0));
    }

    #[test]
    fn the_view_never_crosses_the_bounds_edges() {
        let b = Rect::new(10.0, 10.0, 40.0, 30.0);
        assert_eq!(clamp(0.0, 0.0, (5.0, 5.0), b), Vec2::new(15.0, 15.0));
        assert_eq!(clamp(99.0, 99.0, (5.0, 5.0), b), Vec2::new(45.0, 35.0));
    }

    #[test]
    fn bounds_smaller_than_the_view_anchor_its_top_left_edge() {
        // A 20x10 level in an 80x24 view.
        let b = Rect::new(0.0, 0.0, 20.0, 10.0);
        assert_eq!(clamp(10.0, 5.0, (40.0, 12.0), b), Vec2::new(40.0, 12.0));
    }

    #[test]
    fn zooming_in_lets_the_camera_reach_closer_to_the_edges() {
        let b = Rect::new(0.0, 0.0, 100.0, 100.0);
        // zoom 1: an 80-cell view's centre can't go below x = 40.
        assert_eq!(clamp(0.0, 50.0, (40.0, 12.0), b).x, 40.0);
        // zoom 2: half the world span, so x = 20.
        assert_eq!(clamp(0.0, 50.0, (20.0, 6.0), b).x, 20.0);
    }

    #[test]
    fn speed_zero_jumps_and_any_speed_moves_part_way() {
        assert_eq!(follow_fraction(0.0, SIM_DT), 1.0);
        assert_eq!(follow_fraction(1e9, SIM_DT), 1.0);
        let t = follow_fraction(5.0, SIM_DT);
        assert!((t - (1.0 - (-5.0f32 / 60.0).exp())).abs() < 1e-4, "{t}");
    }

    #[test]
    fn a_camera_goes_equally_far_in_a_second_at_any_frame_rate() {
        let after_a_second = |frames: usize| {
            (0..frames).fold(Vec2::ZERO, |at, _| {
                glide(Some(at), Vec2::new(100.0, 0.0), 2.0, 1.0 / frames as f32)
            })
        };
        let (slow, fast) = (after_a_second(30), after_a_second(144));
        assert!((slow.x - fast.x).abs() < 0.05, "{slow:?} {fast:?}");
    }

    #[test]
    fn a_camera_never_goes_to_a_place_that_is_not_a_number() {
        let nowhere = Vec2::new(f32::NAN, 3.0);
        let here = Vec2::new(4.0, 5.0);
        assert_eq!(glide(Some(here), nowhere, 5.0, SIM_DT), here);
        assert_eq!(glide(None, nowhere, 5.0, SIM_DT), Vec2::ZERO);
    }

    /// 640x360 pixels are 22 and a half text rows. Scripts count the whole
    /// ones, and the camera uses all of them.
    #[test]
    fn a_view_may_end_in_half_a_row() {
        let mut sim = Simulation::new(LevelData::empty(200, 100));
        sim.set_view_size((80.0, 22.5));
        sim.set_view_size((f32::NAN, 10.0)); // ignored
        sim.set_view_size((80.0, 0.0)); // ignored
        assert_eq!(sim.view_cells(), (80, 22));
        assert_eq!(sim.half_view(1.0), Vec2::new(40.0, 11.25));
        sim.set_world_cell_scale((2.0, 1.0));
        assert_eq!(sim.half_view(2.0), Vec2::new(10.0, 5.625));
    }
}
