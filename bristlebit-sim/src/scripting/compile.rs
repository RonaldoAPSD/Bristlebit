// scripting/compile.rs — turning script text into something that can run, and
// putting changed text into a running game.
//
// A script is compiled together with the files it imports (shared_files.rs).
// What is kept is in `Compiled`.

use std::collections::BTreeSet;

use rhai::{Scope, AST};

use crate::level_source::strip_bom;
use crate::state::SimState;

use super::engine::ScriptEngine;
use super::types::*;

/// One script, ready to run.
pub(super) struct Compiled {
    pub(super) ast: AST,
    /// Step 9.5-5: which of the event functions (`on_update`, `on_collide`...)
    /// it defines. The others are not called. Asking Rhai for one that is not
    /// there made an error value every time, for every object, every step.
    lifecycle: Vec<String>,
    /// Its text, for compiling it again when a file it imports changes.
    text: String,
    /// A number for its text and the text of every file it imports. A script
    /// that failed is stopped until this changes, also after loading a game.
    pub(super) print: u64,
    /// The files it imports, and those they import.
    shared: BTreeSet<String>,
}

impl Compiled {
    pub(super) fn defines(&self, fn_name: &str) -> bool {
        self.lifecycle.iter().any(|f| f == fn_name)
    }
}

/// A number for a script's text (64-bit FNV-1a): the same text gives the same
/// number on every machine and in every run, which the standard library's
/// hasher does not promise. `so_far` is the number for the text before it.
fn fingerprint(so_far: u64, text: &str) -> u64 {
    text.bytes().fold(so_far, |hash, byte| (hash ^ u64::from(byte)).wrapping_mul(0x0100_0000_01b3))
}
const NO_TEXT: u64 = 0xcbf2_9ce4_8422_2325;

impl ScriptEngine {
    /// Compiles `source` under a made-up name, unless that is done already.
    pub fn compile_str(&mut self, key: &str, source: &str, log: &mut Vec<LogEntry>) -> bool {
        if self.scripts.contains_key(key) {
            return true;
        }
        match self.make(source) {
            Ok(made) => {
                self.keep(key, made);
                true
            }
            Err(e) => {
                log.push(LogEntry::error(format!("Compile rules '{key}': {e}")));
                false
            }
        }
    }

    /// Compiles the script file at `path`, unless that is done already. The
    /// text comes from the `LevelSource` (R141). Without a source there are no
    /// files, and this fails like any other missing script.
    pub fn compile(&mut self, path: &str, log: &mut Vec<LogEntry>) -> bool {
        if self.scripts.contains_key(path) {
            return true;
        }
        let text = match &self.path_base {
            Some((_, files)) => files.read_to_string(path),
            None => Err("no LevelSource was given".to_string()),
        };
        let made = text
            .map_err(|e| format!("Cannot open script file '{path}': {e}"))
            .and_then(|text| self.make_file(path, &text));
        match made {
            Ok(made) => {
                self.keep(path, made);
                true
            }
            Err(e) => {
                log.push(LogEntry::error(format!("Compile '{path}': {e}")));
                false
            }
        }
    }

    /// Compiles `text` and every file it imports. R121: some editors begin a
    /// file with a byte-order mark, which Rhai does not accept.
    fn make(&self, text: &str) -> Result<Compiled, String> {
        self.shared.start_listing();
        let ast = self
            .engine
            .compile_into_self_contained(&Scope::new(), strip_bom(text))
            .map_err(|e| e.to_string())?;
        const LIFECYCLE: [&str; 6] =
            ["on_start", "on_update", "on_collide", "on_input", "on_turn", "on_load"];
        let lifecycle = ast
            .iter_functions()
            .map(|f| f.name)
            .filter(|n| LIFECYCLE.contains(n))
            .map(str::to_string)
            .collect();
        let shared = self.shared.listed();
        let print = shared
            .iter()
            .filter_map(|path| self.shared.text(path))
            .fold(fingerprint(NO_TEXT, text), |hash, text| fingerprint(hash, &text));
        Ok(Compiled { ast, lifecycle, text: text.to_string(), print, shared })
    }

    /// The same for a file, whose name then shows in error messages.
    fn make_file(&self, path: &str, text: &str) -> Result<Compiled, String> {
        let mut made = self.make(text)?;
        made.ast.set_source(path);
        Ok(made)
    }

    fn keep(&mut self, path: &str, made: Compiled) {
        self.said.retain(|(script, _)| script != path);
        self.scripts.insert(path.to_string(), made);
    }

    /// The script files in use, sorted, with the ones they import. A node
    /// graph's script is not one: it is compiled under a made-up name
    /// (simulation/graph_scripts.rs). Nor is the built-in pause menu.
    pub fn script_files(&self) -> Vec<String> {
        let files: BTreeSet<String> = self
            .scripts
            .keys()
            .filter(|k| !k.starts_with("__script_") && *k != super::scene::BUILTIN_PAUSE_KEY)
            .cloned()
            .chain(self.shared.paths())
            .collect();
        files.into_iter().collect()
    }

    /// Whether the file at `path` was compiled from exactly this text,
    /// wherever it is in use.
    pub fn is_compiled_from(&self, path: &str, text: &str) -> bool {
        let script = self.scripts.get(path).map(|s| s.text == text);
        let shared = self.shared.text(path).map(|t| t == text);
        (script.is_some() || shared.is_some()) && script != Some(false) && shared != Some(false)
    }

    /// Puts a corrected script file into the running game: `text` is what the
    /// file at `path` holds now. A file other scripts import reaches all of
    /// them. If any of it does not compile, that is reported, and everything
    /// goes on as it was.
    pub fn reload(
        &mut self,
        path: &str,
        text: &str,
        state: &mut SimState,
        log: &mut Vec<LogEntry>,
    ) {
        let changed = match self.make_again(path, text) {
            Ok(changed) => changed,
            Err(e) => {
                log.push(LogEntry::error(format!("Reload '{path}': {e}")));
                return;
            }
        };
        for (name, made) in changed {
            // Defect D9: a script stopped by an error gets another chance.
            // Changed text gives it one by itself (`is_stopped`); this is for a
            // file saved again as it was, because the mistake was elsewhere.
            state.stopped_scripts.remove(&name);
            for (id, script) in &state.world.scripts {
                if script.path == name {
                    state.stopped_entities.remove(id);
                    // Defect D8: only objects running this very file lose
                    // their timers. The new text may not know the old names.
                    if name == path {
                        state.timers.remove(id);
                    }
                }
            }
            self.keep(&name, made);
        }
        log.push(LogEntry::info(format!("Hot-reloaded: {path}")));
    }

    /// Every script that has to be compiled again now that the file at `path`
    /// holds `text`. Nothing is changed unless all of them compile.
    fn make_again(&self, path: &str, text: &str) -> Result<Vec<(String, Compiled)>, String> {
        let put_back = match self.shared.contains(path) {
            true => Some(self.shared.replace(&self.engine, path, text)?),
            false => None,
        };
        let mut changed = Vec::new();
        for (name, script) in &self.scripts {
            let made = if name == path {
                self.make_file(path, text)
            } else if script.shared.contains(path) {
                let made = match script.ast.source() {
                    Some(_) => self.make_file(name, &script.text),
                    None => self.make(&script.text),
                };
                made.map_err(|e| format!("'{name}', which imports it, no longer compiles: {e}"))
            } else {
                continue;
            };
            match made {
                Ok(made) => changed.push((name.clone(), made)),
                Err(e) => {
                    if let Some(put_back) = put_back {
                        put_back(&self.shared);
                    }
                    return Err(e);
                }
            }
        }
        // A file that was not in use yet: kept, for whoever attaches it.
        if changed.is_empty() && put_back.is_none() {
            changed.push((path.to_string(), self.make_file(path, text)?));
        }
        Ok(changed)
    }
}
