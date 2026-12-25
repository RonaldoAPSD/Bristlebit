// editor/context.rs — the right-click menus, as in docs/ui/09-menus.png: on a
// panel's title or tab, on a level's tab, in Files, on a line of the Hierarchy or
// of the list of clips, and on the map with the Select tool. With a tool that
// draws, the right button erases, as it always did.
//
// Lines that are not about what was clicked are left out. One that is, but can do
// nothing now, such as Play From Here without a player, is grey. The kit draws the menu exactly where
// the button was pressed, and always inside the window (R81, R83).

use bristlebit::kit::{Item, Style, Ui};
use bristlebit::mouse::MouseState;
use bristlebit::renderer::UiPainter;

use super::graph_nodes::{Group, NODES};
use super::impl_state::NewObject;
use super::pages::PageId;
use super::panel::{DockSide, PanelId};
use super::ui::{HierarchySelection, ToolbarAction, WidgetId};
use super::{EditorMode, EditorState};
use ToolbarAction::*;

/// What the kit calls it.
const NAME: &str = "Context";

/// An open right-click menu.
#[derive(Debug)]
pub struct ContextMenu {
    pub items: Vec<(&'static str, ToolbarAction)>,
    /// How many lines each group has. A line is drawn between two groups.
    groups: Vec<usize>,
    /// Where the button was pressed, in the kit's units.
    at: (f32, f32),
    is_new: bool,
}

type Lines = Vec<(&'static str, ToolbarAction)>;

impl EditorState {
    /// The right-click menu that is open.
    pub fn context_menu(&self) -> Option<&ContextMenu> {
        self.context.as_ref()
    }

    /// Opens the menu for what the right button was pressed on. `true` when
    /// there is one, and nothing else may react to the press.
    pub(super) fn open_context_menu(&mut self, mouse: &MouseState) -> bool {
        if !mouse.right_just_pressed() || !mouse.in_bounds {
            return false;
        }
        let (px, py) = self.ui_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y);
        // What was registered while drawing, so it is what the user sees (R64).
        let hit = self.ui_frame.hit(px, py);
        let in_files = self.panels.panel_at(px, py) == Some(PanelId::FileBrowser)
            && self.panels.get(PanelId::FileBrowser).content_rect().contains(px, py);
        let groups = match hit {
            Some(WidgetId::Tab(id) | WidgetId::TitleBar(id) | WidgetId::EdgeTab(id)) => {
                self.panel_menu(id)
            }
            Some(WidgetId::LevelTab(n)) => {
                if self.level.iter().count() < 2 {
                    self.say("The last level stays open.");
                    return true;
                }
                vec![vec![("Close", CloseLevel(n)), ("Close Others", CloseOtherLevels(n))]]
            }
            Some(WidgetId::TilesetTab(n)) => vec![vec![("Close", CloseTileset(n))]],
            Some(WidgetId::ScriptTab(n)) => vec![vec![("Close", CloseScript(n))]],
            // On this page the panel lists scripts, and not the folder of the map's.
            Some(WidgetId::ScriptFile(n)) => self.script_file_menu(Some(n)),
            _ if in_files && self.page == PageId::Script => self.script_file_menu(None),
            Some(WidgetId::ClipListRow(n)) => {
                let Some(row) = self.clip_rows().into_iter().nth(n) else { return false };
                vec![vec![("Duplicate", DuplicateClip { open: row.open, name: row.name })]]
            }
            Some(WidgetId::FileBrowserRow(n)) => self.files_menu(Some(n)),
            // On the page of the graph a line only leads to its graph.
            Some(WidgetId::HierarchyRow(_)) if self.page == PageId::Graph => return false,
            Some(WidgetId::HierarchyRow(what)) => {
                // The menu says what it is about: that line is marked.
                self.select_in_hierarchy(what);
                self.object_menu(what)
            }
            _ if in_files => self.files_menu(None),
            _ if self.graph_cell_under(mouse).is_some() && self.page == PageId::Graph => {
                node_menu(self.graph_cell_under(mouse))
            }
            _ if matches!(self.mode, EditorMode::Inspect) => {
                let cell = self.mouse_to_grid(mouse.pixel_x, mouse.pixel_y);
                let cell = cell.filter(|(x, y)| self.level.grid.in_bounds(*x, *y));
                let Some(cell) = cell else { return false };
                self.map_menu(cell)
            }
            _ => return false,
        };
        self.open_menu_of(groups, self.kit_space.logical_to_pt(mouse.pixel_x, mouse.pixel_y));
        true
    }

    fn open_menu_of(&mut self, groups: Vec<Lines>, at: (f32, f32)) {
        self.enter_typed_text();
        let groups: Vec<Lines> = groups.into_iter().filter(|g| !g.is_empty()).collect();
        self.context = Some(ContextMenu {
            groups: groups.iter().map(Vec::len).collect(),
            items: groups.into_iter().flatten().collect(),
            at,
            is_new: true,
        });
        self.ignore_drag = true;
    }

    /// The nodes there are, at a place in the kit's units. The one that is chosen goes
    /// in `cell`, or in the middle of the graph.
    pub(super) fn open_node_menu(&mut self, at: (f32, f32), cell: Option<(i32, i32)>) {
        self.open_menu_of(node_menu(cell), at);
    }

    fn panel_menu(&self, id: PanelId) -> Vec<Lines> {
        let panel = self.panels.get(id);
        let docked = !panel.floats && !panel.shrunk;
        let mut moves = Vec::new();
        for (name, side) in [
            ("Move Left", DockSide::Left),
            ("Move Right", DockSide::Right),
            ("Move To Bottom", DockSide::Bottom),
        ] {
            if !docked || panel.place.side() != side {
                moves.push((name, MovePanel(id, side)));
            }
        }
        if !panel.floats || panel.shrunk {
            moves.push(("Float Panel", FloatPanel(id)));
        }
        if !panel.shrunk {
            moves.push(("Shrink To Edge", ShrinkPanel(id)));
        }
        let mut closes = vec![("Close Tab", ClosePanel(id))];
        if docked && self.panels.tabs(panel.place).len() > 1 {
            closes.push(("Close Others", CloseOtherPanels(id)));
        }
        if self.panels.can_reopen() {
            closes.push(("Reopen Closed", ReopenPanels));
        }
        vec![moves, closes]
    }

    /// `n` is the file it is about.
    fn files_menu(&self, n: Option<usize>) -> Vec<Lines> {
        let new =
            vec![("New Folder", NewFolder), ("New Script", NewScript), ("New Level", NewLevel)];
        let delete = n.and_then(|n| self.file_browser_files.get(n)).and_then(|raw| {
            // Deleting a whole folder is not offered.
            if raw.contains("[UP]") || raw.starts_with("/ ") {
                return None;
            }
            let path = self.in_folder(raw.get(3..)?.trim());
            let path = match &self.project_folder {
                Some(root) => format!("{root}/{path}"),
                None => path,
            };
            Some(("Delete", DeleteFile(path)))
        });
        vec![new, delete.into_iter().collect()]
    }

    /// `n` is the script it is about.
    fn script_file_menu(&self, n: Option<usize>) -> Vec<Lines> {
        let root = self.project_folder.as_deref().unwrap_or_default();
        let path = n.and_then(|n| self.script_file_at(n)).map(|path| format!("{root}/{path}"));
        let delete = path.map(|path| ("Delete", DeleteFile(path)));
        vec![vec![("New Script", NewScript)], delete.into_iter().collect()]
    }

    /// For something in the Hierarchy, or on the map.
    fn object_menu(&self, what: HierarchySelection) -> Vec<Lines> {
        let mut edits = Vec::new();
        if let HierarchySelection::Object(id) = what {
            if self.level.grid.objects.get(&id).is_some_and(|o| o.script.is_some()) {
                edits.push(("Edit Script", EditScriptOf(what)));
            }
            edits.push(("Edit Graph", EditGraphOf(what)));
        }
        let rest = vec![
            ("Focus Camera", FocusOn(what)),
            ("Duplicate", DuplicateOf(what)),
            ("Delete", Remove(what)),
        ];
        vec![edits, rest]
    }

    /// For a cell of the map: the object or the spawn that is there, or else the
    /// ground and what can be put on it.
    fn map_menu(&mut self, cell: (i32, i32)) -> Vec<Lines> {
        // What is selected there already, else what is in front.
        let here = self.things_at(cell);
        let selected = self.selected_thing().filter(|what| here.contains(what));
        let what = selected.or(here.first().copied());
        self.selected_pos = Some(cell);
        self.hierarchy_sel = None;
        let is_ground = matches!(what, None | Some(HierarchySelection::Ground { .. }));
        if let Some(what) = what {
            self.select(what);
            if !is_ground {
                return self.object_menu(what);
            }
        }
        let (x, y) = cell;
        let mut lines = vec![
            ("Add Object", AddObjectAt(NewObject::Plain, x, y)),
            ("Add Player", AddObjectAt(NewObject::Player, x, y)),
            ("Add Spawn...", AddSpawnAt(x, y)),
        ];
        if !self.clipboard.is_empty() {
            lines.push(("Paste", PasteAt(x, y)));
        }
        let ground = what.map(|what| {
            vec![
                ("Make Object", MakeObject(x, y)),
                ("Duplicate", DuplicateOf(what)),
                ("Delete", Remove(what)),
            ]
        });
        vec![lines, ground.unwrap_or_default(), vec![("Play From Here", PlayAt(x, y))]]
    }

    /// Over everything else. What is chosen is done in the next step.
    pub(super) fn draw_context_menu(&mut self, painter: &mut UiPainter) {
        let Some(menu) = &self.context else { return };
        let off: Vec<bool> = menu.items.iter().map(|(_, a)| !self.can_do(a)).collect();
        let Some(menu) = &mut self.context else { return };
        let mut ends = 0;
        let last = menu.items.len();
        let ends: Vec<usize> = menu
            .groups
            .iter()
            .map(|n| {
                ends += n;
                ends
            })
            .collect();
        let items: Vec<Item> = menu
            .items
            .iter()
            .enumerate()
            .map(|(n, (name, action))| {
                // A long list says what each part of it is.
                let is_first = n == 0 || ends.contains(&n);
                let group = match action {
                    AddNode { key, .. } if is_first => group_of(key),
                    _ => "",
                };
                let item = Item::new(*name).key(group).off_if(off[n]);
                if n + 1 < last && ends.contains(&(n + 1)) {
                    item.then_line()
                } else {
                    item
                }
            })
            .collect();
        let style = Style::from_theme(&self.theme);
        let mut painter = UiPainter::new(painter.surface(), self.kit_space);
        let screen = painter.screen();
        self.kit.zone(NAME, true, true);
        let mut ui = Ui::new(&mut painter, self.font.as_mut(), style, &mut self.kit, NAME, screen);
        if std::mem::take(&mut menu.is_new) {
            ui.open_menu_at(NAME, menu.at);
        }
        let chosen = ui.context_menu(NAME, "", &items);
        let id = ui.id(NAME);
        painter.clip(None);
        if let Some((_, action)) = chosen.and_then(|n| menu.items.get(n)) {
            self.asked = Some(action.clone());
        }
        if self.kit.popup_of() != Some(id) {
            self.context = None;
            return;
        }
        for (n, r) in self.kit.popup_rows().to_vec().into_iter().enumerate() {
            self.ui_frame.push(WidgetId::ContextMenuRow(n), self.to_ui_rect(r));
        }
    }
}

/// Every kind of node, in its groups.
fn node_menu(at: Option<(i32, i32)>) -> Vec<Lines> {
    let of = |group: Group| {
        let nodes = NODES.iter().filter(|(g, _, _)| *g == group);
        nodes.map(|(_, key, name)| (*name, AddNode { key, at })).collect()
    };
    Group::ALL.into_iter().map(of).collect()
}

fn group_of(key: &str) -> &'static str {
    NODES.iter().find(|(_, k, _)| *k == key).map_or("", |(group, _, _)| group.name())
}
