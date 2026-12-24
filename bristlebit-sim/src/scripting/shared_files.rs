// scripting/shared_files.rs — script files that other scripts use:
//
//     import "scripts/party.rhai" as party;
//
//     fn on_start(id, ctx) { party::new_game(ctx); }
//
// Before step 1-10 a function two scripts needed had to be copied into both.
// The copies were kept alike by hand, and one day they are not.
//
// Reading and compiling a shared file happens while the script that imports it
// is compiled, and the result is kept inside the compiled script
// (`Engine::compile_into_self_contained`). A missing file or a mistake in one is
// therefore reported when the level loads, and not in the middle of a game.
//
// Each file is compiled once, however many scripts use it. This list also
// remembers which files each script used, so that changing a shared file while
// the game runs reaches every script that has it (compile.rs, `reload`).

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::rc::Rc;

use rhai::{Engine, EvalAltResult, Module, ModuleResolver, Position, Scope, Shared};

use crate::level_source::{strip_bom, LevelSource};

/// One compiled shared file.
#[derive(Clone)]
pub(super) struct SharedFile {
    pub(super) text: String,
    module: Shared<Module>,
    /// The files it imports itself, and the ones those import.
    needs: BTreeSet<String>,
}

type Files = BTreeMap<String, SharedFile>;

/// Every shared file of the level, by path. Rhai asks it for a file whenever
/// it meets an `import` it has not seen in that script.
#[derive(Default)]
pub(super) struct SharedFiles {
    /// The level's path and where its files come from, as in
    /// `ScriptEngine::path_base`.
    base: RefCell<Option<(String, Rc<dyn LevelSource>)>>,
    files: RefCell<Files>,
    /// The path each imported name turned out to mean.
    names: RefCell<BTreeMap<String, String>>,
    /// The files being compiled right now, outermost first. Meeting one again
    /// means that they import each other.
    loading: RefCell<Vec<String>>,
    /// The files asked for since `start_listing`.
    asked: RefCell<BTreeSet<String>>,
}

/// What is given to Rhai, which wants to own its resolver.
pub(super) struct Resolver(pub(super) Rc<SharedFiles>);

impl ModuleResolver for Resolver {
    fn resolve(
        &self,
        engine: &Engine,
        _source: Option<&str>,
        name: &str,
        pos: Position,
    ) -> Result<Shared<Module>, Box<EvalAltResult>> {
        self.0.find(engine, name).map_err(|why| EvalAltResult::ErrorRuntime(why.into(), pos).into())
    }
}

impl SharedFiles {
    pub(super) fn set_base(&self, level_path: String, source: Rc<dyn LevelSource>) {
        *self.base.borrow_mut() = Some((level_path, source));
        self.names.borrow_mut().clear();
    }

    /// From here on, note which files are asked for.
    pub(super) fn start_listing(&self) {
        self.asked.borrow_mut().clear();
    }
    /// The files asked for since `start_listing`, with those they need.
    pub(super) fn listed(&self) -> BTreeSet<String> {
        std::mem::take(&mut *self.asked.borrow_mut())
    }

    pub(super) fn paths(&self) -> Vec<String> {
        self.files.borrow().keys().cloned().collect()
    }
    pub(super) fn text(&self, path: &str) -> Option<String> {
        self.files.borrow().get(path).map(|f| f.text.clone())
    }
    pub(super) fn contains(&self, path: &str) -> bool {
        self.files.borrow().contains_key(path)
    }

    /// Compiles `text`, the new contents of the shared file at `path`, and
    /// forgets every shared file that uses it, so that they are compiled again
    /// when next asked for. Returns what was there before, for `put_back`.
    pub(super) fn replace(
        &self,
        engine: &Engine,
        path: &str,
        text: &str,
    ) -> Result<impl FnOnce(&SharedFiles), String> {
        let before = self.files.borrow().clone();
        self.files.borrow_mut().retain(|p, file| p != path && !file.needs.contains(path));
        let put_back = move |shared: &SharedFiles| *shared.files.borrow_mut() = before;
        match self.add(engine, path, text) {
            Ok(_) => Ok(put_back),
            Err(why) => {
                put_back(self);
                Err(why)
            }
        }
    }

    /// The shared file a script calls `name`, compiled.
    fn find(&self, engine: &Engine, name: &str) -> Result<Shared<Module>, String> {
        let Some((level, source)) = self.base.borrow().clone() else {
            return Err(format!("cannot import '{name}': no LevelSource was given"));
        };
        let known = self.names.borrow().get(name).cloned();
        let path = known.unwrap_or_else(|| {
            let path = crate::simulation::resolve_exit_path(name, &level, &|p| source.exists(p));
            self.names.borrow_mut().insert(name.to_string(), path.clone());
            path
        });

        let found = self.files.borrow().get(&path).cloned();
        if let Some(file) = found {
            let mut asked = self.asked.borrow_mut();
            asked.insert(path);
            asked.extend(file.needs);
            return Ok(file.module);
        }
        let text = source
            .read_to_string(&path)
            .map_err(|e| format!("cannot open the imported file '{name}': {e}"))?;
        self.add(engine, &path, &text)
    }

    fn add(&self, engine: &Engine, path: &str, text: &str) -> Result<Shared<Module>, String> {
        if self.loading.borrow().iter().any(|p| p == path) {
            let mut ring = self.loading.borrow().clone();
            ring.push(path.to_string());
            return Err(format!("these files import each other: {}", ring.join(" -> ")));
        }
        self.loading.borrow_mut().push(path.to_string());
        let outer = self.listed();
        let made = compile_module(engine, path, text);
        let needs = self.listed();
        self.loading.borrow_mut().pop();

        let mut asked = outer;
        asked.insert(path.to_string());
        asked.extend(needs.iter().cloned());
        *self.asked.borrow_mut() = asked;

        let module = made?;
        let file = SharedFile { text: text.to_string(), module: module.clone(), needs };
        self.files.borrow_mut().insert(path.to_string(), file);
        Ok(module)
    }
}

fn compile_module(engine: &Engine, path: &str, text: &str) -> Result<Shared<Module>, String> {
    let named = |e: String| format!("in the imported file '{path}': {e}");
    let mut ast = engine
        .compile_into_self_contained(&Scope::new(), strip_bom(text))
        .map_err(|e| named(e.to_string()))?;
    ast.set_source(path);
    // Runs the file's own `import` and `const` lines, once.
    let module =
        Module::eval_ast_as_new(Scope::new(), &ast, engine).map_err(|e| named(e.to_string()))?;
    Ok(module.into())
}
