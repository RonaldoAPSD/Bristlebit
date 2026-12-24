// play/script_watch.rs — noticing that a script file was changed while the
// game runs, and putting the new text into it.
//
// For people making a game: change a script, save it, and the running game
// goes on with it. Games that are exported do not watch (session.rs).
//
// This used to be done inside the simulation, which may not open files or
// look at their dates (R141). It happens between two ticks now.

use std::collections::BTreeMap;
use std::time::SystemTime;

use super::PlayState;
use crate::files::read_text;
use crate::level_source::ProjectFiles;

/// How many ticks go by between two looks at the files: half a second. Asking
/// the system about every script on every tick takes measurable time.
const TICKS_BETWEEN_LOOKS: u32 = 30;

/// When each script file of one level was last changed.
#[derive(Default)]
pub(crate) struct ScriptWatch {
    changed: BTreeMap<String, SystemTime>,
    ticks: u32,
}

impl ScriptWatch {
    /// Call once a tick, before it.
    pub(crate) fn look(&mut self, play: &mut PlayState, files: &ProjectFiles) {
        self.ticks += 1;
        if self.ticks < TICKS_BETWEEN_LOOKS {
            return;
        }
        self.ticks = 0;
        for path in play.sim.script_files() {
            // The game plays the editor's unsaved text, not this file.
            if files.is_unsaved(&path) {
                continue;
            }
            let Ok(changed) = std::fs::metadata(&path).and_then(|m| m.modified()) else { continue };
            let before = self.changed.get(&path);
            if before == Some(&changed) {
                continue;
            }
            // Not read, so not noted either: the next look tries again.
            let Ok(text) = read_text(&path) else { continue };
            // On the first look the text says whether the file has changed
            // since the game read it. There is no earlier date to go by.
            let same = before.is_none() && play.sim.is_script_running(&path, &text);
            // R189: noted even if the text turns out to be broken, so that a
            // mistake is reported once, and not twice a second until it is
            // corrected.
            self.changed.insert(path.clone(), changed);
            if !same {
                play.script_log.extend(play.sim.reload_script(&path, &text));
            }
        }
    }
}
