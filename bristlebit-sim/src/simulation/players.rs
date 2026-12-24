// simulation/players.rs — which players sit at this computer, and turning
// what they press into orders (`orders.rs`).
//
// Reading the players and carrying a tick out are two separate things (step
// 1-7). Reading depends on the keyboard, the mouse and the screen, and those
// differ from one computer to the next. The tick depends only on the game and
// on everyone's orders, and those are the same everywhere. That is what keeps
// two computers in one match playing the same game (R142).

use std::collections::BTreeMap;
use std::rc::Rc;

use crate::components::Controller;
use crate::orders::{Devices, Orders, PlayerOrders, MAX_PLAYERS};
use crate::scripting::WorldSnapshot;
use crate::ui::{without_menu_keys, MenuKeys, Players};
use crate::world::EntityId;

use super::tick::PassInfo;
use super::{Simulation, TickInput};

/// Everyone: a game played at one computer, however many share it.
pub(super) fn all_players() -> Players {
    (0..MAX_PLAYERS).collect()
}

impl Simulation {
    /// Which players sit at this computer. All of them, unless told otherwise.
    /// Not part of the game: it is what differs between the computers.
    pub fn set_local_players(&mut self, players: impl IntoIterator<Item = u8>) {
        self.local_players = players.into_iter().collect();
    }
    pub fn local_players(&self) -> &Players {
        &self.local_players
    }

    /// What the players at this computer do in the coming tick: menu keys, and
    /// `on_input` for the one whose turn it is, if they are here.
    ///
    /// The game itself is left as it was. Give the result to `tick_with`,
    /// together with everyone else's.
    pub fn read_players(&mut self, input: &TickInput<'_>) -> Orders {
        self.read_players_and_world(input).0
    }

    /// `read_players`, and the world as `on_input` read it, if it ran.
    pub(super) fn read_players_and_world(
        &mut self,
        input: &TickInput<'_>,
    ) -> (Orders, Option<Rc<WorldSnapshot>>) {
        let mut orders = Orders::new();
        let widget = self.state.ui.read_keys(&self.local_players, input.input);
        // Step 9-3: an open menu or dialogue box gets the keyboard first. The
        // keys it uses are not there for scripts.
        let devices = Devices {
            players: self.local_players.clone(),
            keys: widget.map_or_else(|| input.input.clone(), |_| without_menu_keys(input.input)),
            mouse: input.mouse,
            gamepad: input.gamepad.clone(),
        };
        if let Some(&first) = self.local_players.first() {
            orders.entry(first).or_default().devices = Some(devices.clone());
        }
        if let Some((player, keys)) = widget.filter(|(_, keys)| *keys != MenuKeys::default()) {
            orders.entry(player).or_default().menu_keys = keys;
            // `on_input` already sees what those keys do to the menu.
            let mut ui = self.state.ui.clone();
            ui.press(player, keys);
            self.script_engine.set_ui_view(ui);
        }
        if self.world_paused() {
            return (orders, None);
        }

        // R136: before the level's first pass, so that what `on_input` draws is
        // kept. Not while paused: a paused level's HUD stays up.
        self.script_engine.clear_level_hud();
        self.level_hud_cleared = true;

        // The camera goes where `on_input` says for as long as it keeps saying
        // so. Behind a pause menu (above), and while the player's own move is
        // still being shown (below), it was not asked, so nothing changes.
        let asked = std::mem::take(&mut self.screen_camera);
        let Some(actor) = self.state.scheduler.peek() else { return (orders, None) };
        let player = self.player_of(actor);
        if player.is_some_and(|p| !self.local_players.contains(&p)) {
            // Someone at another computer is playing. Whatever is pressed here
            // meanwhile was not meant for the turn that comes after theirs.
            self.waiting_presses = Default::default();
            return (orders, None);
        }
        if self.will_wait_for_animation(actor) {
            // D19: a key tapped meanwhile is for the turn that is coming.
            self.waiting_presses.add(&devices);
            self.screen_camera = asked;
            return (orders, None);
        }
        let Some(player) = player else { return (orders, None) };

        let snapshot = self.world_snapshot();
        let mut devices = devices;
        std::mem::take(&mut self.waiting_presses).give_to(&mut devices);
        let info = PassInfo::new(self, vec![devices]);
        let args = info.args(&self.level.spawns, BTreeMap::new());
        // The tick that follows hands these over as its own.
        let out = &mut self.early_output;
        let pass = self.script_engine.run_on_input(
            &mut self.state,
            snapshot.clone(),
            &mut out.logs,
            (player, actor),
            args,
        );
        out.particles.extend(pass.particles);
        out.shake_state = pass.shake_state.or(out.shake_state.take());
        out.flow = pass.flow.or(out.flow.take());
        self.screen_camera = pass.camera;

        if !pass.commands.is_empty() || !pass.ui_ops.is_empty() || pass.failed {
            let mine = orders.entry(player).or_default();
            mine.commands = pass.commands;
            mine.ui = pass.ui_ops;
            mine.failed = pass.failed.then_some(actor);
        }
        (orders, Some(snapshot))
    }

    /// Menus and stopped scripts, at the start of a tick. The commands are
    /// carried out later, by the turn (`run_level_scripts`).
    pub(super) fn begin_orders(&mut self, orders: &Orders) {
        for (&player, order) in orders {
            self.state.ui.press(player, order.menu_keys);
            self.state.ui.apply_from(player, &order.ui);
            if let Some(actor) = order.failed.filter(|&a| self.player_of(a) == Some(player)) {
                self.script_engine.stop_script_of(&mut self.state, actor);
            }
        }
        let menus_touched =
            |o: &PlayerOrders| o.menu_keys != MenuKeys::default() || !o.ui.is_empty();
        if orders.values().any(menus_touched) {
            self.script_engine.set_ui_view(self.state.ui.clone());
        }
    }

    /// The player who controls `id`, or `None` for the computer's actors and
    /// for anything that is not an actor.
    pub(super) fn player_of(&self, id: EntityId) -> Option<u8> {
        match self.state.world.actors.get(&id)?.controller {
            Controller::Player(n) => Some(n),
            Controller::Ai => None,
        }
    }
}
