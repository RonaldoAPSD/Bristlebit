// editor/impl_render/help_page.rs — the "?" page: every key of the map, from the
// shortcut table, and what the mouse does.

use bristlebit::kit::style::{BAR, GAP, PAD, ROW};
use bristlebit::kit::{Style, Ui};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::shortcuts::{Group, Shortcut, MOUSE, SHORTCUTS};
use super::super::ui::{ToolbarAction, STATUS_BAR, TOP_BARS};
use super::super::EditorState;

/// How many letters wide the keys are.
const KEYS: usize = 14;

/// The lines of one group: the key and what it does. Keys that do the same for
/// a layer or a palette tile share a line.
fn lines(group: Group) -> Vec<(String, String)> {
    let rows = SHORTCUTS.iter().filter(|s| s.group == group && !s.keys.is_empty());
    let mut out: Vec<(String, String)> = Vec::new();
    let mut run: Option<(&'static str, String)> = None;
    let series = |s: &Shortcut| match s.action {
        ToolbarAction::SetLayer(_) => Some("Layer"),
        ToolbarAction::PickTile(_) => Some("Tile of the palette"),
        _ => None,
    };
    for s in rows {
        let same = series(s);
        match (same, &run) {
            (Some(name), Some((before, first))) if name == *before => {
                if let Some(line) = out.last_mut() {
                    line.0 = format!("{first}-{}", s.key_label());
                }
            }
            (Some(name), _) => {
                out.push((s.key_label(), name.to_string()));
                run = Some((name, s.key_label()));
            }
            (None, _) => {
                // One line for each key that does it.
                out.extend(s.keys.iter().map(|k| (k.label(), s.short_name().to_string())));
                run = None;
            }
        }
    }
    out
}

impl EditorState {
    pub(super) fn draw_help_page(&mut self, painter: &mut UiPainter) {
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        let (top, bottom) = (TOP_BARS + GAP, STATUS_BAR + GAP);
        let high = (screen.h - top - bottom).max(0.0);
        let area = Rect::new(GAP, top, (screen.w - 2.0 * GAP).max(0.0), high);
        let mouse = MOUSE.iter().map(|(k, what)| (k.to_string(), what.to_string())).collect();
        let columns = [
            vec![("Tools", lines(Group::Tools)), ("While pasting", lines(Group::Pasting))],
            vec![("Edit", lines(Group::Edit)), ("Level", lines(Group::Level))],
            vec![("View", lines(Group::View))],
            vec![("File", lines(Group::File)), ("Mouse", mouse)],
        ];
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, "help", area);
        ui.fill(area, style.panel);
        let title = Rect::new(area.x, area.y, area.w, BAR);
        ui.fill(title, style.title);
        let inner = Rect::new(title.x + PAD, title.y, title.w - 2.0 * PAD, title.h);
        ui.text(inner, "Shortcuts", style.text);
        ui.text_right(inner, "? or Esc: close", style.dim);
        let wide = area.w / columns.len() as f32;
        let keys = ui.letters(KEYS);
        for (n, groups) in columns.into_iter().enumerate() {
            let x = area.x + PAD + wide * n as f32;
            let mut y = area.y + BAR + GAP;
            let row = |ui: &mut Ui, x: f32, w: f32, y: f32, text: &str, color| {
                ui.text(Rect::new(x, y, w, ROW), text, color);
            };
            for (name, lines) in groups {
                row(&mut ui, x, wide - PAD, y, name, style.accent);
                y += ROW;
                for (key, what) in lines {
                    row(&mut ui, x, keys, y, &key, style.text);
                    row(&mut ui, x + keys, wide - keys - PAD, y, &what, style.dim);
                    y += ROW;
                }
                y += GAP;
            }
        }
        painter.clip(None);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_page_shows_every_key_of_the_table() {
        let groups =
            [Group::Tools, Group::Edit, Group::Level, Group::View, Group::File, Group::Pasting];
        let shown: Vec<(String, String)> = groups.into_iter().flat_map(lines).collect();
        for s in SHORTCUTS.iter().filter(|s| !s.keys.is_empty()) {
            let line = |key: String| shown.contains(&(key, s.short_name().to_string()));
            let alone = s.keys.iter().all(|key| line(key.label()));
            let in_a_series =
                matches!(s.action, ToolbarAction::SetLayer(_) | ToolbarAction::PickTile(_));
            assert!(alone || in_a_series, "{} is missing", s.name);
        }
        assert!(shown.contains(&("1-3".into(), "Layer".into())));
        assert!(shown.contains(&("4-0".into(), "Tile of the palette".into())));
    }
}
