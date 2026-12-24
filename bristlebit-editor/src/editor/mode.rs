// editor/mode.rs — `EditorMode`, the one enum that says what the editor is
// doing right now, plus the small payload types its variants carry
// (`TextInputPurpose`, `InspTarget`).
//
// Moved out of editor/mod.rs at Step 8-2 (docs/bristlebit-master-plan.md §5.7)
// — that file sat at exactly CLAUDE.md's 750-line limit, and 8-2 needs to
// add a mode (the tileset importer) and state to `EditorState` there. Pure
// relocation: re-exported from mod.rs (`pub use mode::*`), so every
// `crate::editor::EditorMode`/`super::EditorMode` path still resolves and
// nothing about these types changed.

use super::ui::ToolKind;

/// What an Inspector prompt edits (Step 9-6): the player, or the tile at
/// a grid cell on the active layer.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InspTarget {
    Player,
    Tile {
        gx: i32,
        gy: i32,
    },
    /// The nth named spawn point.
    Spawn(usize),
}

/// What a window asks for (`editor/windows/`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TextInputPurpose {
    LevelName,
    SaveAs,
    NamedSpawn,
    /// Step 1-16: the name of a spawn for a cell that was picked before.
    SpawnNameAt {
        gx: i32,
        gy: i32,
    },
    ResizeLevel,
    /// Step 9.5-5: the level's collision layer names, comma-separated.
    CollisionLayers,
    NewLevelName,
    NewScriptName,
    /// Step 9-6: File > New Scene's name.
    NewSceneName,
    /// Step 1-16: a folder in the one the Files panel shows.
    NewFolderName,
    /// Step 1-17: a group for the tile that is being edited.
    NewGroupName,
}

/// What the text in a field of the kit is for, while it is typed. When something
/// else is about to happen, `enter_typed_text` puts it there: closing the window
/// must not lose a name that nobody had pressed Enter after.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Typed {
    Inspector(InspTarget, super::ui::InspectorField),
    Setting(super::project_settings::ProjectField),
    /// Of the n-th tile of the palette.
    Tile(usize, super::PaletteField),
    /// Of an open tileset, by its number, or of the picture that is picked in it.
    Tileset(u32, super::tileset_doc::TilesetField),
    /// Of an open clip, by its number.
    Clip(u32, super::clip_editor::ClipField),
    /// The value of a node, in the graph of this tile.
    Node(super::graph_page::GraphAt, bristlebit_sim::graph::NodeId),
}

/// Replaces ~15 mutually-exclusive `bool`/`Option` fields that used to live
/// directly on `EditorState` (7C-4, master plan §5.3) — `palette_editor_open`,
/// `palette_search_focused`, `text_input`, `modal`, `selecting`, `cutting`,
/// `pasting`, `active_tool` (partly — see `ToolKind`'s own doc comment),
/// `select_mode`, `placing_spawn`, `placing_named_spawn`, `script_mode`,
/// `graph_mode`, `color_picker_open`, `context_menu`. Correctness used to
/// depend on `handle_update`'s if-chain checking them in exactly the right
/// order (E.g. modal before context menu before color picker before...);
/// now there's one field and one `match`.
///
/// A payload lives directly in a variant when it's small and freshly
/// created every time that mode is entered (`Question`,
/// `TextInputPurpose` — all `Copy` or cheap to move). Payloads that need to
/// persist independently of *which* mode is active right now (the loaded
/// script's buffer, the node graph's pan offset, a prompt's typed text)
/// stay as their own always-present fields on `EditorState`, exactly as
/// before — folding them into the enum would mean projecting a `&mut`
/// through a `match` on every keystroke for no benefit.
///
/// Leaving a page resets `mode` to `Paint(ToolKind::Paint)`. A window (`Prompt`, `Question`,
/// `OpenLevel`) instead holds the mode it interrupted, and gives it back.
#[derive(Debug)]
pub enum EditorMode {
    Paint(ToolKind),
    /// Was `select_mode: bool` — click-to-inspect, no painting.
    Inspect,
    /// Was `selecting`/`cutting`/`sel_anchor`.
    Select {
        start: Option<(i32, i32)>,
        cutting: bool,
    },
    Paste,
    /// `None` places the single default spawn; `Some(name)` adds a named
    /// one — was `placing_spawn: bool` and `placing_named_spawn:
    /// Option<String>`, two fields that were never both engaged at once.
    PlaceSpawn(Option<String>),
    /// The script editor, which fills the window. Scripts open nowhere else:
    /// there is no script panel beside the map.
    Script,
    /// The node graph of the tile in `EditorState::graph_page`.
    Graph,
    PaletteEditor,
    /// A window that asks for a name or a size: see editor/windows/. Like a
    /// question it goes back to the mode it interrupted.
    Prompt(super::windows::Prompt),
    /// Something is about to lose work: see editor/questions.rs.
    Question(super::questions::Question),
    /// Step 8-2: the tilesets, which are in `EditorState::tileset`.
    Tilesets,
    /// Step 8-3: the animation clips, which are in `EditorState::clip`.
    ClipEditor,
    /// Step 9-6: File > Project Settings. State lives in
    /// `EditorState::settings`.
    ProjectSettings,
    /// Step 1-16: File > Open Level (`open_level.rs`).
    OpenLevel,
    /// Step 1-16: Edit > Editor Settings (`impl_render/settings_page.rs`).
    EditorSettings,
}

impl Default for EditorMode {
    fn default() -> Self {
        EditorMode::Paint(ToolKind::Paint)
    }
}
