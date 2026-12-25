// engine.rs — The main game engine: the game loop and the trait your game implements.

use std::collections::BTreeMap;
use std::io;
use std::sync::Arc;
use std::time::{Duration, Instant};

use winit::event_loop::EventLoop;
use winit::keyboard::ModifiersState;
use winit::platform::pump_events::EventLoopExtPumpEvents;
use winit::window::Window;

use crate::audio::AudioEngine;
use crate::gamepad::GamepadState;
use crate::input::InputManager;
use crate::level_source::UnsavedFiles;
use crate::mouse::MouseState;
use crate::project::StartResult;
use crate::renderer::{AssetManager, Renderer};
use crate::sim::{self, Devices, StepClock};
use bristlebit_sim::event::EventBus;
use bristlebit_sim::level::LevelData;
use bristlebit_sim::scripting::LogEntry;
use rest::Rest;

// R76 (docs/bristlebit-master-plan.md §3.2): the winit `ApplicationHandler`
// shims (`WindowInit`/`EventPump`) split out to their own file — see
// engine/window.rs's own header comment for why they're two structs, not
// one, and why this is a pure file split with no behavior change.
mod fullscreen;
mod icon;
mod place;
mod rest;
mod window;
pub use place::WindowPlace;
use window::{EventPump, WindowInit};

// ── Mode transition ───────────────────────────────────────────────────────────

/// What a state wants next. `Engine::run` deals with `Push`, `Pop` and `Quit`,
/// and returns the rest to its caller (`bristlebit-app`), which decides what
/// goes on the stack.
///
/// `ToPlay` from the editor does not replace it: the game goes on top of it,
/// so that its undo steps and panels are still there afterwards, and
/// `ToEditor` goes back down to it (R51). `ToPlay` and `LoadGame` from a
/// running level never get this far: its `PlaySession` carries them out.
///
/// One is made per change of state, so the size of a save in it does not matter.
#[allow(clippy::large_enum_variant)]
pub enum Transition {
    /// Switch to play mode with new level data (stacked over the editor).
    ToPlay(LevelData),
    /// Load a saved game session (replaces the current play state).
    LoadGame(bristlebit_sim::save::SaveState),
    /// Return to editor (pops everything above it).
    ToEditor,
    /// Open editor with a specific project/level result.
    ToEditorWithResult(StartResult),
    /// Return to start screen (pops the whole stack).
    ToStart,
    /// Push a new state on top of the stack (e.g. Pause Menu).
    Push(Box<dyn GameState>),
    /// Pop the top state from the stack.
    Pop,
    /// Exit the application entirely.
    Quit,
}

// ── Context structs ───────────────────────────────────────────────────────────

pub struct UpdateContext<'a> {
    pub input: &'a mut InputManager,
    pub mouse: &'a MouseState,
    pub gamepad: &'a GamepadState,
    /// How long a tick is, in seconds: always `SIM_DT`. What should move at
    /// the screen's own speed belongs in `GameState::advance_frame`.
    pub delta_time: f32,
    pub quit: &'a mut bool,
    pub viewport_width: usize,
    pub viewport_height: usize,
    /// `Engine`'s own `AudioEngine` (Step 7.5-11, docs/bristlebit-master-
    /// plan.md §5.6, R30) — one device stream for the app's entire
    /// lifetime, not recreated every time a `GameState` like `PlayState`
    /// is (a level transition destroys and rebuilds it). Borrowed, not
    /// owned, for the same reason `input`/every other field here
    /// is: `Engine` keeps it across frames; a `GameState` only gets it for
    /// the duration of one `update` call.
    pub audio: &'a mut AudioEngine,
}

pub struct RenderContext<'a> {
    pub renderer: &'a mut Renderer,
    pub assets: &'a mut AssetManager,
    pub mouse: &'a MouseState,
    pub delta_time: f32,
    pub elapsed: f32,
}

// ── GameState trait ───────────────────────────────────────────────────────────

pub trait GameState {
    fn on_start(
        &mut self,
        _events: &mut EventBus,
        _viewport_width: usize,
        _viewport_height: usize,
    ) {
    }
    fn on_stop(&mut self, _events: &mut EventBus) {}
    fn on_pause(&mut self) {}
    fn on_resume(
        &mut self,
        _events: &mut EventBus,
        _viewport_width: usize,
        _viewport_height: usize,
    ) {
    }

    /// One tick, a sixtieth of a second: the rules, and reading input.
    fn update(&mut self, ctx: UpdateContext);
    /// Once per drawn frame, before its ticks, with the real time since the
    /// last one. Only for what is purely looks, such as a gliding camera, so
    /// that it is as smooth as the screen allows. Nothing here may change
    /// what happens in the game.
    fn advance_frame(&mut self, _frame_dt: f32, _viewport_width: usize, _viewport_height: usize) {}
    /// Whether this state has a transition waiting to be taken, and so must
    /// not run another tick (`sim::run_frame`).
    fn is_leaving(&self) -> bool {
        false
    }
    /// Whether this state has just begun something new by itself, such as the
    /// next level of a game. Asked once a frame (`sim::run_frame`). The time
    /// that took is then not made up for, and a tick runs at once.
    fn take_restart(&mut self) -> bool {
        false
    }
    fn render(&mut self, ctx: RenderContext);

    /// Whether the picture would be the same as last time, unless the player
    /// does something. Then no frames are drawn until they do
    /// (engine/rest.rs). A game always moves, so the usual answer is no.
    fn is_still(&self) -> bool {
        false
    }
    /// The size in pixels of what this state shows, if that is always the same.
    /// It is then drawn as big as it fits in the window. `None` is a screen
    /// that uses whatever room there is, such as the editor.
    fn view(&self) -> Option<(u32, u32)> {
        None
    }
    /// Whether the states BENEATH this one should still be drawn each frame
    /// (R51, docs/bristlebit-master-plan.md §3.2). Default `false`: an ordinary
    /// state fully covers whatever is under it, so the engine draws nothing
    /// below it — `PlayState` over the editor, the editor over nothing. Only
    /// a genuine overlay (a small panel that needs the play screen visible
    /// around it — the Rust pause menu was the one user until Step 9-1 made
    /// it a scene) returns `true`. See `state_stack::render_start_index` for
    /// how the engine uses this.
    fn is_overlay(&self) -> bool {
        false
    }
    fn take_transition(&mut self) -> Option<Transition> {
        None
    }

    /// The user wants to close the window. `true` lets it close. A state with
    /// unsaved work returns `false`, asks its own question, and closes later
    /// with `Transition::Quit` if the answer allows it (R124).
    ///
    /// The engine asks only the state on top. A play preview has nothing to
    /// save, so it says yes, and `app.rs` then asks the editor beneath it.
    fn close_requested(&mut self) -> bool {
        true
    }

    /// Takes the `set_persistent` values out of a game that is ending, so
    /// that the next level can start with them. Nothing for other states.
    fn take_persistent(&mut self) -> BTreeMap<String, rhai::Dynamic> {
        BTreeMap::new()
    }

    /// Drains this state's own script log for the caller to hand to
    /// whatever comes next on the stack (7C-7, master plan §5.3, R18) —
    /// needed because `Engine`'s stack stores `Box<dyn GameState>` with no
    /// downcasting, so `app.rs` can't reach a popped state's concrete
    /// fields directly (`PlayState::take_log`, in this case) once
    /// `pop_state` has handed it back as a trait object. Default no-op:
    /// only a state that actually keeps a script log (`PlayState`) needs
    /// to override this.
    fn take_script_log(&mut self) -> Vec<LogEntry> {
        Vec::new()
    }
    /// Receives a script log drained from another, now-popped state (7C-7,
    /// master plan §5.3, R18) — e.g. `EditorState` after F5 returns, so a
    /// script error the player triggered during preview reaches the
    /// editor's own console instead of vanishing with the `PlayState` that
    /// logged it. Default no-op: only a state with somewhere to put it
    /// (`EditorState`) needs to override this.
    fn receive_script_log(&mut self, _entries: Vec<LogEntry>) {}

    /// The editor's open files that differ from the disk, for a preview to
    /// play (step 1-15). None for every other state.
    fn unsaved_files(&mut self) -> UnsavedFiles {
        UnsavedFiles::default()
    }
}

// ── Engine ────────────────────────────────────────────────────────────────────

pub struct Engine {
    pub renderer: Renderer,
    /// The renderer draws into this same window; kept here as well for the
    /// things that are not drawing, such as its icon.
    window: Arc<Window>,
    pub event_loop: EventLoop<()>,
    pub assets: AssetManager,
    pub input: InputManager,
    pub mouse: MouseState,
    pub gamepad: GamepadState,
    pub events: EventBus,
    /// Step 7.5-11 (docs/bristlebit-master-plan.md §5.6, R30): moved here from
    /// `PlayState` so the underlying device stream survives a level
    /// transition (which destroys and recreates `PlayState` entirely) —
    /// see `audio.rs`'s own header comment for the full reasoning. Threaded
    /// into whichever `GameState` is running via `UpdateContext::audio`
    /// (`sim::step`).
    pub audio: AudioEngine,
    pub width: usize,
    pub height: usize,

    /// The keyboard modifier keys (Ctrl/Shift/Alt/Super) currently held —
    /// see `EventPump::modifiers`'s own doc comment (R24, 7B-4) for why
    /// this lives here rather than on `EventPump` itself.
    modifiers: ModifiersState,

    state_stack: Vec<Box<dyn GameState>>,
    clock: StepClock,
    /// Whether to draw at all while nothing happens.
    rest: Rest,
    /// Whether anything happened since the last frame.
    stirred: bool,
}

impl Engine {
    pub fn new(width: usize, height: usize, title: &str) -> io::Result<Self> {
        let mut event_loop =
            EventLoop::new().map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        // 7B-1 (docs/bristlebit-master-plan.md §5.2): pump until WindowInit's
        // resumed() fires and hands back a window — see that struct's own
        // doc comment. Desktop platforms (this project's only targets)
        // fire resumed() on the very first pump; looping is defensive, not
        // load-bearing, in case a platform ever needs more than one.
        let mut window_init = WindowInit { width, height, title: title.to_string(), window: None };
        while window_init.window.is_none() {
            event_loop.pump_app_events(Some(Duration::ZERO), &mut window_init);
        }
        let window = window_init.window.take().unwrap();

        // 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): Renderer::new no
        // longer takes width/height — it derives the real cell grid from
        // the window itself (see that function's own doc comment). Read
        // it back here rather than trusting the `width`/`height` this
        // function was originally asked for, which `WindowInit` only ever
        // used as an initial sizing guess.
        let renderer = Renderer::new(Arc::clone(&window))?;
        let width = renderer.width;
        let height = renderer.height;

        let engine = Engine {
            renderer,
            window,
            event_loop,
            assets: AssetManager::new(),
            input: InputManager::new(),
            mouse: MouseState::new(),
            gamepad: GamepadState::new(),
            events: EventBus::new(),
            audio: AudioEngine::new(),
            width,
            height,
            modifiers: ModifiersState::empty(),
            state_stack: Vec::new(),
            clock: StepClock::new(),
            rest: Rest::new(),
            stirred: true,
        };
        engine.center_window();
        Ok(engine)
    }

    /// The name on the title bar and the taskbar.
    pub fn set_title(&self, title: &str) {
        self.window.set_title(title);
    }

    /// Puts a picture on the title bar and taskbar. `pngs` is one square icon
    /// drawn at several sizes; the best fit for this screen is used. Until
    /// this is called, the window has the system's plain icon.
    pub fn set_window_icon(&self, pngs: &[&[u8]]) -> io::Result<()> {
        icon::apply(&self.window, pngs)
    }

    pub fn push_state(&mut self, state: Box<dyn GameState>) {
        if let Some(top) = self.state_stack.last_mut() {
            top.on_pause();
        }
        self.state_stack.push(state);
        self.lay_out();
        if let Some(state) = self.state_stack.last_mut() {
            state.on_start(&mut self.events, self.width, self.height);
        }
        self.clock.restart();
        self.rest = Rest::new();
        // R19 (7A-2, docs/bristlebit-master-plan.md): the deepest legitimate
        // stack is EditorState -> PlayState -> one overlay (3; the Rust
        // pause menu was that overlay until Step 9-1 made it a scene). A
        // 4th means something (like the ToStart orphan this step fixes)
        // failed to pop before pushing again — catch that in debug builds
        // rather than let the stack grow unboundedly across state changes.
        debug_assert!(self.state_stack.len() <= 3, "editor state stack depth exceeded 3 ({}) — a Transition handler is missing a pop_state", self.state_stack.len());
    }

    pub fn pop_state(&mut self) -> Option<Box<dyn GameState>> {
        let mut old = self.state_stack.pop();
        if let Some(ref mut s) = old {
            s.on_stop(&mut self.events);
        }
        self.lay_out();
        self.rest = Rest::new();
        if let Some(top) = self.state_stack.last_mut() {
            top.on_resume(&mut self.events, self.width, self.height);
        }
        old
    }

    /// Draws at the size the state on show wants (`GameState::view`).
    fn lay_out(&mut self) {
        let shown = crate::state_stack::render_start_index(&self.state_stack);
        self.renderer.set_view(self.state_stack.get(shown).and_then(|s| s.view()));
        (self.width, self.height) = (self.renderer.width, self.renderer.height);
        self.mouse.remap(self.renderer.screen_mapping());
    }

    pub fn state_stack_len(&self) -> usize {
        self.state_stack.len()
    }

    /// The top of the state stack, mutably (7C-7, master plan §5.3, R18) —
    /// lets a caller reach the current state's `GameState` methods (e.g.
    /// `receive_script_log`) without needing to hold onto the concrete
    /// value itself, which `push_state`'s `Box<dyn GameState>` already
    /// erased.
    pub fn top_state_mut(&mut self) -> Option<&mut (dyn GameState + '_)> {
        match self.state_stack.last_mut() {
            Some(s) => Some(s.as_mut()),
            None => None,
        }
    }

    fn poll_events(&mut self) {
        self.gamepad.poll();

        // 7B-1 (docs/bristlebit-master-plan.md §5.2): pump_events deprecated
        // in favor of pump_app_events, which wants an ApplicationHandler
        // rather than a closure — see EventPump's own doc comment above.
        let mut pump = EventPump {
            input: &mut self.input,
            mouse: &mut self.mouse,
            renderer: &mut self.renderer,
            engine_width: &mut self.width,
            engine_height: &mut self.height,
            modifiers: &mut self.modifiers,
            toggle_fullscreen: false,
            stirred: false,
        };
        let _ = self.event_loop.pump_app_events(Some(self.rest.nap()), &mut pump);
        let toggle = pump.toggle_fullscreen;
        self.stirred = pump.stirred || self.input.any_held() || self.mouse.any_held();
        self.update_fullscreen(toggle);

        // R55 (7C-5 follow-up, docs/bristlebit-master-plan.md §5.1): used to
        // also call `self.input.finish_text_capture()` here — see
        // `run()`'s own comment on why that's wrong and where the call
        // moved instead.
    }

    /// Main engine execution loop.
    ///
    /// NOTE: At least one state MUST be pushed to the stack (via `push_state`)
    /// before calling this, or it will return `Ok(None)` immediately.
    ///
    /// R23 (7B-4, docs/bristlebit-master-plan.md §5.2/§3): this loop used to
    /// also `thread::sleep` at the tail of every iteration to hold to
    /// `TARGET_FPS`, on top of the GPU present call already blocking on
    /// vsync (`wgpu::PresentMode::Fifo`, renderer/mod.rs) — two independent
    /// pacing mechanisms racing each other, whichever was slightly slower
    /// each frame. Fifo alone already paces the loop correctly (it blocks
    /// `Renderer::present` until the next vblank), so the sleep just added
    /// variable extra latency on top for no benefit — removed.
    pub fn run(&mut self) -> io::Result<Option<Transition>> {
        let start_time = Instant::now();
        let mut last_frame = Instant::now();

        loop {
            self.poll_events();
            // Cleared first: a state that says "not yet" must not be asked
            // again on every following frame.
            if std::mem::take(&mut self.input.quit_requested)
                && self.state_stack.last_mut().is_none_or(|top| top.close_requested())
            {
                return Ok(Some(Transition::Quit));
            }

            let now = Instant::now();
            let delta_time = now.duration_since(last_frame).as_secs_f32();
            let elapsed = now.duration_since(start_time).as_secs_f32();
            last_frame = now;

            // Only the top-most state runs. How many ticks this frame is worth,
            // and what a tick is, is sim.rs's business.
            if let Some(state) = self.state_stack.last_mut() {
                let mut devices = Devices {
                    input: &mut self.input,
                    mouse: &mut self.mouse,
                    gamepad: &mut self.gamepad,
                    audio: &mut self.audio,
                };
                let viewport = (self.width, self.height);
                if sim::run_frame(
                    state.as_mut(),
                    &mut devices,
                    &mut self.clock,
                    delta_time,
                    viewport,
                ) {
                    return Ok(Some(Transition::Quit));
                }
            }

            // Render from the topmost OPAQUE state up — not every state from
            // the bottom (R51, docs/bristlebit-master-plan.md §3.2). This loop
            // used to draw the whole stack bottom-to-top, which was only ever
            // invisible because `PlayState::render` opened with an opaque
            // full-screen fill that buried the paused `EditorState` beneath
            // it; 7B-3 replaced that fill with the GPU clear (which runs once,
            // HERE, before anything draws) and the editor's chrome started
            // showing through everywhere play drew nothing. `update` has
            // always been top-only (above); render now matches, except for a
            // state that opts in as an overlay (`GameState::is_overlay`).
            let first = crate::state_stack::render_start_index(&self.state_stack);
            let moves = self.state_stack[first..].iter().any(|s| !s.is_still());
            if self.rest.draws(self.stirred || moves) {
                self.renderer.clear();
                for state in &mut self.state_stack[first..] {
                    state.render(RenderContext {
                        renderer: &mut self.renderer,
                        assets: &mut self.assets,
                        mouse: &self.mouse,
                        delta_time,
                        elapsed,
                    });
                }
                self.renderer.present()?;
            }

            // Process transitions from top-most state
            if let Some(state) = self.state_stack.last_mut() {
                if let Some(t) = state.take_transition() {
                    match t {
                        Transition::Push(new_state) => {
                            self.push_state(new_state);
                        }
                        Transition::Pop => {
                            self.pop_state();
                            if self.state_stack.is_empty() {
                                return Ok(None);
                            }
                        }
                        Transition::Quit => {
                            return Ok(Some(Transition::Quit));
                        }
                        other => {
                            return Ok(Some(other));
                        } // Handle ToPlay, ToEditor etc externally for now
                    }
                }
            } else {
                return Ok(None); // Stack empty
            }
        }
    }
}
