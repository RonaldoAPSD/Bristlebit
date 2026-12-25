// editor/impl_render/map_strips.rs — the two strips above the map: a tab for
// each open level, and the tools with the layer list. As in docs/ui/01-map.png
// and 30-moving-panels.png.

use bristlebit::kit::style::{BAR, LINE, PAD, ROW};
use bristlebit::kit::{Response, Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::layers::{layer_name, LayerLocks, LAYERS};
use super::super::panel::PanelId;
use super::super::ui::{ToolKind, ToolbarAction, WidgetId, TOOL_STRIP};
use super::super::{EditorMode, EditorState};

/// Beside the name on a tab.
const TAB_SIDE: f32 = 12.0;
/// The biggest brush.
pub(in crate::editor) const BIGGEST_BRUSH: usize = 9;
/// The layer list, and where its columns are.
const LIST: (f32, f32) = (276.0, 34.0 + ROW * LAYERS as f32 + 8.0);
const SHOW: f32 = 143.0;
const LOCK: f32 = 215.0;

/// The tools in the order of picture 01. The strip has shorter names for two of
/// them than the menu.
const TOOLS: [(&str, ToolbarAction); 6] = [
    ("Select", ToolbarAction::EnterInspect),
    ("Brush", ToolbarAction::SetTool(ToolKind::Paint)),
    ("Rect", ToolbarAction::SetTool(ToolKind::Rect)),
    ("Line", ToolbarAction::SetTool(ToolKind::Line)),
    ("Fill", ToolbarAction::SetTool(ToolKind::Fill)),
    ("Erase", ToolbarAction::SetTool(ToolKind::Erase)),
];

impl EditorState {
    /// The tool that is lit on the strip. Under a window it is the one that comes back
    /// when the window closes (R224).
    pub fn lit_tool(&self) -> Option<ToolbarAction> {
        match self.mode_beneath() {
            EditorMode::Inspect => Some(ToolbarAction::EnterInspect),
            EditorMode::Paint(tool) => Some(ToolbarAction::SetTool(*tool)),
            _ => None,
        }
    }

    pub(super) fn draw_map_strips(&mut self, painter: &mut UiPainter) {
        let style = Style::from_theme(&self.theme);
        let map = self.panels.viewport();
        let (all, content) = (self.kit_rect(map.rect), self.kit_rect(map.content_rect()));
        let tabs = Rect::new(all.x, all.y, all.w, BAR);
        let strip = Rect::new(all.x, all.y + BAR, all.w, TOOL_STRIP);
        let area = Rect::new(all.x, all.y, all.w, (content.y - all.y).max(0.0));

        let front = self.level.front();
        let levels: Vec<(u32, String, bool)> = self
            .level
            .iter()
            .map(|(n, doc)| {
                let star = if doc.is_unsaved() { " *" } else { "" };
                (n, format!("{}{star}", doc.grid.name), Some(n) == front)
            })
            .collect();
        let tool = self.lit_tool();
        let (size, active, layers) = (self.brush_size, self.active_layer, self.level.layers);
        let (mut list_open, was_open) = (self.layers_open, self.layers_were_open);

        self.enter_zone(PanelId::Viewport);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "map", area);
        ui.fill(area, style.panel);
        let mut asked;
        let mut places = Vec::new();

        // ── A tab for each level ──────────────────────────────────────────────
        let (shown, plus, tab_places) = tab_strip(&mut ui, tabs, &levels, Some("New level"));
        asked = shown.map(ToolbarAction::ShowOpenLevel);
        if plus.clicked {
            asked = Some(ToolbarAction::NewLevel);
        }
        places.extend(tab_places.into_iter().map(|(n, r)| (WidgetId::LevelTab(n), r)));
        places.push((WidgetId::NewLevelTab, plus.rect));
        // ── The tools ─────────────────────────────────────────────────────────
        let row = Rect::new(strip.x + PAD, strip.y + 3.0, (strip.w - 2.0 * PAD).max(0.0), ROW);
        let button = format!("[{} v]", layer_name(active));
        let button_w = ui.width(&button);
        let button_at = Rect::new(row.x + row.w - button_w, row.y, button_w, ROW);
        let tools = Rect::new(row.x, row.y, (row.w - button_w - PAD).max(0.0), ROW);
        ui.inside(tools, |ui| {
            ui.row(ROW, |ui| {
                let letter = ui.letters(1);
                for (n, (name, action)) in TOOLS.iter().enumerate() {
                    if n > 0 {
                        ui.space(letter);
                    }
                    let on = tool.as_ref() == Some(action);
                    if ui.pill(name, on) && !on {
                        asked = Some(action.clone());
                    }
                    places.push((WidgetId::Tool(n), ui.last()));
                }
                ui.space(2.0 * letter);
                ui.note("Size");
                ui.space(letter);
                if ui.enabled(size > 1, |ui| ui.small("-")) {
                    asked = Some(ToolbarAction::SetBrushSize(size - 1));
                }
                places.push((WidgetId::BrushSmaller, ui.last()));
                ui.space(letter);
                ui.label(&size.to_string());
                ui.space(letter);
                if ui.enabled(size < BIGGEST_BRUSH, |ui| ui.small("+")) {
                    asked = Some(ToolbarAction::SetBrushSize(size + 1));
                }
                places.push((WidgetId::BrushBigger, ui.last()));
            });
        });

        // ── The layer list ────────────────────────────────────────────────────
        let id = ui.id("layers");
        let r = ui.touch(id, button_at, true);
        ui.text(button_at, &button, if list_open || r.hover { style.accent } else { style.text });
        places.push((WidgetId::LayersButton, button_at));
        if list_open {
            let x = (button_at.x + button_w + 53.0).min(all.x + all.w - PAD) - LIST.0;
            let sheet = Rect::new(x.max(0.0), strip.y + strip.h + LINE, LIST.0, LIST.1);
            list_open = ui.sheet_under(sheet, |ui| {
                asked = layer_list(ui, sheet, active, layers, &mut places).or(asked.take());
            });
        }
        if r.clicked {
            // The press on it already closed an open list.
            list_open = !was_open;
        }
        painter.clip(None);

        self.layers_open = list_open;
        for (id, place) in places {
            self.ui_frame.push(id, self.to_ui_rect(place));
        }
        self.asked = asked.or(self.asked.take());
    }
}

/// A tab for each open document, and a `+` if there is help for one. `tabs`: its
/// number, its name, and whether it is in front. Returns the one that was chosen, what was done to the
/// `+`, and where each tab is.
pub(super) fn tab_strip(
    ui: &mut Ui,
    area: Rect,
    tabs: &[(u32, String, bool)],
    plus_help: Option<&str>,
) -> (Option<u32>, Response, Vec<(u32, Rect)>) {
    let (mut chosen, mut plus, mut places) = (None, Response::default(), Vec::new());
    ui.inside(area, |ui| {
        ui.row(BAR, |ui| {
            let letter = ui.letters(1).max(1.0);
            let room = area.w - 2.0 * TAB_SIDE - letter;
            let wide: f32 = tabs.iter().map(|(_, n, _)| ui.width(n) + 2.0 * TAB_SIDE).sum();
            // Too many for the strip: each name gets its share, so that all of them
            // can still be clicked.
            let share = room.max(0.0) / tabs.len().max(1) as f32;
            let most = ((share - 2.0 * TAB_SIDE) / letter).floor().max(1.0) as usize;
            for (n, name, on) in tabs {
                let shown: String =
                    if wide > room { name.chars().take(most).collect() } else { name.clone() };
                let r = ui.named(n.to_le_bytes(), |ui| ui.tab(&shown, *on));
                if r.clicked && !on {
                    chosen = Some(*n);
                }
                places.push((*n, r.rect));
            }
            if let Some(help) = plus_help {
                plus = ui.tab("+", false);
                ui.help(plus, help);
            }
        });
    });
    (chosen, plus, places)
}

/// One row for each layer. A press on the name works on that layer from then on.
fn layer_list(
    ui: &mut Ui,
    sheet: Rect,
    active: u8,
    layers: LayerLocks,
    places: &mut Vec<(WidgetId, Rect)>,
) -> Option<ToolbarAction> {
    let s = ui.style;
    let mut asked = None;
    let left = sheet.x + LINE + PAD;
    let line = |y: f32, x: f32, w: f32| Rect::new(sheet.x + x, y, w, ROW);
    let head = sheet.y + 8.0;
    ui.text(Rect::new(left, head, 100.0, ROW), "Layer", s.dim);
    ui.text(line(head, SHOW, 60.0), "show", s.dim);
    ui.text(line(head, LOCK, 60.0), "lock", s.dim);
    for layer in 0..LAYERS as u8 {
        let n = usize::from(layer);
        let y = head + ROW * (layer + 1) as f32;
        let on = layer == active;
        let row = Rect::new(sheet.x + LINE, y, sheet.w - 2.0 * LINE, ROW);
        if on {
            ui.fill(row, s.accent);
        }
        let color = if on { s.on_accent } else { s.text };
        ui.named([layer], |ui| {
            // The boxes before the row, or it would get their presses.
            for (what, x, ticked, action) in [
                ("show", SHOW, !layers.hidden[n], ToolbarAction::ToggleLayerShown(layer)),
                ("lock", LOCK, layers.locked[n], ToolbarAction::ToggleLayerLocked(layer)),
            ] {
                let place = line(y, x + 10.0, 40.0);
                let id = ui.id(what);
                if ui.touch(id, place, true).clicked {
                    asked = Some(action);
                }
                ui.text(place, if ticked { "[x]" } else { "[ ]" }, color);
                let id = if what == "show" { WidgetId::LayerShown } else { WidgetId::LayerLocked };
                places.push((id(layer), place));
            }
            let id = ui.id("row");
            let r = ui.touch(id, row, true);
            if r.clicked {
                asked = Some(ToolbarAction::SetLayer(layer));
            }
            let mark = if on { "> " } else { "  " };
            let name = Rect::new(left, y, SHOW - PAD, ROW);
            let color = if r.hover && !on { s.accent } else { color };
            ui.text(name, &format!("{mark}{}", layer_name(layer)), color);
            places.push((WidgetId::LayerRow(layer), name));
        });
    }
    asked
}
