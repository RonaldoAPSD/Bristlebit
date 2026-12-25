// editor/pages.rs — the pages of the editor, and what can be done on each.
//
// A PAGE fills the window between the bars: the map, a script, the tilesets,
// the project's settings (docs/ui/). Each has its own panels around its work
// area, and remembers its own layout. A question or a text box is not a page
// but a WINDOW: it lies over one, and that page stays where it is.
//
// Three rules hold for every page, and `tests/editor_pages.rs` checks them on
// each one there is:
//
//   - The menus and keys do nothing to what the page does not show. `can_do`
//     below decides that, for all of them, in one place (R221).
//   - Leaving never saves and never loses anything. A page shows documents
//     (documents/mod.rs), and those stay open with their changes.
//   - Escape and the page tabs lead away from it, and so does opening something
//     that belongs on another page.
//
// `mode` says what the user is doing and `page` where. `settle_page` makes the
// second follow the first, once after every step.

use super::panel::{PanelId, PanelManager, Place, SavedLayout};
use super::ui::{Page, ToolKind, ToolbarAction, MAP_STRIPS};
use super::{EditorMode, EditorState};
use bristlebit::kit::style::BAR;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug, Hash)]
pub enum PageId {
    Map,
    Script,
    Graph,
    /// The tile and colour editor.
    Tiles,
    Tilesets,
    Clips,
    ProjectSettings,
    EditorSettings,
}

impl PageId {
    pub const ALL: [PageId; 8] = [
        PageId::Map,
        PageId::Script,
        PageId::Graph,
        PageId::Tiles,
        PageId::Tilesets,
        PageId::Clips,
        PageId::ProjectSettings,
        PageId::EditorSettings,
    ];

    /// The page a mode belongs to. `None` for a window, which lies over
    /// whatever page was there.
    pub fn of(mode: &EditorMode) -> Option<PageId> {
        Some(match mode {
            EditorMode::Paint(_)
            | EditorMode::Inspect
            | EditorMode::Select { .. }
            | EditorMode::Paste
            | EditorMode::PlaceSpawn(_) => PageId::Map,
            EditorMode::Script => PageId::Script,
            EditorMode::Graph => PageId::Graph,
            EditorMode::PaletteEditor => PageId::Tiles,
            EditorMode::Tilesets => PageId::Tilesets,
            EditorMode::ClipEditor => PageId::Clips,
            EditorMode::ProjectSettings => PageId::ProjectSettings,
            EditorMode::EditorSettings => PageId::EditorSettings,
            EditorMode::Prompt(_) | EditorMode::Question(_) | EditorMode::OpenLevel => return None,
        })
    }

    /// What its layout is called in the user's preferences.
    pub fn word(self) -> &'static str {
        match self {
            PageId::Map => "map",
            PageId::Script => "script",
            PageId::Graph => "graph",
            PageId::Tiles => "tiles",
            PageId::Tilesets => "tilesets",
            PageId::Clips => "clips",
            PageId::ProjectSettings => "project settings",
            PageId::EditorSettings => "editor settings",
        }
    }

    /// The tab at the top right that is lit. As in the pictures: the tiles, the
    /// tilesets and the clips are parts of the map, and settings of nothing.
    pub fn tab(self) -> Option<Page> {
        match self {
            PageId::Map | PageId::Tiles | PageId::Tilesets | PageId::Clips => Some(Page::Map),
            PageId::Script => Some(Page::Script),
            PageId::Graph => Some(Page::Graph),
            PageId::ProjectSettings | PageId::EditorSettings => None,
        }
    }

    /// Its panels, each with its title and its place in the standard layout.
    /// Tabs in one place stand in this order, the first one in front.
    pub fn panels(self) -> &'static [(PanelId, &'static str, Place)] {
        match self {
            PageId::Map => &[
                (PanelId::Hierarchy, "Hierarchy", Place::LeftTop),
                (PanelId::Palette, "Palette", Place::LeftBottom),
                (PanelId::Inspector, "Inspector", Place::RightTop),
                (PanelId::FileBrowser, "Files", Place::Bottom),
                (PanelId::Console, "Console", Place::Bottom),
            ],
            PageId::Script => &[
                (PanelId::Hierarchy, "Hierarchy", Place::LeftTop),
                (PanelId::FileBrowser, "Files", Place::LeftBottom),
                (PanelId::Inspector, "Inspector", Place::RightTop),
                (PanelId::Console, "Console", Place::Bottom),
            ],
            PageId::Graph => &[
                (PanelId::Hierarchy, "Hierarchy", Place::LeftTop),
                (PanelId::Palette, "Nodes", Place::LeftBottom),
                (PanelId::Inspector, "Inspector", Place::RightTop),
                (PanelId::Console, "Console", Place::Bottom),
                (PanelId::FileBrowser, "Files", Place::Bottom),
            ],
            PageId::Tiles => &[
                (PanelId::Palette, "Palette", Place::LeftTop),
                (PanelId::Inspector, "Inspector", Place::RightTop),
            ],
            PageId::Tilesets => &[
                (PanelId::Hierarchy, "Tilesets", Place::LeftTop),
                (PanelId::Palette, "Pictures", Place::LeftBottom),
                (PanelId::Inspector, "Inspector", Place::RightTop),
            ],
            PageId::Clips => &[
                (PanelId::Hierarchy, "Clips", Place::LeftTop),
                (PanelId::Palette, "Frames", Place::Bottom),
                (PanelId::Inspector, "Inspector", Place::RightTop),
            ],
            PageId::ProjectSettings => &[(PanelId::Hierarchy, "Project settings", Place::LeftTop)],
            _ => &[],
        }
    }

    /// How much of the left side its upper panel gets at first, from 0 to 1.
    pub fn left_split(self) -> f32 {
        match self {
            PageId::Tilesets => 0.22,
            PageId::Script => 0.19,
            _ => 0.415,
        }
    }

    /// How high the panels under its work area are at first.
    pub fn bottom_high(self) -> f32 {
        match self {
            PageId::Clips => 200.0,
            PageId::Script => 118.0,
            PageId::Graph => 146.0,
            _ => 176.0,
        }
    }

    /// How much of the work area its own tabs and tools take, at the top.
    pub fn strips(self) -> f32 {
        match self {
            PageId::Map | PageId::Script => MAP_STRIPS,
            PageId::Tilesets | PageId::Clips | PageId::Graph => BAR,
            _ => 0.0,
        }
    }

    /// Whether the work area is made of the UI kit. The map, the text of a script
    /// and the nodes of a graph are not, and take the mouse and the keyboard themselves.
    pub fn is_kit(self) -> bool {
        !matches!(self, PageId::Map | PageId::Script | PageId::Graph)
    }
}

impl EditorState {
    /// The page on the screen, which is also there under a window.
    pub fn page(&self) -> PageId {
        self.page
    }

    /// Goes to the page that `mode` is about now, with its panels.
    pub(super) fn settle_page(&mut self) {
        let Some(page) = PageId::of(&self.mode).filter(|page| *page != self.page) else { return };
        // What was half typed on the old page counts as entered.
        self.enter_typed_text();
        self.kit.blur();
        self.context = None;
        self.layers_open = false;
        self.tile_colour = Default::default();
        match self.page {
            PageId::Tilesets => self.leave_tileset(),
            PageId::Clips => self.leave_clip(),
            PageId::Graph => self.leave_graph(),
            _ => {}
        }
        if (self.page == PageId::Tiles) != (page == PageId::Tiles) {
            self.palette.turn_search();
        }
        self.panels.cancel_drag();
        self.remember_layout();

        let mut panels = self.other_panels.remove(&page).unwrap_or_else(|| {
            let mut panels = PanelManager::for_page(page);
            // Before step 1-17 this page had only the Console and Files, both at the
            // bottom. A layout from then says nothing about the page as it is now.
            let is_old = |l: &SavedLayout| {
                page == PageId::Script && !l.panels.iter().any(|p| p.name == "hierarchy")
            };
            if let Some(layout) = self.prefs.layouts.get(page.word()).filter(|l| !is_old(l)) {
                panels.restore(layout);
            }
            panels
        });
        let ((w, h), unit) = (self.panels.screen_size_pt(), self.panels.unit());
        panels.apply_layout(w, h, unit);
        let before = std::mem::replace(&mut self.panels, panels);
        self.other_panels.insert(self.page, before);
        self.page = page;
    }

    /// The panels of the map, wherever the user is. Moving the map to a cell
    /// needs its size, also when that is asked for from another page.
    pub(super) fn map_panels(&self) -> &PanelManager {
        match self.page {
            PageId::Map => &self.panels,
            _ => self.other_panels.get(&PageId::Map).unwrap_or(&self.panels),
        }
    }

    /// Shows what the Console says. From a page that has none, on the map.
    pub(super) fn show_console(&mut self) {
        if self.panels.has(PanelId::Console) {
            self.panels.show(PanelId::Console);
        } else if let Some(map) = self.other_panels.get_mut(&PageId::Map) {
            map.show(PanelId::Console);
            self.mode = EditorMode::Paint(ToolKind::Paint);
        }
    }

    /// Whether the map is on the screen and can be worked on, which it is not on
    /// another page and under a window.
    pub(super) fn is_on_map(&self) -> bool {
        matches!(
            self.mode,
            EditorMode::Paint(_)
                | EditorMode::Inspect
                | EditorMode::Select { .. }
                | EditorMode::Paste
        )
    }

    /// Whether an action would do anything here and now. In the menus, those
    /// that would not are grey, and their keys do nothing either.
    ///
    /// There is no "all others" in this list on purpose. Whoever adds an action
    /// has to say where it works.
    pub(super) fn can_do(&self, action: &ToolbarAction) -> bool {
        use ToolbarAction::*;
        let map = self.is_on_map();
        match action {
            // ── About the document the page shows ────────────────────────────
            Undo => self.has_history() && self.undo_len() > 0,
            Redo => self.has_history() && self.redo_len() > 0,
            // The user's own settings are saved as soon as they are changed.
            Save => self.page != PageId::EditorSettings,

            // ── About the map, the level on it, or how it is drawn ───────────
            EnterPaste => map && !self.clipboard.is_empty(),
            Duplicate | Delete => map && self.selected_thing().is_some(),
            SetTool(_) | EnterInspect | EnterCopy | EnterCut | PasteFlipX | PasteFlipY
            | PasteTurnLeft | PasteTurnRight | Cancel | SetLayer(_) | PickTile(_) | EditTile(_)
            | SetBrushSize(_) | ToggleLayerShown(_) | ToggleLayerLocked(_) | ToggleSolid
            | ToggleTrigger | EditTag | AttachScript | EditExit | EditScriptOf(_)
            | EditGraphOf(_) | FocusOn(_) | DuplicateOf(_) | Remove(_) | MakeObject(..)
            | AddObjectAt(..) | AddObject(_) | AddSpawnAt(..) | PasteAt(..) | AddNamedSpawn
            | RenameLevel | ResizeLevel | CollisionLayers | ToggleGrid | TogglePhysics
            | ResetView | SaveAs | CloseLevel(_) | CloseOtherLevels(_) => map,

            // Only a player can start somewhere else.
            PlayFromHere | PlayAt(..) => map && self.level.grid.player().is_some(),

            // ── About the tile that is being edited ──────────────────────────
            CopyTile | NewGroup => self.page == PageId::Tiles,
            DeleteTile => self.page == PageId::Tiles && self.palette.len() > 1,

            // ── About the pictures of a tileset ──────────────────────────────
            NamePicture(_) | AddPictures { .. } | ShowOpenTileset(_) | CloseTileset(_) => {
                self.page == PageId::Tilesets
            }
            RemovePicture => self.page == PageId::Tilesets && self.tileset.picked_at().is_some(),

            // ── About the clip that is shown ─────────────────────────────────
            NewClip | ShowOpenClip(_) | AddClipToPalette | DuplicateClip { .. } => {
                self.page == PageId::Clips
            }

            // ── About the scripts that are open ──────────────────────────────
            ShowOpenScript(_) | ShowScriptFile(_) | CloseScript(_) => self.page == PageId::Script,

            // ── About the graph on the page ──────────────────────────────────
            AddNode { .. } | TidyGraph => matches!(self.mode, EditorMode::Graph),

            // ── About the panels of this page ────────────────────────────────
            ToggleInspector => self.panels.has(PanelId::Inspector),
            ToggleConsole | ClearConsole => self.panels.has(PanelId::Console),
            TogglePalette => self.panels.has(PanelId::Palette),
            ToggleHierarchy => self.panels.has(PanelId::Hierarchy),
            ToggleFileBrowser => self.panels.has(PanelId::FileBrowser),
            ResetLayout | ReopenPanels => self.panels.all().next().is_some(),
            MovePanel(id, _)
            | FloatPanel(id)
            | ShrinkPanel(id)
            | ClosePanel(id)
            | CloseOtherPanels(id) => self.panels.has(*id),

            // ── These go to what they are about, or ask in a window ──────────
            ShowMap | ShowGraph | ShowScript | EditorSettings | ProjectSettings | ImportTileset
            | OpenTilesets | ShowTileset(_) | OpenClipEditor | ShowClip(_) | OpenLevel
            | OpenFile(_) | ShowLevel(_) | ShowOpenLevel(_) | NewLevel | NewScript | NewScene
            | NewFolder | DeleteFile(_) | SaveAll | Export | Play | CloseProject | OpenDocs
            | ToggleHelp => true,

            // ── The page they are on is the only place that asks for them ────
            SetTheme(_) | SetUiScale(_) => self.page == PageId::EditorSettings,
        }
    }

    /// Whether Undo has something to be about: the document on the screen.
    fn has_history(&self) -> bool {
        match self.page {
            PageId::Map => self.is_on_map(),
            // Those are saved as soon as they are changed.
            PageId::EditorSettings => false,
            // For the graph they are the level's steps, and `step_graph` looks
            // whether the next one is about it.
            PageId::Graph
            | PageId::Script
            | PageId::Tiles
            | PageId::Tilesets
            | PageId::Clips
            | PageId::ProjectSettings => PageId::of(&self.mode).is_some(),
        }
    }
}
