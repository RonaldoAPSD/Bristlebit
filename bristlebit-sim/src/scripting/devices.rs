// scripting/devices.rs — reading the keyboard, the mouse and gamepads.
//
// Everyone's keys are in here, not only this computer's: they come with each
// player's orders (`orders.rs`), so that a script gets the same answer on every
// computer in a match (R182). Which of them a script sees depends on whose
// object it runs on:
//
//   - an object a player controls sees that player's own keys, mouse and pads;
//   - any other object, and every scene, sees what anybody presses.
//
// With everyone at one computer that comes to the same thing.
//
// `on_turn` and `on_collide` see nothing pressed: a turn is decided by the
// command given for it.

use crate::components::Controller;
use crate::orders::Devices;

use super::api::ScriptCtx;

impl ScriptCtx {
    /// The first answer from the devices this object may see.
    fn ask<T>(&self, question: impl Fn(&Devices) -> Option<T>) -> Option<T> {
        let state = self.inner.borrow();
        let mine = match state.actor_controllers.get(&self.entity_id) {
            Some(Controller::Player(n)) => Some(*n),
            _ => None,
        };
        let visible = |d: &&Devices| mine.is_none_or(|n| d.players.contains(&n));
        state.devices.iter().filter(visible).find_map(question)
    }
    fn is_true(&self, question: impl Fn(&Devices) -> bool) -> bool {
        self.ask(|d| question(d).then_some(())).is_some()
    }

    pub fn is_held(&mut self, key: String) -> bool {
        self.is_true(|d| d.keys.is_held(&key))
    }
    pub fn just_pressed(&mut self, key: String) -> bool {
        self.is_true(|d| d.keys.just_pressed(&key))
    }

    /// The mouse in cells of the view.
    pub fn get_mouse_x(&mut self) -> f64 {
        self.ask(|d| Some(d.mouse.cell.0)).unwrap_or(0.0) as f64
    }
    pub fn get_mouse_y(&mut self) -> f64 {
        self.ask(|d| Some(d.mouse.cell.1)).unwrap_or(0.0) as f64
    }
    /// The mouse on the map, which depends on where the camera is.
    pub fn get_mouse_world_x(&mut self) -> f64 {
        self.ask(|d| Some(d.mouse.world.0)).unwrap_or(0.0) as f64
    }
    pub fn get_mouse_world_y(&mut self) -> f64 {
        self.ask(|d| Some(d.mouse.world.1)).unwrap_or(0.0) as f64
    }

    pub fn mouse_left_pressed(&mut self) -> bool {
        self.is_true(|d| d.mouse.pressed.0)
    }
    pub fn mouse_right_pressed(&mut self) -> bool {
        self.is_true(|d| d.mouse.pressed.1)
    }
    pub fn mouse_left_held(&mut self) -> bool {
        self.is_true(|d| d.mouse.held.0)
    }
    pub fn mouse_right_held(&mut self) -> bool {
        self.is_true(|d| d.mouse.held.1)
    }

    pub fn gp_is_held(&mut self, gp_id: i64, btn: String) -> bool {
        let button = (gp_id as usize, btn);
        self.is_true(|d| d.gamepad.held.contains(&button))
    }
    pub fn gp_just_pressed(&mut self, gp_id: i64, btn: String) -> bool {
        let button = (gp_id as usize, btn);
        self.is_true(|d| d.gamepad.pressed.contains(&button))
    }
    /// A stick or trigger. The first one that is not at rest counts.
    pub fn gp_axis(&mut self, gp_id: i64, axis: String) -> f64 {
        let axis = (gp_id as usize, axis);
        self.ask(|d| d.gamepad.axes.get(&axis).copied().filter(|v| *v != 0.0)).unwrap_or(0.0) as f64
    }
}
