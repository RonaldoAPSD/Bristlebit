// editor/start_screen/mod.rs — what Bristlebit opens with: the projects the user
// had, the samples and the guides, and New Project. Both pages are made of the UI
// kit and look like docs/ui/05-start-screen.png and 06-new-project.png.
//
//   mod.rs          what is remembered, and one step and one frame of it
//   home.rs         the page with the projects
//   new_project.rs  the page that makes one
//   actions.rs      what the buttons and keys do
//   parts.rs        what both pages have: the bars, a message, a question
//
// Nothing is done while drawing. What was pressed goes in `asked`, and the next
// step carries it out: some of it opens a window of the system, which must not
// happen in the middle of a frame. The editor itself works the same way.
//
// The screen never opens the editor or a game. It ends with a `Transition`, and
// `bristlebit-app` does that.

mod actions;
mod home;
mod new_project;
mod parts;

use std::collections::{BTreeMap, BTreeSet};

use bristlebit::engine::{GameState, RenderContext, Transition, UpdateContext};
use bristlebit::input::{InputManager, Key};
use bristlebit::kit::KitState;
use bristlebit::mouse::MouseState;
use bristlebit::renderer::{Color, DrawSurface, Font, Texture, UiPainter, UiSpace};
use bristlebit::theme::Theme;
use bristlebit_sim::math::Rect;
use bristlebit_sim::scripting::{LogEntry, LogLevel};

use super::guides::Guide;
use super::prefs::{EditorPrefs, PrefsStore};
use super::projects::about::About;
use super::projects::picture::Preview;
use super::projects::places::{Demo, Places};
use super::projects::recent::{RecentList, RecentStore};
use super::projects::system::System;
use super::system_clipboard::SystemClipboard;
use super::theme_loader::{
    list_available_themes, load_editor_theme_named, load_theme_fonts, Loaded,
};
use new_project::NewProject;

/// Everything the start screen needs from outside. Tests make their own, so that
/// none of them touches the user's folders or settings.
pub struct Setup {
    pub places: Places,
    pub system: System,
    pub recent: RecentStore,
    pub prefs: EditorPrefs,
}

impl Setup {
    /// The user's own. Only `bristlebit-app` asks for it.
    pub fn of_this_computer() -> Self {
        Setup {
            places: Places::of_this_computer(),
            system: System::real(),
            recent: RecentStore::user(),
            prefs: PrefsStore::user().load(),
        }
    }
}

/// What was pressed.
#[derive(Debug, Clone, PartialEq)]
enum Ask {
    Open(String),
    Play(String),
    Show(String),
    Remove(String),
    PickProject,
    /// The page that makes a project, starting from this entry of its list if one
    /// is given.
    New(Option<usize>),
    Learn(Guide),
    /// The answer to the question: yes or no.
    Answer(bool),
    CloseMessage,
    // On the page that makes a project.
    PickPlace,
    Create,
    Back,
}

/// Each place that can be pressed, for the tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Spot {
    New,
    PickProject,
    Learn(Guide),
    Find,
    List,
    /// A project, by its place in what the list shows.
    Row(usize),
    Sample(usize),
    Open,
    Play,
    Show,
    Remove,
    Answer(bool),
    CloseMessage,
    From(usize),
    Name,
    PickPlace,
    Time,
    Tile,
    View,
    Create,
    Back,
}

/// A line about what happened. It stays until it is closed or the next one comes.
#[derive(Debug, Clone, PartialEq)]
struct Message {
    text: String,
    is_bad: bool,
}

/// What is asked about a folder that was picked to open.
#[derive(Debug, Clone, PartialEq)]
enum Question {
    /// Make a project of it?
    MakeHere(String),
    /// It is a part of a project. Open that one?
    OpenAround { folder: String, project: String },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Page {
    Home,
    New,
}

/// A demo that was found, and its picture.
struct Sample {
    demo: Demo,
    folder: std::path::PathBuf,
    about: Option<About>,
    picture: Option<Preview>,
}

pub struct StartScreen {
    places: Places,
    system: System,
    recent: RecentStore,
    list: RecentList,
    clipboard: SystemClipboard,
    page: Page,

    /// What is looked for in the list, and the folder of the project that is marked.
    find: String,
    marked: Option<String>,
    /// What is known about each project, by its folder. Filled one per step.
    about: BTreeMap<String, About>,
    /// The folders to read about again. Until then the old answer stays on the screen.
    again: BTreeSet<String>,
    samples: Vec<Sample>,
    new: NewProject,

    message: Option<Message>,
    question: Option<Question>,
    asked: Option<Ask>,
    /// The next frame gives the keyboard to the list: Enter was pressed in Find.
    to_list: bool,
    pending: Option<Transition>,

    theme: Theme,
    font: Box<dyn Font>,
    font_scale: f32,
    prefs: EditorPrefs,
    space: UiSpace,
    kit: KitState,
    logo: Option<[Texture; 2]>,
    /// Frames to draw although nothing was pressed: something changed by itself.
    fresh: u8,
    spots: Vec<(Spot, Rect)>,
}

/// How many frames show a change: the kit may be one behind (kit/mod.rs).
const FRESH: u8 = 3;

impl StartScreen {
    pub fn new(setup: Setup) -> Self {
        let Setup { places, system, mut recent, prefs } = setup;
        let theme = if list_available_themes().contains(&prefs.theme) {
            prefs.theme.as_str()
        } else {
            super::theme_loader::DEFAULT_THEME
        };
        // If it can't be read, the editor says so in its Console.
        let Loaded { theme, font, .. } = load_editor_theme_named(theme, 1.0);
        let mut message = None;
        let old = places.old_projects.clone();
        if let Err(why) = recent.change(|list| old.iter().for_each(|dir| list.look_in_old(dir))) {
            let text = format!("The list of projects could not be saved: {why}");
            message = Some(Message { text, is_bad: true });
        }
        let list = recent.load();
        let samples = places.found_demos().into_iter().map(|(demo, folder)| Sample {
            demo,
            folder,
            about: None,
            picture: None,
        });
        let hedgehog = include_bytes!("../../../../branding/logo/hedgehog-for-dark.png");
        let name = include_bytes!("../../../../branding/logo/wordmark-for-dark.png");
        let logo = Texture::from_file_bytes(hedgehog)
            .and_then(|hedgehog| Ok([hedgehog, Texture::from_file_bytes(name)?]));
        StartScreen {
            samples: samples.collect(),
            new: NewProject::new(&places),
            marked: list.projects.first().map(|p| p.folder.clone()),
            clipboard: SystemClipboard::default(),
            page: Page::Home,
            find: String::new(),
            about: BTreeMap::new(),
            again: BTreeSet::new(),
            question: None,
            asked: None,
            to_list: false,
            pending: None,
            font_scale: 1.0,
            space: UiSpace::identity((0.0, 0.0)),
            kit: KitState::default(),
            logo: logo.ok(),
            fresh: FRESH,
            spots: Vec::new(),
            places,
            system,
            recent,
            list,
            message,
            theme,
            font,
            prefs,
        }
    }

    /// The same with something to say at once: why a project did not open (R155).
    pub fn saying(mut self, why: impl Into<String>) -> Self {
        self.say_bad(why);
        self
    }

    fn say(&mut self, text: impl Into<String>, is_bad: bool) {
        self.message = Some(Message { text: text.into(), is_bad });
        self.fresh = FRESH;
    }
    fn say_bad(&mut self, text: impl Into<String>) {
        self.say(text, true);
    }

    /// The projects with what is looked for in their name or folder, by their
    /// places in `list`.
    fn found(&self) -> Vec<usize> {
        let find = self.find.trim().to_lowercase();
        let all = self.list.projects.iter().enumerate();
        let fits = |text: &str| text.to_lowercase().contains(&find);
        all.filter(|(_, p)| fits(&p.name) || fits(&p.folder)).map(|(n, _)| n).collect()
    }

    /// Reads about one more project, the marked one first. A step of its own for
    /// each, so that a long list does not stop the screen.
    fn read_one_more(&mut self) -> bool {
        if let Some(sample) = self.samples.iter_mut().find(|s| s.about.is_none()) {
            let about = About::read(&super::projects::slashes(&sample.folder));
            sample.picture = Preview::of_demo(&sample.folder, sample.demo.look_at);
            sample.about = Some(about);
            return true;
        }
        let unread =
            |folder: &&String| !self.about.contains_key(*folder) || self.again.contains(*folder);
        let all = self.list.projects.iter().map(|p| &p.folder);
        let next = self.marked.iter().chain(all).find(unread).cloned();
        let Some(folder) = next else { return false };
        let about = About::read(&folder);
        self.again.remove(&folder);
        self.about.insert(folder, about);
        true
    }

    /// One step: carries out what was pressed, and collects what is pressed now.
    fn step(&mut self, input: &mut InputManager, mouse: &MouseState, dt: f32) {
        if let Some(ask) = self.asked.take() {
            self.fresh = FRESH;
            if matches!(ask, Ask::New(_)) {
                // The N that opened the page is not the first letter of the name.
                input.take_text();
            }
            self.carry_out(ask);
        }
        // Another program may have moved a folder or put a level right (R266).
        if input.came_back() {
            self.again.extend(self.about.keys().cloned());
        }
        if self.read_one_more() {
            self.fresh = FRESH;
        }
        let typing = self.kit.takes_text();
        self.kit.waiting.gather(input, mouse, self.space, typing, dt);
        let held = |a: Key, b: Key| input.is_held(a) || input.is_held(b);
        let ctrl = held(Key::LeftCtrl, Key::RightCtrl);
        let alt = held(Key::LeftAlt, Key::RightAlt);
        if typing && ctrl && input.just_pressed(Key::V) {
            self.kit.waiting.clipboard = self.clipboard.text();
        }
        if self.question.is_some() {
            return; // the keys are the question's
        }
        match self.page {
            Page::Home => self.home_keys(input, typing, ctrl || alt),
            Page::New => self.new_project_keys(input, ctrl),
        }
    }

    fn effective_scale(&self, surface: &dyn DrawSurface) -> f32 {
        let scale = self.prefs.ui_scale.on_screen(surface);
        // As in the editor (`EditorState::fit_kit`): never smaller than in the pictures.
        (scale / 2.0).max(1.0)
    }

    /// One frame. Apart from `render`, so that tests can draw without a window.
    pub fn draw(&mut self, surface: &mut dyn DrawSurface) {
        let scale = self.effective_scale(surface);
        if scale != self.font_scale {
            self.font = load_theme_fonts(&self.theme, scale).0;
            self.font_scale = scale;
        }
        self.space = UiSpace::from_surface(surface, scale);
        surface.draw_rect_filled(
            0,
            0,
            surface.width(),
            surface.height(),
            ' ',
            Color::Reset,
            Color::Reset,
        );
        self.spots.clear();
        self.kit.begin(true);
        let mut painter = UiPainter::new(surface, self.space);
        let area = self.draw_bars(&mut painter);
        match self.page {
            Page::Home => self.draw_home(&mut painter, area),
            Page::New => self.draw_new_project(&mut painter, area),
        }
        self.draw_question(&mut painter);
        self.kit.finish(&mut painter, self.font.as_mut());
        if let Some(text) = self.kit.copied.take() {
            self.clipboard.copy(&text);
        }
        self.fresh = self.fresh.saturating_sub(1);
    }

    // ── For the tests ─────────────────────────────────────────────────────────

    /// Where a part is, in the pixels of the surface.
    pub fn place_of(&self, spot: Spot) -> Option<Rect> {
        let place = self.spots.iter().find(|(s, _)| *s == spot);
        place.map(|(_, rect)| self.space.rect_to_logical(*rect))
    }
    pub fn message(&self) -> Option<&str> {
        self.message.as_ref().map(|m| m.text.as_str())
    }
    pub fn places(&self) -> &Places {
        &self.places
    }
    pub fn system(&mut self) -> &mut System {
        &mut self.system
    }
    pub fn recent(&self) -> RecentList {
        self.recent.load()
    }
    pub fn marked(&self) -> Option<&str> {
        self.marked.as_deref()
    }
    pub fn find(&self) -> &str {
        &self.find
    }
    pub fn theme(&self) -> &Theme {
        &self.theme
    }
    pub fn prefs(&self) -> &EditorPrefs {
        &self.prefs
    }
    pub fn is_making(&self) -> bool {
        self.page == Page::New
    }
    pub fn new_name(&self) -> &str {
        &self.new.name
    }
    /// Why the marked project shows a question mark.
    pub fn problem_of(&self, folder: &str) -> Option<&str> {
        self.about.get(folder)?.problem.as_deref()
    }
}

impl GameState for StartScreen {
    fn update(&mut self, ctx: UpdateContext) {
        self.step(ctx.input, ctx.mouse, ctx.delta_time);
    }
    fn render(&mut self, ctx: RenderContext) {
        self.draw(ctx.renderer);
    }
    fn take_transition(&mut self) -> Option<Transition> {
        self.pending.take()
    }
    fn is_still(&self) -> bool {
        self.fresh == 0 && self.asked.is_none() && self.kit.wakes_in().is_none()
    }

    /// Back from a game that was played from here. It may have saved something.
    fn on_resume(&mut self, _: &mut bristlebit_sim::event::EventBus, _: usize, _: usize) {
        self.fresh = FRESH;
    }
    /// What its scripts logged. This screen has no Console, but nobody should have
    /// to find out by chance that a script failed.
    fn receive_script_log(&mut self, entries: Vec<LogEntry>) {
        let errors: Vec<_> = entries.iter().filter(|e| e.level == LogLevel::Error).collect();
        if let Some(first) = errors.first() {
            let text = bristlebit::start_level::first_line(&first.text);
            let more = match errors.len() {
                1 => String::new(),
                n => format!(" And {} more.", n - 1),
            };
            self.say_bad(format!("The game had an error: {text}.{more} Play it from the editor with F5 to see everything in the Console."));
        }
    }
}
