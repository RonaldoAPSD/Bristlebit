// simulation/check.rs — whether everything a level needs is there, found out without
// playing it. Export asks before it calls a game finished (R244).
//
// Only what is certain: a script that does not compile, one that is missing, and a way
// to a level that is not there. What a script does while it runs nobody can know.

use std::collections::BTreeSet;

use crate::graph::NodeKind;
use crate::level::{split_spawn_target, LevelData, PLAYER_SPAWN};
use crate::level_source::LevelSource;
use crate::scripting::LogEntry;

use super::spawn::called;
use super::Simulation;
use crate::state::GraphScript;

/// What is wrong with what `level` names, each in a sentence that begins with the
/// object. `files` finds its scripts and the other levels.
pub fn check_level(level: LevelData, files: Box<dyn LevelSource>) -> Vec<String> {
    let mut sim = Simulation::new(level);
    sim.set_level_source(files);
    let mut problems = Vec::new();
    // Many objects can run one script, and each mistake in it is one problem.
    let mut seen = BTreeSet::new();
    for (n, object) in sim.level.objects.clone().iter().enumerate() {
        let who = called(object);
        let mut logs = Vec::new();
        if let Some(way) = &object.next_level {
            problems.extend(sim.why_no_way(way).map(|why| format!("The exit of {who} {why}")));
        }
        let script = object.script.as_deref().map(|path| sim.in_level(path));
        if let Some(path) = &script {
            if !sim.level_source_exists(path) {
                problems.push(format!("{who} runs the script {path}, which is not there"));
                continue;
            }
        }
        if let Some(graph) = &object.graph {
            for node in &graph.nodes {
                if let NodeKind::LoadLevel { path } = &node.kind {
                    let why = sim.why_no_way(path);
                    problems.extend(why.map(|why| format!("The graph of {who} {why}")));
                }
            }
            let made = crate::graph::generate_graph(graph);
            let defined_fns = made.defined_fns.iter().map(|f| f.to_string()).collect();
            if !made.source.is_empty() {
                let graph = GraphScript { source: made.source, defined_fns, file: script };
                sim.compile_graph_script(n as crate::world::EntityId, &who, &graph, &mut logs);
            }
        } else if let Some(path) = script {
            sim.script_engine.compile(&path, &mut logs);
        }
        let new = logs.into_iter().map(|l| l.text).filter(|text| seen.insert(text.clone()));
        problems.extend(new);
    }
    problems
}

/// What is wrong with each of the script files, also those that no object runs: a
/// scene, or one that another script gives to an object. `level_path` is any level of
/// the project, from which imported files are looked for.
pub fn check_scripts(
    scripts: &[String],
    level_path: &str,
    files: Box<dyn LevelSource>,
) -> Vec<String> {
    let mut level = LevelData::empty(1, 1);
    level.path = level_path.to_string();
    let mut sim = Simulation::new(level);
    sim.set_level_source(files);
    let mut logs: Vec<LogEntry> = Vec::new();
    for path in scripts {
        sim.script_engine.compile(path, &mut logs);
    }
    logs.into_iter().map(|l| l.text).collect()
}

impl Simulation {
    /// Why nobody arrives at `target`, a level or `level#spawn`.
    fn why_no_way(&self, target: &str) -> Option<String> {
        if target.is_empty() {
            return None; // no exit at all
        }
        let (path, spawn) = split_spawn_target(target);
        if path.is_empty() {
            return Some("leads nowhere: it has no level".to_string());
        }
        let full = self.in_level(path);
        if !self.level_source_exists(&full) {
            return Some(format!("leads to {path}, which is not there"));
        }
        let next = match self.level_source.load_level(&full) {
            Ok(next) => next,
            Err(why) => {
                let why = why.lines().next().unwrap_or_default();
                return Some(format!("leads to {path}, which can't be read: {why}"));
            }
        };
        // Where the player stands is a place to arrive at, also without a name.
        let is_there = |s: &&str| next.spawns.contains_key(*s) || *s == PLAYER_SPAWN;
        let spawn = spawn.filter(|s| !is_there(s))?;
        Some(format!("leads to the spawn {spawn} in {path}, and there is none"))
    }
}
