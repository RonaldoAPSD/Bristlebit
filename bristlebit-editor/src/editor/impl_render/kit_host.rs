// editor/impl_render/kit_host.rs — the UI kit inside the editor: its scale, and
// which part of the screen its mouse and keyboard are in.
//
// The kit's units are the pixels of the agreed pictures, and at the usual scale
// two of them make one old unit. `kit_rect` goes from old to new.

use bristlebit::mouse::MouseState;
use bristlebit::renderer::{DrawSurface, UiPainter, UiSpace};
use bristlebit_sim::math::Rect;

use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui::{UiRect, STATUS_BAR, TOP_BARS};
use super::super::{EditorMode, EditorState};

/// What the kit calls the inside of a panel (`KitState::zone`).
pub(in crate::editor) fn zone_name(id: PanelId) -> &'static str {
    match id {
        PanelId::Viewport => "Map",
        PanelId::Hierarchy => "Hierarchy",
        PanelId::Palette => "Palette",
        PanelId::Inspector => "Inspector",
        PanelId::Console => "Console",
        PanelId::FileBrowser => "Files",
    }
}

impl EditorState {
    /// Sets the kit's scale.
    pub(super) fn fit_kit(&mut self, renderer: &dyn DrawSurface, ui_scale: f32) {
        // Never smaller than in the pictures: the letters could not be read.
        let scale = (ui_scale / 2.0).max(1.0);
        self.kit_space = UiSpace::from_surface(renderer, scale);
    }

    /// How many old units one of the kit's is.
    pub(super) fn kit_unit(&self) -> f32 {
        self.kit_space.pt_to_logical() / self.ui_space.pt_to_logical()
    }
    pub(in crate::editor) fn kit_rect(&self, r: UiRect) -> Rect {
        let k = self.kit_unit();
        Rect::new(r.x / k, r.y / k, r.w / k, r.h / k)
    }
    pub(in crate::editor) fn to_ui_rect(&self, r: Rect) -> UiRect {
        let k = self.kit_unit();
        UiRect::new(r.x * k, r.y * k, r.w * k, r.h * k)
    }

    /// Whether the kit's parts can be used: not while a menu or a dialog is
    /// open over them.
    pub(in crate::editor) fn kit_is_live(&self) -> bool {
        matches!(
            self.mode,
            EditorMode::Paint(_)
                | EditorMode::Inspect
                | EditorMode::Select { .. }
                | EditorMode::Paste
                | EditorMode::Script
                | EditorMode::Graph
                | EditorMode::PaletteEditor
                | EditorMode::Tilesets
                | EditorMode::ClipEditor
                | EditorMode::ProjectSettings
                | EditorMode::OpenLevel
                | EditorMode::Prompt(_)
                | EditorMode::Question(_)
                | EditorMode::EditorSettings
        )
    }

    /// The panel that is on top at this place, in points, if it is made of the
    /// kit there: every panel is, and of the work area what `PageId::is_kit` says,
    /// or only the strips above it. The one answer to "whose is this press", for
    /// drawing and for input.
    pub(in crate::editor) fn kit_panel_at(&self, px: f32, py: f32) -> Option<PanelId> {
        let work_is_kit = self.page.is_kit() || self.is_on_map_strips(px, py);
        let is_kit = |id: &PanelId| *id != PanelId::Viewport || work_is_kit;
        self.panels.panel_at(px, py).filter(is_kit)
    }
    /// The level tabs and the tools are the map panel's, but they are not the map.
    pub(in crate::editor) fn is_on_map_strips(&self, px: f32, py: f32) -> bool {
        self.panels.panel_at(px, py) == Some(PanelId::Viewport)
            && py < self.panels.viewport().content_rect().y
    }

    /// Whether the mouse is on the title bar, the menus or the status bar.
    pub(in crate::editor) fn is_on_bars(&self, mouse: &MouseState) -> bool {
        let (_, y) = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let (_, high) = self.kit_space.screen_pt();
        mouse.in_bounds && (y < TOP_BARS || y >= high - STATUS_BAR)
    }

    pub(super) fn begin_kit(&mut self, mouse: &MouseState) {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let dragging = self.asset_drag.is_some() || self.map_drag.is_some();
        let free = self.kit_is_live() && !dragging && !self.panels.is_moving();
        let window = PageId::of(&self.mode).is_none();
        let on_bars = self.is_on_bars(mouse);
        self.kit_mouse_on_bars = free && on_bars && !window;
        self.kit_mouse_in = self.kit_panel_at(px, py).filter(|_| free && !window && !on_bars);
        self.kit.begin(self.kit_mouse_in.is_some() || self.kit_mouse_on_bars || free && window);
    }
    /// Before the inside of a panel is placed: its parts get the mouse only if
    /// no other panel lies over them, and Tab goes round inside it. The strips
    /// above the map leave the keyboard to the map.
    pub(super) fn enter_zone(&mut self, id: PanelId) {
        let keys = id != PanelId::Viewport || self.page.is_kit();
        self.kit.zone(zone_name(id), self.kit_mouse_in == Some(id), keys);
    }
    pub(super) fn finish_kit(&mut self, painter: &mut UiPainter) {
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        self.kit.finish(&mut painter, self.font.as_mut());
        if let Some(text) = self.kit.copied.take() {
            Self::sync_os_clipboard_copy(&text);
        }
    }
}
