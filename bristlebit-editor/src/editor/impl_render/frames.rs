// editor/impl_render/frames.rs — everything around the insides of the panels:
// titles, tabs, the gaps between them, the strips of shrunk panels, and what is
// drawn while a panel is dragged. As in docs/ui/01-map.png and
// 30-moving-panels.png.
//
// It is drawn with the UI kit, in the kit's units. The places that can be
// clicked go into `UiFrame`, like those of the rest of the editor, and
// `input/panels/mod.rs` acts on them.

use bristlebit::kit::style::{BAR, GAP, LINE, PAD};
use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::documents::DocId;
use super::super::pages::PageId;
use super::super::panel::{DockSide, PanelId, EDGE};
use super::super::ui::{WidgetId, STATUS_BAR};
use super::super::EditorState;

/// Beside the name on a tab.
const TAB_SIDE: f32 = 12.0;
/// Around the names in a strip of shrunk panels.
const STRIP_GAP: f32 = 6.0;
/// The corner that makes a floating panel bigger.
const CORNER: f32 = 14.0;

impl EditorState {
    /// Draws with the kit inside `area` (kit units), and registers the places
    /// `draw` returns.
    fn with_kit(
        &mut self,
        painter: &mut UiPainter,
        area: Rect,
        draw: impl FnOnce(&mut Ui, Style) -> Vec<(WidgetId, Rect)>,
    ) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "frames", area);
        let places = draw(&mut ui, style);
        painter.clip(None);
        for (id, rect) in places {
            let rect = self.to_ui_rect(rect);
            self.ui_frame.push(id, rect);
        }
    }

    /// The palette is a document, so its panel has the mark for one that is not
    /// saved.
    fn panel_title(&self, id: PanelId) -> String {
        // So are the settings, and the list of them is what names their page.
        let mark = match (self.page, id) {
            (PageId::Map | PageId::Tiles, PanelId::Palette) => self.is_unsaved(DocId::Palette),
            (PageId::ProjectSettings, PanelId::Hierarchy) => self.is_unsaved(DocId::Settings),
            _ => false,
        };
        if (self.page, id) == (PageId::Tilesets, PanelId::Palette) && self.tileset.front().is_some()
        {
            return format!("Pictures in {}", self.tileset.content.name);
        }
        if let Some(title) = self.script_panel_title(id).filter(|_| self.page == PageId::Script) {
            return title;
        }
        format!("{}{}", self.panels.get(id).title, if mark { " *" } else { "" })
    }

    /// A panel without its inside: its background, and its title or the tabs of
    /// everything in its place.
    pub(super) fn draw_frame(&mut self, painter: &mut UiPainter, id: PanelId) {
        let panel = self.panels.get(id);
        let (rect, floats) = (panel.rect, panel.floats);
        let title = self.panel_title(id);
        let tabs: Vec<(PanelId, String)> = if floats {
            Vec::new()
        } else {
            let tabs = self.panels.tabs(panel.place);
            tabs.into_iter().map(|t| (t, self.panel_title(t))).collect()
        };
        self.ui_frame.push(WidgetId::PanelBody(id), rect);
        let all = self.kit_rect(rect);
        let hot = self.hot;
        let detail = self.panel_detail(id).unwrap_or_default();
        self.with_kit(painter, all, |ui, s| {
            let mut places = Vec::new();
            let bar = Rect::new(all.x, all.y, all.w, BAR.min(all.h));
            ui.fill(all, s.panel);
            if tabs.len() > 1 {
                let wide: Vec<f32> =
                    tabs.iter().map(|(_, name)| ui.width(name) + 2.0 * TAB_SIDE).collect();
                // Too many for the panel: each gives up its share, so that all
                // of them can still be clicked.
                let part = (bar.w / wide.iter().sum::<f32>()).min(1.0);
                let mut x = bar.x;
                for ((tab, name), w) in tabs.iter().zip(wide) {
                    let place = Rect::new(x, bar.y, (w * part).floor(), bar.h);
                    let color = if *tab == id {
                        ui.fill(place, s.accent);
                        s.on_accent
                    } else if hot == Some(WidgetId::Tab(*tab)) {
                        s.text
                    } else {
                        s.dim
                    };
                    let side = TAB_SIDE * part;
                    let text = Rect::new(x + side, bar.y, place.w - side, bar.h);
                    ui.text(text, name, color);
                    places.push((WidgetId::Tab(*tab), place));
                    x += place.w;
                }
                let room = (bar.x + bar.w - PAD - x - TAB_SIDE).max(0.0);
                ui.text_right(Rect::new(x + TAB_SIDE, bar.y, room, bar.h), &detail, s.dim);
            } else {
                ui.fill(bar, s.title);
                let close = Rect::new(bar.x + bar.w - BAR, bar.y, BAR, bar.h);
                let room = (bar.w - PAD - BAR).max(0.0);
                ui.text(Rect::new(bar.x + PAD, bar.y, room, bar.h), &title, s.text);
                let after = ui.width(&title) + 2.0 * PAD;
                let left = Rect::new(bar.x + after, bar.y, (room - after).max(0.0), bar.h);
                ui.text_right(left, &detail, s.dim);
                let on_x = hot == Some(WidgetId::CloseBtn(id));
                let x = Rect::new(close.x, close.y, BAR - PAD, close.h);
                ui.text_right(x, "X", if on_x { s.accent } else { s.text });
                places.push((WidgetId::TitleBar(id), bar));
                places.push((WidgetId::CloseBtn(id), close));
            }
            places
        });
    }

    /// The line around a floating panel, and the corner it is made bigger by.
    /// Over its inside, or that would hide them.
    pub(super) fn draw_floating_edge(&mut self, painter: &mut UiPainter, id: PanelId) {
        let all = self.kit_rect(self.panels.get(id).rect);
        let on_corner = self.hot == Some(WidgetId::ResizeHandle(id));
        self.with_kit(painter, all, |ui, s| {
            ui.outline(all, s.back);
            let corner = Rect::new(all.x + all.w - CORNER, all.y + all.h - CORNER, CORNER, CORNER);
            // Three steps, like stairs.
            let color = if on_corner { s.accent } else { s.back };
            for n in 1..=3 {
                let w = 4.0 * n as f32;
                let y = all.y + all.h - CORNER + 4.0 * n as f32 - 2.0;
                ui.fill(Rect::new(all.x + all.w - w, y, w, 4.0), color);
            }
            vec![(WidgetId::ResizeHandle(id), corner)]
        });
    }

    /// The gaps between the docked panels, which can be dragged, and the names
    /// of the panels shrunk to an edge.
    pub(super) fn draw_gaps_and_strips(&mut self, painter: &mut UiPainter) {
        let (gaps, strips) = (self.panels.gaps().to_vec(), self.panels.strips().to_vec());
        let shrunk: Vec<_> = strips
            .into_iter()
            .map(|(side, strip)| {
                let ids = self.panels.shrunk_at(side).into_iter();
                let names: Vec<_> = ids.map(|id| (id, self.panels.get(id).title)).collect();
                (side, strip, names)
            })
            .collect();
        let moving = self.panels.moving_gap();
        let hot = self.hot;
        let screen = UiPainter::new(painter.surface(), self.kit_space).screen();
        self.with_kit(painter, screen, |ui, s| {
            let mut places = Vec::new();
            for (gap, rect) in gaps {
                if moving == Some(gap) || moving.is_none() && hot == Some(WidgetId::Gap(gap)) {
                    ui.fill(rect, s.accent);
                }
                places.push((WidgetId::Gap(gap), rect));
            }
            for (side, strip, names) in shrunk {
                ui.fill(strip, s.panel);
                places.push((WidgetId::EdgeStrip, strip));
                let mut at = STRIP_GAP;
                for (id, name) in names {
                    let long = ui.width(name) + 2.0 * PAD;
                    let back = if hot == Some(WidgetId::EdgeTab(id)) { s.title } else { s.back };
                    let tab = if side == DockSide::Bottom {
                        Rect::new(strip.x + at, strip.y, long, strip.h)
                    } else {
                        Rect::new(strip.x, strip.y + at, EDGE, long)
                    };
                    ui.fill(tab, back);
                    if side == DockSide::Bottom {
                        ui.text(Rect::new(tab.x + PAD, tab.y, long, tab.h), name, s.text);
                    } else {
                        let text = Rect::new(tab.x, tab.y + PAD, tab.w, tab.h);
                        ui.text_turned(text, name, s.text);
                    }
                    places.push((WidgetId::EdgeTab(id), tab));
                    at += long + STRIP_GAP;
                }
            }
            places
        });
    }

    /// While a panel is dragged: where it can be dropped, the panel itself at
    /// the mouse, and what the keys do.
    pub(super) fn draw_dragged_panel(&mut self, painter: &mut UiPainter) {
        let (Some(id), Some(copy)) = (self.panels.dragged(), self.panels.dragged_copy()) else {
            return;
        };
        let title = self.panels.get(id).title;
        let boxes = self.panels.drop_boxes();
        let here = self.panels.drop_box_here().map(|b| b.area);
        let screen = UiPainter::new(painter.surface(), self.kit_space).screen();
        self.with_kit(painter, screen, |ui, s| {
            for to in &boxes {
                if !to.over_map {
                    // What the panel says must not run through what the box says.
                    // Up to the next box, so that no strip of it stays bright.
                    let a = to.area;
                    let around = Rect::new(a.x - GAP, a.y - GAP, a.w + 2.0 * GAP, a.h + 2.0 * GAP);
                    ui.fill_faint(around, s.panel, 0.8);
                }
                let lines = lines_for(ui, &to.says, to.area.w - 2.0 * PAD);
                let lines: Vec<&str> = lines.iter().map(String::as_str).collect();
                ui.drop_place(to.area, &lines, here == Some(to.area));
            }
            Vec::new()
        });

        let all = self.kit_rect(copy);
        let bar = Rect::new(all.x, all.y, all.w, BAR);
        self.with_kit(painter, all, |ui, s| {
            ui.fill(all, s.panel);
            ui.fill(bar, s.accent);
            let text = Rect::new(bar.x + PAD, bar.y, bar.w - 2.0 * PAD, bar.h);
            ui.text(text, title, s.on_accent);
            Vec::new()
        });
        let inside =
            Rect::new(all.x + LINE, all.y + BAR, all.w - 2.0 * LINE, (all.h - BAR - LINE).max(0.0));
        let inside = self.to_ui_rect(inside);
        self.draw_contents(painter, id, inside);
        self.with_kit(painter, all, |ui, s| {
            ui.outline(all, s.accent);
            Vec::new()
        });
    }

    /// The status bar while a panel is dragged.
    pub(super) fn draw_drag_hints(&mut self, painter: &mut UiPainter) {
        let Some(id) = self.panels.dragged() else { return };
        let lead = format!("Moving {}", self.panels.get(id).title);
        let screen = UiPainter::new(painter.surface(), self.kit_space).screen();
        let bar = Rect::new(0.0, screen.h - STATUS_BAR, screen.w, STATUS_BAR);
        self.with_kit(painter, bar, |ui, s| {
            ui.fill(bar, s.panel);
            ui.row(bar.h, |ui| {
                let two = ui.letters(2);
                ui.space(PAD);
                ui.label_as(&lead, s.accent);
                ui.space(two);
                ui.label_as("|", s.text);
                for (key, what) in [
                    ("Drop", ":put it there"),
                    ("Esc", ":put it back"),
                    ("Double-click a title", ":shrink to the edge"),
                    ("Ctrl+0", ":reset layout"),
                ] {
                    ui.space(two);
                    ui.label_as(key, s.accent);
                    ui.label_as(what, s.text);
                }
            });
            Vec::new()
        });
    }

    /// Which place that can be clicked the mouse is on. Asked before a frame is
    /// drawn, so it is about the frame the user is looking at.
    pub(super) fn find_hot(&mut self, mouse: &bristlebit::mouse::MouseState) {
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        let free = mouse.in_bounds && self.kit_is_live() && !self.panels.is_moving();
        self.hot = self.ui_frame.hit(px, py).filter(|_| free);
        // A list the Inspector opened may lie over it.
        let at = self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        if self.kit.is_covering(at.0, at.1) {
            self.hot = None;
        }
    }
}

/// Puts the parts of a box's text on as few lines as they fit on.
fn lines_for(ui: &mut Ui, parts: &[String], room: f32) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for part in parts {
        let joined = lines.last().map(|last| format!("{last} {part}"));
        match joined.filter(|j| ui.width(j) <= room) {
            Some(joined) => *lines.last_mut().expect("there is a last line") = joined,
            None => lines.push(part.clone()),
        }
    }
    lines
}
