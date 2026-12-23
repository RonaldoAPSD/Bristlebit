// simulation/graph_scripts.rs — running the scripts that node graphs become.
//
// When a level starts, each object's graph is turned into Rhai source and, if
// the object has a script file as well, joined with it. The result is compiled
// under a made-up name, `__script_<entity id>`, since no file holds it.
//
// Because no file holds it, a loaded game used to look for a file called
// `__script_12`, find none, and leave every graph dead (R127). The source is
// now part of `SimState`, and `compile_saved_scripts` starts it from there.

use crate::graph::shared_functions;
use crate::scripting::LogEntry;
use crate::state::GraphScript;
use crate::world::EntityId;

use super::Simulation;

const GRAPH_KEY_PREFIX: &str = "__script_";

/// The script name an object's graph is compiled under. `ScriptEngine` never
/// looks for a changed file behind a name that starts this way.
pub(super) fn graph_key(id: EntityId) -> String {
    format!("{GRAPH_KEY_PREFIX}{id}")
}

impl Simulation {
    /// Joins a graph's script with the object's own script file and compiles
    /// the two as one. Returns whether it can run; if not, the reason is in
    /// `logs`, where `object` says which object it is about.
    ///
    /// Both defining the same event function (R34) is an error the author has
    /// to settle, because Rhai refuses a script that defines one twice.
    pub(super) fn compile_graph_script(
        &mut self,
        id: EntityId,
        object: &str,
        graph: &GraphScript,
        logs: &mut Vec<LogEntry>,
    ) -> bool {
        let mut source = graph.source.clone();
        if let Some(file) = &graph.file {
            if let Ok(own) = self.level_source.read_to_string(file) {
                let shared = shared_functions(&graph.defined_fns, &own);
                if !shared.is_empty() {
                    logs.push(LogEntry::error(format!(
                        "{object}: node graph and script '{file}' both define {} — neither can run until one of the two is removed.",
                        shared.join(", "),
                    )));
                    return false;
                }
                source.push('\n');
                source.push_str(&own);
            }
        }
        self.script_engine.compile_str(&graph_key(id), &source, logs)
    }

    /// Compiles every script a loaded game uses: files from disk, and graphs
    /// from the save.
    pub(super) fn compile_saved_scripts(&mut self, logs: &mut Vec<LogEntry>) {
        let scripts: Vec<(EntityId, String)> =
            self.state.world.scripts.iter().map(|(id, s)| (*id, s.path.clone())).collect();
        for (id, path) in scripts {
            if let Some(graph) = self.state.graph_scripts.get(&path).cloned() {
                self.compile_graph_script(id, &format!("Object {id}"), &graph, logs);
            } else if path.starts_with(GRAPH_KEY_PREFIX) {
                logs.push(LogEntry::warn(format!(
                    "Object {id} does nothing: this save is from before saves kept node graphs"
                )));
            } else {
                self.script_engine.compile(&path, logs);
            }
        }
    }
}
