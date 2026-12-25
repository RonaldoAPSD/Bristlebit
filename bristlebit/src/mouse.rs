// mouse.rs — Mouse input tracking, backend-agnostic.

use crate::input::INPUT_BUFFER_WINDOW;
use crate::press_buffer::{Kind, PressBuffer};
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

/// A backend-agnostic representation of a mouse button.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum MouseButton {
    Left,
    Right,
    Middle,
    Other(u16),
}

impl MouseButton {
    pub fn from_winit(button: winit::event::MouseButton) -> Self {
        match button {
            winit::event::MouseButton::Left => MouseButton::Left,
            winit::event::MouseButton::Right => MouseButton::Right,
            winit::event::MouseButton::Middle => MouseButton::Middle,
            winit::event::MouseButton::Other(id) => MouseButton::Other(id),
            _ => MouseButton::Other(999),
        }
    }
}

use crate::renderer::{ScreenMapping, CELL_H, CELL_W};

/// Tracks the mouse position and button state across frames.
///
/// Like the keys, what happens is handed over step by step (`press_buffer.rs`). The
/// place goes along: in the step that sees a press, the mouse is where it was pressed,
/// also if it has moved on since (R241). While no press waits, the place is always the
/// newest, so that what is drawn follows the mouse closely.
pub struct MouseState {
    /// Character cell column under the cursor.
    pub cell_x: usize,

    /// Character cell row under the cursor.
    pub cell_y: usize,

    /// Internal pixel X position.
    pub pixel_x: f32,

    /// Internal pixel Y position.
    pub pixel_y: f32,

    /// Where the system last said the cursor was, in the window's own pixels.
    physical: (f32, f32),

    /// True if the cursor is inside the window.
    pub in_bounds: bool,

    /// How far the wheel was turned for this step, in lines. Two turns are 2.0, so
    /// whoever uses it has to look at how much it is, and not only at the sign (R242).
    pub wheel_x: f32,
    pub wheel_y: f32,
    /// The same for what no step has seen yet.
    wheel_waiting: (f32, f32),

    buffer: PressBuffer<MouseButton>,
    /// Where the mouse went after a press that still waits, with the number of button
    /// events before it. `None`: out of the window.
    moves: VecDeque<(u64, Option<(f32, f32)>)>,
    /// From the window's pixels to the ones above.
    mapping: ScreenMapping,
}

impl MouseState {
    pub fn new() -> Self {
        MouseState {
            cell_x: 0,
            cell_y: 0,
            pixel_x: 0.0,
            pixel_y: 0.0,
            physical: (0.0, 0.0),
            in_bounds: false,
            wheel_x: 0.0,
            wheel_y: 0.0,
            wheel_waiting: (0.0, 0.0),
            buffer: PressBuffer::new(),
            moves: VecDeque::new(),
            mapping: ScreenMapping {
                origin_px: (0.0, 0.0),
                cell_px: (CELL_W as f32, CELL_H as f32),
            },
        }
    }

    /// Goes on to the next step. Call once per simulation step, before running
    /// game/script update code.
    pub fn consume_step(&mut self) {
        (self.wheel_x, self.wheel_y) = std::mem::take(&mut self.wheel_waiting);
        while self.moves.front().is_some_and(|(at, _)| *at <= self.buffer.taken()) {
            if let Some((_, place)) = self.moves.pop_front() {
                self.go_to(place);
            }
        }
        self.buffer.consume_step(false, self.moves.front().map(|(at, _)| *at));
    }

    /// Age out buffered presses no simulation step claimed in time.
    /// Call once per frame (real delta time) after the frame's simulation
    /// steps have had their chance to consume them.
    pub fn decay(&mut self, dt: f32) {
        self.buffer.decay(dt);
    }

    /// Update mouse position from a raw physical cursor position (7B-2,
    /// docs/bristlebit-master-plan.md §5.2, R21) — `mapping` converts to the
    /// letterbox-origin-relative, scale-descaled logical pixel position
    /// `pixel_x`/`pixel_y` store (was pre-descaled by the caller via the
    /// old single-axis `scale_factor()` before this ever saw it, which is
    /// exactly what missed the letterbox origin and the vertical axis).
    pub fn handle_move(&mut self, physical_x: f32, physical_y: f32, mapping: ScreenMapping) {
        self.mapping = mapping;
        self.move_to(Some((physical_x, physical_y)));
    }

    /// The mouse left the window.
    pub fn handle_out(&mut self) {
        self.move_to(None);
    }

    fn move_to(&mut self, place: Option<(f32, f32)>) {
        let at = self.buffer.arrived();
        match self.moves.back_mut() {
            Some(last) if last.0 == at => last.1 = place,
            None if !self.buffer.is_waiting() => self.go_to(place),
            _ => self.moves.push_back((at, place)),
        }
    }

    fn go_to(&mut self, place: Option<(f32, f32)>) {
        self.in_bounds = place.is_some();
        if let Some(physical) = place {
            self.physical = physical;
            self.remap(self.mapping);
        }
    }

    /// The picture in the window has moved or changed size under a cursor that
    /// has not: a game started, or the window was resized. Without this, a
    /// click before the next movement would land somewhere else.
    pub fn remap(&mut self, mapping: ScreenMapping) {
        self.mapping = mapping;
        let (px, py) = mapping.physical_to_logical(self.physical);
        self.pixel_x = px;
        self.pixel_y = py;
        self.cell_x = (px / CELL_W as f32) as usize;
        self.cell_y = (py / CELL_H as f32) as usize;
    }

    pub fn handle_pressed(&mut self, button: MouseButton) {
        self.buffer.handle_pressed(button, Kind::Plain, INPUT_BUFFER_WINDOW);
    }

    pub fn handle_released(&mut self, button: MouseButton) {
        self.buffer.handle_released(button);
    }

    pub fn handle_scroll(&mut self, dx: f32, dy: f32) {
        self.wheel_waiting.0 += dx;
        self.wheel_waiting.1 += dy;
    }

    // ── Button query methods ─────────────────────────────────────────────────

    /// Whether a button is held, or anything waits for a step.
    pub fn any_held(&self) -> bool {
        self.buffer.any_held() || !self.moves.is_empty() || self.wheel_waiting != (0.0, 0.0)
    }
    pub fn is_held(&self, button: MouseButton) -> bool {
        self.buffer.is_held(button)
    }
    pub fn just_pressed(&self, button: MouseButton) -> bool {
        self.buffer.just_pressed(button)
    }
    /// True in the one step after the button came up. The end of a drag is better
    /// noticed by asking whether the button is still held: that is also right for
    /// someone who did not look in this step (R195).
    pub fn just_released(&self, button: MouseButton) -> bool {
        self.buffer.just_released(button)
    }

    // Shorthands for common buttons to avoid breaking too much code
    pub fn left_held(&self) -> bool {
        self.is_held(MouseButton::Left)
    }
    pub fn right_held(&self) -> bool {
        self.is_held(MouseButton::Right)
    }
    pub fn middle_held(&self) -> bool {
        self.is_held(MouseButton::Middle)
    }

    pub fn left_just_pressed(&self) -> bool {
        self.just_pressed(MouseButton::Left)
    }
    pub fn right_just_pressed(&self) -> bool {
        self.just_pressed(MouseButton::Right)
    }
    pub fn middle_just_pressed(&self) -> bool {
        self.just_pressed(MouseButton::Middle)
    }

    pub fn left_just_released(&self) -> bool {
        self.just_released(MouseButton::Left)
    }
    pub fn right_just_released(&self) -> bool {
        self.just_released(MouseButton::Right)
    }
    pub fn middle_just_released(&self) -> bool {
        self.just_released(MouseButton::Middle)
    }

    /// The sim-safe half of this state — see `MouseSnapshot`'s own doc
    /// comment (command.rs, Step 5i) for why scripting reads this instead
    /// of `&MouseState` directly. No middle-button field: nothing in the
    /// scripting API exposes one today (`mouse_left_held`/`mouse_right_held`
    /// only), so there's nothing to carry.
    pub fn snapshot(&self) -> bristlebit_sim::command::MouseSnapshot {
        bristlebit_sim::command::MouseSnapshot {
            cell: (self.cell_x as f32, self.cell_y as f32),
            world: (0.0, 0.0), // `PlayState` knows, not the mouse.
            held: (self.left_held(), self.right_held()),
            pressed: (self.left_just_pressed(), self.right_just_pressed()),
        }
    }
}
