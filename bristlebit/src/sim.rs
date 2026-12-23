// sim.rs — how many ticks a drawn frame runs, and running them.
//
// A tick is one sixtieth of a second of the program: of the game, in play mode
// (`Simulation::tick` has its order), or of the editor's own controls. Screens
// draw 30, 60, 144 or any other number of frames a second, and a frame that
// had a lot to do takes longer than most. `StepClock` turns those uneven
// frames into the right number of ticks, so that a 5-second timer takes 5
// seconds on every one of them (R125).
//
// These are free functions and not methods on `Engine`, because `Engine` needs
// a real window. Tests drive the same code without one: `tests/one_clock.rs`
// at several frame rates, and the editor's harness one tick at a time.

use crate::audio::AudioEngine;
use crate::engine::{GameState, UpdateContext};
use crate::gamepad::GamepadState;
use crate::input::InputManager;
use crate::mouse::MouseState;
use bristlebit_sim::simulation::SIM_DT;

/// The most ticks one frame may run. After a long hitch, such as a file
/// loading or the window being dragged, the rest of the lost time is dropped:
/// better a short pause than a rush of ticks that makes the next frame late
/// as well.
const MAX_STEPS_PER_FRAME: u32 = 8;

/// The keyboard, mouse, gamepads and sound, which every tick needs together.
pub struct Devices<'a> {
    pub input: &'a mut InputManager,
    pub mouse: &'a mut MouseState,
    pub gamepad: &'a mut GamepadState,
    pub audio: &'a mut AudioEngine,
}

/// Real time that has gone by and has not been turned into ticks yet.
///
/// Always less than one tick between frames. At 144 frames a second, most
/// frames run no tick at all; at 30, every frame runs two.
pub struct StepClock {
    /// In seconds. `f64`, so that adding up thousands of tiny frame times does
    /// not slowly lose some of them.
    waiting: f64,
}

impl StepClock {
    pub fn new() -> Self {
        StepClock { waiting: SIM_DT as f64 }
    }

    /// For a state, or a level, that has just begun. One tick is ready at once,
    /// because until the first one has run there is no HUD to draw.
    pub fn restart(&mut self) {
        *self = Self::new();
    }

    fn add(&mut self, frame_dt: f32) {
        self.waiting += frame_dt as f64;
    }

    /// Takes one tick's worth of time, if there is that much.
    fn take_step(&mut self) -> bool {
        let ready = self.waiting >= SIM_DT as f64;
        if ready {
            self.waiting -= SIM_DT as f64;
        }
        ready
    }
}

impl Default for StepClock {
    fn default() -> Self {
        Self::new()
    }
}

/// One drawn frame of `state`, except for the drawing: first whatever moves at
/// the screen's own speed, then as many ticks as `frame_dt` seconds are worth.
/// Returns whether the program should close.
pub fn run_frame(
    state: &mut dyn GameState,
    devices: &mut Devices<'_>,
    clock: &mut StepClock,
    frame_dt: f32,
    viewport: (usize, usize),
) -> bool {
    // Loading a level can take longer than a frame. That time is dropped, as it
    // is for a state that was just put on top: otherwise the new level would
    // begin with a rush of ticks, and forget keys pressed meanwhile.
    let restarted = state.take_restart();
    let frame_dt = if restarted { 0.0 } else { frame_dt };
    if restarted {
        clock.restart();
    }
    state.advance_frame(frame_dt, viewport.0, viewport.1);
    clock.add(frame_dt);
    let mut steps = 0;
    // A state on its way out runs no more ticks. The level has already been
    // left, and a second tick could take the stairs again.
    while steps < MAX_STEPS_PER_FRAME && !state.is_leaving() && clock.take_step() {
        steps += 1;
        if step(state, devices, viewport) {
            return true;
        }
    }
    if steps == MAX_STEPS_PER_FRAME {
        clock.waiting = 0.0;
    }
    // R55: only after a tick, never on a frame without one. Asking for typed
    // text is renewed inside `update`, so on a frame with no tick nothing could
    // have renewed it, and this would throw away what was just typed. At 144
    // frames a second that lost letters out of ordinary fast typing.
    if steps > 0 {
        devices.input.finish_frame_text_capture();
    }
    // A press that no tick claimed waits for a later frame, for as long as
    // `INPUT_BUFFER_WINDOW` in real time.
    devices.input.decay(frame_dt);
    devices.mouse.decay(frame_dt);
    devices.gamepad.decay(frame_dt);
    false
}

/// Exactly one tick of `state`: it claims the key presses that are waiting,
/// so that no other tick sees them, and updates. Returns whether the program
/// should close.
pub fn step(
    state: &mut dyn GameState,
    devices: &mut Devices<'_>,
    (viewport_width, viewport_height): (usize, usize),
) -> bool {
    devices.input.consume_step();
    devices.mouse.consume_step();
    devices.gamepad.consume_step();
    let mut quit = false;
    state.update(UpdateContext {
        input: &mut *devices.input,
        mouse: &*devices.mouse,
        gamepad: &*devices.gamepad,
        delta_time: SIM_DT,
        quit: &mut quit,
        viewport_width,
        viewport_height,
        audio: &mut *devices.audio,
    });
    quit
}
