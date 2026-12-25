// editor/shortcuts.rs — every key of the map screen, in one table: which keys,
// what they do, and what that is called.
//
// Everything that has to know about them reads this table: the key handling
// (`input/shortcuts.rs`), the menus (`ui/menu.rs`), the status bar
// (`impl_render/bars.rs`) and the "?" page. So a key cannot do one thing and be
// shown as another, and changing one is changing a line here.
//
// Two rules, both tested below:
//
//   - No key has two actions. The only keys with a second meaning are those that
//     turn what is being pasted, and only while something is being pasted.
//   - Ctrl, Shift and Alt count. Ctrl+C is not C with something held down: if it
//     is not in the table, it does nothing.
//
// Actions without a key are here as well, for their names. What the mouse does
// is not: that is not one press (`MOUSE` lists it for the "?" page).

use super::impl_state::NewObject;
use super::ui::{ToolKind, ToolbarAction};
use bristlebit::input::{InputManager, Key};
use ToolbarAction::*;

/// One key with what has to be held down with it.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Chord {
    pub key: Key,
    pub ctrl: bool,
    pub shift: bool,
}

const fn key(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: false }
}
const fn shift(key: Key) -> Chord {
    Chord { key, ctrl: false, shift: true }
}
const fn ctrl(key: Key) -> Chord {
    Chord { key, ctrl: true, shift: false }
}
const fn ctrl_shift(key: Key) -> Chord {
    Chord { key, ctrl: true, shift: true }
}

impl Chord {
    /// As it is written in a menu: `Ctrl+S`.
    pub fn label(&self) -> String {
        if *self == shift(Key::Slash) {
            return "?".to_string();
        }
        let ctrl = if self.ctrl { "Ctrl+" } else { "" };
        let shift = if self.shift { "Shift+" } else { "" };
        format!("{ctrl}{shift}{}", key_label(self.key))
    }
}

fn key_label(key: Key) -> String {
    match key {
        Key::Escape => "Esc".into(),
        Key::Delete => "Del".into(),
        Key::Semicolon => ";".into(),
        Key::Apostrophe => "'".into(),
        Key::LeftBracket => "[".into(),
        Key::RightBracket => "]".into(),
        // `Key1` is the 1 above the letters.
        other => format!("{other:?}").replace("Key", ""),
    }
}

/// Where a line stands on the "?" page.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Group {
    Tools,
    Edit,
    Level,
    View,
    File,
    /// Only while something is being pasted.
    Pasting,
}

pub struct Shortcut {
    pub action: ToolbarAction,
    /// As the menus write it. "..." at the end: a box or a page opens.
    pub name: &'static str,
    /// The first one is shown in the menus.
    pub keys: &'static [Chord],
    pub group: Group,
}

const fn row(
    group: Group,
    action: ToolbarAction,
    name: &'static str,
    keys: &'static [Chord],
) -> Shortcut {
    Shortcut { action, name, keys, group }
}

pub static SHORTCUTS: &[Shortcut] = &[
    // ── Tools ────────────────────────────────────────────────────────────────
    row(Group::Tools, SetTool(ToolKind::Paint), "Brush", &[key(Key::B)]),
    row(Group::Tools, SetTool(ToolKind::Rect), "Rectangle", &[key(Key::R)]),
    row(Group::Tools, SetTool(ToolKind::Line), "Line", &[key(Key::L)]),
    row(Group::Tools, SetTool(ToolKind::Fill), "Fill", &[key(Key::F)]),
    row(Group::Tools, SetTool(ToolKind::Erase), "Eraser", &[key(Key::E)]),
    row(Group::Tools, EnterInspect, "Select", &[key(Key::Q)]),
    row(Group::Tools, SetLayer(0), "Background", &[key(Key::Key1)]),
    row(Group::Tools, SetLayer(1), "Main", &[key(Key::Key2)]),
    row(Group::Tools, SetLayer(2), "Foreground", &[key(Key::Key3)]),
    row(Group::Tools, PickTile(0), "Palette, tile 1", &[key(Key::Key4)]),
    row(Group::Tools, PickTile(1), "Palette, tile 2", &[key(Key::Key5)]),
    row(Group::Tools, PickTile(2), "Palette, tile 3", &[key(Key::Key6)]),
    row(Group::Tools, PickTile(3), "Palette, tile 4", &[key(Key::Key7)]),
    row(Group::Tools, PickTile(4), "Palette, tile 5", &[key(Key::Key8)]),
    row(Group::Tools, PickTile(5), "Palette, tile 6", &[key(Key::Key9)]),
    row(Group::Tools, PickTile(6), "Palette, tile 7", &[key(Key::Key0)]),
    // ── Edit ─────────────────────────────────────────────────────────────────
    row(Group::Edit, Undo, "Undo", &[ctrl(Key::Z)]),
    row(Group::Edit, Redo, "Redo", &[ctrl(Key::Y)]),
    row(Group::Edit, EnterCopy, "Copy Area", &[key(Key::C)]),
    row(Group::Edit, EnterCut, "Cut Area", &[key(Key::X)]),
    row(Group::Edit, EnterPaste, "Paste", &[key(Key::V)]),
    row(Group::Edit, Duplicate, "Duplicate", &[ctrl(Key::D)]),
    row(Group::Edit, Delete, "Delete", &[key(Key::Delete)]),
    row(Group::Edit, EditTag, "Tag...", &[key(Key::I)]),
    row(Group::Edit, AttachScript, "Script...", &[key(Key::T)]),
    row(Group::Edit, EditExit, "Exit...", &[key(Key::D)]),
    row(Group::Edit, ToggleSolid, "Solid", &[key(Key::Semicolon)]),
    row(Group::Edit, ToggleTrigger, "Trigger", &[key(Key::Apostrophe)]),
    row(Group::Edit, OpenTilesets, "Tilesets...", &[]),
    row(Group::Edit, OpenClipEditor, "Animation Clips...", &[]),
    row(Group::Edit, EditorSettings, "Editor Settings...", &[]),
    row(Group::Edit, Cancel, "Cancel", &[key(Key::Escape)]),
    // ── Level ────────────────────────────────────────────────────────────────
    row(Group::Level, AddObject(NewObject::Plain), "Add Object", &[]),
    row(Group::Level, AddObject(NewObject::Player), "Add Player", &[]),
    row(Group::Level, AddNamedSpawn, "Add Spawn...", &[shift(Key::P)]),
    row(Group::Level, RenameLevel, "Rename...", &[key(Key::N)]),
    row(Group::Level, ResizeLevel, "Resize...", &[key(Key::Z)]),
    row(Group::Level, CollisionLayers, "Collision Layers...", &[]),
    // ── View ─────────────────────────────────────────────────────────────────
    row(Group::View, ToggleHierarchy, "Hierarchy", &[key(Key::H)]),
    row(Group::View, TogglePalette, "Palette", &[key(Key::F4)]),
    row(Group::View, ToggleInspector, "Inspector", &[key(Key::F2)]),
    row(Group::View, ToggleFileBrowser, "Files", &[]),
    row(Group::View, ToggleConsole, "Console", &[key(Key::F1)]),
    row(Group::View, ClearConsole, "Clear the Console", &[]),
    row(Group::View, ToggleGrid, "Grid", &[key(Key::Tab)]),
    row(Group::View, TogglePhysics, "Collision", &[key(Key::G)]),
    row(Group::View, ShowGraph, "Graph", &[ctrl(Key::G)]),
    row(Group::View, ResetView, "Go to the player, or the middle", &[key(Key::Home)]),
    row(Group::View, ResetLayout, "Reset Layout", &[ctrl(Key::Key0)]),
    // ── File ─────────────────────────────────────────────────────────────────
    row(Group::File, NewLevel, "New Level...", &[]),
    row(Group::File, NewScript, "New Script...", &[]),
    row(Group::File, NewScene, "New Scene...", &[]),
    row(Group::File, OpenLevel, "Open Level...", &[ctrl(Key::O)]),
    row(Group::File, Save, "Save", &[ctrl(Key::S)]),
    row(Group::File, SaveAs, "Save As...", &[ctrl_shift(Key::S)]),
    row(Group::File, SaveAll, "Save All", &[]),
    row(Group::File, ImportTileset, "Import Tileset...", &[]),
    row(Group::File, ProjectSettings, "Project Settings...", &[]),
    row(Group::File, Export, "Export Game...", &[]),
    row(Group::File, Play, "Play", &[key(Key::F5)]),
    row(Group::File, PlayFromHere, "Play From Here", &[shift(Key::F5)]),
    row(Group::File, CloseProject, "Close Project", &[]),
    row(Group::File, OpenDocs, "Script Functions", &[]),
    row(Group::File, ToggleHelp, "Shortcuts", &[shift(Key::Slash)]),
    // ── While pasting ────────────────────────────────────────────────────────
    row(Group::Pasting, PasteFlipX, "Flip across", &[key(Key::H)]),
    row(Group::Pasting, PasteFlipY, "Flip down", &[key(Key::J)]),
    row(Group::Pasting, PasteTurnLeft, "Turn left", &[key(Key::LeftBracket)]),
    row(Group::Pasting, PasteTurnRight, "Turn right", &[key(Key::RightBracket)]),
];

/// What the mouse does on the map, for the "?" page.
pub const MOUSE: &[(&str, &str)] = &[
    ("Wheel", "Zoom"),
    ("Ctrl+wheel", "Zoom faster"),
    ("Middle drag", "Move the map"),
    ("Arrows", "Move the map"),
    ("Right click", "Erase, or a menu"),
    ("Shift+drag", "Rectangle"),
    ("Alt+drag", "Scatter"),
];

/// The line of the table that is about `action`.
pub fn of(action: &ToolbarAction) -> Option<&'static Shortcut> {
    SHORTCUTS.iter().find(|s| s.action == *action)
}

impl Shortcut {
    /// The key as the menus show it, or nothing.
    pub fn key_label(&self) -> String {
        self.keys.first().map(Chord::label).unwrap_or_default()
    }
    /// The name without the "...", for places where nothing opens.
    pub fn short_name(&self) -> &'static str {
        self.name.trim_end_matches("...")
    }
}

/// What was pressed in this step, with its key, in the order of the presses. While
/// something is being pasted, the keys that turn it come before those of the map.
pub fn pressed(input: &InputManager, pasting: bool) -> Vec<(Key, &'static Shortcut)> {
    if input.is_held(Key::LeftAlt) || input.is_held(Key::RightAlt) {
        return Vec::new();
    }
    let ctrl = input.is_held(Key::LeftCtrl) || input.is_held(Key::RightCtrl);
    let shift = input.is_held(Key::LeftShift) || input.is_held(Key::RightShift);
    let is_pressed = |c: &&Chord| (c.ctrl, c.shift) == (ctrl, shift) && input.just_pressed(c.key);
    let mut found: Vec<(Chord, &'static Shortcut)> = Vec::new();
    for only_pasting in [true, false] {
        let rows = SHORTCUTS.iter().filter(|s| (s.group == Group::Pasting) == only_pasting);
        for s in rows.filter(|_| pasting || !only_pasting) {
            if let Some(c) = s.keys.iter().find(is_pressed) {
                if !found.iter().any(|(taken, _)| taken == c) {
                    found.push((*c, s));
                }
            }
        }
    }
    found.sort_by_key(|(chord, _)| input.place_of(chord.key));
    found.into_iter().map(|(chord, s)| (chord.key, s)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn chords(pasting: bool) -> Vec<(Chord, &'static str)> {
        let rows = SHORTCUTS.iter().filter(|s| (s.group == Group::Pasting) == pasting);
        rows.flat_map(|s| s.keys.iter().map(|c| (*c, s.name))).collect()
    }

    #[test]
    fn no_key_has_two_actions() {
        for pasting in [false, true] {
            let all = chords(pasting);
            for (n, (chord, name)) in all.iter().enumerate() {
                let other = all[..n].iter().find(|(c, _)| c == chord);
                assert!(other.is_none(), "{} is {name} and {other:?}", chord.label());
            }
        }
        // While pasting, H turns the piece over. It is the one key that means
        // something else then.
        let map = chords(false);
        let both: Vec<String> = chords(true)
            .iter()
            .filter(|(c, _)| map.iter().any(|(m, _)| m == c))
            .map(|(c, _)| c.label())
            .collect();
        assert_eq!(both, ["H"]);
    }

    #[test]
    fn no_action_and_no_name_is_there_twice() {
        for (n, s) in SHORTCUTS.iter().enumerate() {
            assert!(!s.name.is_empty());
            let twin = SHORTCUTS[..n].iter().find(|o| o.action == s.action || o.name == s.name);
            assert!(twin.is_none(), "{} and {:?}", s.name, twin.map(|t| t.name));
        }
    }

    /// Every letter there is: with Ctrl held down it does what the table says
    /// about Ctrl and that letter, or nothing.
    #[test]
    fn ctrl_and_a_letter_never_runs_the_letter_alone() {
        const LETTERS: [Key; 26] = [
            Key::A,
            Key::B,
            Key::C,
            Key::D,
            Key::E,
            Key::F,
            Key::G,
            Key::H,
            Key::I,
            Key::J,
            Key::K,
            Key::L,
            Key::M,
            Key::N,
            Key::O,
            Key::P,
            Key::Q,
            Key::R,
            Key::S,
            Key::T,
            Key::U,
            Key::V,
            Key::W,
            Key::X,
            Key::Y,
            Key::Z,
        ];
        for letter in LETTERS {
            for held in [Key::LeftCtrl, Key::RightCtrl, Key::LeftAlt] {
                for pasting in [false, true] {
                    let mut input = InputManager::new();
                    input.handle_pressed(held);
                    input.handle_pressed(letter);
                    input.consume_step();
                    for (_, s) in pressed(&input, pasting) {
                        assert!(held != Key::LeftAlt, "Alt+{letter:?} ran {}", s.name);
                        assert!(s.keys.contains(&ctrl(letter)), "Ctrl+{letter:?} ran {}", s.name);
                    }
                }
            }
        }
    }

    #[test]
    fn keys_are_written_as_on_the_keyboard() {
        let label = |action| of(&action).unwrap().key_label();
        assert_eq!(label(Save), "Ctrl+S");
        assert_eq!(label(SaveAs), "Ctrl+Shift+S");
        assert_eq!(label(ToggleHelp), "?");
        assert_eq!(label(Delete), "Del");
        assert_eq!(label(SetLayer(0)), "1");
        assert_eq!(label(ResetLayout), "Ctrl+0");
        assert_eq!(label(SaveAll), "");
    }
}
