// editor/documents/level.rs — an open level.

use std::collections::BTreeMap;

use bristlebit::files::{read_text, OnDisk};
use bristlebit_sim::level::{LevelData, TileRecord};

use super::super::commands::Command;
use super::super::grid::LevelGrid;
use super::super::layers::LayerLocks;
use super::{short_name, DiskCopy, History};

/// The cells one stroke of the brush has changed: what was there before it, and
/// what is there now.
type Stroke = BTreeMap<(i32, i32, u8), (Option<TileRecord>, Option<TileRecord>)>;

pub struct LevelDoc {
    pub grid: LevelGrid,
    pub disk: DiskCopy,
    /// Whoever changes `grid` notes it here (`EditorState::level.record`).
    /// That is all it takes: the unsaved mark follows from it.
    pub history: History<Command>,
    /// A brush or eraser stroke from the press until the button is let go, when
    /// it becomes one step to undo. A `BTreeMap`, so that a cell touched twice
    /// keeps what was there first, and the cells come in a steady order.
    pub stroke: Option<Stroke>,
    /// Which part of the map is shown, so that coming back to a level finds it
    /// as it was left.
    pub scroll: (f32, f32),
    pub target_scroll: (f32, f32),
    pub zoom: f32,
    /// Whether the user has moved the map or changed its size. Until then all of it is
    /// shown, however large the window is (`show_whole_level`).
    pub is_moved: bool,
    /// Hidden and locked layers. Not in the file, like the view.
    pub layers: LayerLocks,
    /// How often it was read again from its file since it was opened.
    pub reads: u32,
}

impl LevelDoc {
    /// A level that goes in the file at `path` when it is saved.
    pub fn new(path: &str, grid: LevelGrid) -> Self {
        LevelDoc {
            grid,
            disk: DiskCopy::unread(path),
            history: History::default(),
            stroke: None,
            scroll: (0.0, 0.0),
            target_scroll: (0.0, 0.0),
            zoom: 1.0,
            is_moved: false,
            layers: LayerLocks::default(),
            reads: 0,
        }
    }

    pub fn load(path: &str) -> Result<Self, String> {
        let data = LevelData::load(path).map_err(|e| format!("Failed to load '{path}': {e}"))?;
        let mut doc = Self::new(path, LevelGrid::from_level_data(&data));
        doc.disk = DiskCopy::read(path);
        Ok(doc)
    }

    /// Reads the file again, dropping what is here. Keeps the view.
    pub fn reload(&mut self) -> Result<(), String> {
        let path = self.disk.path().to_string();
        let data = LevelData::from_ron(&path, &read_text(&path)?)?;
        self.grid = LevelGrid::from_level_data(&data);
        self.disk = DiskCopy::read(&path);
        self.history = History::default();
        self.stroke = None;
        self.reads += 1;
        Ok(())
    }

    /// Notes a change that has been made to `grid`, so that it can be undone.
    /// A stroke that is still being drawn came before it, and so goes in the
    /// list first (R206).
    pub fn record(&mut self, change: Command) {
        self.end_stroke();
        self.history.record(change);
    }

    /// Makes a change and notes it.
    pub fn change(&mut self, change: Command) {
        change.apply(&mut self.grid);
        self.record(change);
    }

    /// Notes one cell of the stroke being drawn. `after` is `None` when it was
    /// erased.
    pub fn record_stroke(
        &mut self,
        cell: (i32, i32, u8),
        before: Option<TileRecord>,
        after: Option<TileRecord>,
    ) {
        self.stroke
            .get_or_insert_with(Stroke::new)
            .entry(cell)
            .and_modify(|(_, a)| *a = after.clone())
            .or_insert((before, after));
    }

    /// The button was let go: the stroke becomes one step.
    pub fn end_stroke(&mut self) {
        let Some(stroke) = self.stroke.take() else { return };
        let cells: Vec<_> = stroke
            .into_iter()
            .map(|((x, y, layer), (before, after))| (x, y, layer, before, after))
            .collect();
        if !cells.is_empty() {
            self.history.record(Command::Batch { cells });
        }
    }

    pub fn undo(&mut self) -> bool {
        self.end_stroke();
        let Some(step) = self.history.undo(Clone::clone) else { return false };
        step.reverse(&mut self.grid);
        true
    }

    pub fn redo(&mut self) -> bool {
        self.end_stroke();
        let Some(step) = self.history.redo(Clone::clone) else { return false };
        step.apply(&mut self.grid);
        true
    }

    pub fn is_unsaved(&self) -> bool {
        self.stroke.is_some() || !self.history.is_saved()
    }

    /// Writes the file over whatever is in it.
    pub fn write(&mut self) -> Result<(), String> {
        self.end_stroke();
        self.disk.write(&self.grid.to_level_data().to_ron()?)?;
        self.history.mark_saved();
        Ok(())
    }

    /// The level's name, and the file's too when that is a different one.
    pub fn label(&self) -> String {
        let (name, file) = (self.grid.name.trim(), short_name(self.disk.path()));
        if name.is_empty() || name.eq_ignore_ascii_case(&file) {
            file
        } else {
            format!("{name} ({file})")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use bristlebit::renderer::color::Color;

    /// R206: a change noted in the middle of a stroke went into the undo list
    /// before the stroke that it came after.
    #[test]
    fn r206_a_change_noted_in_the_middle_of_a_stroke_comes_after_it() {
        let tile =
            |glyph| TileRecord::new(2, 2, 1, glyph, Color::White, Color::Reset, false, false, "");
        let mut doc = LevelDoc::new("", LevelGrid::new(8, 8));
        let glyph = |doc: &LevelDoc| doc.grid.get(2, 2, 1).map(|t| t.glyph);
        doc.grid.place(2, 2, 1, tile('a'));
        doc.record_stroke((2, 2, 1), None, Some(tile('a')));
        doc.change(Command::cell(2, 2, 1, Some(tile('a')), Some(tile('b'))));
        assert_eq!(doc.history.steps(), (2, 0));
        assert!(doc.undo());
        assert_eq!(glyph(&doc), Some('a'));
        assert!(doc.undo());
        assert_eq!(glyph(&doc), None);
        assert!(doc.redo() && doc.redo());
        assert_eq!(glyph(&doc), Some('b'));
    }
}
