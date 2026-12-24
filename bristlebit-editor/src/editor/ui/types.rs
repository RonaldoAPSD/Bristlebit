// editor/ui/types.rs — Shared UI types.

/// Cell-space text metrics for the editor's still-monospace, 8px-per-cell
/// UI (Phase 7 Part 2c, docs/bristlebit-phase7-plan.md) — a thin wrapper over
/// `Font::measure` that returns whole cells instead of pixels, since every
/// `ui::draw_*` call site works in cells. Exact under `BitmapFont` (its
/// own native size, so this reproduces the pre-Part-2c `.len()`
/// arithmetic bit-for-bit); becomes meaningful the day a caller ever hands
/// this a `TtfFont` instead. Shared here rather than duplicated per file,
/// since every `ui/` submodule needs the exact same computation —
/// `start_screen/drawing.rs` used to keep its own byte-for-byte copy
/// (before it had any dependency on `ui`), now reaches in for this one
/// like everything else does (7C-2, master plan §5.3, E2).
pub fn cells(font: &mut dyn bristlebit::renderer::Font, text: &str) -> usize {
    (font.measure(text, bristlebit::renderer::CELL_W as f32).0
        / bristlebit::renderer::CELL_W as f32)
        .round() as usize
}

// ── DockSide ──────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DockSide {
    Left,
    Right,
    Bottom,
}

// ── PanelId ───────────────────────────────────────────────────────────────────

#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum PanelId {
    Viewport,
    Hierarchy,
    Palette,
    Inspector,
    Console,
    FileBrowser,
}

// ── Context Menu ─────────────────────────────────────────────────────────────

#[derive(Debug, Clone)]
pub enum ContextMenuAction {
    // File Browser
    NewLevel,
    NewScript,
    NewFolder,
    DeleteFile(String),
    // A panel's title or tab
    MoveTo(PanelId, DockSide),
    FloatPanel(PanelId),
    ShrinkPanel(PanelId),
    ClosePanel(PanelId),
    CloseOthers(PanelId),
    ReopenClosed,
    // Hierarchy
    FocusCamera(HierarchySelection),
    DuplicateEntity(HierarchySelection),
    DeleteEntity(HierarchySelection),
}

#[derive(Debug)]
pub struct ContextMenu {
    pub x: usize,
    pub y: usize,
    pub items: Vec<(&'static str, ContextMenuAction)>,
    pub selected: usize,
}

// ── Hierarchy selection ───────────────────────────────────────────────────────

// 7C-1 (master plan §5.3): `Eq`/`Hash` added so this can be a `WidgetId`
// variant's own payload (`WidgetId::HierarchyRow`) — `WidgetId` itself
// derives both.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HierarchySelection {
    Player,
    Spawn(usize),
    /// An object: a tile that does something.
    Tile {
        x: i32,
        y: i32,
        layer: u8,
    },
}

// ── Tool / toolbar types ──────────────────────────────────────────────────────

/// The persistent "paint brush" a click on the canvas uses — 7C-4 (master
/// plan §5.3): shrunk from its old 8-variant self (`Select`/`Copy`/`Cut`/
/// `Paste` used to live here too, as values of `EditorState::active_tool`
/// kept manually in sync with the *separate* `select_mode`/`selecting`/
/// `cutting`/`pasting` bools that actually drove behavior — the exact
/// "two sources of truth" `EditorMode` replaces). Those four are now
/// `EditorMode` variants in their own right (`Inspect`, `Select`, `Paste`).
#[derive(Clone, Copy, PartialEq, Debug)]
pub enum ToolKind {
    Paint,
    Rect,
    Line,
    Fill,
    Erase,
}

// `Eq, Hash` added in Phase 7 Part 1d (docs/bristlebit-phase7-plan.md) so
// `MenuKind` can be a `WidgetId` field (`ui/frame.rs`) — `WidgetId` itself
// derives both (matching `PanelId`'s existing derives, which `WidgetId`
// already depended on) for the same reason `PanelId` does: cheap value
// equality for `UiFrame::hit`'s comparisons.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum MenuKind {
    File,
    Edit,
    Level,
    View,
    Tools,
    Help,
    Theme,
}

/// The pages of the program, as tabs at the top right. More come with their own
/// steps: Data (3-2) and Events (3-5).
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
pub enum Page {
    Map,
    Graph,
    Script,
}

impl Page {
    pub const ALL: [Page; 3] = [Page::Map, Page::Graph, Page::Script];

    pub fn name(self) -> &'static str {
        match self {
            Page::Map => "Map",
            Page::Graph => "Graph",
            Page::Script => "Script",
        }
    }
    pub fn action(self) -> ToolbarAction {
        match self {
            Page::Map => ToolbarAction::ShowMap,
            Page::Graph => ToolbarAction::ShowGraph,
            Page::Script => ToolbarAction::ShowScript,
        }
    }
}

/// What the menus have to know to show what is on, and what can be done.
pub struct MenuState {
    pub can_undo: bool,
    pub can_redo: bool,
    pub clipboard_full: bool,
    pub show_palette: bool,
    pub show_grid: bool,
    pub show_hierarchy: bool,
    pub show_inspector: bool,
    pub show_console: bool,
    pub show_file_browser: bool,
    pub show_physics: bool,
    /// Whether Delete has something to delete.
    pub something_selected: bool,
    pub current_theme: String,
    /// What the user chose, so `Auto` and not the scale it comes to.
    pub current_ui_scale: crate::editor::prefs::UiScaleChoice,
}

/// Something the user can ask for with a menu, a tab, a button or a key.
/// `run_action` (impl_state/actions.rs) carries it out. What it is called and
/// which key does it is in the shortcut table (`editor/shortcuts.rs`).
#[derive(Debug, Clone, PartialEq)]
pub enum ToolbarAction {
    // Tools
    SetTool(ToolKind),
    EnterInspect,
    EnterCopy,
    EnterCut,
    EnterPaste,
    PasteFlipX,
    PasteFlipY,
    PasteTurnLeft,
    PasteTurnRight,
    /// Escape: drops what is half done.
    Cancel,
    SetLayer(u8),
    /// Picks the n-th tile of the palette to paint with.
    PickTile(usize),
    /// The next of a few sizes.
    BrushSize,
    SetBrushSize(usize),
    /// Hides or shows a layer in the editor, or locks it (`editor/layers.rs`).
    ToggleLayerShown(u8),
    ToggleLayerLocked(u8),
    /// A line from, and then to, the cell the mouse is on.
    LineHere,
    FillHere,
    // Edit
    Undo,
    Redo,
    /// The selected tile, or else what the mouse is on.
    Delete,
    ToggleSolid,
    ToggleTrigger,
    EditTag,
    AttachScript,
    EditExit,
    // Level
    SetSpawn,
    AddNamedSpawn,
    RenameLevel,
    ResizeLevel,
    /// Step 9.5-5: the level's layer names.
    CollisionLayers,
    // View
    ShowMap,
    ShowGraph,
    /// Back to the script that is open.
    ShowScript,
    ToggleInspector,
    ToggleConsole,
    TogglePalette,
    ToggleHierarchy,
    ToggleFileBrowser,
    ClearConsole,
    ToggleGrid,
    TogglePhysics,
    /// The map on the player's start, at its normal size.
    ResetView,
    ResetLayout,
    /// 7D-4: `themes/<name>/`.
    SetTheme(String),
    SetUiScale(crate::editor::prefs::UiScaleChoice),
    // File
    NewLevel,
    NewScript,
    /// Step 9-6: `scenes/<name>.rhai` from a template.
    NewScene,
    /// The window that asks which level.
    OpenLevel,
    /// A line of the Files panel: goes into a folder, or opens a level or script.
    OpenFile(usize),
    /// The level in this file, opened if it was not.
    ShowLevel(String),
    /// One that is open already, by its number in `Open`.
    ShowOpenLevel(u32),
    CloseLevel(u32),
    CloseOtherLevels(u32),
    Save,
    SaveAs,
    /// Step 1-15: every open file that has changes.
    SaveAll,
    /// Step 8-2: a picture, and then the importer.
    ImportTileset,
    /// Step 8-3: the clip editor.
    OpenClipEditor,
    /// Step 9-6.
    ProjectSettings,
    Export,
    Play,
    PlayFromHere,
    CloseProject,
    // Help
    OpenDocs,
    ToggleHelp,
}
