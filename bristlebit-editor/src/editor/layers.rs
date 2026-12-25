// editor/layers.rs — hiding and locking the three layers of a level.
//
// This is about the editor only, like where the map is scrolled to. It is kept
// with the open level and not in its file: saving, playing and exporting always
// have every layer, whatever is hidden here.
//
// Everything that changes tiles asks `may_change_layer` first: the tools, the
// keys, dropping a picture on the map, the Inspector and the node graph. Undo
// and Redo do not ask. They only take back what could be done.

use super::shortcuts;
use super::ui::ToolbarAction;
use super::EditorState;

pub const LAYERS: usize = 3;

/// Which layers are not shown, and which cannot be changed.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct LayerLocks {
    pub hidden: [bool; LAYERS],
    pub locked: [bool; LAYERS],
}

/// `Main`, as the menus and the status bar call it.
pub fn layer_name(layer: u8) -> &'static str {
    shortcuts::of(&ToolbarAction::SetLayer(layer)).map_or("?", |row| row.name)
}

impl EditorState {
    pub(super) fn is_layer_hidden(&self, layer: u8) -> bool {
        self.level.layers.hidden.get(usize::from(layer)).copied().unwrap_or(false)
    }
    fn is_layer_locked(&self, layer: u8) -> bool {
        self.level.layers.locked.get(usize::from(layer)).copied().unwrap_or(false)
    }

    /// Whether the layer in use may be changed. Says why, if not.
    pub(super) fn may_change_layer(&mut self) -> bool {
        self.may_change(self.active_layer)
    }

    /// Whether the ground and the objects of a layer may be changed. Says why, if
    /// not.
    pub(super) fn may_change(&mut self, layer: u8) -> bool {
        let why = self.why_not_layer(layer);
        let is_free = why.is_none();
        why.into_iter().for_each(|why| self.say(why));
        is_free
    }

    /// Why a layer may not be changed, if it is locked or hidden.
    pub(super) fn why_not_layer(&self, layer: u8) -> Option<String> {
        let why = if self.is_layer_locked(layer) {
            "locked"
        } else if self.is_layer_hidden(layer) {
            "hidden"
        } else {
            return None;
        };
        Some(format!("{} is {why}, so it was not changed.", layer_name(layer)))
    }

    /// Shows a layer or hides it.
    pub(super) fn toggle_layer_shown(&mut self, layer: u8) {
        self.finish_edits();
        if let Some(hidden) = self.level.layers.hidden.get_mut(usize::from(layer)) {
            *hidden = !*hidden;
        }
    }
    pub(super) fn toggle_layer_locked(&mut self, layer: u8) {
        self.finish_edits();
        if let Some(locked) = self.level.layers.locked.get_mut(usize::from(layer)) {
            *locked = !*locked;
        }
    }
}
