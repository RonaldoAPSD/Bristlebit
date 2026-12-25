// lib.rs — bristlebit: the engine crate — rendering, windowing, input devices,
// audio, and play-mode orchestration, all built on top of `bristlebit-sim`.
//
// Split out of a single `bristlebit` crate in Phase 5 Step 5i
// (docs/bristlebit-phase5-plan.md §5.5) — see `bristlebit-sim`'s own `lib.rs` for
// the full reasoning (the module-to-crate table, the two prep gaps that
// step found, and why `sim.rs` lives here rather than in `bristlebit-sim`
// despite its name).
//
// `editor` and `app` (top-level Editor <-> Play orchestration) are NOT
// here — `editor` is its own `bristlebit-editor` crate (depends on this one),
// and `app` moved into the thin `bristlebit-app` bin crate alongside
// `main.rs`, since it's the one place that needs BOTH this crate's
// `PlayState`/`Engine` and `bristlebit-editor`'s `EditorState` — this crate
// can't depend on `bristlebit-editor` (that's the dependency direction
// reversed) or the workspace would cycle.

pub mod audio;
pub mod camera;
pub mod engine;
pub mod files;
pub mod gamepad;
pub mod input;
pub mod kit;
pub mod level_source;
pub mod message;
pub mod mouse;
pub mod play;
pub mod player_program;
pub mod press_buffer;
pub mod project;
pub mod renderer;
pub mod report;
pub mod session;
pub mod sim;
pub mod start_level;
pub mod state_stack;
pub mod theme;
pub mod ui;

/// The bristlebit prelude: import everything a game needs in one shot.
///
/// Add this to the top of your game file:
/// ```rust
/// use bristlebit::prelude::*;
/// ```
///
/// Re-exports `bristlebit_sim` types alongside this crate's own, so a caller
/// (a game, the `bristlebit-app` bin crate, an integration test) never needs
/// to know or care that `World`/`LevelData`/etc. physically live in a
/// different crate — exactly the same one-import experience the
/// pre-Step-5i single crate gave. Does **not** re-export `EditorState`/
/// `run_editor_app`/`StartScreen` — those moved out of this
/// crate entirely (see this file's header comment); reach them via
/// `bristlebit_editor` and the `bristlebit-app` bin crate directly.
pub mod prelude {
    // ── Math ──────────────────────────────────────────────────────────────
    // Fundamental types: 2D vectors and rectangles. (bristlebit-sim)
    pub use bristlebit_sim::math::{IVec2, Rect, Vec2};

    // ── Camera ────────────────────────────────────────────────────────────
    // World-space <-> screen-space conversion (Phase 2).
    pub use crate::camera::Camera;

    // ── Renderer ──────────────────────────────────────────────────────────
    // The terminal renderer and its color palette.
    pub use crate::renderer::{AssetManager, Color, Renderer, Texture, TextureId, WgpuBackend};

    // ── Components ────────────────────────────────────────────────────────
    // The core components every entity can have, plus Phase 3's animation
    // playback (Animator) and shared clip-definition (AnimationClip,
    // ClipFrames) types. (bristlebit-sim)
    pub use bristlebit_sim::components::{
        Actor, AnimationClip, Animator, ClipFrames, Collider, Controller, Sprite, SpriteSource,
        Tag, Transform,
    };

    // ── World ─────────────────────────────────────────────────────────────
    // The entity database and the EntityId type alias. (bristlebit-sim)
    pub use bristlebit_sim::world::{EntityId, World};

    // ── Input ─────────────────────────────────────────────────────────────
    // The input manager and Key.
    // Game code uses Key::W, Key::Up, Key::Escape, etc.
    pub use crate::gamepad::{GamepadAxis, GamepadButton, GamepadState};
    pub use crate::input::{InputManager, Key};

    // ── Events ────────────────────────────────────────────────────────────
    // The event bus and all event types. (bristlebit-sim)
    pub use bristlebit_sim::event::{EventBus, GameEvent};

    // ── Engine ────────────────────────────────────────────────────────────
    // The engine itself and the trait + context types for game code.
    pub use crate::engine::{Engine, GameState, RenderContext, UpdateContext};

    // ── Mouse ─────────────────────────────────────────────────────────────
    // Mouse position + button state (available in UpdateContext and RenderContext).
    pub use crate::mouse::MouseState;

    // ── Level ─────────────────────────────────────────────────────────────
    // Serializable level format for saving/loading levels. (bristlebit-sim)
    pub use bristlebit_sim::layers::CollisionMask;
    pub use bristlebit_sim::level::{ActorRecord, LevelData, ObjectRecord, TileRecord};
    pub use bristlebit_sim::save::SaveState;
    // `LevelData::load(path)`, `level.save(path)`, and the same for a save.
    pub use crate::files::OnDisk;

    // ── Project ───────────────────────────────────────────────────────────
    pub use crate::project::StartResult;
    pub use crate::project::{GameplayLoop, ProjectData};
    // `TurnModel` (Step 7.5-7, docs/bristlebit-master-plan.md §5.6) lives in
    // bristlebit-sim (`Simulation::set_turn_model` consumes it) but is
    // selected via `ProjectData::turn_model` — re-exported here alongside
    // the rest of the project-settings surface, same reasoning as every
    // other `bristlebit_sim` type this prelude re-exports.
    pub use bristlebit_sim::scheduler::TurnModel;

    // ── Play mode ─────────────────────────────────────────────────────────
    // Runs a level loaded from a LevelData.
    pub use crate::play::PlayState;
    // Runs a whole game: level after level, and saved games.
    pub use crate::session::{Launch, PlaySession};

    // ── Engine transition ─────────────────────────────────────────────────
    pub use crate::engine::Transition;

    // ── Theme (7D-1, docs/bristlebit-master-plan.md §5.4) ──────────────────────
    // Chrome-only styling data — panels, menus, modals, text fields; never
    // the viewport/tile grid, which stay on the engine's
    // own renderer regardless of theme (7C-9 decision gate, §7.1).
    pub use crate::theme::{
        FontChoice, FontSizes, Metrics, NineSlice, PaletteRole, SliceRole, Theme,
    };
}
