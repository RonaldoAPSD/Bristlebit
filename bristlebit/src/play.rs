// play.rs — Play mode: run a level built from a LevelData file.
//
// The game itself (scripts, turns, physics, collisions) is a `Simulation`,
// which `PlayState` owns and ticks once per `update`. What is left here is
// presentation: the camera (follow/lerp/clamp), particles, camera shake, the
// FPS counter and F3 debug overlay, audio playback, and drawing.

mod animation;
// Step 9-2: the per-frame camera follow — see that file's header.
mod camera_ctl;
// Step 9-3: drawing script menus and dialogue — see that file's header.
mod ui_draw;
// Step 9-1: apply_output/flush_audio — see that file's header.
mod outcome;
// Step 1-20: the engine's own lines over a game that is being made.
mod notices;
mod overlay_draw;
mod render; // Step 9.6-3
mod script_watch;

use std::collections::BTreeMap;

use crate::camera::Camera;
use crate::engine::{GameState, RenderContext, Transition, UpdateContext};
use crate::input::Key;
use crate::renderer::color::Color;
use crate::renderer::{background, Behind, Scaling, Under, View};
use animation::{PlayingAnimation, RenderOverrides};
use bristlebit_sim::command::MouseSnapshot;
use bristlebit_sim::components::{AnimationClip, SpriteSource};
use bristlebit_sim::event::EventBus;
use bristlebit_sim::level::LevelData;
use bristlebit_sim::math::{Rect, Vec2};
use bristlebit_sim::save::SaveState;
use bristlebit_sim::scheduler::GameplayLoop;
use bristlebit_sim::scripting::LogEntry;
use bristlebit_sim::simulation::{Simulation, TickInput};
use bristlebit_sim::state::SimState;
pub use notices::short as short_message;
use notices::Notices;
use rand::rngs::SmallRng;
use rand::{Rng, SeedableRng};
use render::{
    camera_shake_jitter, clip_frame, draw_debug_overlay, draw_hud_queue, flipped_src, sprite_size,
    ClipFrame,
};
pub use render::{DrawCommand, DrawList, Space};
pub(crate) use script_watch::ScriptWatch;
// `resolve_exit_path` moved into `bristlebit-sim`'s `simulation` module (Phase
// 5.5, docs/bristlebit-phase5.5-plan.md Part 2) — every real caller
// (`Simulation::do_on_start`, its exit-tile resolution) is sim-side now.
// Re-exported here so `bristlebit-editor/src/editor/impl_state.rs`'s existing
// `use bristlebit::play::resolve_exit_path` import stays valid unchanged.
pub use bristlebit_sim::simulation::resolve_exit_path;

// Draw-list types (Space, DrawCommand, DrawList) and rendering support
// (sprite_size and others) live in play/render.rs — see that file's
// header comment for why they were split out.

/// A glyph is drawn as big as one world cell.
const ONE_CELL: Vec2 = Vec2 { x: 1.0, y: 1.0 };

// ── Particles ────────────────────────────────────────────────────────────────

#[derive(Clone)]
pub struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub glyph: char,
    pub fg: Color,
    pub life: f32,
}

// The Esc pause menu used to be a Rust `PauseMenuState` here
// (`play/pause_menu.rs`); since Step 9-1 (docs/bristlebit-master-plan.md §5.8)
// it's a scene — `bristlebit-sim`'s built-in `builtin_pause.rhai`, or the
// project's own `scenes/pause.rhai` — pushed by `update` below.

// ── PlayState ─────────────────────────────────────────────────────────────────

// ShakeState lives in scripting/types.rs (bristlebit-sim) — it's a
// scripting-facing value (ctx.shake_camera queues one, TickOutput carries
// it out), not something PlayState itself defines the shape of.
pub use bristlebit_sim::scripting::ShakeState;

/// What belongs to one screen and not to the game: the values scripts keep with
/// `set_local`, such as a cursor or the row of a menu, and the camera that is drawn.
#[derive(Clone)]
pub struct OwnScreen {
    locals: BTreeMap<String, rhai::Dynamic>,
    camera: Camera,
}

pub struct PlayState {
    fps: f32,
    /// Whether this game is being made (`Launch::is_testing`): not in an exported one.
    testing: bool,
    /// Toggled by F3, only while testing. Engine chrome (level name, exact position, backend,
    /// FPS) is a debug tool switched on during play, not permanent
    /// always-on UI — see docs/HANDOFF.md's Step 4g.
    show_debug: bool,
    /// Owns the level, scripting, and turn scheduler — everything a
    /// deterministic step actually needs (Phase 5.5,
    /// docs/bristlebit-phase5.5-plan.md Part 2). Everything else on this
    /// struct is presentation.
    sim: Simulation,
    pending_transition: Option<Transition>,
    // `audio: AudioEngine` used to live here — Step 7.5-11 (docs/bristlebit-
    // master-plan.md §5.6, R30) moved it onto `Engine` instead, so it
    // survives this exact struct being destroyed and recreated on every
    // level transition. `flush_audio` (below) now takes it as a borrowed
    // parameter, sourced from `UpdateContext::audio` — see that field's own
    // doc comment (engine.rs) and `audio.rs`'s header comment for why.
    script_log: Vec<LogEntry>,
    /// The newest of them on the screen, for a moment.
    notices: Notices,
    pub shake_state: Option<ShakeState>,
    pub shake_timer: f32,
    /// Owns world<->screen conversion for this level (Step 2e). This is the
    /// camera as drawn; the game has its own (play/camera_ctl.rs).
    pub camera: Camera,
    /// False until the first tick has run, and with it the scripts that say
    /// where the camera should start.
    camera_placed: bool,
    /// How much of the game is seen (`set_view`), and how that fills the window.
    view: View,
    pub particles: Vec<Particle>,
    /// The animations being shown (`ctx.animate_move` and so on). Only how far
    /// each has got on screen: how long a turn waits for one is counted by the
    /// simulation, in ticks (`SimState::animations`, R148). Several entities'
    /// animations play side by side.
    animations: Vec<PlayingAnimation>,
    /// Drives particle velocity/life at spawn time (defect D3) — the one
    /// draw site here at a deterministic once-per-sim-step cadence
    /// (`apply_output`). Seeded once from the level seed, never
    /// reallocated from OS entropy. R15 (7A-5): shake jitter used to draw
    /// from this same stream inside `render` (once per real frame, making
    /// particle spawns frame-rate dependent) — shake now uses `render_rng`.
    rng: SmallRng,
    /// R15 (7A-5): shake jitter's own stream, independent of `rng` so
    /// calling `render` a different number of times never changes `rng`.
    render_rng: SmallRng,
    /// Source-texture pixels per world unit, for a `Sprite` whose `size` is
    /// `None` (Step 3b). Defaults to `ProjectData::pixels_per_unit`'s own
    /// default (8.0); `set_pixels_per_unit` lets a caller that actually has
    /// the project's settings (`app.rs`) override it after construction.
    pixels_per_unit: f32,
    /// Step 9-3 (docs/bristlebit-master-plan.md §5.8): the bundled Cascadia
    /// Mono that script menus and dialogue draw with — loaded on the first
    /// frame that has one open. `None` if it failed to parse (they then
    /// don't draw; the simulation still runs them).
    ui_font: Option<ui_draw::UiFont>,
    ui_font_tried: bool,
}

/// A different constant offset from the level's seed for `PlayState::rng`
/// than the one `Simulation`'s `ScriptEngine` seeds from directly, so
/// script randomness and particle/shake randomness are two independent
/// deterministic streams instead of mirroring each other's sequence.
const PLAYSTATE_RNG_SEED_OFFSET: u64 = 0x9E3779B97F4A7C15; // splitmix64's golden-ratio constant

/// R15 (7A-5): `render_rng`'s offset — a third independent stream, same
/// reasoning as `PLAYSTATE_RNG_SEED_OFFSET`.
const RENDER_RNG_SEED_OFFSET: u64 = 0x2545F4914F6CDD1D;

impl PlayState {
    fn new_with_sim(mut sim: Simulation, seed: u64) -> Self {
        // The disk, with paths as they are, so that a test can play a level
        // without a project. A session gives its project's files (`set_files`).
        sim.set_level_source(Box::new(crate::level_source::FsLevelSource));
        let folder = crate::project::ProjectData::folder_of(&sim.level().path);
        let view = crate::project::default_view();
        let (view_w, view_h) = crate::project::view_in_cells(view);
        PlayState {
            fps: 0.0,
            testing: true,
            show_debug: false,
            sim,
            pending_transition: None,
            script_log: Vec::new(),
            notices: Notices::new(folder),
            shake_state: None,
            shake_timer: 0.0,
            camera: Camera::new(view_w, view_h),
            camera_placed: false,
            view: View { size: view, scaling: Scaling::default() },
            particles: Vec::new(),
            animations: Vec::new(),
            rng: SmallRng::seed_from_u64(seed.wrapping_add(PLAYSTATE_RNG_SEED_OFFSET)),
            render_rng: SmallRng::seed_from_u64(seed ^ RENDER_RNG_SEED_OFFSET),
            pixels_per_unit: crate::project::default_pixels_per_unit(),
            ui_font: None,
            ui_font_tried: false,
        }
    }

    /// A level from its beginning. `persistent` is what the run has kept from
    /// the levels before it (`GameState::take_persistent`); empty for a new run.
    pub fn from_level(data: LevelData, persistent: BTreeMap<String, rhai::Dynamic>) -> Self {
        let seed = data.seed;
        let mut sim = Simulation::new(data);
        sim.state.persistent = persistent;
        Self::new_with_sim(sim, seed)
    }

    /// Goes on with a saved game — see `Simulation::from_save`. `level` is
    /// the save's own level, read again from its file.
    pub fn from_save(level: LevelData, save: SaveState) -> Self {
        let seed = level.seed;
        Self::new_with_sim(Simulation::from_save(level, save), seed)
    }

    /// The game being played, whole: what a save of it holds.
    pub fn state(&self) -> &SimState {
        &self.sim.state
    }
    /// The same as a save, with the level it is in: what `save_game` writes now.
    pub fn save(&self) -> SaveState {
        self.sim.save()
    }
    /// What this screen has for itself and no save holds.
    pub fn screen(&self) -> OwnScreen {
        OwnScreen { locals: self.sim.locals(), camera: self.camera }
    }
    pub(crate) fn set_screen(&mut self, screen: OwnScreen) {
        self.sim.set_locals(screen.locals);
        (self.camera, self.camera_placed) = (screen.camera, true);
    }
    /// The same, writable, for tests and tools that set up a situation.
    pub fn state_mut(&mut self) -> &mut SimState {
        &mut self.sim.state
    }

    /// The project's files, for scripts, levels and saves. Before `on_start`.
    pub(crate) fn set_files(&mut self, files: crate::level_source::ProjectFiles) {
        self.sim.set_level_source(Box::new(files));
    }

    /// Adds a line to the script log, for what goes wrong around the game.
    pub(crate) fn log(&mut self, entry: LogEntry) {
        self.script_log.push(entry);
    }

    /// Whether the engine may draw something of its own on the screen: its lines
    /// (`notices.rs`) and the panel of F3. Also for the next level of the same game.
    pub(crate) fn set_testing(&mut self, on: bool) {
        self.testing = on;
        self.notices.on = on;
    }
    /// Whether the panel of F3 is on the screen.
    pub fn shows_debug(&self) -> bool {
        self.show_debug
    }
    /// Shows a line for a moment, without logging it.
    pub(crate) fn say(&mut self, text: &str) {
        self.notices.say(text);
    }
    /// The engine's own lines on the screen now.
    pub fn notices(&self) -> Vec<String> {
        self.notices.texts()
    }

    /// Step 9-1: this run is an editor preview (F5), so the pause menu's
    /// Back to Editor row (`return_to_editor`) is offered and works.
    pub fn set_editor_preview(&mut self, on: bool) {
        self.sim.set_editor_preview(on);
    }

    /// Step 9-3: open menus and the dialogue box (tests, debugging).
    pub fn ui(&self) -> &bristlebit_sim::ui::UiModel {
        self.sim.ui()
    }

    /// Step 9-1: the scene stack's names, bottom to top (tests, debugging).
    pub fn scene_names(&self) -> Vec<String> {
        self.sim.scene_names()
    }

    /// Override the default `pixels_per_unit` with the owning project's
    /// actual setting. Optional — callers that don't have a `ProjectData`
    /// handy (tests, anything constructing a level standalone) just keep
    /// the default.
    pub fn set_pixels_per_unit(&mut self, value: f32) {
        self.pixels_per_unit = value;
    }

    /// Override the default `TurnModel` (`Alternating`) with the owning
    /// project's actual setting — Step 7.5-7 (docs/bristlebit-master-plan.md
    /// §5.6). Same reasoning as `set_pixels_per_unit` immediately above:
    /// a setter, not a constructor parameter, since `PlayState::from_level`/
    /// `from_save` never see a `ProjectData`; optional for the same reason.
    pub fn set_turn_model(&mut self, model: bristlebit_sim::scheduler::TurnModel) {
        self.sim.set_turn_model(model);
    }

    /// Step 9-5: every project play setting at once — pixels per unit, the
    /// turn model, the view size and the world cell (`set_world_cell`, play/camera_ctl.rs).
    /// What `PlaySession` calls; the single setters stay for tests.
    pub fn apply_play_settings(&mut self, settings: &crate::project::PlaySettings) {
        self.set_pixels_per_unit(settings.pixels_per_unit);
        self.sim.set_gameplay_loop(settings.gameplay_loop);
        self.set_turn_model(settings.turn_model);
        self.sim.set_ai_turns_per_step(settings.ai_turns_per_step); // Step 9.5-3
        self.set_view(settings.view_size());
        self.view.scaling = settings.scaling;
        self.set_world_cell(settings);
    }

    /// Forwarding accessors onto the owned `Simulation` — kept public
    /// because `tests/save_load_globals.rs` (an external integration test
    /// using only `bristlebit::prelude`) reads a script-set global directly to
    /// verify D17's save/load round trip. Nothing inside this crate needs
    /// these anymore; the field itself lives on `Simulation` now.
    pub fn globals(&self) -> &BTreeMap<String, rhai::Dynamic> {
        self.sim.globals()
    }
    pub fn clips(&self) -> &BTreeMap<String, AnimationClip> {
        self.sim.clips()
    }

    pub(crate) fn log_so_far(&self) -> &[LogEntry] {
        &self.script_log
    }

    pub fn take_log(&mut self) -> Vec<LogEntry> {
        std::mem::take(&mut self.script_log)
    }
}

impl PlayState {
    /// Moves on everything that is only looks by `dt` seconds: camera shake,
    /// animations being shown and particles. Scripts read none of it back.
    fn advance_looks(&mut self, dt: f32) {
        if self.shake_timer > 0.0 {
            self.shake_timer -= dt;
            if self.shake_timer <= 0.0 {
                self.shake_state = None;
            }
        }
        self.animations.retain_mut(|a| a.advance(dt));
        self.particles.retain_mut(|p| {
            p.x += p.vx * dt;
            p.y += p.vy * dt;
            p.life -= dt;
            p.life > 0.0
        });
    }
}

impl GameState for PlayState {
    // The window's size, which the engine hands to `on_start`, `update` and
    // `advance_frame`, is left alone in all three. A game that could see it
    // would be another game in another window.

    fn view(&self) -> Option<View> {
        Some(self.view)
    }

    fn on_start(&mut self, _events: &mut EventBus, _window_w: usize, _window_h: usize) {
        let logs = self.sim.on_start();
        self.script_log.extend(logs);
    }

    /// The looks of a turn-based game move with the screen, so that a camera
    /// glide is smooth on a fast one. In real time they move with the ticks,
    /// below: there, everything the camera follows does too, and the two at
    /// different speeds would shake against each other.
    fn advance_frame(&mut self, frame_dt: f32, _window_w: usize, _window_h: usize) {
        if frame_dt > 0.0 {
            self.fps = self.fps * 0.9 + (1.0 / frame_dt) * 0.1;
        }
        self.notices.advance(&self.script_log, frame_dt);
        if self.sim.gameplay_loop() == GameplayLoop::TurnBased {
            self.advance_looks(frame_dt);
            if self.camera_placed {
                self.follow_camera(frame_dt);
            }
        }
    }

    fn is_leaving(&self) -> bool {
        self.pending_transition.is_some()
    }

    /// One tick: what the keys do outside the game, then the game's own tick,
    /// which has the whole order of things (`Simulation::tick`).
    fn update(&mut self, ctx: UpdateContext) {
        let UpdateContext { input, mouse, gamepad, delta_time, audio, .. } = ctx;

        // Step 9-1: Esc opens the pause scene when no scene is open (an
        // open scene gets Esc in its own `on_input` instead). Not a return:
        // the tick below runs, starting the scene this same frame — and a
        // scene never gets `on_input` on the tick it was pushed, so this
        // same Esc press can't immediately close it again.
        if input.just_pressed(Key::Escape) {
            self.sim.request_pause(&mut self.script_log);
        }
        // Scripts are told of the key as of any other. In a finished game it is only theirs.
        if self.testing && input.just_pressed(Key::F3) {
            self.show_debug = !self.show_debug;
        }

        let real_time = self.sim.gameplay_loop() == GameplayLoop::RealTime;
        if real_time {
            self.advance_looks(delta_time);
        }
        if !self.camera_placed {
            self.camera.position = self.first_camera_place();
        }

        let output = self.sim.tick(TickInput {
            input: &input.snapshot(),
            // On the camera as it was drawn last: what the player pointed at.
            mouse: MouseSnapshot { world: self.mouse_in_world(mouse), ..mouse.snapshot() },
            gamepad: &gamepad.snapshot(),
            external_commands: &[],
        });
        // After it, because then everything it follows has moved. In a
        // turn-based game this only puts it in place, or jumps at speed 0.
        self.follow_camera(if real_time { delta_time } else { 0.0 });
        self.camera_placed = true;
        self.apply_output(output);
        self.flush_audio(audio);
    }

    fn render(&mut self, ctx: RenderContext) {
        let RenderContext { renderer, assets, .. } = ctx;
        let world = &self.sim.state.world;
        // 7B-3 (docs/bristlebit-master-plan.md §5.2): used to blank the whole
        // viewport here with a width*height loop of individual blank-glyph
        // draw calls — purely to get DEFAULT_BG as the background, since
        // the render pass's own per-frame GPU clear was hardcoded to pure
        // black. The clear color now matches DEFAULT_BG
        // (renderer/backend.rs's `render()`), so the GPU clear alone
        // already does this — but ONLY because `Engine::run` no longer draws
        // the paused `EditorState` between that clear and this state (R51,
        // §3.2: that fill had also been burying the editor under an F5
        // preview, and removing it exposed the editor's chrome through every
        // cell play didn't draw). Don't re-add a fill here; the engine's
        // opaque-state rule (`state_stack.rs`) is the real fix.

        // Shake jitters a *copy* — self.camera.position must stay the stable,
        // unshaken value that flush_audio's distance falloff and the mouse
        // position read.
        let mut render_camera = self.camera;
        let jitter = camera_shake_jitter(&mut self.render_rng, self.shake_state, self.shake_timer);
        render_camera.position.x += jitter.x;
        render_camera.position.y += jitter.y;

        // Phase 5.5 Part 3: built once from whatever's currently playing so
        // the loop below can look up a position/tint/shake override per
        // command without ever touching `World` — grid state has already
        // resolved (see play/animation.rs's own header comment).
        let overrides = RenderOverrides::build(&self.animations, world);

        // Step 8-1: tilemap cells only inside the camera's view (one cell
        // of slack is `Tilemap::visible_cells`' own, for shake/rounding).
        let view_min = render_camera.screen_to_world(Vec2::ZERO);
        let view_max = render_camera
            .screen_to_world(Vec2::new(self.camera.viewport_width, self.camera.viewport_height));
        let view =
            Rect::new(view_min.x, view_min.y, view_max.x - view_min.x, view_max.y - view_min.y);
        let draw_list = DrawList::from_world_in(world, Some(view));
        // Step 1-21: what a character without a background has behind it.
        let mut behind = Behind::new(view, background());
        // Step 9.6-3: script overlays go in where OVERLAY_Z falls.
        let overlays = self.sim.pending_overlays();
        let mut overlays_drawn = overlays.is_empty();
        for cmd in draw_list.commands {
            if !overlays_drawn && cmd.z >= bristlebit_sim::scripting::OVERLAY_Z {
                overlay_draw::draw_world_overlays(renderer, &render_camera, &mut behind, overlays);
                overlays_drawn = true;
            }
            let mut world_pos = overrides.position(cmd.id).unwrap_or(cmd.world_pos);
            let mut tint = overrides.tint(cmd.id).unwrap_or(cmd.tint);
            if cmd.dim {
                tint = render::dimmed(tint); // Step 9.5-2: remembered, out of view
            }
            if let Some(scale) = overrides.shake_scale(cmd.id) {
                let intensity = animation::SHAKE_INTENSITY * scale;
                // R15 (7A-5): render_rng, not rng.
                world_pos.x += self.render_rng.gen_range(-intensity..=intensity);
                world_pos.y += self.render_rng.gen_range(-intensity..=intensity);
            }

            // Defect D13: glyphs and sprites alike are left out when none of
            // them is in view.
            match cmd.source {
                SpriteSource::Glyph { ch, bg } => {
                    if !render_camera.sees(world_pos, ONE_CELL) {
                        continue;
                    }
                    let bg = if cmd.dim { render::dimmed(*bg) } else { *bg };
                    let colors = (tint, bg);
                    renderer.draw_char_over(&render_camera, &mut behind, world_pos, *ch, colors);
                }
                SpriteSource::Texture { path, src } => {
                    let id = assets.load(path);
                    if let Some(t) = assets.get(id) {
                        let size =
                            sprite_size(cmd.size, *src, t.width, t.height, self.pixels_per_unit);
                        if !render_camera.sees(world_pos, size) {
                            continue;
                        }
                        behind.put(world_pos, size, Under::Picture);
                        let src = flipped_src(*src, t.width, t.height, cmd.flip); // Step 9-7
                        renderer.draw_texture_world(
                            &render_camera,
                            world_pos,
                            t,
                            size,
                            0.0,
                            tint,
                            src,
                        );
                    }
                }
                SpriteSource::Clip { name } => {
                    // Glyph clips (scripts' `register_clip`) and, since Step
                    // 8-3, sheet clips (project clips: `ClipFrames::Rects`).
                    let frame = world.animators.get(&cmd.id).map(|a| a.frame).unwrap_or(0);
                    match self.sim.clips().get(name).and_then(|c| clip_frame(c, frame)) {
                        Some(ClipFrame::Glyph(ch)) => {
                            if render_camera.sees(world_pos, ONE_CELL) {
                                renderer.draw_char_over(
                                    &render_camera,
                                    &mut behind,
                                    world_pos,
                                    ch,
                                    (tint, Color::Reset),
                                );
                            }
                        }
                        Some(ClipFrame::Rect(path, rect)) => {
                            let id = assets.load(path);
                            if let Some(t) = assets.get(id) {
                                let size = sprite_size(
                                    cmd.size,
                                    Some(rect),
                                    t.width,
                                    t.height,
                                    self.pixels_per_unit,
                                );
                                if !render_camera.sees(world_pos, size) {
                                    continue;
                                }
                                behind.put(world_pos, size, Under::Picture);
                                let r = flipped_src(Some(rect), t.width, t.height, cmd.flip);
                                renderer.draw_texture_world(
                                    &render_camera,
                                    world_pos,
                                    t,
                                    size,
                                    0.0,
                                    tint,
                                    r,
                                );
                            }
                        }
                        None => {}
                    }
                }
            }
        }

        if !overlays_drawn {
            overlay_draw::draw_world_overlays(renderer, &render_camera, &mut behind, overlays);
        }
        for p in &self.particles {
            let world_pos = Vec2::new(p.x, p.y);
            if render_camera.sees(world_pos, ONE_CELL) {
                let colors = (p.fg, Color::Reset);
                renderer.draw_char_over(&render_camera, &mut behind, world_pos, p.glyph, colors);
            }
        }

        renderer.begin_text();
        // Step 4g: engine chrome is an F3-toggled debug overlay, not
        // permanent always-on bars — the world gets the full viewport, and
        // gameplay HUD (health, gold, controls hint, etc.) is drawn by
        // scripts via ctx.draw_hud (the loop below), not hardcoded here.
        if self.show_debug {
            let pos = self
                .sim
                .state
                .camera_entity
                .map(|id| world.get_global_position(id))
                .unwrap_or(Vec2::ZERO);
            draw_debug_overlay(renderer, &self.sim.level().name, pos, self.fps);
        }

        draw_hud_queue(renderer, self.sim.pending_hud_draws().iter());
        // Step 9-1: scene scripts' HUD, above the level's.
        draw_hud_queue(renderer, self.sim.scene_hud_draws().iter());

        // Step 9-3: script menus and the dialogue box, above every HUD.
        let (ui, here) = (self.sim.ui(), self.sim.local_players());
        if ui.open_dialogue(here).is_some() || ui.active_menu(here).is_some() {
            if !self.ui_font_tried {
                self.ui_font_tried = true;
                match ui_draw::UiFont::new() {
                    Ok(f) => self.ui_font = Some(f),
                    Err(e) => self.script_log.push(LogEntry::error(format!("UI font: {e}"))),
                }
            }
            if let Some(font) = self.ui_font.as_mut() {
                let (vw, vh) = (renderer.width, renderer.height);
                let scale = renderer.picture_scale();
                ui_draw::draw_ui(renderer, font.at(scale), ui, here, (vw, vh), scale);
            }
        }
        self.notices.draw(renderer);
        // Not cleared here anymore (Step 4g) — see
        // ScriptEngine::run_scripts's own clear for why: clearing on every
        // render, regardless of whether a script actually ran that frame,
        // made a script's drawn HUD vanish the instant the game paused.
    }

    fn take_persistent(&mut self) -> BTreeMap<String, rhai::Dynamic> {
        std::mem::take(&mut self.sim.state.persistent)
    }

    fn take_transition(&mut self) -> Option<Transition> {
        self.pending_transition.take()
    }

    // 7C-7 (master plan §5.3, R18): reuses the existing `take_log` — see
    // that method's own doc comment for why it's a `mem::take`, not a
    // clone.
    fn take_script_log(&mut self) -> Vec<LogEntry> {
        self.take_log()
    }
}

// Tests split into play/tests.rs — see that file's header comment — once
// this file approached the project's 600-line hard limit (CLAUDE.md).
#[cfg(test)]
mod tests;
#[cfg(test)]
mod unseen_tests;
