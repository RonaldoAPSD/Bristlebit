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

// ── Hierarchy selection ───────────────────────────────────────────────────────

// 7C-1 (master plan §5.3): `Eq`/`Hash` added so this can be a `WidgetId`
// variant's own payload (`WidgetId::HierarchyRow`) — `WidgetId` itself
// derives both.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum HierarchySelection {
    Object(crate::editor::grid::ObjectId),
    /// By its place in the list of spawns.
    Spawn(usize),
    /// A tile of the ground. It is on the map only, and never in the Hierarchy.
    Ground {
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
    pub show_palette: bool,
    pub show_grid: bool,
    pub show_hierarchy: bool,
    pub show_inspector: bool,
    pub show_console: bool,
    pub show_file_browser: bool,
    pub show_physics: bool,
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
    /// Opens the tile and colour editor on it.
    EditTile(usize),
    // On that page: a copy of the tile, away with it, and a new group for it.
    CopyTile,
    DeleteTile,
    NewGroup,
    SetBrushSize(usize),
    /// Hides or shows a layer in the editor, or locks it (`editor/layers.rs`).
    ToggleLayerShown(u8),
    ToggleLayerLocked(u8),
    // Edit
    Undo,
    Redo,
    /// What is selected. With a drawing tool and nothing selected, the key erases
    /// what the mouse is on.
    Delete,
    /// A copy of what is selected.
    Duplicate,
    ToggleSolid,
    ToggleTrigger,
    EditTag,
    AttachScript,
    EditExit,
    // Something in the Hierarchy or on the map, from its right-click menu
    EditScriptOf(HierarchySelection),
    EditGraphOf(HierarchySelection),
    FocusOn(HierarchySelection),
    DuplicateOf(HierarchySelection),
    Remove(HierarchySelection),
    // A cell of the map, from the menu of the ground
    /// Makes an object of the tile there.
    MakeObject(i32, i32),
    AddObjectAt(crate::editor::impl_state::NewObject, i32, i32),
    AddSpawnAt(i32, i32),
    PasteAt(i32, i32),
    PlayAt(i32, i32),
    // Level
    AddObject(crate::editor::impl_state::NewObject),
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
    /// The map on the player, or on the middle of the level, at its normal size.
    ResetView,
    ResetLayout,
    // A panel, from its right-click menu
    MovePanel(PanelId, DockSide),
    FloatPanel(PanelId),
    ShrinkPanel(PanelId),
    ClosePanel(PanelId),
    CloseOtherPanels(PanelId),
    ReopenPanels,
    /// 7D-4: `themes/<name>/`.
    /// The page with the theme and the size of the interface.
    EditorSettings,
    SetTheme(String),
    SetUiScale(crate::editor::prefs::UiScaleChoice),
    // File
    NewLevel,
    NewScript,
    /// Step 9-6: `scenes/<name>.rhai` from a template.
    NewScene,
    /// In the folder the Files panel shows.
    NewFolder,
    /// Asks first.
    DeleteFile(String),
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
    /// Step 1-17: on the page of the scripts, one that is open already, a script of
    /// the project, and closing one.
    ShowOpenScript(u32),
    ShowScriptFile(String),
    CloseScript(u32),
    /// Step 1-17: on the page of the graph, a new node of the kind called `key`, in a
    /// cell or in the middle of what is shown, and everything in columns.
    AddNode {
        key: &'static str,
        at: Option<(i32, i32)>,
    },
    TidyGraph,
    /// Step 8-2: a picture, and then the page of the tilesets with it.
    ImportTileset,
    /// Step 1-17: that page, a tileset of the project by its name, one that is open
    /// already, and closing one.
    OpenTilesets,
    ShowTileset(String),
    ShowOpenTileset(u32),
    CloseTileset(u32),
    // On that page: a name that was typed, away with one, and into the palette.
    NamePicture(crate::editor::tileset_doc::NewName),
    RemovePicture,
    AddPictures {
        all: bool,
    },
    /// Step 8-3: the page of the animation clips, a clip of the project by its name,
    /// and one that is open already.
    OpenClipEditor,
    ShowClip(String),
    ShowOpenClip(u32),
    // On that page: an empty one, and a tile that plays the one that is shown.
    NewClip,
    AddClipToPalette,
    /// A copy of a clip in the list: one that is open, by its number in `Open`, or
    /// else the project's of that name.
    DuplicateClip {
        open: Option<u32>,
        name: String,
    },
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
