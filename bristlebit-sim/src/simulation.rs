// simulation.rs — Simulation: the device-free, headless-steppable
// simulation core (Phase 5.5, docs/bristlebit-phase5.5-plan.md Part 2).
//
// It owns every value a script, a turn or a collision reads or writes, all of
// it in one `SimState` (state.rs), and moves it on one `tick` at a time. A tick
// takes only plain data (`InputSnapshot`, `MouseSnapshot`, `GamepadSnapshot`,
// `Command`), never a window, a keyboard or a clock. What only the screen
// needs, such as the camera's smooth position, particles and shake, belongs to
// `bristlebit::play::PlayState`, which holds a `Simulation` and ticks it.
//
// A tick is given what every player did (`orders.rs`), and does not know which
// of them sit at this computer. Finding that out is `read_players`' job.
// `TickInput::external_commands` is how a test gives an actor an order.

// `Simulation::do_on_start` lives in `simulation/spawn.rs` — a genuine
// child module (Rust 2018+'s file+sibling-directory layout: `simulation.rs`
// and `simulation/` coexist, so `mod spawn;` here resolves to
// `simulation/spawn.rs`), not a `scripting`-style module-tree sibling. See
// that file's own header comment for why this one is a child instead.
pub mod camera;
mod spawn;
// Which players sit here, and what they do in a tick (step 1-7).
mod players;
// The order of one tick, and the level's scripts and turns within it.
mod step;
mod tick;
// R127: the scripts made from node graphs — see that file's header comment.
mod graph_scripts;
// Step 9-1: the scene stack — see that file's header comment.
pub mod scenes;
// Step 8-2: tileset-region sprite resolution for `do_on_start` — see that
// file's own header comment.
mod sprites;
mod tiles;
mod tilesets;

use std::collections::BTreeMap;
use std::path::Path;

use crate::command::{Command, GamepadSnapshot, InputSnapshot, MouseSnapshot};
use crate::components::{AnimationClip, Controller};
use crate::layers::LayerRegistry;
use crate::level::LevelData;
use crate::level_source::{LevelSource, NullLevelSource};
use crate::math::Vec2;
use crate::save::SaveState;
use crate::scheduler::{GameplayLoop, TurnModel, TurnScheduler};
use crate::scripting::{HudDraw, LogEntry, ScriptEngine, ShakeState};
use crate::state::SimState;
use crate::world::{EntityId, World};
use std::rc::Rc;

// ── Path resolution ─────────────────────────────────────────────────────────
//
// Moved here from `bristlebit::play` (Step 5a-era code) — it's pure string/Path
// logic with no engine dependency, and every one of its callers
// (`Simulation::do_on_start`, a tick's exit-tile resolution) is sim-side
// now. `bristlebit::play` keeps a `pub use` re-export so
// `bristlebit-editor/src/editor/impl_state.rs`'s existing
// `use bristlebit::play::resolve_exit_path` import is untouched.
//
// Step 7.5-9 (docs/bristlebit-master-plan.md §5.6, R17 fix): `exists` used to
// be a bare `Path::new(next).exists()` — real filesystem access inside
// `bristlebit-sim`, reachable from every step that resolves a script/texture/
// exit path. Now an injected closure instead: every `bristlebit-sim`-internal
// caller passes `&|p| self.level_source.exists(p)` (routing through
// `Simulation`'s own `LevelSource`, never touching `std::fs` itself), and a caller outside
// `bristlebit-sim`, where real files are allowed, passes a plain
// `Path::new(p).exists()` closure. Neither side needs to know about the
// other's own notion of "exists."
//
// Step 9-6 (docs/bristlebit-master-plan.md §5.8): a project's own paths are
// PROJECT-relative now (`scripts/player.rhai`, `audio/hit.ogg`,
// `floor2.level`), so a project works wherever its folder sits and
// whatever directory the game was started from. The level's own folder is
// tried first, then each folder above it up to the project root (the first
// one holding a `project.ron` — so a level in `levels/` still finds
// `scripts/`), and only then the working directory. The working-directory
// fallback is what keeps an old repo-relative path (`demos/roguelike/
// scripts/player.rhai`, every shipped level before this step) loading
// when the game runs from the repo root. It used to be tried FIRST, which
// is why such paths were the only ones that worked.
/// How many folders above a level `resolve_exit_path` looks in for the
/// project root before giving up.
const PROJECT_ROOT_SEARCH_DEPTH: usize = 8;

pub fn resolve_exit_path(
    next: &str,
    current_level_path: &str,
    exists: &dyn Fn(&str) -> bool,
) -> String {
    if Path::new(next).is_absolute() || current_level_path.is_empty() {
        return next.to_string();
    }
    let level_dir = Path::new(current_level_path).parent().filter(|d| *d != Path::new(""));
    let mut dir = level_dir;
    for _ in 0..PROJECT_ROOT_SEARCH_DEPTH {
        let Some(d) = dir else { break };
        let candidate = d.join(next).to_string_lossy().into_owned();
        if exists(&candidate) {
            return candidate;
        }
        if exists(&d.join("project.ron").to_string_lossy()) {
            break; // the project root: nothing above it is ours
        }
        dir = d.parent().filter(|p| *p != Path::new(""));
    }
    if exists(next) {
        return next.to_string();
    }
    // Found nowhere: name the place it was expected, beside the level, so
    // the "not found" error points somewhere useful.
    match level_dir {
        Some(d) => d.join(next).to_string_lossy().into_owned(),
        None => next.to_string(),
    }
}

/// Step 7.5-9 (docs/bristlebit-master-plan.md §5.6, R41 fix): folds whatever
/// `World::diagnostics` accumulated this call (e.g. `get_global_position`'s
/// hierarchy-cycle safety net) into the same `logs` a `tick` or
/// `on_start` call already returns — reusing the existing `LogEntry`
/// pipeline (already surfaced through the editor console) rather than
/// adding a second, unwired reporting channel nothing downstream reads yet.
/// `world.rs` itself can't build a `LogEntry` directly (it sits BELOW
/// `scripting` in this crate's own layering), so the conversion happens
/// here, one level up, at every call site that already has both types in
/// scope.
fn drain_diagnostics_into(world: &World, logs: &mut Vec<LogEntry>) {
    for d in world.diagnostics.borrow_mut().drain(..) {
        logs.push(LogEntry::warn(d.message));
    }
}

/// True if a player controls `id`, at whichever computer that player sits.
fn is_player(world: &World, id: EntityId) -> bool {
    matches!(world.actors.get(&id).map(|a| a.controller), Some(Controller::Player(_)))
}

/// True if `id` is any `Actor` (a player's or the computer's) whose own
/// `physics` flag is set — Step 7.5-6 (docs/bristlebit-master-plan.md §5.6):
/// what a tick's solid-collision resolution gates on, broader
/// than `is_player`'s narrower "who receives on_input" question.
/// `unwrap_or(false)`: an entity with no `Actor` at all (every enemy in
/// the shooter demo, deliberately — an actor in a real-time level would
/// stall the player's `on_input` under `TurnScheduler`; the retired
/// `gen_shooter.rs` explained it at length) never gets engine-side resolution this way either;
/// `physics: false` is the same "opt out" for an entity that DOES have an
/// `Actor` but manages its own collision by hand.
fn actor_has_physics(world: &World, id: EntityId) -> bool {
    world.actors.get(&id).map(|a| a.physics).unwrap_or(false)
}

/// Every actor a player controls, in `EntityId` order (`world.actors` is a
/// `BTreeMap`, Step 5b) — for `fill_gaps_of_old_save`, whose camera follows the
/// first of them.
fn player_ids(world: &World) -> impl Iterator<Item = EntityId> + '_ {
    world
        .actors
        .iter()
        .filter(|(_, a)| matches!(a.controller, Controller::Player(_)))
        .map(|(&id, _)| id)
}

/// The length of one tick, in seconds. Every game runs 60 a second, turn-based
/// ones too.
pub const SIM_DT: f32 = 1.0 / 60.0;

// ── Tick input/output ────────────────────────────────────────────────────────

/// Everything one tick needs from outside the simulation.
///
/// There is no time in it: a tick is always `SIM_DT` long, and how many have
/// run is counted in `SimState`. There is no window or camera in it either
/// (step 1-8): the view has the size the project says (`set_view_size`), and
/// the camera is in `SimState`. A caller cannot get any of them wrong.
#[derive(Clone, Copy)]
pub struct TickInput<'a> {
    pub input: &'a InputSnapshot,
    pub mouse: MouseSnapshot,
    pub gamepad: &'a GamepadSnapshot,
    /// Orders from no player in particular, such as a test's
    /// (`tests/external_commands.rs`). They count the same as an actor's own
    /// `ctx.submit()`. One per actor: a second replaces the first.
    pub external_commands: &'a [Command],
}

/// What a caller needs back after a tick.
/// `pending_level`/`pending_load` are already-resolved (loaded from disk),
/// not raw path strings — the caller's only job is turning a `Some` here
/// into its own `Transition` (a `bristlebit`-only type `Simulation` can't
/// reference). `shake_state` reports "a script asked for this just now"; the
/// caller starts a fresh timer for it. (Camera requests used to come back
/// here too, as `camera_override`; since Step 9-2 they live on
/// `SimState::camera` instead.)
#[derive(Default)]
pub struct TickOutput {
    pub turn_triggered: bool,
    pub shake_state: Option<ShakeState>,
    pub particles: Vec<crate::scripting::ParticleRequest>,
    pub pending_level: Option<LevelData>,
    pub pending_load: Option<SaveState>,
    /// Visual events queued this tick (Phase 5.5 Part 3,
    /// docs/bristlebit-phase5.5-plan.md) — `bristlebit::play::PlayState` drains
    /// these into its own presentation-side playback queue. How long each one
    /// holds up its actor's next turn is counted in `SimState::animations`.
    pub animations: Vec<crate::scripting::AnimationEvent>,
    /// Step 9-1: a script's `quit_game`/`return_to_editor` this step.
    pub flow: Option<crate::scripting::FlowRequest>,
    // Phase 6: `logs`/`particles`/`animations` are a fresh Vec every call —
    // the exact per-step allocation category D11/Phase 6 exists to reduce.
    // Kept as-is here to keep this phase's diff readable; revisit with
    // reusable buffers or `&mut Vec` out-params if profiling ever calls
    // for it.
    pub logs: Vec<LogEntry>,
}

/// What `bristlebit::play::PlayState::flush_audio` needs each call — a narrow
/// view into `ScriptEngine`'s pending-audio queues rather than exposing the
/// whole engine, so `Simulation` stays the only thing that touches it.
pub struct AudioRequests {
    pub sounds: Vec<String>,
    pub spatial_sounds: Vec<(String, f32, f32)>,
    pub music: Option<String>,
    pub stop_music: bool,
}

// ── Simulation ────────────────────────────────────────────────────────────────

pub struct Simulation {
    level: LevelData,
    script_engine: ScriptEngine,
    /// The whole of the running game (step 1-5): what a save holds, and all
    /// that a step may read or change between one call and the next. The other
    /// fields here come from the level or the project, or last for one step.
    /// Public, because the host draws it and runs its physics.
    pub state: SimState,
    /// What was asked for before the tick that has to answer it: by the
    /// level's `on_start` or `on_load` (R136), which return only log lines,
    /// and by `on_input`, which runs before the tick (`read_players`). The
    /// next tick hands this over as its own output.
    early_output: TickOutput,
    /// The players at this computer (`set_local_players`). Not in `SimState`,
    /// because it is different on each computer in a match.
    local_players: crate::ui::Players,
    /// What was pressed at this computer while the next turn waited for an
    /// animation (D19). Presses become part of the game only as orders, so
    /// this is not saved.
    waiting_presses: crate::command::WaitingPresses,
    /// `read_players` has emptied the level's HUD for the coming tick, and
    /// `on_input` may have drawn on it since.
    level_hud_cleared: bool,
    /// Whether `state` came from a save, so that `on_start` must not spawn
    /// the level again.
    is_loading_save: bool,
    /// Phase 6 Step 7 (docs/bristlebit-phase6-plan.md): built once here, from
    /// `level.collision_layers`, before anything else runs — see
    /// `crate::layers::LayerRegistry`'s own doc comment for why fixed at
    /// load and never grown. `ScriptEngine` holds its own independent copy
    /// (built identically, passed in at `ScriptEngine::new`) rather than
    /// sharing this one by reference, since threading a reference through
    /// every `WorldSnapshot`/`ScriptState` constructor would touch far more
    /// signatures for no real benefit — the registry is at most 31 entries.
    layers: LayerRegistry,
    /// Step 7.5-7 (docs/bristlebit-master-plan.md §5.6): which formula
    /// `run_actor_turn` (simulation/step.rs) falls back to for a turn's
    /// cost when a script doesn't call `ctx.act(cost)` itself — see
    /// `TurnModel`'s own doc comment (scheduler.rs). Defaults to
    /// `TurnModel::Alternating` (unchanged pre-7.5-7 behavior for every
    /// project that never calls `set_turn_model`); not part of `SimState`
    /// or `LevelData` — it's a project-level setting, not per-run state,
    /// same category as `pixels_per_unit`.
    turn_model: TurnModel,
    /// Step 9.5-3: how many turns one step may resolve while the next
    /// actor due is AI (project setting; 1 = one actor per step, as ever).
    ai_turns_per_step: u32,
    /// Step 7.5-9 (docs/bristlebit-master-plan.md §5.6, R17 fix): the one
    /// seam through which this `Simulation` can ever touch a file — see
    /// `LevelSource`'s own doc comment (level_source.rs) for why the
    /// default is a working-nothing `NullLevelSource`, not real disk
    /// access, and `set_level_source`'s own doc comment for who's expected
    /// to override it.
    /// Step 9-6: an `Rc` (was a `Box`) so the script engine can share it
    /// to resolve the paths scripts pass to `set_script`/`set_texture`.
    level_source: Rc<dyn LevelSource>,
    /// Step 9-1: this run was started from the editor (F5).
    editor_preview: bool,
    /// Files `save_game` named during this tick, and the one `load_game` did.
    /// Always empty between two ticks: `save_and_load` ends each one.
    saves_asked_for: Vec<String>,
    load_asked_for: Option<String>,
    /// Where everything was when this tick began, for `resolve_solid_collision`.
    /// Kept only so that its memory is used again. Looked up by id, never
    /// looped over, so its order cannot matter.
    #[allow(clippy::disallowed_types)]
    prev_positions: std::collections::HashMap<EntityId, Vec2>,
    /// Whether this is a real-time or a turn-based game: a project setting,
    /// like `turn_model`.
    gameplay_loop: GameplayLoop,
    /// Step 9-5 (docs/bristlebit-master-plan.md §5.8): screen (glyph) cells
    /// one world unit spans at zoom 1, per axis — (1, 1) unless the project
    /// sets a non-8×16 world cell. See `set_world_cell_scale`.
    world_cell_scale: (f32, f32),
    /// How much a player sees, in text cells: a project setting
    /// (`set_view_size`, simulation/camera.rs).
    view: (f32, f32),
    /// What `on_input` is asking of the camera, for this screen only. It
    /// differs between the computers in a match, so it is not in `SimState`.
    screen_camera: crate::scripting::CameraWrites,
    /// Step 9-7: `set_sprite` results by (tileset, region) — found, or why
    /// not — and project clips that couldn't be loaded (simulation/
    /// sprites.rs). For the life of the level, so each file is read and
    /// each problem reported once.
    sprite_regions: BTreeMap<(String, String), Result<(String, crate::math::Rect), String>>,
    missing_clips: std::collections::BTreeSet<String>,
}

impl Simulation {
    pub fn new(level: LevelData) -> Self {
        let state = SimState::new(level.seed);
        let layers = LayerRegistry::new(&level.collision_layers);
        let mut script_engine = ScriptEngine::new(layers.clone());
        // Step 9.6-4: what `get_level_width`/`get_level_height` answer.
        script_engine.set_level_size(level.width as i64, level.height as i64);
        Simulation {
            level,
            script_engine,
            state,
            early_output: TickOutput::default(),
            local_players: players::all_players(),
            waiting_presses: Default::default(),
            level_hud_cleared: false,
            is_loading_save: false,
            layers,
            turn_model: TurnModel::default(),
            ai_turns_per_step: 1,
            level_source: Rc::new(NullLevelSource),
            editor_preview: false,
            saves_asked_for: Vec::new(),
            load_asked_for: None,
            prev_positions: Default::default(),
            gameplay_loop: GameplayLoop::default(),
            world_cell_scale: (1.0, 1.0),
            view: camera::DEFAULT_VIEW,
            screen_camera: Default::default(),
            sprite_regions: BTreeMap::new(),
            missing_clips: Default::default(),
        }
    }

    /// Step 9-5: the project's world cell as a per-axis multiple of the
    /// glyph cell (`bristlebit::project::PlaySettings::cell_scale`) — what
    /// says how much of the world fits in the view. Set once by play mode, like
    /// `set_turn_model`; a non-positive or non-finite axis is ignored.
    pub fn set_world_cell_scale(&mut self, scale: (f32, f32)) {
        let ok = |v: f32| v.is_finite() && v > 0.0;
        if ok(scale.0) && ok(scale.1) {
            self.world_cell_scale = scale;
        }
    }

    /// Sets what `LevelSource` a level transition or a node-graph tile's
    /// script-source combine reads through — a setter, not a constructor
    /// parameter, same reasoning `set_turn_model`/`set_pixels_per_unit`
    /// give: `Simulation::new`/`from_save` take only a `LevelData`/
    /// `SaveState`. Unlike those two, though, this ISN'T an optional
    /// per-project override — a real game always needs a working one
    /// (`bristlebit::play::PlayState` wires up its own `FsLevelSource`
    /// unconditionally, in `new_with_sim`), and a test that exercises
    /// level transitions needs to supply its own (`bristlebit/tests/
    /// common/mod.rs`'s `TurnHarness` does the same). Every OTHER test —
    /// the majority, which never touches a level transition or a
    /// node-graph tile — needs nothing here at all; `NullLevelSource`'s
    /// own "reports not found" behavior is exactly what those tests
    /// already expect from a level exit that was never meant to resolve
    /// (e.g. `actor_physics.rs`'s deliberately-bogus `"unused.level"`).
    pub fn set_level_source(&mut self, source: Box<dyn LevelSource>) {
        self.level_source = Rc::from(source);
        // Step 9-6: scripts' own paths resolve the same way the level's do.
        self.script_engine
            .set_path_resolver(self.level.path.clone(), Rc::clone(&self.level_source));
    }

    /// A small forwarding helper so `resolve_exit_path`'s injected `exists`
    /// closure (`&|p| self.level_source_exists(p)`, used at every internal
    /// call site in `simulation/spawn.rs`/`simulation/step.rs`) borrows
    /// only this one method's own `&self.level_source` field, not `self`
    /// as a whole — the same call always also borrows `&self.level.path`
    /// as `resolve_exit_path`'s other argument, and keeping the closure's
    /// own capture disjoint from that avoids relying on the compiler to
    /// work it out from a longer inline expression.
    fn level_source_exists(&self, path: &str) -> bool {
        self.level_source.exists(path)
    }

    /// Loads the level a transition names — an exit tile's target or a
    /// script's `load_level` — resolved against this level's own path.
    /// Step 9-4: a target may end in `#spawn` (`"town.level#inn_door"`);
    /// the loaded level then enters at that spawn point
    /// (`LevelData::entry_spawn`, read by `do_on_start`). One function for
    /// both routes, so an exit and a script can never disagree on it.
    fn load_transition(&self, target: &str) -> Result<LevelData, String> {
        let (path, spawn) = crate::level::split_spawn_target(target);
        let full = resolve_exit_path(path, &self.level.path, &|p| self.level_source_exists(p));
        let mut next = self.level_source.load_level(&full)?;
        next.entry_spawn = spawn.map(str::to_string);
        Ok(next)
    }

    /// Sets which `TurnModel` `run_actor_turn`'s own cost fallback uses —
    /// a setter, not a constructor parameter, same reasoning
    /// `set_pixels_per_unit`'s own doc comment gives (`bristlebit::play::
    /// PlayState`): `Simulation::new`/`from_save` take only a `LevelData`/
    /// `SaveState`, never a `ProjectData`, and threading one through would
    /// touch every constructor call site for a project-level setting that
    /// changes rarely. Called once, right after construction, by whichever
    /// caller has the owning `ProjectData` in scope
    /// (`bristlebit::play::PlayState::set_turn_model` forwards here).
    pub fn set_turn_model(&mut self, model: TurnModel) {
        self.turn_model = model;
    }

    /// Real time or turns — see `GameplayLoop`. Set like `set_turn_model`.
    pub fn set_gameplay_loop(&mut self, gameplay_loop: GameplayLoop) {
        self.gameplay_loop = gameplay_loop;
    }
    pub fn gameplay_loop(&self) -> GameplayLoop {
        self.gameplay_loop
    }

    /// Step 9.5-3: see `ai_turns_per_step` and `run_level_scripts`'s turn loop. Clamped
    /// to 1..=1024 — a cap so a level of actors that never wait can't hang
    /// a frame.
    pub fn set_ai_turns_per_step(&mut self, n: u32) {
        self.ai_turns_per_step = n.clamp(1, 1024);
    }

    /// Goes on with a saved game. `level` is the file `save.level_path`
    /// names, read again. `on_start` still has to be called; it then prepares
    /// the scripts and runs their `on_load`, and never `on_start`, which would
    /// put back starting values such as a full health bar.
    pub fn from_save(level: LevelData, save: SaveState) -> Self {
        let mut sim = Self::new(level);
        sim.is_loading_save = true;
        let fresh = std::mem::replace(&mut sim.state, save.state);
        if save.version == 0 {
            sim.fill_gaps_of_old_save(fresh);
        }
        sim
    }

    /// What a save from before step 1-5 did not say, filled in the way loading
    /// always used to: the random stream starts again from the level's seed
    /// (`fresh` is a new game's state), and the camera follows the player.
    fn fill_gaps_of_old_save(&mut self, fresh: SimState) {
        self.state.random = fresh.random;
        self.state.camera_entity = player_ids(&self.state.world).next();
        if self.state.scheduler.is_empty() {
            self.rebuild_scheduler();
        }
        self.restore_legacy_exits();
    }

    /// The game as a save holds it, right now.
    pub fn save(&self) -> SaveState {
        SaveState::new(self.level.path.clone(), self.state.clone())
    }

    /// How long the level has been running, in seconds of game time: what
    /// `get_elapsed()` gives. A paused world still counts.
    pub fn elapsed(&self) -> f32 {
        self.state.step_count as f32 * SIM_DT
    }

    pub fn level(&self) -> &LevelData {
        &self.level
    }
    /// This simulation's layer name<->bit table (Phase 6 Step 7,
    /// docs/bristlebit-phase6-plan.md) — exposed for `bench_sim`'s direct,
    /// isolated `WorldSnapshot::build` timing, which needs the same
    /// registry a real step would use without re-deriving it from
    /// `level().collision_layers` by hand.
    pub fn layers(&self) -> &LayerRegistry {
        &self.layers
    }
    /// Step 9-3: open menus and the dialogue box, for drawing.
    pub fn ui(&self) -> &crate::ui::UiModel {
        &self.state.ui
    }
    /// Whose turn is up — lets a caller target `TickInput::external_commands`
    /// at the right actor.
    pub fn current_actor(&self) -> Option<EntityId> {
        self.state.scheduler.peek()
    }
    pub fn globals(&self) -> &BTreeMap<String, rhai::Dynamic> {
        &self.state.globals
    }
    pub fn clips(&self) -> &BTreeMap<String, AnimationClip> {
        &self.state.clips
    }
    pub fn pending_hud_draws(&self) -> &[HudDraw] {
        &self.script_engine.pending_hud_draws
    }
    /// Step 9.6-3: this frame's world-space overlays (`ctx.highlight_cell`,
    /// `draw_world`), cleared and refilled like `pending_hud_draws`.
    pub fn pending_overlays(&self) -> &[crate::scripting::WorldOverlay] {
        &self.script_engine.pending_overlays
    }

    pub fn take_audio_requests(&mut self) -> AudioRequests {
        AudioRequests {
            sounds: std::mem::take(&mut self.script_engine.pending_sounds),
            spatial_sounds: std::mem::take(&mut self.script_engine.pending_spatial_sounds),
            music: self.script_engine.pending_music.take(),
            stop_music: std::mem::replace(&mut self.script_engine.stop_music, false),
        }
    }

    /// Starts the turn order from every `Actor` in the world. Goes through
    /// `world.actors` (a `BTreeMap`, Step 5b) in ascending `EntityId` order,
    /// though `TurnScheduler::insert`'s own rank/id tiebreak already makes the
    /// *outcome* order-independent.
    fn rebuild_scheduler(&mut self) {
        self.state.scheduler = TurnScheduler::new();
        for (&id, actor) in &self.state.world.actors {
            self.state.scheduler.insert(id, actor.controller);
        }
    }

    /// Rebuilds `World.exits` for a save written before Step 8-1 — the
    /// only kind of `World` that can be loaded without them (`World.exits` is
    /// `#[serde(default)]`). Such a save's world was spawned by the pre-8-1 `do_on_start`, which gave every
    /// tile an entity, in order, starting at id 1 — so "exit id = tile
    /// index plus one" (R7's original `index_exits`, 7A-3) is still
    /// exactly right for it. Which tile list: `level.tiles` if the level file is still a
    /// v3 one; `all_tiles()` (sorted (layer, y, x), the order every
    /// generator and the editor always wrote) if it has since been
    /// re-baked to v4, whose own `tiles` no longer lists the walls.
    /// Skipped when the world already carries exits, or has a tilemap
    /// (then it's a post-8-1 save, and its exits — if it has none — really
    /// are none).
    fn restore_legacy_exits(&mut self) {
        let world = &mut self.state.world;
        if !world.exits.is_empty() || !world.tilemaps.is_empty() {
            return;
        }
        let tiles = if self.level.tilemap.is_some() {
            self.level.all_tiles()
        } else {
            self.level.tiles.clone()
        };
        for (i, tile) in tiles.iter().enumerate() {
            if let Some(ref path) = tile.next_level {
                world.add_exit(i as EntityId + 1, path.clone());
            }
        }
    }

    // on_start lives beside do_on_start, in simulation/spawn.rs.

    // tick is in simulation/tick.rs.
}

#[cfg(test)]
#[path = "simulation/path_tests.rs"]
mod path_tests;
