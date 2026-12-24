// editor/ui/menu.rs — what is in the menus along the top, as in
// docs/ui/09-menus.png.
//
// Only which actions, in which order. Their names and keys come from the
// shortcut table (`editor/shortcuts.rs`), and the UI kit draws them and handles
// the mouse and the keyboard (`impl_render/bars.rs`).

use super::types::*;
use crate::editor::prefs::UiScaleChoice;
use crate::editor::shortcuts;
use bristlebit::kit::{Item, Mark};
use MenuKind::*;
use ToolbarAction::*;

/// The menus, from left to right. Layers moves to the tool strip and Theme to
/// Editor Settings later in step 1-16; the pictures have neither.
pub const MENUS: [(MenuKind, &str); 8] = [
    (File, "File"),
    (Edit, "Edit"),
    (Level, "Level"),
    (View, "View"),
    (Tools, "Tools"),
    (Help, "Help"),
    (Layers, "Layers"),
    (Theme, "Theme"),
];

/// One line of a menu.
pub struct MenuLine {
    pub label: String,
    pub key: String,
    pub action: ToolbarAction,
    /// The last one of its group: a line is drawn under it.
    pub ends_group: bool,
}

impl MenuLine {
    fn new(action: ToolbarAction) -> Self {
        let row = shortcuts::of(&action);
        MenuLine {
            label: row.map(|r| r.name).unwrap_or_default().to_string(),
            key: row.map(|r| r.key_label()).unwrap_or_default(),
            action,
            ends_group: false,
        }
    }

    /// The line as the kit shows it.
    pub fn item(&self, now: &MenuState) -> Item {
        let item = Item::new(&*self.label).key(&self.key).off_if(!now.allows(&self.action));
        let item = match now.mark(&self.action) {
            Some(mark) => item.mark(mark),
            None => item,
        };
        if self.ends_group {
            item.then_line()
        } else {
            item
        }
    }
}

fn groups(groups: Vec<Vec<MenuLine>>) -> Vec<MenuLine> {
    let last = groups.len().saturating_sub(1);
    let mut lines = Vec::new();
    for (n, group) in groups.into_iter().enumerate() {
        lines.extend(group);
        if let Some(line) = lines.last_mut() {
            line.ends_group = n != last;
        }
    }
    lines
}

/// The lines of one menu. `themes` are the themes there are, for the Theme menu.
pub fn menu_entries(kind: MenuKind, themes: &[String]) -> Vec<MenuLine> {
    let named = |label: String, action| MenuLine { label, ..MenuLine::new(action) };
    let all = |actions: Vec<ToolbarAction>| actions.into_iter().map(MenuLine::new).collect();
    groups(match kind {
        File => vec![
            all(vec![NewLevel, NewScript, NewScene, OpenLevel, Save, SaveAs, SaveAll]),
            all(vec![ImportTileset, OpenClipEditor]),
            all(vec![ProjectSettings, Export]),
            all(vec![Play, PlayFromHere]),
            all(vec![CloseProject]),
        ],
        Edit => vec![all(vec![Undo, Redo]), all(vec![EnterCopy, EnterCut, EnterPaste, Delete])],
        // Rename, Resize and Collision Layers go to Level Settings with 2-8.
        Level => vec![
            all(vec![SetSpawn, AddNamedSpawn]),
            all(vec![RenameLevel, ResizeLevel, CollisionLayers]),
        ],
        View => vec![
            all(vec![
                ToggleHierarchy,
                TogglePalette,
                ToggleInspector,
                ToggleFileBrowser,
                ToggleConsole,
            ]),
            all(vec![ToggleGrid, TogglePhysics]),
            all(vec![ResetLayout]),
        ],
        Tools => vec![all(vec![
            SetTool(ToolKind::Paint),
            SetTool(ToolKind::Rect),
            SetTool(ToolKind::Line),
            SetTool(ToolKind::Fill),
            EnterInspect,
        ])],
        Help => vec![all(vec![OpenDocs, ToggleHelp])],
        Layers => vec![all(vec![SetLayer(0), SetLayer(1), SetLayer(2)])],
        Theme => vec![
            themes.iter().map(|name| named(name.clone(), SetTheme(name.clone()))).collect(),
            UiScaleChoice::ALL.iter().map(|&c| named(c.menu_label(), SetUiScale(c))).collect(),
        ],
    })
}

impl MenuState {
    /// `[x]` or `(o)` in front, for what is on or off.
    fn mark(&self, action: &ToolbarAction) -> Option<Mark> {
        Some(match action {
            ToggleHierarchy => Mark::Tick(self.show_hierarchy),
            TogglePalette => Mark::Tick(self.show_palette),
            ToggleInspector => Mark::Tick(self.show_inspector),
            ToggleFileBrowser => Mark::Tick(self.show_file_browser),
            ToggleConsole => Mark::Tick(self.show_console),
            ToggleGrid => Mark::Tick(self.show_grid),
            TogglePhysics => Mark::Tick(self.show_physics),
            SetLayer(layer) => Mark::Choice(*layer == self.active_layer),
            SetTheme(name) => Mark::Choice(*name == self.current_theme),
            SetUiScale(choice) => Mark::Choice(*choice == self.current_ui_scale),
            _ => return None,
        })
    }

    /// Whether it would do anything now.
    fn allows(&self, action: &ToolbarAction) -> bool {
        match action {
            Undo => self.can_undo,
            Redo => self.can_redo,
            EnterPaste => self.clipboard_full,
            Delete => self.something_selected,
            _ => true,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_of_every_menu_has_a_name() {
        for (kind, name) in MENUS {
            let lines = menu_entries(kind, &["one".to_string()]);
            assert!(!lines.is_empty(), "{name}");
            assert!(lines.iter().all(|l| !l.label.is_empty()), "{name}");
            assert!(!lines.last().unwrap().ends_group, "{name}: no line under the last group");
        }
    }
}
