// ui.rs — the state behind script menus and dialogue boxes: which are open,
// what's highlighted, which page is showing, and how the keyboard moves
// them.
//
// ── WHY (Step 9-3, docs/bristlebit-master-plan.md §5.8) ─────────────────────────
//
// Before 9-3, `draw_menu(...)` only DREW a list with one row highlighted —
// every script that wanted a working menu kept its own selection index,
// read the arrow keys itself, and redrew the list every frame (the old
// built-in pause menu did exactly that). Dialogue had nothing at all.
//
// A menu or dialogue box is now engine-owned state, here, in the
// simulation: a script opens one (`menu_open`, `draw_dialogue`), the engine
// moves the highlight / turns the page / confirms / cancels from the step's
// buffered input BEFORE any script runs, and scripts poll the result
// (`menu_selection`, `menu_closed`, `dialogue_done`). The keys a widget uses
// are taken out of that step's input, so a player doesn't walk while a menu
// is open. Being simulation state, it's deterministic, replays, and saves.
//
// Every menu and dialogue box belongs to one player (step 1-7, R147), and only
// that player's keys move it. The keys themselves never get this far: the
// computer a player sits at turns them into `MenuKeys`, which is what the
// other computers in a match are sent. Players who share a keyboard share it
// as before: it goes to the newest box any of them has open.
//
// Drawing is presentation: `bristlebit::play` draws whatever is open here
// with a real TTF font on the pixel path. Because the simulation can't
// measure a font, dialogue is wrapped and paged here by CHARACTER count —
// `wrap_text` — with a budget chosen so the bundled monospace UI font fits
// one character per cell (`bristlebit/src/play/ui_draw.rs`).

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};

use crate::command::InputSnapshot;

/// Lines of text one dialogue page shows.
pub const DIALOGUE_LINES: usize = 3;
/// Closed menus kept readable (`menu_selection`/`menu_closed`) until a
/// script forgets them with `menu_close`; past this many, the oldest go.
pub const MAX_CLOSED_MENUS: usize = 32;

/// Keys a widget reads.
const UP: [&str; 2] = ["up", "w"];
const DOWN: [&str; 2] = ["down", "s"];
const CONFIRM: [&str; 2] = ["enter", "space"];
const CANCEL: &str = "escape";

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum MenuState {
    Open,
    Confirmed,
    Cancelled,
}

/// Players, by number. Here it is always the ones at one keyboard.
pub type Players = BTreeSet<u8>;

/// Which menu keys a player pressed in one tick, whatever their real keys are.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct MenuKeys {
    pub up: bool,
    pub down: bool,
    pub confirm: bool,
    pub cancel: bool,
}

/// One menu.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Menu {
    pub items: Vec<String>,
    pub selected: usize,
    pub state: MenuState,
    pub title: String,
    /// Top-left cell; `None` centres it on that axis.
    pub x: Option<i64>,
    pub y: Option<i64>,
    /// Width in cells; `None` fits the longest item or title.
    pub width: Option<i64>,
    /// Escape cancels it.
    pub cancelable: bool,
    /// The entity whose script opened it — popping that entity's scene
    /// closes it (`close_owned_by`).
    #[serde(default)]
    pub owner: i64,
    /// The player whose keys move it. Saves from before step 1-7 do not say,
    /// and had only one set of menus: player 0's.
    #[serde(default)]
    pub player: u8,
}

/// The dialogue box.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Dialogue {
    pub id: i64,
    pub speaker: String,
    /// The text as given — `draw_dialogue` with the same text and speaker
    /// while this is still showing does nothing.
    pub text: String,
    /// Wrapped lines, `DIALOGUE_LINES` per page.
    pub pages: Vec<Vec<String>>,
    pub page: usize,
    pub done: bool,
    /// The entity whose script opened it — see `Menu::owner`.
    #[serde(default)]
    pub owner: i64,
    /// The player who reads it — see `Menu::player`.
    #[serde(default)]
    pub player: u8,
}

/// Every open (and recently closed) widget, of every player.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(from = "SavedUi")]
pub struct UiModel {
    pub menus: BTreeMap<i64, Menu>,
    /// One dialogue box per player: opening another replaces it.
    pub dialogues: BTreeMap<u8, Dialogue>,
    /// The next id `menu_open`/`draw_dialogue` hands out. Shared by all
    /// players, so an id alone says which menu is meant.
    pub next_id: i64,
}

/// `UiModel` as any save has it. Before save format 2 there was a single
/// `dialogue`, for whoever was playing.
#[derive(Deserialize)]
struct SavedUi {
    menus: BTreeMap<i64, Menu>,
    #[serde(default)]
    dialogue: Option<Dialogue>,
    #[serde(default)]
    dialogues: BTreeMap<u8, Dialogue>,
    next_id: i64,
}

impl From<SavedUi> for UiModel {
    fn from(saved: SavedUi) -> Self {
        let mut dialogues = saved.dialogues;
        if let Some(d) = saved.dialogue {
            dialogues.entry(d.player).or_insert(d);
        }
        UiModel { menus: saved.menus, dialogues, next_id: saved.next_id }
    }
}

/// A widget request a script queued this pass.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub enum UiOp {
    OpenMenu(i64, Menu),
    CloseMenu(i64),
    OpenDialogue(Dialogue),
    /// Turn the page of this player's dialogue box, or of everyone's.
    AdvanceDialogue(Option<u8>),
    /// Close this player's dialogue box, or everyone's.
    CloseDialogue(Option<u8>),
}

impl UiModel {
    /// The dialogue box showing to any of `players`: the newest, if several.
    pub fn open_dialogue(&self, players: &Players) -> Option<&Dialogue> {
        self.dialogues
            .values()
            .filter(|d| !d.done && players.contains(&d.player))
            .max_by_key(|d| d.id)
    }

    /// Whether any player has a dialogue box open.
    pub fn any_dialogue_open(&self) -> bool {
        self.dialogues.values().any(|d| !d.done)
    }

    /// The menu of `players` that has the keyboard: the newest open one.
    pub fn active_menu(&self, players: &Players) -> Option<(i64, &Menu)> {
        let open = |m: &Menu| m.state == MenuState::Open && players.contains(&m.player);
        self.menus.iter().rev().find(|(_, m)| open(m)).map(|(&id, m)| (id, m))
    }

    /// The open menus of `players`, oldest first (the drawing order).
    pub fn open_menus<'a>(
        &'a self,
        players: &'a Players,
    ) -> impl Iterator<Item = (i64, &'a Menu)> + 'a {
        self.menus
            .iter()
            .filter(|(_, m)| m.state == MenuState::Open && players.contains(&m.player))
            .map(|(&id, m)| (id, m))
    }

    /// The highlighted row of an open menu, the chosen row of a confirmed
    /// one, `-1` for a cancelled or unknown one.
    pub fn menu_selection(&self, id: i64) -> i64 {
        match self.menus.get(&id) {
            Some(m) if m.state != MenuState::Cancelled => m.selected as i64,
            _ => -1,
        }
    }

    /// True once confirmed or cancelled (and for an unknown id).
    pub fn menu_closed(&self, id: i64) -> bool {
        self.menus.get(&id).map(|m| m.state != MenuState::Open).unwrap_or(true)
    }

    /// True once dialogue `id` was read to the end, closed, or replaced.
    pub fn dialogue_done(&self, id: i64) -> bool {
        self.dialogues.values().find(|d| d.id == id).map(|d| d.done).unwrap_or(true)
    }

    /// Closes every menu and dialogue that entity `owner`'s script opened —
    /// a popped scene's widgets go with it.
    pub fn close_owned_by(&mut self, owner: i64) {
        self.menus.retain(|_, m| m.owner != owner);
        for d in self.dialogues.values_mut().filter(|d| d.owner == owner) {
            d.done = true;
        }
    }

    /// The boxes of `player`, or everyone's.
    fn dialogues_of(&mut self, player: Option<u8>) -> impl Iterator<Item = &mut Dialogue> {
        self.dialogues.values_mut().filter(move |d| player.is_none_or(|p| p == d.player))
    }

    fn advance_dialogue(&mut self, player: Option<u8>) {
        for d in self.dialogues_of(player).filter(|d| !d.done) {
            if d.page + 1 < d.pages.len() {
                d.page += 1;
            } else {
                d.done = true;
            }
        }
    }

    /// Applies one pass's requests, in order.
    pub fn apply(&mut self, ops: Vec<UiOp>) {
        for op in ops {
            match op {
                UiOp::OpenMenu(id, menu) => {
                    self.menus.insert(id, menu);
                    self.next_id = self.next_id.max(id.saturating_add(1));
                }
                UiOp::CloseMenu(id) => {
                    self.menus.remove(&id);
                }
                UiOp::OpenDialogue(d) => {
                    self.next_id = self.next_id.max(d.id.saturating_add(1));
                    self.dialogues.insert(d.player, d);
                }
                UiOp::AdvanceDialogue(player) => self.advance_dialogue(player),
                UiOp::CloseDialogue(player) => {
                    self.dialogues_of(player).for_each(|d| d.done = true);
                }
            }
        }
        self.trim_closed();
    }

    /// Applies what `player`'s `on_input` asked for. A player can only touch
    /// their own widgets, whatever the request says.
    pub fn apply_from(&mut self, player: u8, ops: &[UiOp]) {
        let own = |id: &i64| self.menus.get(id).is_none_or(|m| m.player == player);
        let ops = ops
            .iter()
            .filter(|op| match op {
                UiOp::OpenMenu(id, _) | UiOp::CloseMenu(id) => own(id),
                _ => true,
            })
            .cloned()
            .map(|op| match op {
                UiOp::OpenMenu(id, menu) => UiOp::OpenMenu(id, Menu { player, ..menu }),
                UiOp::OpenDialogue(d) => UiOp::OpenDialogue(Dialogue { player, ..d }),
                UiOp::AdvanceDialogue(_) => UiOp::AdvanceDialogue(Some(player)),
                UiOp::CloseDialogue(_) => UiOp::CloseDialogue(Some(player)),
                close @ UiOp::CloseMenu(_) => close,
            })
            .collect();
        self.apply(ops);
    }

    fn trim_closed(&mut self) {
        let closed: Vec<i64> = self
            .menus
            .iter()
            .filter(|(_, m)| m.state != MenuState::Open)
            .map(|(&id, _)| id)
            .collect();
        for id in closed.iter().take(closed.len().saturating_sub(MAX_CLOSED_MENUS)) {
            self.menus.remove(id);
        }
    }

    /// Whether an Escape press by `players` right now closes a menu, and so
    /// must not also open the pause menu (R131). Not for a dialogue box or a
    /// menu that can't be cancelled: they ignore Escape, and the player must
    /// still be able to pause or quit there.
    pub fn escape_closes_menu(&self, players: &Players) -> bool {
        self.open_dialogue(players).is_none()
            && self.active_menu(players).is_some_and(|(_, m)| m.cancelable)
    }

    /// Which of `players`, sharing one keyboard, it belongs to right now, and
    /// the menu keys pressed on it: a dialogue box first (it's modal), else
    /// the newest open menu. `None` with no widget open.
    pub fn read_keys(&self, players: &Players, input: &InputSnapshot) -> Option<(u8, MenuKeys)> {
        let player = self
            .open_dialogue(players)
            .map(|d| d.player)
            .or_else(|| self.active_menu(players).map(|(_, m)| m.player))?;
        let pressed = |keys: &[&str]| keys.iter().any(|k| input.pressed.contains(*k));
        let keys = MenuKeys {
            up: pressed(&UP),
            down: pressed(&DOWN),
            confirm: pressed(&CONFIRM),
            cancel: pressed(&[CANCEL]),
        };
        Some((player, keys))
    }

    /// `player`'s menu keys, at the start of a tick: they go to that player's
    /// dialogue box, or else to their newest open menu.
    pub fn press(&mut self, player: u8, keys: MenuKeys) {
        let me = Players::from([player]);
        if self.open_dialogue(&me).is_some() {
            if keys.confirm {
                self.advance_dialogue(Some(player));
            }
            return;
        }
        let Some((id, _)) = self.active_menu(&me) else { return };
        let Some(m) = self.menus.get_mut(&id) else { return };
        let n = m.items.len().max(1);
        if keys.up {
            m.selected = (m.selected + n - 1) % n;
        }
        if keys.down {
            m.selected = (m.selected + 1) % n;
        }
        if keys.confirm && !m.items.is_empty() {
            m.state = MenuState::Confirmed;
        } else if keys.cancel && m.cancelable {
            m.state = MenuState::Cancelled;
        }
    }
}

/// `input` without the keys an open widget uses, pressed or held: what scripts
/// see while one is open, so that a player doesn't walk through a menu.
pub fn without_menu_keys(input: &InputSnapshot) -> InputSnapshot {
    let mut rest = input.clone();
    for k in UP.iter().chain(&DOWN).chain(&CONFIRM).chain([&CANCEL]) {
        rest.pressed.remove(*k);
        rest.held.remove(*k);
    }
    rest
}

/// `text` word-wrapped to at most `width` characters per line: breaks at
/// spaces, honours `\n`, and hard-breaks a single word longer than a line
/// (so every line really fits). Always at least one line.
pub fn wrap_text(text: &str, width: usize) -> Vec<String> {
    let width = width.max(1);
    let mut lines = Vec::new();
    for para in text.split('\n') {
        let mut line = String::new();
        for word in para.split(' ').filter(|w| !w.is_empty()) {
            let mut word: Vec<char> = word.chars().collect();
            while word.len() > width {
                if !line.is_empty() {
                    lines.push(std::mem::take(&mut line));
                }
                lines.push(word.drain(..width).collect());
            }
            let word: String = word.into_iter().collect();
            let fits = line.chars().count() + usize::from(!line.is_empty()) + word.chars().count();
            if !line.is_empty() && fits > width {
                lines.push(std::mem::take(&mut line));
            }
            if !line.is_empty() {
                line.push(' ');
            }
            line.push_str(&word);
        }
        lines.push(line);
    }
    lines
}

/// `text` wrapped to `width` and cut into pages of `DIALOGUE_LINES`.
pub fn paginate(text: &str, width: usize) -> Vec<Vec<String>> {
    let lines = wrap_text(text, width);
    lines.chunks(DIALOGUE_LINES).map(|c| c.to_vec()).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The one player of a game with one player.
    fn me() -> Players {
        Players::from([0])
    }

    /// One tick's keys, with everyone at this keyboard.
    fn handle(ui: &mut UiModel, input: &InputSnapshot) -> Option<InputSnapshot> {
        let (player, keys) = ui.read_keys(&Players::from([0, 1]), input)?;
        ui.press(player, keys);
        Some(without_menu_keys(input))
    }

    fn keys(k: &[&str]) -> InputSnapshot {
        let s: BTreeSet<String> = k.iter().map(|x| x.to_string()).collect();
        InputSnapshot { held: s.clone(), pressed: s }
    }

    fn menu(items: &[&str]) -> Menu {
        Menu {
            items: items.iter().map(|s| s.to_string()).collect(),
            selected: 0,
            state: MenuState::Open,
            title: String::new(),
            x: None,
            y: None,
            width: None,
            cancelable: true,
            owner: 0,
            player: 0,
        }
    }

    #[test]
    fn a_popped_scenes_widgets_close_with_it() {
        let mut ui = UiModel::default();
        let mut mine = menu(&["a"]);
        mine.owner = 7;
        ui.apply(vec![UiOp::OpenMenu(0, menu(&["b"])), UiOp::OpenMenu(1, mine)]);
        ui.close_owned_by(7);
        assert!(ui.menus.contains_key(&0) && !ui.menus.contains_key(&1));
    }

    #[test]
    fn wrap_breaks_at_spaces_honours_newlines_and_splits_long_words() {
        assert_eq!(wrap_text("the quick brown fox", 9), vec!["the quick", "brown fox"]);
        assert_eq!(wrap_text("a\nb", 10), vec!["a", "b"]);
        assert_eq!(wrap_text("abcdefghij", 4), vec!["abcd", "efgh", "ij"]);
        assert_eq!(wrap_text("", 5), vec![""]);
        for line in wrap_text("lorem ipsum dolor sit amet, consectetur", 7) {
            assert!(line.chars().count() <= 7, "{line}");
        }
    }

    #[test]
    fn pages_hold_three_lines() {
        let p = paginate("one two three four five six seven", 5);
        assert_eq!(p.len(), 3);
        assert!(p.iter().all(|page| page.len() <= DIALOGUE_LINES));
    }

    #[test]
    fn arrows_move_the_newest_menu_and_wrap_around_and_the_keys_are_taken() {
        let mut ui = UiModel::default();
        ui.apply(vec![
            UiOp::OpenMenu(0, menu(&["a", "b"])),
            UiOp::OpenMenu(1, menu(&["x", "y", "z"])),
        ]);
        let left = handle(&mut ui, &keys(&["up", "d"])).expect("a menu took input");
        assert_eq!(ui.menu_selection(1), 2, "up from the top wraps to the bottom");
        assert_eq!(ui.menu_selection(0), 0, "only the newest menu moves");
        assert!(!left.pressed.contains("up") && left.pressed.contains("d"));
    }

    #[test]
    fn confirm_and_cancel_close_a_menu() {
        let mut ui = UiModel::default();
        ui.apply(vec![UiOp::OpenMenu(5, menu(&["a", "b"]))]);
        handle(&mut ui, &keys(&["down"]));
        handle(&mut ui, &keys(&["enter"]));
        assert!(ui.menu_closed(5));
        assert_eq!(ui.menu_selection(5), 1);

        let mut ui = UiModel::default();
        ui.apply(vec![UiOp::OpenMenu(5, menu(&["a"]))]);
        handle(&mut ui, &keys(&["escape"]));
        assert!(ui.menu_closed(5));
        assert_eq!(ui.menu_selection(5), -1, "cancelled");

        let mut m = menu(&["a"]);
        m.cancelable = false;
        let mut ui = UiModel::default();
        ui.apply(vec![UiOp::OpenMenu(5, m)]);
        handle(&mut ui, &keys(&["escape"]));
        assert!(!ui.menu_closed(5), "a menu that can't be cancelled ignores Escape");
    }

    #[test]
    fn dialogue_pages_turn_on_confirm_and_it_closes_after_the_last() {
        let mut ui = UiModel::default();
        let d = Dialogue {
            id: 3,
            speaker: "Old man".into(),
            text: "t".into(),
            pages: vec![vec!["one".into()], vec!["two".into()]],
            page: 0,
            done: false,
            owner: 0,
            player: 0,
        };
        ui.apply(vec![UiOp::OpenDialogue(d), UiOp::OpenMenu(4, menu(&["a"]))]);
        handle(&mut ui, &keys(&["enter"]));
        assert_eq!(ui.open_dialogue(&me()).map(|d| d.page), Some(1));
        assert!(!ui.menu_closed(4), "the dialogue had the keyboard, not the menu");
        handle(&mut ui, &keys(&["space"]));
        assert!(ui.dialogue_done(3));
        assert!(ui.open_dialogue(&me()).is_none());
    }

    #[test]
    fn no_widget_leaves_input_alone() {
        let mut ui = UiModel::default();
        assert!(handle(&mut ui, &keys(&["enter"])).is_none());
    }

    #[test]
    fn only_the_newest_closed_menus_are_kept() {
        let mut ui = UiModel::default();
        for id in 0..(MAX_CLOSED_MENUS as i64 + 5) {
            let mut m = menu(&["a"]);
            m.state = MenuState::Confirmed;
            ui.apply(vec![UiOp::OpenMenu(id, m)]);
        }
        assert_eq!(ui.menus.len(), MAX_CLOSED_MENUS);
        assert!(!ui.menus.contains_key(&0));
        assert!(ui.menu_closed(0), "a forgotten menu still reads as closed");
    }

    /// R147: each player has a set of menus of their own.
    #[test]
    fn a_players_keys_move_only_their_own_menu() {
        let mut ui = UiModel::default();
        let theirs = Menu { player: 1, ..menu(&["x", "y", "z"]) };
        ui.apply(vec![UiOp::OpenMenu(0, menu(&["a", "b"])), UiOp::OpenMenu(1, theirs)]);
        let down = MenuKeys { down: true, ..MenuKeys::default() };
        ui.press(0, down);
        assert_eq!((ui.menu_selection(0), ui.menu_selection(1)), (1, 0));
        ui.press(1, down);
        ui.press(1, down);
        assert_eq!((ui.menu_selection(0), ui.menu_selection(1)), (1, 2));
        // At separate computers, each keyboard belongs to its own player.
        assert_eq!(ui.read_keys(&me(), &keys(&["down"])), Some((0, down)));
        assert_eq!(ui.read_keys(&Players::from([1]), &keys(&["down"])), Some((1, down)));
    }

    /// R147: what arrives from another computer cannot reach into my menus.
    #[test]
    fn a_players_requests_touch_only_their_own_widgets() {
        let mut ui = UiModel::default();
        ui.apply(vec![UiOp::OpenMenu(0, menu(&["mine"]))]);
        ui.apply_from(
            1,
            &[UiOp::CloseMenu(0), UiOp::OpenMenu(0, menu(&["x"])), UiOp::OpenMenu(1, menu(&["y"]))],
        );
        assert_eq!(ui.menus[&0].items, ["mine"]);
        assert_eq!(ui.menus[&1].player, 1, "whoever it said it was for");
    }
}
