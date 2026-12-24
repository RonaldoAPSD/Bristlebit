// editor/impl_render/bars.rs — the title bar, the menus, the page tabs and the
// status bar, as in docs/ui/01-map.png. All of it is made of the UI kit.
//
// Nothing is done while drawing. What was chosen goes in `self.asked`, and the
// next step carries it out: some of it opens a window of the system, which must
// not happen in the middle of a frame.

use bristlebit::kit::style::{BAR, PAD};
use bristlebit::kit::{Item, Style, Ui};
use bristlebit::mouse::MouseState;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::layers::layer_name;
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::shortcuts;
use super::super::ui::{
    menu_entries, MenuLine, MenuState, Page, ToolKind, ToolbarAction, WidgetId, MENUS, MENU_BAR,
    STATUS_BAR, TOP_BARS,
};
use super::super::{EditorMode, EditorState};

/// Between the last page tab and Play.
const BEFORE_PLAY: f32 = 14.0;

impl EditorState {
    /// Everything above the panels. Call it between `begin_kit` and
    /// `finish_kit`, which draws an open menu over the rest.
    pub(super) fn draw_top_bars(&mut self, painter: &mut UiPainter) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let title = Rect::new(0.0, 0.0, screen.w, BAR);
        let bar = Rect::new(0.0, BAR, screen.w, MENU_BAR);

        let about = self.title_text();
        let now = self.menu_state();
        let lines: Vec<_> = MENUS.iter().map(|(kind, _)| menu_entries(*kind)).collect();
        let menus: Vec<(&str, Vec<Item>)> = MENUS
            .iter()
            .zip(&lines)
            .map(|((_, name), lines)| {
                let item = |l: &MenuLine| l.item(&now, self.can_do(&l.action));
                (*name, lines.iter().map(item).collect())
            })
            .collect();
        let page = self.page.tab();
        // The tiles, the tilesets and the clips light the Map's tab, which leads
        // back to the map from there.
        let is_there = self.page == PageId::Map;
        let has_graph = page == Some(Page::Graph)
            || self.graph_target().is_some()
            || self.can_go_back_to_graph();
        let open_first = std::mem::take(&mut self.open_menus);

        self.kit.zone("Bars", self.kit_mouse_on_bars, false);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "bars", screen);
        ui.fill(title, style.title);
        let name = "BRISTLEBIT EDITOR";
        let after = 2.0 * PAD + ui.width(name);
        ui.text(Rect::new(PAD, title.y, after, title.h), name, style.text);
        let room = Rect::new(after, title.y, (title.w - after - PAD).max(0.0), title.h);
        ui.text_right(room, &about, style.accent);

        ui.fill(bar, style.panel);
        if open_first {
            ui.open_menu(menus[0].0);
        }
        let menu_ids: Vec<_> = menus.iter().map(|(name, _)| ui.id(name)).collect();
        let chosen = ui.inside(bar, |ui| ui.menu_bar(MENU_BAR, &menus));
        let mut asked =
            chosen.and_then(|(menu, line)| Some(lines.get(menu)?.get(line)?.action.clone()));

        // From the right: Play, and the pages before it. In a window too narrow
        // for all of it the menus stay, and the rest goes.
        let menus_end: f32 = menus.iter().map(|(name, _)| ui.width(name) + 2.0 * PAD).sum();
        let play = "[ F5 Play ]";
        let play_w = ui.width(play) + 2.0 * PAD;
        let play_at = Rect::new(screen.w - play_w, bar.y, play_w, bar.h);
        let mut places = Vec::new();
        if play_at.x >= menus_end {
            let id = ui.id("Play");
            let r = ui.touch(id, play_at, true);
            if r.hover {
                ui.fill(play_at, style.back);
            }
            let text = Rect::new(play_at.x + PAD, bar.y, play_w, bar.h);
            ui.text(text, play, style.start);
            if r.clicked {
                asked = Some(ToolbarAction::Play);
            }
            places.push((WidgetId::PlayButton, play_at));
        }
        let widths: Vec<f32> =
            Page::ALL.iter().map(|p| ui.width(&format!("[ {} ]", p.name())) + 2.0 * PAD).collect();
        let mut x = play_at.x - BEFORE_PLAY - widths.iter().sum::<f32>();
        if x >= menus_end {
            for (to, w) in Page::ALL.into_iter().zip(widths) {
                let place = Rect::new(x, bar.y, w, bar.h);
                let on = to != Page::Graph || has_graph;
                let clicked = ui.inside(place, |ui| {
                    ui.enabled(on, |ui| ui.page_tab(to.name(), Some(to) == page, bar.h))
                });
                if clicked && (Some(to) != page || to == Page::Map && !is_there) {
                    asked = Some(to.action());
                }
                places.push((WidgetId::PageTab(to), place));
                x += w;
            }
        }
        painter.clip(None);

        // Where everything is, for the tests, and so that nothing under an open
        // menu lights up.
        self.ui_frame
            .push(WidgetId::MenuBar, self.to_ui_rect(Rect::new(0.0, 0.0, screen.w, TOP_BARS)));
        let open = self.kit.popup_of();
        self.active_menu = None;
        for ((kind, _), id) in MENUS.iter().zip(menu_ids) {
            if let Some(r) = self.kit.rect_of(id) {
                self.ui_frame.push(WidgetId::MenuLabel(*kind), self.to_ui_rect(r));
            }
            if open == Some(id) {
                self.active_menu = Some(*kind);
                for (n, r) in self.kit.popup_rows().to_vec().into_iter().enumerate() {
                    self.ui_frame.push(WidgetId::MenuItem(*kind, n), self.to_ui_rect(r));
                }
            }
        }
        for (id, place) in places {
            self.ui_frame.push(id, self.to_ui_rect(place));
        }
        self.asked = asked.or(self.asked.take());
    }

    /// `*Emberfall / Town  48x30  U:4 R:0`. A message takes the place of the
    /// name for a moment.
    fn title_text(&self) -> String {
        let level = &self.level.grid;
        let name = match (&self.save_message, &self.project_name) {
            (Some(message), _) => message.clone(),
            (None, Some(project)) => format!("{project} / {}", level.name),
            (None, None) => level.name.clone(),
        };
        let star = if self.level.is_unsaved() { "*" } else { "" };
        let (undo, redo) = self.steps_shown();
        format!("{star}{name}  {}x{}  U:{undo} R:{redo}", level.width, level.height)
    }

    fn menu_state(&self) -> MenuState {
        MenuState {
            show_palette: self.panels.is_drawn(PanelId::Palette),
            show_grid: self.show_grid,
            show_hierarchy: self.panels.is_drawn(PanelId::Hierarchy),
            show_inspector: self.panels.is_drawn(PanelId::Inspector),
            show_console: self.panels.is_drawn(PanelId::Console),
            show_file_browser: self.panels.is_drawn(PanelId::FileBrowser),
            show_physics: self.show_physics,
        }
    }

    /// Along the bottom: on the map where the mouse is, the layer, and what the
    /// keys do with the tool that is in use; on another page what it shows, and
    /// its keys.
    pub(super) fn draw_status_bar(&mut self, painter: &mut UiPainter, mouse: &MouseState) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let area = Rect::new(0.0, screen.h - STATUS_BAR, screen.w, STATUS_BAR);

        let window = PageId::of(&self.mode).is_none();
        let (lead, then) = if window {
            (String::new(), String::new())
        } else if self.page != PageId::Map {
            (self.page_lead(), "|".to_string())
        } else {
            let at = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
            let lead = at.or(self.selected_pos).or(self.inspected_pos);
            let lead = lead.map(|(x, y)| format!("({x},{y})")).unwrap_or_default();
            (lead, format!("[LAYER: {}]", layer_name(self.active_layer)))
        };
        let keys = match self.page {
            // As in picture 19.
            _ if window => {
                [("Enter", "the amber button"), ("Tab", "next"), ("Esc", "cancel, always safe")]
                    .map(|(key, what)| (key.to_string(), what.to_string()))
                    .to_vec()
            }
            PageId::Map => self.map_keys(),
            page => page_keys(page),
        };

        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "status", area);
        ui.fill(area, style.panel);
        ui.row(area.h, |ui| {
            let two = ui.letters(2);
            ui.space(PAD);
            if !lead.is_empty() {
                ui.label_as(&lead, style.accent);
                ui.space(two);
            }
            if !then.is_empty() {
                ui.label_as(&then, style.text);
                ui.space(two);
            }
            for (n, (key, what)) in keys.iter().enumerate() {
                if n > 0 {
                    ui.space(two);
                }
                ui.label_as(key, style.accent);
                ui.label_as(&format!(":{what}"), style.text);
            }
        });
        painter.clip(None);
        self.ui_frame.push(WidgetId::StatusBar, self.to_ui_rect(area));
    }

    /// What the status bar starts with on a page that is not the map.
    fn page_lead(&self) -> String {
        match self.page {
            PageId::Map => String::new(),
            PageId::Graph => match self.graph().map_or(0, |g| g.nodes.len()) {
                1 => "1 node".to_string(),
                n => format!("{n} nodes"),
            },
            PageId::Script => format!("line {}", self.script.cursor.1 + 1),
            PageId::Tiles => {
                let tile = self.palette.current();
                tile.name.clone()
            }
            PageId::Tilesets => match self.tileset.content.pictures.len() {
                1 => "1 picture".to_string(),
                n => format!("{n} pictures"),
            },
            PageId::Clips => match self.clip.content.frames.len() {
                1 => "1 frame".to_string(),
                n => format!("{n} frames"),
            },
            PageId::ProjectSettings => "project.ron".to_string(),
            PageId::EditorSettings => "Editor settings".to_string(),
        }
    }

    /// What the mouse and the keys do on the map now. The keys and their names
    /// are those of the shortcut table; one without a key is left out.
    fn map_keys(&self) -> Vec<(String, String)> {
        use ToolbarAction::*;
        let mouse = |what: &str, does: &str| (what.to_string(), does.to_string());
        let key = |action: ToolbarAction| {
            let row = shortcuts::of(&action).filter(|row| !row.keys.is_empty())?;
            Some((row.key_label(), row.short_name().to_lowercase()))
        };
        let keys = |actions: Vec<ToolbarAction>| actions.into_iter().filter_map(key);
        let mut out = Vec::new();
        match &self.mode {
            EditorMode::Paste => {
                out.push(mouse("Click", "put it there"));
                out.extend(keys(vec![
                    PasteFlipX,
                    PasteFlipY,
                    PasteTurnLeft,
                    PasteTurnRight,
                    Cancel,
                ]));
                return out;
            }
            EditorMode::Select { cutting, .. } => {
                out.push(mouse("Drag", if *cutting { "cut an area" } else { "copy an area" }));
                out.extend(keys(vec![Cancel]));
                return out;
            }
            EditorMode::PlaceSpawn(_) => {
                out.push(mouse("Click", "put the spawn there"));
                out.extend(keys(vec![Cancel]));
                return out;
            }
            _ if self.rect_anchor.is_some() => {
                out.push(mouse("Let go", "fill the rectangle"));
                out.extend(keys(vec![Cancel]));
                return out;
            }
            _ if self.line_anchor.is_some() => {
                out.push(mouse("Click", "end of the line"));
                out.extend(keys(vec![Cancel]));
                return out;
            }
            EditorMode::Inspect => out.push(mouse("Click", "select")),
            EditorMode::Paint(tool) => {
                let does = match tool {
                    ToolKind::Paint => mouse("Click", "paint"),
                    ToolKind::Rect => mouse("Drag", "rectangle"),
                    ToolKind::Line => mouse("Click", "start of a line"),
                    ToolKind::Fill => mouse("Click", "fill"),
                    ToolKind::Erase => mouse("Click", "erase"),
                };
                out.push(does);
                if *tool != ToolKind::Erase {
                    out.push(mouse("Right click", "erase"));
                }
            }
            _ => {}
        }
        // The tools that are not in use now.
        let tools = [EnterInspect, SetTool(ToolKind::Paint), SetTool(ToolKind::Fill)];
        let in_use = match &self.mode {
            EditorMode::Inspect => Some(EnterInspect),
            EditorMode::Paint(tool) => Some(SetTool(*tool)),
            _ => None,
        };
        out.extend(keys(tools.into_iter().filter(|t| Some(t) != in_use.as_ref()).collect()));
        if let (Some((first, _)), Some((last, _))) = (key(SetLayer(0)), key(SetLayer(2))) {
            out.push((format!("{first}-{last}"), "layer".to_string()));
        }
        if self.graph_target().is_some() {
            out.extend(keys(vec![ShowGraph]));
        }
        out.extend(keys(vec![TogglePhysics, ToggleHelp]));
        out
    }
}

/// What the status bar says about the keys of a page that is not the map.
fn page_keys(page: PageId) -> Vec<(String, String)> {
    let own: &[(&str, &str)] = match page {
        PageId::Script => &[("Ctrl+S", "save"), ("Ctrl+F", "find"), ("F5", "play")],
        PageId::Tiles => &[("Type", "pick a character"), ("Tab", "next part"), ("Ctrl+S", "save")],
        PageId::ProjectSettings => &[("Ctrl+S", "save"), ("Ctrl+Z", "undo"), ("Tab", "next")],
        PageId::Tilesets => &[
            ("Click", "name a picture"),
            ("Drag", "pick several cells"),
            ("Del", "remove the name"),
        ],
        PageId::Clips => &[
            ("Space", "play or pause"),
            (", .", "step"),
            ("Click", "add a frame"),
            ("Del", "remove"),
        ],
        PageId::Graph => {
            &[("Space", "add node"), ("Drag", "connect"), ("Del", "remove"), ("T", "tidy")]
        }
        PageId::Map | PageId::EditorSettings => &[],
    };
    // Each as its picture says it.
    let back = match page {
        PageId::ProjectSettings => ("Esc", "back"),
        PageId::EditorSettings => ("Esc", "back to the map"),
        _ => ("Esc", "back to map"),
    };
    own.iter().chain([&back]).map(|(k, what)| (k.to_string(), what.to_string())).collect()
}
