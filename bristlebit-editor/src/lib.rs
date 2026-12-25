// lib.rs — bristlebit-editor: the level/script editor.
//
// Split out of the single `bristlebit` crate in Phase 5 Step 5i
// (docs/bristlebit-phase5-plan.md §5.5) — depends on both `bristlebit-sim`
// (World, level data, components — what a level actually contains) and
// `bristlebit` (renderer, input, `PlayState` for F5 preview). See
// `bristlebit-sim`'s own `lib.rs` for the full module-to-crate reasoning.

pub mod editor;

/// Re-exports for the one thing outside this crate that needs it —
/// `bristlebit-app`'s `app.rs`, the only place that orchestrates both this
/// crate's `EditorState` and `bristlebit`'s `PlayState`/`Engine` (see
/// `bristlebit`'s own `lib.rs` for why that orchestration couldn't stay in
/// `bristlebit` itself without a dependency cycle).
pub mod prelude {
    pub use crate::editor::prefs::{user_prefs_path, PrefsStore};
    pub use crate::editor::projects::places::Places;
    pub use crate::editor::projects::recent::RecentStore;
    pub use crate::editor::start_screen::{Setup, StartScreen};
    pub use crate::editor::EditorState;
}
