// editor/start_screen/actions.rs — what the buttons and keys of the start screen do.
//
// A project is only ever read here. What writes is `projects/making.rs`, after
// Create, or after a yes to the question about a folder that is no project yet.

use std::path::Path;
use std::time::SystemTime;

use bristlebit::engine::Transition;
use bristlebit::input::{InputManager, Key};
use bristlebit::project::{ProjectData, StartResult};

use super::super::guides::{pages_folder, Guide};
use super::super::projects::opening::{find_level, is_project};
use super::super::projects::recent::{full, seconds};
use super::super::projects::{making, nesting, opening, slashes};
use super::{Ask, Page, Question, StartScreen};

impl StartScreen {
    /// The keys of the page with the projects. Letters are only for the search while
    /// it is typed in. Escape does nothing here: the window has a button to close it.
    pub(super) fn home_keys(&mut self, input: &InputManager, typing: bool, held: bool) {
        if typing {
            // Then Enter once more opens what was found.
            self.to_list |= input.just_pressed(Key::Enter);
            return;
        }
        if held {
            return;
        }
        let marked = self.marked.clone();
        let mut ask = |key: Key, ask: Option<Ask>| {
            if input.just_pressed(key) && self.asked.is_none() {
                self.asked = ask;
            }
        };
        ask(Key::N, Some(Ask::New(None)));
        ask(Key::O, Some(Ask::PickProject));
        ask(Key::P, marked.clone().map(Ask::Play));
        ask(Key::Delete, marked.map(Ask::Remove));
    }

    pub(super) fn carry_out(&mut self, ask: Ask) {
        if !matches!(ask, Ask::Answer(_)) {
            // The one before was about something else.
            self.message = None;
        }
        match ask {
            Ask::Open(folder) => self.open(&folder),
            Ask::Play(folder) => self.play(&folder),
            Ask::Show(folder) => {
                if let Err(why) = (self.system.show_folder)(Path::new(&folder)) {
                    self.say_bad(format!("{folder} can't be shown: {why}."));
                }
            }
            Ask::Remove(folder) => self.remove(&folder),
            Ask::PickProject => {
                let start = self.new.parent.clone().or_else(|| self.places.documents.clone());
                let start = start.unwrap_or_default();
                if let Some(folder) = (self.system.pick_folder)("Open a project", &start) {
                    self.open(&full(&folder.to_string_lossy()));
                }
            }
            Ask::New(from) => {
                if let Some(from) = from {
                    self.new.start_from(from, &self.samples);
                }
                self.new.is_new = true;
                self.go_to(Page::New);
            }
            Ask::Learn(guide) => self.learn(guide),
            Ask::Answer(yes) => match self.question.take().filter(|_| yes) {
                Some(Question::MakeHere(folder)) => match making::make_in(Path::new(&folder)) {
                    Ok(project) => self.leave_with(project),
                    Err(why) => self.say_bad(why),
                },
                Some(Question::OpenAround { project, .. }) => self.open(&project),
                None => {}
            },
            Ask::CloseMessage => {}
            Ask::PickPlace => {
                let start = self.new.parent.clone().or_else(|| self.places.documents.clone());
                let title = "Where to make the project";
                if let Some(folder) = (self.system.pick_folder)(title, &start.unwrap_or_default()) {
                    // R232. The place that was there before stays, and what is typed.
                    match nesting::why_not_in(&folder, self.places.demos.as_deref()) {
                        Some(why) => self.say_bad(why),
                        None => self.new.parent = Some(folder),
                    }
                    self.new.look_again();
                }
            }
            Ask::Create => self.create(),
            Ask::Back => self.go_to(Page::Home),
        }
    }

    fn go_to(&mut self, page: Page) {
        self.kit.blur();
        self.page = page;
    }

    /// Opens the project in `folder`, or asks first if it is none yet.
    fn open(&mut self, folder: &str) {
        if !Path::new(folder).is_dir() {
            return self.say_bad(format!("The folder {folder} is not there."));
        }
        if self.is_a_sample(folder) {
            return self.say_bad(
                "That is one of the samples, and they stay as they are. Pick it under Samples to \
                 work on a copy.",
            );
        }
        if !ProjectData::exists_in(folder) {
            // R232: also a folder with levels, which would be a project if it stood
            // by itself.
            if let Some(project) = nesting::project_around(Path::new(folder)) {
                self.ask(Question::OpenAround { folder: folder.to_string(), project });
                return;
            }
            if !is_project(folder) {
                let demos = self.places.demos.as_deref();
                match nesting::why_not_here(Path::new(folder), demos) {
                    Some(why) => self.say_bad(why),
                    None => self.ask(Question::MakeHere(folder.to_string())),
                }
                return;
            }
        }
        let last = self.list.find(folder).and_then(|p| p.level.clone());
        match opening::open(folder, last.as_deref()) {
            Ok(project) => self.leave_with(project),
            Err(why) => self.say_bad(format!("The project could not be opened. {why}")),
        }
    }

    fn ask(&mut self, question: Question) {
        self.kit.blur();
        self.question = Some(question);
    }

    /// Whether a folder is in that of the samples.
    fn is_a_sample(&self, folder: &str) -> bool {
        let demos = self.places.demos.as_deref();
        demos.is_some_and(|demos| nesting::is_in(demos, Path::new(folder)))
    }

    /// Goes to the editor, with the project at the top of the list next time.
    pub(super) fn leave_with(&mut self, mut project: StartResult) {
        let now = seconds(SystemTime::now());
        let (folder, name) = (&project.project_folder, &project.project_name);
        if let Err(why) = self.recent.change(|list| list.opened(folder, name, now)) {
            // Not worth staying here for.
            let why = format!("The list of recent projects could not be saved: {why}");
            project.note.get_or_insert(why);
        }
        self.pending = Some(Transition::ToEditorWithResult(project));
    }

    /// Plays what is saved, from the level the game starts on. The editor is not
    /// opened, and the game comes back here.
    fn play(&mut self, folder: &str) {
        match find_level(folder, None) {
            Ok(Some(level)) => match level.passed_over {
                // Another level would not be the game.
                Some(why) => self.say_bad(format!("The game could not be played. {why}")),
                None => self.pending = Some(Transition::ToPlay(level.data)),
            },
            Ok(None) if Path::new(folder).is_dir() => {
                self.say_bad("There is no level to play in this project yet.");
            }
            Ok(None) => self.say_bad(format!("The folder {folder} is not there.")),
            Err(why) => self.say_bad(format!("The game could not be played. {why}")),
        }
    }

    /// Takes a project off the list. Its folder is not touched.
    fn remove(&mut self, folder: &str) {
        let Some(at) = self.list.projects.iter().position(|p| p.folder == folder) else { return };
        let name = self.list.projects[at].name.clone();
        let changed = self.recent.change(|list| list.remove(folder));
        self.list = self.recent.load();
        // The one that is in its place now, so that Del can be pressed again.
        let next = self.list.projects.get(at).or(self.list.projects.last());
        self.marked = next.map(|p| p.folder.clone());
        match changed {
            Ok(()) => {
                self.say(format!("{name} is off the list. Its files are still in {folder}."), false)
            }
            Err(why) => self.say_bad(format!("The list could not be saved: {why}")),
        }
    }

    fn learn(&mut self, guide: Guide) {
        let page = guide.write(&pages_folder(), self.places.guides.as_deref());
        match page.and_then(|page| (self.system.open_page)(&page)) {
            Ok(()) => self.say(format!("\"{}\" is open in your browser.", guide.name()), false),
            Err(why) => self.say_bad(format!("\"{}\" could not be opened: {why}.", guide.name())),
        }
    }

    /// Makes the project. When it cannot, the page stays as it is.
    fn create(&mut self) {
        let shown = self.new.folder();
        self.new.look_again();
        if let Some(why) = self.new.no_place.clone() {
            return self.say_bad(why);
        }
        let Some(folder) = self.new.folder().filter(|_| self.new.is_ready()) else { return };
        if shown.as_ref() != Some(&folder) {
            // The user has to see where it goes before it goes there.
            let used = shown.map(slashes).unwrap_or_default();
            return self.say_bad(format!(
                "{} has just been used by something else. It would go in {} now: press Create \
                 again if that is right.",
                self.places.short(Path::new(&used)),
                self.places.short(&folder)
            ));
        }
        match making::make(self.new.name.trim(), &self.new.starts_from(&self.samples), &folder) {
            Ok(project) => self.leave_with(project),
            Err(why) => {
                self.new.look_again();
                self.say_bad(format!("The project could not be made. {why}"));
            }
        }
    }
}
