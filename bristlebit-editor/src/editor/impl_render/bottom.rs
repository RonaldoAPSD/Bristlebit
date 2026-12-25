// editor/impl_render/bottom.rs — the insides of the Files panel and the Console.
// As in docs/ui/01-map.png and 07-script.png.

use bristlebit::kit::style::{PAD, ROW};
use bristlebit::kit::{Icon, LogLine, Picture, Style, Ui};
use bristlebit::renderer::color::Color;
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;
use bristlebit_sim::scripting::LogLevel;

use super::super::assets::{self, AssetRef};
use super::super::pages::PageId;
use super::super::panel::PanelId;
use super::super::ui::{ToolbarAction, UiRect, WidgetId};
use super::super::EditorState;

/// A card with the room beside it, and the room above the first row.
const CARD: (f32, f32) = (128.0, 128.0);
const ABOVE: f32 = 7.0;

/// What the Console shows.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub enum ConsoleFilter {
    /// Errors and warnings.
    Problems,
    /// What scripts and the editor say when all is well.
    Log,
    #[default]
    All,
}

impl ConsoleFilter {
    pub fn shows(self, level: &LogLevel) -> bool {
        let is_problem = !matches!(level, LogLevel::Info);
        match self {
            ConsoleFilter::Problems => is_problem,
            ConsoleFilter::Log => !is_problem,
            ConsoleFilter::All => true,
        }
    }
}

/// How one file is shown: its name without what the picture already says, and
/// what it is.
struct Card {
    name: String,
    kind: &'static str,
    word: &'static str,
    color: Color,
    /// For the help beside the mouse.
    about: String,
}

/// `raw` is a line of `file_browser_files`: a mark for the kind, and the name.
fn card_for(raw: &str) -> Card {
    const LEVEL: Color = Color::Rgb(88, 207, 168);
    const PLAIN: Color = Color::Rgb(202, 205, 213);
    let name = raw.get(3..).unwrap_or_default().trim();
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let card = |name: &str, kind, word, color| Card {
        name: name.to_string(),
        kind,
        word,
        color,
        about: raw.get(3..).unwrap_or_default().trim().to_string(),
    };
    if raw.contains("[UP]") {
        return Card { about: "The folder this one is in".into(), ..card("..", "up", "", PLAIN) };
    }
    match raw.get(..3).unwrap_or_default() {
        "[] " => card(stem, "level", "Lv", LEVEL),
        "{} " => card(stem, "script", "fn", PLAIN),
        assets::IMAGE_PREFIX => card(name, "picture", "?", PLAIN),
        assets::TILESET_PREFIX => card(stem, "tileset", "?", PLAIN),
        assets::CLIP_PREFIX => card(stem, "clip", "?", PLAIN),
        ":: " if name.ends_with(".palette.ron") => card("palette", "tiles", "Pa", PLAIN),
        ":: " => card(stem, "settings", "Pr", PLAIN),
        // A folder's mark is one letter shorter.
        _ => {
            let name = raw.trim_start_matches("/ ").trim();
            Card { about: format!("{name}, a folder"), ..card(name, "folder", "", PLAIN) }
        }
    }
}

impl EditorState {
    /// Which folder the Files panel is in, beside its tab: `rpg / scripts`.
    pub(in crate::editor) fn panel_detail(&self, id: PanelId) -> Option<String> {
        // On the page of the scripts the panel lists every folder with one in it.
        let is_there = id == PanelId::FileBrowser && self.page != PageId::Script;
        let folder = self.project_folder.as_ref().filter(|_| is_there)?;
        let root = std::path::Path::new(folder).file_name();
        let root = root.map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let inside = self.current_folder.replace('\\', "/");
        let inside = inside.split('/').filter(|part| !part.is_empty() && *part != ".");
        Some(std::iter::once(root.as_str()).chain(inside).collect::<Vec<_>>().join(" / "))
    }

    pub(super) fn draw_files(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::FileBrowser);
        let style = Style::from_theme(&self.theme);
        let unsaved: Vec<bool> =
            self.file_browser_keys.iter().map(|key| self.is_file_unsaved(key)).collect();
        let (sprites, thumbs, time) = (&self.sprites, &self.file_thumbs, self.anim_time);
        let files = &self.file_browser_files;
        let folder = &self.current_folder;
        let went_up = self.went_up;

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "files", area);
        ui.fill(area, style.panel);
        let (mut pressed, mut opened) = (None, None);
        let mut places = Vec::new();
        if files.is_empty() {
            ui.space(ABOVE);
            ui.padded(|ui| ui.note("There are no files here yet."));
        }
        // Another folder starts at its top.
        ui.scrolled_by(&format!("cards of {folder}"), area, area, |ui| {
            ui.space(ABOVE);
            let across = (((area.w - PAD) / CARD.0) as usize).max(1);
            for (row, line) in files.chunks(across).enumerate() {
                let left = ui.rest();
                if !ui.is_shown(Rect::new(left.x, left.y, area.w, CARD.1)) {
                    ui.space(CARD.1);
                    continue;
                }
                ui.row(CARD.1, |ui| {
                    ui.space(PAD);
                    for (n, raw) in line.iter().enumerate() {
                        let n = row * across + n;
                        let mut card = card_for(raw);
                        let asset = assets::classify(folder, raw);
                        let picture = asset
                            .as_ref()
                            .and_then(|a| assets::thumbnail(a, sprites, thumbs, time))
                            .map(|(texture, src)| Picture { texture, src });
                        let icon = match picture {
                            Some(picture) => Icon::Picture(picture),
                            None if card.word.is_empty() => Icon::Folder(style.accent),
                            None => Icon::Word(card.word, card.color),
                        };
                        if unsaved.get(n) == Some(&true) {
                            card.name.push_str(" *");
                        }
                        let on = n == self.file_browser_cursor;
                        let r = ui
                            .named(n.to_le_bytes(), |ui| ui.card(icon, &card.name, card.kind, on));
                        if r.pressed {
                            // A script opens with one click, as a level does.
                            let is_script = matches!(asset, Some(AssetRef::Script(_)));
                            pressed = Some((n, asset.clone(), r.double || is_script));
                        }
                        // By the press, and not when the button comes up: a
                        // folder has other cards in the same places by then.
                        // One that can be dragged opens with a double click, once it is
                        // clear that it is no drag (`update_asset_drag`).
                        // The second press of a double click is not one on what stands
                        // there now, such as the way back up (R255). Only going up
                        // twice is really that.
                        let again = !r.double || went_up && raw.contains("[UP]");
                        if r.by_key || r.pressed && again && asset.is_none() {
                            opened = Some(n);
                        }
                        let about = match &asset {
                            Some(asset) => {
                                let what = assets::describe(asset, sprites, thumbs);
                                format!("{}: {what}", card.about)
                            }
                            None => card.about,
                        };
                        ui.help(r, &about);
                        places.push((n, r.rect));
                    }
                });
            }
        });
        painter.clip(None);

        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (n, rect) in places {
            self.ui_frame.push(WidgetId::FileBrowserRow(n), self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        if let Some((n, asset, opens)) = pressed {
            self.file_browser_cursor = n;
            // Step 8-4: a picture, a tileset or a clip may be dragged onto the
            // palette or the map (`impl_state/asset_drop.rs`).
            if let (Some(asset), Some(at)) = (asset, self.kit.mouse()) {
                let unit = self.kit_unit();
                self.begin_asset_drag(asset, at.0 * unit, at.1 * unit, opens);
            }
        }
        if let Some(n) = opened {
            self.asked = Some(ToolbarAction::OpenFile(n));
        }
    }

    pub(super) fn draw_console(&mut self, painter: &mut UiPainter, area: UiRect) {
        let area = self.kit_rect(area);
        self.enter_zone(PanelId::Console);
        let style = Style::from_theme(&self.theme);
        let filter = self.console_filter;
        // On the page of the scripts, what is wrong in the open ones as it is now. It
        // is no message: it goes away when it is put right.
        let wrong = if self.page == PageId::Script { self.script_problems() } else { Vec::new() };
        let count = |f: ConsoleFilter| {
            let live = if f.shows(&LogLevel::Error) { wrong.len() } else { 0 };
            self.console_log.iter().filter(|e| f.shows(&e.level)).count() + live
        };
        let problems = format!("Problems {}", count(ConsoleFilter::Problems));
        let mut lines: Vec<LogLine> = self
            .console_log
            .iter()
            .filter(|e| filter.shows(&e.level))
            .map(|e| {
                let (mark, color) = match e.level {
                    LogLevel::Error => ("!", style.danger),
                    LogLevel::Warning => ("!", style.accent),
                    LogLevel::Info => ("ok", style.good),
                };
                LogLine { mark, color, text: &e.text, words: style.text }
            })
            .collect();
        if filter.shows(&LogLevel::Error) && !wrong.is_empty() {
            for text in &wrong {
                lines.push(LogLine { mark: "!", color: style.danger, text, words: style.text });
            }
            let text = "Checked as you type.";
            lines.push(LogLine { mark: "", color: style.dim, text, words: style.dim });
        }

        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let mut ui =
            Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "console", area);
        ui.fill(area, style.panel);
        ui.space(6.0);
        let mut chosen = filter;
        let mut clear = false;
        let mut places = Vec::new();
        ui.padded(|ui| {
            ui.row(ROW, |ui| {
                let two = ui.letters(2);
                ui.note("Show");
                ui.space(two / 2.0);
                for (n, (name, what)) in [
                    (problems.as_str(), ConsoleFilter::Problems),
                    ("Log", ConsoleFilter::Log),
                    ("All", ConsoleFilter::All),
                ]
                .into_iter()
                .enumerate()
                {
                    // The number in the name must not change which part it is.
                    if ui.named([n as u8], |ui| ui.small_on(name, what == filter)) {
                        chosen = what;
                    }
                    places.push((WidgetId::ConsoleShow(what), ui.last()));
                    ui.space(two);
                }
                clear = ui.enabled(!self.console_log.is_empty(), |ui| ui.small("Clear"));
                places.push((WidgetId::ConsoleClear, ui.last()));
            });
        });
        let rest = ui.rest();
        if lines.is_empty() {
            ui.padded(|ui| ui.note("Nothing to show."));
        } else {
            // Each filter has a place of its own.
            ui.log(&format!("log {filter:?}"), rest, area, &lines);
        }
        painter.clip(None);
        drop(lines);
        self.ui_frame.clip(Some(self.to_ui_rect(area)));
        for (id, rect) in places {
            self.ui_frame.push(id, self.to_ui_rect(rect));
        }
        self.ui_frame.clip(None);
        self.console_filter = chosen;
        if clear {
            self.asked = Some(ToolbarAction::ClearConsole);
        }
    }
}
