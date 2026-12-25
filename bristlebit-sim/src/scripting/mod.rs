// scripting/mod.rs — Scripting module re-exports.

mod api;
mod api_animation;
mod api_ext;
mod api_spatial;
mod apply;
mod collisions;
mod compile;
mod devices;
mod engine;
// Step 1-7: `on_input`, and what a script may do in it.
mod input_pass;
mod lifecycle;
mod numbers;
mod registry;
mod shared_files;
mod values;
mod writes;
// Step 9-1: the scene stack's scripting half — see that file's header.
mod scene;
// Step 9-2: the script-drivable camera — see that file's header.
mod camera;
// Step 9-3: menus and dialogue for scripts — see that file's header.
mod data;
mod fov_api;
mod locals;
mod overlay;
mod players;
mod sprite;
mod state;
mod tactics;
mod tiles;
mod types;
mod widgets;

pub use api::*;
pub use camera::{CameraSettings, CameraTarget, CameraWrites, MAX_ZOOM, MIN_ZOOM};
pub(crate) use data::data_to_ron;
pub use engine::*;
pub use fov_api::FovOp;
pub use locals::MAX_LOCALS;
pub use overlay::{WorldOverlay, DEFAULT_TINT_ALPHA, MAX_OVERLAYS, OVERLAY_Z};
pub use scene::{FlowRequest, SceneInfo, SceneOp, BUILTIN_PAUSE_KEY, BUILTIN_PAUSE_SOURCE};
pub use sprite::SpriteOp;
pub use tiles::TileOp;
pub use types::*;
pub use widgets::DIALOGUE_MARGIN_COLS;
pub(crate) use writes::Write;
pub use writes::{MapOp, StackOp};
// `WorldSnapshot` itself stays otherwise internal (`pub(super)` within this
// module) — this one re-export is just so `play.rs` can build one once per
// step and share it across `on_input`/`on_update`/`on_turn` (Step 5f's
// performance fix; see that type's own doc comment in scripting/state.rs).
pub use state::WorldSnapshot;
// `PassArgs` (Step 7.5-10, docs/bristlebit-master-plan.md §5.6) is what every
// `run_*` method on `ScriptEngine` (re-exported via `engine::*` above) takes
// in place of its old 11-17 positional arguments — callers outside this
// module (`simulation.rs`, `simulation/step.rs`, `simulation/spawn.rs`)
// need to be able to construct one.
pub use state::PassArgs;
