// level/spawns.rs — the named places of a level, and who arrives at them.
//
// A transition can name the place where the next level is entered:
// `ctx.load_level(path, name)`, or an exit to `path#name` (step 9-4). Walking out
// of a house puts the player at the door of that house. Player 1's object is put
// there. Without a name it starts where it stands in the level (step 1-19), and
// in a level without such an object nobody is moved.
//
// Until level format 10 the player's start was the spawn called "player", and
// scripts and exits still use that name. `name_players_start` gives it the place
// of the player's object, unless a level has a spawn with that name of its own.

use super::{LevelData, ObjectRecord};

/// The name of the place where the player starts.
pub const PLAYER_SPAWN: &str = "player";

impl LevelData {
    /// Adds a named spawn point, renaming it (`"door"` → `"door_2"`, …) if
    /// the name is already taken. Returns the name it got.
    pub fn add_spawn(&mut self, name: &str, at: (f32, f32)) -> String {
        let name = unique_name(self, name);
        self.spawns.insert(name.clone(), at);
        name
    }

    /// Which object enters the level for the players, by its place in `objects`:
    /// one that player 1 drives. Of several it is the one tagged "player", or
    /// else the first.
    fn who_enters(&self) -> Option<usize> {
        let first = |tagged: bool| {
            self.objects
                .iter()
                .position(|o| o.driven_by() == Some(0) && (!tagged || o.tag == PLAYER_SPAWN))
        };
        first(true).or_else(|| first(false))
    }

    /// The object that enters the level: player 1's.
    pub fn player(&self) -> Option<&ObjectRecord> {
        self.who_enters().map(|n| &self.objects[n])
    }
    pub fn player_mut(&mut self) -> Option<&mut ObjectRecord> {
        self.who_enters().map(|n| &mut self.objects[n])
    }

    /// Puts that object somewhere else, if there is one.
    pub fn move_player(&mut self, (x, y): (f32, f32)) {
        if let Some(player) = self.player_mut() {
            (player.x, player.y) = (x, y);
        }
    }

    /// Makes "player" the name of the place where player 1's object stands.
    pub(crate) fn name_players_start(&mut self) {
        if let Some(at) = self.player().map(|p| (p.x, p.y)) {
            self.spawns.entry(PLAYER_SPAWN.to_string()).or_insert(at);
        }
    }

    /// Puts player 1's object at the place this visit begins at (`entry_spawn`).
    /// Returns the name if the level has no such place; then nobody is moved.
    pub(crate) fn enter(&mut self) -> Result<(), String> {
        let Some(name) = self.entry_spawn.clone() else { return Ok(()) };
        match self.spawns.get(&name).copied() {
            Some(at) => {
                self.move_player(at);
                Ok(())
            }
            // Where the player starts, in a level that nobody enters.
            None if name == PLAYER_SPAWN => Ok(()),
            None => Err(name),
        }
    }
}

fn unique_name(level: &LevelData, name: &str) -> String {
    if !level.spawns.contains_key(name) {
        return name.to_string();
    }
    (2..).map(|n| format!("{name}_{n}")).find(|n| !level.spawns.contains_key(n)).unwrap_or_default()
}

/// Splits an exit or `load_level` target `"path#spawn"` into the path and
/// the spawn name. No `#`, or an empty name after it, means no name.
pub fn split_spawn_target(target: &str) -> (&str, Option<&str>) {
    match target.rsplit_once('#') {
        Some((path, name)) if !name.is_empty() => (path, Some(name)),
        Some((path, _)) => (path, None),
        None => (target, None),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(level: &LevelData) -> (f32, f32) {
        level.player().map(|p| (p.x, p.y)).unwrap()
    }

    #[test]
    fn a_level_is_entered_at_the_named_spawn_or_where_the_player_stands() {
        let mut level = LevelData::empty(4, 4);
        level.objects.push(ObjectRecord::player(1.0, 2.0, 0));
        level.add_spawn("door", (3.0, 3.0));
        assert_eq!((level.enter(), at(&level)), (Ok(()), (1.0, 2.0)));
        level.entry_spawn = Some("nowhere".into());
        assert_eq!((level.enter(), at(&level)), (Err("nowhere".into()), (1.0, 2.0)));
        level.entry_spawn = Some("door".into());
        assert_eq!((level.enter(), at(&level)), (Ok(()), (3.0, 3.0)));
    }

    #[test]
    fn player_is_the_name_of_where_the_player_starts() {
        let mut level = LevelData::empty(4, 4);
        level.name_players_start();
        assert!(level.spawns.is_empty(), "nobody starts in a level without a player");
        level.entry_spawn = Some(PLAYER_SPAWN.into());
        assert_eq!(level.enter(), Ok(()), "and to go there anyway is no mistake");
        level.objects.push(ObjectRecord::player(1.0, 2.0, 0));
        level.name_players_start();
        assert_eq!(level.spawns.get("player"), Some(&(1.0, 2.0)));
        // A spawn that somebody gave this name is that spawn.
        level.spawns.insert("player".into(), (3.0, 0.0));
        level.name_players_start();
        assert_eq!((level.enter(), at(&level)), (Ok(()), (3.0, 0.0)));
    }

    #[test]
    fn of_several_objects_of_player_1_the_one_tagged_player_enters() {
        let mut level = LevelData::empty(9, 9);
        let mut horse = ObjectRecord::player(1.0, 1.0, 0);
        horse.tag = "horse".into();
        level.objects.push(ObjectRecord::player(5.0, 5.0, 1));
        level.objects.push(horse);
        assert_eq!(at(&level), (1.0, 1.0), "the first, and never another player's");
        level.objects.push(ObjectRecord::player(2.0, 2.0, 0));
        assert_eq!(at(&level), (2.0, 2.0));
    }

    #[test]
    fn a_target_splits_into_path_and_spawn_name() {
        assert_eq!(split_spawn_target("town.level#inn_door"), ("town.level", Some("inn_door")));
        assert_eq!(split_spawn_target("town.level"), ("town.level", None));
        assert_eq!(split_spawn_target("town.level#"), ("town.level", None));
    }
}
