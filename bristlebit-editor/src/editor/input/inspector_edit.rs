// editor/input/inspector_edit.rs — what the editor does with a change made in
// the Inspector.
//
// The Inspector changes a copy of the selected tile or player
// (ui/panels/inspector.rs). Here the copy is put back, as one undo step if it
// differs: a tile through `Command::Batch`, the same record of before and after
// that painting makes, and the player through `Command::UpdatePlayer`.

use super::super::clip_editor::ClipField;
use super::super::commands::Command;
use super::super::impl_render::{set_tile_text, set_tileset_name, set_tileset_number};
use super::super::project_settings::set_project_field;
use super::super::tileset_doc::{NewName, TilesetField};
use super::super::ui::{set_text, Answers, Ask, Subject, ToolbarAction};
use super::super::{EditorMode, EditorState, InspTarget, Typed};
use bristlebit::renderer::color::Color;
use bristlebit_sim::level::{PlayerRecord, TileRecord};
use bristlebit_sim::scripting::{parse_color, LogEntry};

/// A typed colour: a name `parse_color` knows, or `#RRGGBB`. `None` for
/// anything it doesn't recognise (`parse_color` itself would quietly turn
/// that into `Reset`).
pub(in crate::editor) fn parse_colour_input(text: &str) -> Option<Color> {
    let t = text.trim();
    if t.is_empty() || t.eq_ignore_ascii_case("reset") || t.eq_ignore_ascii_case("none") {
        return Some(Color::Reset);
    }
    let c = parse_color(t);
    (c != Color::Reset).then_some(c)
}

/// `name=value`, `name = value` or `name value`. `Some((name, None))`
/// means "remove": a name with no value.
pub(in crate::editor) fn parse_stat_input(text: &str) -> Option<(String, Option<f64>)> {
    let t = text.trim();
    let (name, value) = match t.split_once('=') {
        Some((n, v)) => (n.trim(), v.trim()),
        None => match t.split_once(char::is_whitespace) {
            Some((n, v)) => (n.trim(), v.trim()),
            None => (t, ""),
        },
    };
    if name.is_empty() || !name.chars().all(|c| c.is_alphanumeric() || c == '_') {
        return None;
    }
    if value.is_empty() {
        return Some((name.to_string(), None));
    }
    value.parse::<f64>().ok().filter(|v| v.is_finite()).map(|v| (name.to_string(), Some(v)))
}

impl EditorState {
    /// Takes over what one frame of the Inspector came to
    /// (ui/panels/inspector.rs): the changed copy as one undo step, what to
    /// complain about, and what to open.
    pub(in crate::editor) fn take_inspector_answers(
        &mut self,
        target: Option<InspTarget>,
        subject: Subject,
        answers: Answers,
    ) {
        for why in answers.problems {
            self.console_log.push(LogEntry::warn(format!("Inspector: {why}")));
        }
        self.typing = None;
        let Some(target) = target else { return };
        self.typing = answers.typing.map(|(id, field)| (id, Typed::Inspector(target, field)));
        self.replace_target(target, subject);
        match (answers.ask, target) {
            (Some(Ask::OpenScript(path)), _) => self.open_script(&path),
            (Some(Ask::OpenGraph), InspTarget::Tile { gx, gy }) => self.open_graph(gx, gy),
            _ => {}
        }
    }

    fn replace_target(&mut self, target: InspTarget, subject: Subject) {
        match (target, subject) {
            (InspTarget::Tile { gx, gy }, Subject::Tile(new)) => {
                self.edit_tile(gx, gy, |t| *t = new);
            }
            (InspTarget::Player, Subject::Player(new)) => self.edit_player(|p| *p = new),
            _ => {}
        }
    }

    /// Enters the text that is being typed in the Inspector. For when something
    /// else is about to be selected, saved or closed: the field would be gone
    /// before it could hand its text over.
    pub(in crate::editor) fn enter_typed_text(&mut self) {
        // Any other field keeps its text, and hands it over in the next frame.
        let Some((id, into)) = self.typing.filter(|(id, _)| self.kit.focus() == Some(*id)) else {
            return;
        };
        let Some((_, text)) = self.kit.take_edit().filter(|(of, _)| *of == id) else { return };
        self.typing = None;
        match into {
            Typed::Inspector(target, field) => {
                let Some(mut subject) = self.inspector_subject(target) else { return };
                match set_text(&mut subject, field, &text) {
                    Ok(()) => self.replace_target(target, subject),
                    Err(why) => self.console_log.push(LogEntry::warn(format!("Inspector: {why}"))),
                }
            }
            Typed::Tile(n, field) => {
                if let Some(tile) = self.palette.tiles.get_mut(n) {
                    set_tile_text(tile, field, &text);
                }
            }
            Typed::Tileset(n, field) => self.enter_tileset_text(n, field, &text),
            Typed::Clip(n, field) => {
                let Some(clip) = self.clip.get_mut(n) else { return };
                match (field, text.trim().replace(',', ".").parse::<f32>()) {
                    (ClipField::Name, _) => {
                        if let Err(why) = clip.set_name(&text) {
                            self.say(why);
                        }
                    }
                    (ClipField::Speed, Ok(fps)) => clip.set_fps(fps),
                    (ClipField::Speed, Err(_)) => {} // as in the field itself
                }
            }
            Typed::Setting(field) => {
                let Some(settings) = self.settings.as_mut() else { return };
                match set_project_field(&mut settings.data, field, &text) {
                    Ok(()) => self.use_project_settings(),
                    Err(why) => self.say(why),
                }
            }
        }
    }

    fn enter_tileset_text(&mut self, n: u32, field: TilesetField, text: &str) {
        let Some(doc) = self.tileset.get_mut(n) else { return };
        match field {
            TilesetField::Name => {
                if let Err(why) = set_tileset_name(doc, text) {
                    self.say(why);
                }
            }
            TilesetField::Picture => {
                let to = text.trim().to_string();
                let Some(picked) = doc.picked.clone().filter(|_| !to.is_empty()) else { return };
                let from = doc.picked_at().map(|at| doc.content.pictures[at].name.clone());
                let new = NewName { n, block: picked.block, from, to };
                if !self.name_picture_unasked(&new) {
                    self.asked = Some(ToolbarAction::NamePicture(new));
                }
            }
            _ => set_tileset_number(doc, field, text),
        }
    }

    /// A copy of what `target` names.
    pub(in crate::editor) fn inspector_subject(&self, target: InspTarget) -> Option<Subject> {
        Some(match target {
            InspTarget::Player => Subject::Player(self.level.grid.player.clone()),
            InspTarget::Spawn(n) => Subject::Spawn(
                self.level.grid.extra_spawns.get(n).map(|(name, _, _)| name.clone())?,
            ),
            InspTarget::Tile { gx, gy } => Subject::Tile(self.shown_tile((gx, gy))?.clone()),
        })
    }

    /// Opens the node graph of a tile, making an empty one if it has none.
    pub(in crate::editor) fn open_graph(&mut self, gx: i32, gy: i32) {
        if !self.may_change_layer() {
            return;
        }
        self.edit_tile(gx, gy, |t| {
            t.graph.get_or_insert_with(Default::default);
        });
        self.mode = EditorMode::Graph { gx, gy };
        self.graph_view_ox = 4;
        self.graph_view_oy = 3;
        self.graph_selected_node = None;
        self.graph_connecting = None;
        self.graph_notice = None;
        self.graph_palette_open = None;
    }

    /// One undoable change to the tile at `(gx, gy)` on the active layer.
    /// A change that changes nothing records nothing.
    fn edit_tile(&mut self, gx: i32, gy: i32, change: impl FnOnce(&mut TileRecord)) {
        let layer = self.active_layer;
        let Some(before) = self.level.grid.get(gx, gy, layer).cloned() else { return };
        let mut after = before.clone();
        change(&mut after);
        if format!("{before:?}") == format!("{after:?}") || !self.may_change_layer() {
            return;
        }
        self.level.record(Command::Batch {
            cells: vec![(gx, gy, layer, Some(before), Some(after.clone()))],
        });
        self.level.grid.place(gx, gy, layer, after);
    }

    /// One undoable change to the player record.
    fn edit_player(&mut self, change: impl FnOnce(&mut PlayerRecord)) {
        let before = self.level.grid.player.clone();
        let mut after = before.clone();
        change(&mut after);
        if format!("{before:?}") == format!("{after:?}") {
            return;
        }
        self.level.record(Command::UpdatePlayer {
            before: Box::new(before),
            after: Box::new(after.clone()),
        });
        self.level.grid.player = after;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colours_take_names_hex_and_reset_but_not_nonsense() {
        assert_eq!(parse_colour_input("Red"), Some(Color::Red));
        assert_eq!(parse_colour_input("#ff8800"), Some(Color::Rgb(255, 136, 0)));
        assert_eq!(parse_colour_input("reset"), Some(Color::Reset));
        assert_eq!(parse_colour_input(""), Some(Color::Reset));
        assert_eq!(parse_colour_input("blurple"), None);
    }

    #[test]
    fn stats_take_several_spellings_and_an_empty_value_removes() {
        assert_eq!(parse_stat_input("hp=6"), Some(("hp".into(), Some(6.0))));
        assert_eq!(parse_stat_input(" atk = 1.5 "), Some(("atk".into(), Some(1.5))));
        assert_eq!(parse_stat_input("range 4"), Some(("range".into(), Some(4.0))));
        assert_eq!(parse_stat_input("hp="), Some(("hp".into(), None)));
        assert_eq!(parse_stat_input("hp=lots"), None);
        assert_eq!(parse_stat_input("bad name=1"), None);
        assert_eq!(parse_stat_input("=3"), None);
    }
}
