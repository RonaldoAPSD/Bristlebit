// editor/ui/frame.rs — UiFrame: one pass produces both drawing and
// hit-testing (Phase 7 Part 1d, docs/bristlebit-phase7-plan.md).
//
// THE BUG THIS STRUCTURALLY CLOSES (defect E5, docs/bristlebit-refactor-plan.md):
// before this, a panel's title bar, close button, and resize handle were
// each drawn by one piece of code (`draw_panel_chrome`) and hit-tested by a
// SEPARATE piece of code (`Panel::on_title_bar`/`on_close_btn`/
// `on_resize_handle`) that recomputed the same rect from scratch, by
// convention, with no compiler-enforced link between the two. The close
// button was a real, live instance of exactly this: `draw_panel_chrome`
// drew `"[X]"` at one cell offset, while `on_close_btn`'s hitbox covered a
// DIFFERENT (one-cell-shifted) range — a bug that could only be found by
// reading both functions side by side, not by anything the type system
// could catch. Every one of the old bugs in `Issues.txt` was this same
// class: a click landing somewhere other than where the thing was drawn.
//
// THE FIX: a widget's rect is registered at the exact point it's drawn —
// `UiFrame::push` takes literally the same `UiRect` value the draw call
// just used, not a recomputed copy. There is only one rect. A widget can
// no longer drift out of sync with its own hitbox, because there's nothing
// left to drift apart from.
//
// THE ONE-FRAME LAG, AND WHY IT'S FINE: `Engine::run()`'s per-frame order
// is `update()` (reads input) then `render()` (draws, and — after this
// step — populates `UiFrame`). That means an `update()` call always reads
// the `UiFrame` `render()` populated on the PREVIOUS frame, not the one
// about to be drawn this frame. This is harmless here: panel geometry only
// changes in response to input in the first place (a drag, a resize, a
// dock-side reflow), so "this frame's hit-test reflects last frame's
// layout" is indistinguishable from "this frame's hit-test reflects this
// frame's layout" to a human clicking at 60fps — the layout was already
// stable by the time a frame that could observe a change even renders.
//
// MIGRATION ORDER (this phase's own plan, Part 1d): panel chrome and tabs
// first (this step — E5's actual site), then the toolbar, then palette
// entries, then inspector rows, each independently verifiable by clicking
// things. `WidgetId` grows one variant at a time as each of those lands.

use super::rect::UiRect;
use super::types::{HierarchySelection, MenuKind, Page, PanelId};
use crate::editor::panel::Gap;
use crate::editor::PaletteField;

/// Identifies one interactive chrome element a frame's draw pass registered
/// a hit rect for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WidgetId {
    /// All of a panel, pushed before everything in it. Without it, a click on
    /// an empty spot of a floating panel would find the panel underneath.
    PanelBody(PanelId),
    TitleBar(PanelId),
    CloseBtn(PanelId),
    /// The lower right corner of a floating panel, which makes it bigger.
    ResizeHandle(PanelId),
    Tab(PanelId),
    /// The name of a panel that is shrunk to the edge.
    EdgeTab(PanelId),
    /// The strip those names are in.
    EdgeStrip,
    /// The gap between two areas, which moves.
    Gap(Gap),
    /// The title bar and the menu bar, all of them. What is on them is pushed
    /// after it, and so is found first.
    MenuBar,
    PageTab(Page),
    PlayButton,
    /// Above the map: a tab for each open level, the tools in their order, the
    /// size of the brush, and the list of layers.
    LevelTab(u32),
    NewLevelTab,
    Tool(usize),
    BrushSmaller,
    BrushBigger,
    LayersButton,
    LayerRow(u8),
    LayerShown(u8),
    LayerLocked(u8),
    StatusBar,
    /// Step 1-16: the window of File > Open Level.
    OpenLevelBox,
    /// Edit > Editor Settings: the list of themes, and the sizes in their order.
    SettingsTheme,
    SettingsSize(usize),
    /// The name of a menu ("File", "Edit", …).
    MenuLabel(MenuKind),
    /// A line of the open menu, by its place in `menu_entries`.
    MenuItem(MenuKind, usize),
    /// The palette panel's search field.
    PaletteSearchBar,
    /// Its two ways to show the tiles.
    PaletteList,
    PalettePictures,
    /// The palette's "[+ New]" button.
    PaletteNewBtn,
    /// The palette's "[ Edit ]" button.
    PaletteEditBtn,
    /// One row (header or item) of the palette list, by index into
    /// `TilePalette::build_layout()` — same "index, not the resolved value"
    /// reasoning as `MenuItem`.
    PaletteRow(usize),
    /// One field of the Inspector, for the player as well as for a tile. The
    /// UI kit answers the clicks on it; its place is kept so that tests can
    /// find it (`impl_render/inspector.rs`, `inspector_place`).
    InspectorRow(InspectorField),
    /// A question's tick box, button and [X] (editor/questions.rs), each by
    /// its number in the question's own list.
    QuestionTick(usize),
    /// A window (`editor/windows/`), its buttons from the left, and its fields.
    Window,
    WindowButton(usize),
    WindowText,
    WindowWidth,
    WindowHeight,
    /// 7C-1: the advanced color picker modal's title-bar close button.
    ColorPickerClose,
    /// 7C-1: the advanced color picker's hue bar. Unlike every other
    /// widget above, this one is a continuous drag area, not a discrete
    /// click target — the input handler reads this widget's own registered
    /// rect back via `UiFrame::rect_of` to turn a mouse position into a hue
    /// percentage, instead of recomputing the bar's origin independently of
    /// `draw_color_picker_modal` (the exact class of bug E5 names).
    ColorPickerHueBar,
    /// 7C-1: the advanced color picker's saturation/value map — same
    /// continuous-drag reasoning as `ColorPickerHueBar`.
    ColorPickerSvMap,
    /// 7C-1: the advanced color picker's Apply button.
    ColorPickerApply,
    /// Step 8-2: the tileset importer's text fields (click to focus).
    ImporterField(crate::editor::importer::ImportField),
    /// Step 8-2: the importer's sheet preview — one continuous area, like
    /// `ColorPickerHueBar`; the input side maps a click back to a cell.
    ImporterSheet,
    ImporterImport,
    ImporterCancel,
    /// Step 9-6: a row of the Project Settings dialog, and its Close.
    ProjectSettingsRow(crate::editor::project_settings::ProjectField),
    /// A line of the list beside them.
    SettingsBox(crate::editor::project_settings::SettingsBox),
    /// Step 8-3: the clip editor's widgets — a saved clip in its list (by
    /// index into the project's clips, name order), its text fields, the
    /// loop toggle, the tileset switcher, the sheet (one continuous area;
    /// the input side maps a click back to a region), one frame of the
    /// strip (by index), and its buttons.
    ClipListRow(usize),
    ClipNew,
    ClipField(crate::editor::clip_editor::ClipField),
    ClipLoop,
    ClipTilesetCycle,
    ClipSheet,
    ClipFrame(usize),
    ClipMoveLeft,
    ClipMoveRight,
    ClipDeleteFrame,
    ClipPlay,
    ClipSave,
    ClipAddToPalette,
    ClipClose,
    /// 7C-1: the advanced color picker's Cancel button.
    ColorPickerCancel,
    /// 7C-1: one swatch of the palette editor's foreground/background color
    /// grid, by `(is_fg, index into ui::widgets::PALETTE_COLORS)`.
    PaletteEditorSwatch {
        is_fg: bool,
        index: usize,
    },
    /// R65 (§3 in the master plan, 7D-3 checkpoint 4): the palette editor
    /// modal's own title-bar close button — was hit-tested by comparing
    /// `mouse.cell_y == my` against `mx + mw - 4..mx + mw - 1` (integer
    /// cells), independently of where `draw_palette_editor_modal` actually
    /// draws `"[X]"` in real px.
    PaletteEditorClose,
    /// R65: the whole Name/Glyph/Tag row a click anywhere on it focuses for
    /// typing — was `mouse.cell_y == my + N` for a fixed `N` per field,
    /// independently of the field's own drawn row.
    PaletteEditorField(PaletteField),
    /// R65: the Solid or Trigger toggle text — was a fixed `cx..cx+10`/
    /// `cx+13..cx+25` cell range on one shared row, independently of each
    /// toggle's own measured label width.
    PaletteEditorToggle {
        is_solid: bool,
    },
    /// R65: the foreground or background "custom color" label that opens
    /// the advanced color picker — was a fixed `cx..cx+30` cell range,
    /// independently of the label's own measured width.
    PaletteEditorCustomColor {
        is_fg: bool,
    },
    /// R65: the palette editor's "[ Save & Close ]" button — was a fixed
    /// `mx+2..mx+20` cell range on the bottom row.
    PaletteEditorSaveClose,
    /// R65: the palette editor's "[ Delete ]" button — was a fixed
    /// `mx+22..mx+34` cell range on the bottom row.
    PaletteEditorDelete,
    /// 7C-1: one row of an open right-click context menu, by index into
    /// `ContextMenu::items` — same "index, not the resolved value"
    /// reasoning as `MenuItem`.
    ContextMenuRow(usize),
    /// 7C-1: one row of the node graph's "Add Node" palette, by index into
    /// `graph_ui::palette_entries()` — covers header rows too (they're
    /// pushed but never selectable, so a click on one still resolves to
    /// "inside the palette, no-op" rather than "outside the palette,
    /// close"), matching what the removed manual arithmetic did.
    GraphPaletteRow(usize),
    /// 7C-1: one row of the Hierarchy panel — the player, or an extra spawn
    /// by index.
    HierarchyRow(HierarchySelection),
    /// A group, by its place in the list.
    HierarchyBranch(usize),
    /// 7C-1: one row of the File Browser panel, by index into
    /// `EditorState::file_browser_files`.
    FileBrowserRow(usize),
    ConsoleShow(crate::editor::ConsoleFilter),
    ConsoleClear,
    /// 7C-1: `StartScreen`'s main menu, by index into `MENU_LABELS`.
    StartMenuItem(usize),
    /// 7C-1: `StartScreen`'s new-project folder browser, by absolute index
    /// into `StartScreen::fb_entries` (not a visible-row offset).
    StartFolderItem(usize),
    /// 7C-1: `StartScreen`'s open-project and level-picker browsers (they
    /// share one draw function, `draw_browser`, so one widget id covers
    /// both — never ambiguous, since only one screen renders per frame), by
    /// absolute index into whichever list is showing.
    StartBrowserItem(usize),
    /// 7C-1: `StartScreen`'s new-project template/loop cards — both
    /// screens (`NewLoop`/`NewTemplate`) share this one variant
    /// the same way `StartBrowserItem` is shared, since `draw_card_wizard`
    /// and `draw_template_step` use identical card geometry.
    StartTemplateItem(usize),
}

/// See `WidgetId::InspectorRow`. `ui/panels/inspector.rs` says which subject
/// shows which.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum InspectorField {
    /// The title of a part that folds.
    Section(&'static str),
    Glyph,
    Sprite,
    Fg,
    Bg,
    Clip,
    Solid,
    Trigger,
    CameraFollow,
    ColliderW,
    ColliderH,
    Layer,
    /// The layers it bumps into.
    Mask,
    ActorToggle,
    ActorPhysics,
    ActorSpeed,
    ActorController,
    TintAware,
    TintAsleep,
    /// The nth stat, in name order.
    ActorStat(u16),
    ActorStatAdd,
    Tag,
    Exit,
    /// The spawn point an exit leads to.
    ExitSpawn,
    Script,
    ScriptOpen,
    GraphBtn,
    /// In the box that opens for a colour.
    ColourCode,
    ColourDone,
}

pub struct UiHit {
    pub id: WidgetId,
    pub rect: UiRect,
}

/// One frame's worth of (widget, rect) pairs, in draw order. Cleared once
/// at the start of every `render()` call, then rebuilt as that pass draws;
/// queried by the FOLLOWING frame's `update()` call — see this module's
/// header comment for why that one-frame lag doesn't matter here.
#[derive(Default)]
pub struct UiFrame {
    hits: Vec<UiHit>,
    /// What is drawn now is cut off outside this, and so are its hit rects.
    clip: Option<UiRect>,
}

impl UiFrame {
    pub fn new() -> Self {
        UiFrame::default()
    }

    /// Call once at the very start of a render pass, before any drawing.
    pub fn clear(&mut self) {
        self.hits.clear();
        self.clip = None;
    }

    /// Set together with the painter's own clip: what is not on the screen
    /// cannot be clicked either (R162).
    pub fn clip(&mut self, to: Option<UiRect>) {
        self.clip = to;
    }

    /// Register `rect` as `id`'s hit target. Call this at the exact point
    /// something is drawn, passing the exact rect the draw call just used
    /// — never a value recomputed independently. That discipline is the
    /// entire point of this type; see this module's header comment.
    pub fn push(&mut self, id: WidgetId, rect: UiRect) {
        let rect = match self.clip {
            None => rect,
            Some(c) => {
                let (x, y) = (rect.x.max(c.x), rect.y.max(c.y));
                let (w, h) = (rect.right().min(c.right()) - x, rect.bottom().min(c.bottom()) - y);
                if w <= 0.0 || h <= 0.0 {
                    return;
                }
                UiRect::new(x, y, w, h)
            }
        };
        self.hits.push(UiHit { id, rect });
    }

    /// The topmost widget at pixel `(px, py)`, or `None`. Hits are pushed
    /// in draw order (back-to-front — panels are drawn via
    /// `PanelManager::in_draw_order`, lowest z first, and a panel's own
    /// sub-widgets are pushed in the order they are drawn),
    /// so the LAST push containing the point is the topmost. This is also
    /// how a more specific widget nested inside a broader one (the close
    /// button sitting inside the title bar's own row) wins: as long as the
    /// specific one is pushed after the broader one, it's found first here.
    pub fn hit(&self, px: f32, py: f32) -> Option<WidgetId> {
        self.hits.iter().rev().find(|h| h.rect.contains(px, py)).map(|h| h.id)
    }

    /// The rect most recently pushed under `id`, or `None` if nothing this
    /// frame registered it. 7C-1 (master plan §5.3): exists for continuous
    /// drag widgets (the advanced color picker's hue bar and SV map) that
    /// need their own drawn origin back to convert a mouse position into a
    /// percentage — `hit` alone only says WHICH widget was clicked, not
    /// where its rect actually is, and recomputing that origin a second
    /// time in the input handler is exactly the drift risk E5 names.
    pub fn rect_of(&self, id: WidgetId) -> Option<UiRect> {
        self.hits.iter().rev().find(|h| h.id == id).map(|h| h.rect)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hit_returns_none_on_an_empty_frame() {
        let frame = UiFrame::new();
        assert_eq!(frame.hit(10.0, 10.0), None);
    }

    #[test]
    fn hit_finds_a_widget_whose_rect_contains_the_point() {
        let mut frame = UiFrame::new();
        frame.push(WidgetId::TitleBar(PanelId::Inspector), UiRect::new(0.0, 0.0, 100.0, 20.0));
        assert_eq!(frame.hit(50.0, 10.0), Some(WidgetId::TitleBar(PanelId::Inspector)));
        assert_eq!(frame.hit(150.0, 10.0), None, "outside every pushed rect must miss");
    }

    #[test]
    fn hit_returns_the_topmost_last_pushed_widget_when_rects_overlap() {
        // Exactly the close-button-inside-title-bar case: a later, more
        // specific push must win over an earlier, broader one that also
        // contains the same point.
        let mut frame = UiFrame::new();
        frame.push(WidgetId::TitleBar(PanelId::Inspector), UiRect::new(0.0, 0.0, 100.0, 20.0));
        frame.push(WidgetId::CloseBtn(PanelId::Inspector), UiRect::new(80.0, 0.0, 20.0, 20.0));
        assert_eq!(frame.hit(90.0, 10.0), Some(WidgetId::CloseBtn(PanelId::Inspector)), "the more specific, later-pushed close button must win over the broader title bar underneath it");
        assert_eq!(
            frame.hit(10.0, 10.0),
            Some(WidgetId::TitleBar(PanelId::Inspector)),
            "outside the close button's rect, the title bar still wins"
        );
    }

    #[test]
    fn hit_prefers_a_later_pushed_panel_over_an_earlier_one_at_the_same_point() {
        // Two unrelated, fully overlapping panels — the one drawn later
        // (higher z, per PanelManager::in_draw_order) must win.
        let mut frame = UiFrame::new();
        frame.push(WidgetId::TitleBar(PanelId::Console), UiRect::new(0.0, 0.0, 50.0, 20.0));
        frame.push(WidgetId::TitleBar(PanelId::Palette), UiRect::new(0.0, 0.0, 50.0, 20.0));
        assert_eq!(frame.hit(10.0, 10.0), Some(WidgetId::TitleBar(PanelId::Palette)));
    }

    #[test]
    fn clear_removes_every_previously_pushed_hit() {
        let mut frame = UiFrame::new();
        frame.push(WidgetId::ResizeHandle(PanelId::Console), UiRect::new(0.0, 0.0, 10.0, 10.0));
        frame.clear();
        assert_eq!(
            frame.hit(5.0, 5.0),
            None,
            "a cleared frame must not remember last frame's hits"
        );
    }

    #[test]
    fn rect_of_returns_the_exact_rect_a_widget_was_pushed_with() {
        let mut frame = UiFrame::new();
        frame.push(WidgetId::ColorPickerHueBar, UiRect::new(12.0, 34.0, 288.0, 20.0));
        assert_eq!(
            frame.rect_of(WidgetId::ColorPickerHueBar),
            Some(UiRect::new(12.0, 34.0, 288.0, 20.0))
        );
    }

    #[test]
    fn rect_of_returns_none_for_a_widget_never_pushed_this_frame() {
        let frame = UiFrame::new();
        assert_eq!(frame.rect_of(WidgetId::ColorPickerSvMap), None);
    }
}
