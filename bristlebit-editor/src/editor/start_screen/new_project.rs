// editor/start_screen/new_project.rs — New Project, one page as in
// docs/ui/06-new-project.png: what to start from, what that looks like, and the name
// and place. "How it looks" in the picture comes with step 2-1.
//
// The page always says which folder it will make. Nothing is written before Create
// (`projects/making.rs`), and when that fails everything stays as it was typed.

use std::path::PathBuf;

use bristlebit::input::{InputManager, Key};
use bristlebit::kit::style::{BAR, GAP, INDENT, PAD, ROW};
use bristlebit::kit::{Item, Look, Style, Ui};
use bristlebit::project::{GameplayLoop, ProjectData, Scaling, NEW_PROJECT_VIEW};
use bristlebit::renderer::UiPainter;
use bristlebit_sim::math::Rect;

use super::super::project_settings::{size_name, view_fits, TILES, TIMES, VIEWS};
use super::super::projects::making::StartFrom;
use super::super::projects::names::{free_name, FreeName};
use super::super::projects::nesting::why_not_in;
use super::super::projects::places::Places;
use super::home::{Of, Shot};
use super::parts::end_of;
use super::{Ask, Sample, Spot, StartScreen, FRESH};

/// One entry of "Start from".
const ENTRY: f32 = 62.0;
/// The line under the picture.
const WORDS: f32 = 30.0;
/// The two buttons, with the space around them.
const BUTTONS: f32 = PAD + 2.0 * 44.0 + GAP + PAD;
/// "Name and place" and "More choices" when nothing is wrong.
const PLACE: f32 = BAR + 234.0;
const CHOICES: f32 = BAR + 158.0;
/// Room for all three columns, and for the first and the last.
const THREE_COLUMNS: f32 = 1000.0;
const TWO_COLUMNS: f32 = 620.0;
/// Every so many steps the folder is looked at again: another program may have
/// taken its name.
const LOOK_EVERY: u32 = 60;

/// What is chosen and typed so far. It stays when the page is left.
pub(super) struct NewProject {
    /// 0 is the empty project, and then the demos.
    from: Option<usize>,
    pub name: String,
    /// The user typed it, so picking a demo must not change it.
    is_typed: bool,
    /// The folder it goes in, and why there is none.
    pub parent: Option<PathBuf>,
    pub no_place: Option<String>,
    /// The folder of the samples, where nothing is made.
    demos: Option<PathBuf>,
    time: GameplayLoop,
    tile: usize,
    view: usize,
    /// The folder it will get in `parent`, for this name.
    free: Option<(String, FreeName)>,
    steps: u32,
    /// The page has just been opened: the keyboard goes to the name.
    pub is_new: bool,
    /// Ctrl+Enter was pressed. Carried out after the letters that came with it have
    /// been taken, which is while drawing.
    create: bool,
    /// Enter was pressed in the name.
    to_create: bool,
}

impl NewProject {
    pub fn new(places: &Places) -> Self {
        let place = places.for_new_projects();
        NewProject {
            from: Some(0),
            name: String::new(),
            is_typed: false,
            no_place: place.as_ref().err().cloned(),
            parent: place.ok(),
            demos: places.demos.clone(),
            time: GameplayLoop::RealTime,
            tile: 0,
            view: VIEWS.iter().position(|v| *v == NEW_PROJECT_VIEW).unwrap_or(0),
            free: None,
            steps: 0,
            is_new: false,
            create: false,
            to_create: false,
        }
    }

    fn at(&self) -> usize {
        self.from.unwrap_or(0)
    }

    /// Picks an entry. A demo brings its name along, unless another one was typed.
    pub fn start_from(&mut self, from: usize, samples: &[Sample]) {
        self.from = Some(from.min(samples.len()));
        if !self.is_typed {
            let sample = self.at().checked_sub(1).and_then(|n| samples.get(n));
            self.name = sample.map(|s| s.demo.name.to_string()).unwrap_or_default();
        }
    }

    pub fn starts_from(&self, samples: &[Sample]) -> StartFrom {
        match self.at().checked_sub(1).and_then(|n| samples.get(n)) {
            Some(sample) => StartFrom::CopyOf(sample.folder.clone()),
            None => StartFrom::Empty {
                gameplay_loop: self.time,
                tile: TILES[self.tile],
                view: VIEWS[self.view],
            },
        }
    }

    /// Looks whether the place is still good (R232), and which folder is free for the
    /// name. Returns whether that changed.
    pub fn look_again(&mut self) -> bool {
        let place = self.no_place.clone();
        if let Some(parent) = &self.parent {
            self.no_place = why_not_in(parent, self.demos.as_deref());
        }
        let free = self.parent.as_ref().filter(|_| !self.name.trim().is_empty());
        let free = free.map(|parent| (self.name.clone(), free_name(parent, &self.name)));
        let changed = free != self.free || place != self.no_place;
        self.free = free;
        changed
    }

    /// The folder it will make.
    pub fn folder(&self) -> Option<PathBuf> {
        let (_, free) = self.free.as_ref()?;
        Some(self.parent.as_ref()?.join(&free.name))
    }

    pub fn is_ready(&self) -> bool {
        self.no_place.is_none() && self.free.as_ref().is_some_and(|(name, _)| *name == self.name)
    }
}

impl StartScreen {
    pub(super) fn new_project_keys(&mut self, input: &mut InputManager, ctrl: bool) {
        // From the first moment on, so that fast typing loses nothing (R156).
        if self.new.is_new || self.kit.takes_text() {
            input.begin_text_capture();
        }
        let is_open = self.kit.popup_is_open();
        if input.just_pressed(Key::Escape) && !is_open && self.asked.is_none() {
            // Once is enough, also while typing: nothing typed is lost by it.
            self.kit.blur();
            self.asked = Some(Ask::Back);
        }
        if input.just_pressed(Key::Enter) {
            self.new.create |= ctrl;
            self.new.to_create |= !ctrl && self.kit.takes_text() && !is_open;
        }
        self.new.steps = self.new.steps.wrapping_add(1);
        if self.new.steps.is_multiple_of(LOOK_EVERY) && self.new.look_again() {
            self.fresh = FRESH;
        }
    }

    pub(super) fn draw_new_project(&mut self, painter: &mut UiPainter, area: Rect) {
        let mut form = Form {
            style: Style::from_theme(&self.theme),
            places: &self.places,
            samples: &self.samples,
            has_demos: self.places.demos.is_some(),
            new: &mut self.new,
            asked: None,
            shots: Vec::new(),
            spots: Vec::new(),
        };
        if std::mem::take(&mut form.new.is_new) {
            form.new.look_again();
            self.kit.blur();
            form.new.is_new = true;
        }
        let mut ui =
            Ui::new(painter, self.font.as_mut(), form.style, &mut self.kit, "new project", area);
        match area.w {
            w if w >= THREE_COLUMNS => {
                let (left, right) = if w >= 1380.0 { (300.0, 344.0) } else { (268.0, 320.0) };
                let middle = w - left - right - 2.0 * GAP;
                let column = |x: f32, w: f32| Rect::new(area.x + x, area.y, w, area.h);
                form.entries(&mut ui, column(0.0, left));
                form.what_you_get(&mut ui, column(left + GAP, middle));
                form.side(&mut ui, column(left + middle + 2.0 * GAP, right));
            }
            w if w >= TWO_COLUMNS => {
                let right = 320.0;
                let left = w - right - GAP;
                form.entries(&mut ui, Rect::new(area.x, area.y, left, area.h));
                form.side(&mut ui, Rect::new(area.x + left + GAP, area.y, right, area.h));
            }
            _ => {
                let list = (area.h * 0.35).max(BAR + ENTRY);
                form.entries(&mut ui, Rect::new(area.x, area.y, area.w, list));
                let y = area.y + list + GAP;
                form.side(&mut ui, Rect::new(area.x, y, area.w, area.h - list - GAP));
            }
        }
        let Form { mut asked, shots, mut spots, .. } = form;
        painter.clip(None);
        self.new.is_new = false;
        if std::mem::take(&mut self.new.create) && self.new.is_ready() {
            asked = Some(Ask::Create);
        }
        self.spots.append(&mut spots);
        self.asked = self.asked.take().or(asked);
        self.draw_shots(painter, &shots);
    }
}

/// One frame of the page.
struct Form<'a> {
    style: Style,
    places: &'a Places,
    samples: &'a [Sample],
    has_demos: bool,
    new: &'a mut NewProject,
    asked: Option<Ask>,
    shots: Vec<Shot>,
    spots: Vec<(Spot, Rect)>,
}

impl Form<'_> {
    fn sample(&self) -> Option<&Sample> {
        self.new.at().checked_sub(1).and_then(|n| self.samples.get(n))
    }

    fn entries(&mut self, ui: &mut Ui, area: Rect) {
        let (samples, s) = (self.samples, self.style);
        ui.panel(area, "1. Start from", false, |ui| {
            ui.space(4.0);
            let all = ui.rest();
            let note = if self.has_demos && !samples.is_empty() { 0.0 } else { 4.0 * ROW };
            let list = Rect::new(all.x, all.y, all.w, (all.h - note).max(ENTRY));
            let mut at = Some(self.new.at());
            let spots = &mut self.spots;
            ui.list_of("from", list, ENTRY, samples.len() + 1, &mut at, |ui, n, r, on, hover| {
                spots.push((Spot::From(n), ui.seen(r)));
                if on || hover {
                    ui.fill(r, if on { s.accent } else { s.title });
                }
                let (name, has) = match n.checked_sub(1).and_then(|n| samples.get(n)) {
                    Some(sample) => (format!("Copy of {}", sample.demo.name), sample.demo.has),
                    None => ("Empty".to_string(), "a blank level"),
                };
                let (text, dim) = if on { (s.on_accent, s.on_accent) } else { (s.text, s.dim) };
                let line = |x: f32, y: f32| Rect::new(r.x + x, r.y + y, r.w - x - 4.0, ROW);
                ui.text(line(PAD, 5.0), &name, text);
                ui.text(line(PAD + INDENT, 30.0), has, dim);
            });
            if let Some(n) = at.filter(|n| *n != self.new.at()) {
                self.new.start_from(n, samples);
                self.new.look_again();
            }
            if note > 0.0 {
                let at = Rect::new(all.x, list.y + list.h, all.w, note);
                ui.inside(at, |ui| {
                    ui.padded(|ui| {
                        ui.paragraph(
                            "The samples are not here. They belong in a folder called demos, \
                             beside the program.",
                            s.dim,
                        )
                    })
                });
            }
        });
    }

    fn what_you_get(&mut self, ui: &mut Ui, area: Rect) {
        let s = self.style;
        let about = self
            .sample()
            .map_or("An empty level. You paint the ground and put in what you need.", |sample| {
                sample.demo.about
            });
        let which = self.new.at().checked_sub(1);
        ui.panel(area, "What you get", false, |ui| {
            let all = ui.rest();
            let at = Rect::new(all.x, all.y, all.w, (all.h - WORDS).max(0.0));
            ui.fill(at, s.field);
            match which {
                Some(n) => self.shots.push(Shot { of: Of::Sample(n), at, seen: ui.seen(at) }),
                None => {
                    // The cells of the level, with nothing in them.
                    let (w, h) = TILES[self.new.tile];
                    let (w, h) = (w as f32 * 2.0, h as f32 * 2.0);
                    for n in 1..(at.w / w).ceil() as usize {
                        ui.fill_faint(Rect::new(at.x + w * n as f32, at.y, 1.0, at.h), s.dim, 0.2);
                    }
                    for n in 1..(at.h / h).ceil() as usize {
                        ui.fill_faint(Rect::new(at.x, at.y + h * n as f32, at.w, 1.0), s.dim, 0.2);
                    }
                }
            }
            let line = Rect::new(all.x, at.y + at.h, all.w, WORDS);
            ui.fill(line, s.field);
            ui.text(Rect::new(line.x + PAD, line.y, line.w - 2.0 * PAD, WORDS), about, s.text);
        });
    }

    /// The name, the place, the choices and the buttons. The buttons can always be
    /// seen: what is above them scrolls if it has to.
    fn side(&mut self, ui: &mut Ui, area: Rect) {
        let above = Rect::new(area.x, area.y, area.w, (area.h - BUTTONS - GAP).max(0.0));
        ui.scrolled("side", above, |ui| {
            let at = ui.rest();
            // Why a place is no good takes more lines than that it is.
            let place = PLACE + if self.new.no_place.is_some() { 3.0 * ROW } else { 0.0 };
            self.name_and_place(ui, Rect::new(at.x, at.y, at.w, place));
            ui.space(place + GAP);
            let high = CHOICES.max(above.h - place - GAP);
            self.more_choices(ui, Rect::new(at.x, at.y + place + GAP, at.w, high));
            ui.space(high);
        });
        let buttons = Rect::new(area.x, area.y + area.h - BUTTONS, area.w, BUTTONS);
        ui.fill(buttons, self.style.panel);
        ui.inside(buttons, |ui| {
            ui.space(PAD);
            ui.padded(|ui| {
                let works = self.new.is_ready();
                if std::mem::take(&mut self.new.to_create) && works {
                    let id = ui.id("Create and open");
                    ui.give_keyboard(id);
                }
                if ui.enabled(works, |ui| ui.wide_button("Create and open", Look::Primary)) {
                    self.asked = Some(Ask::Create);
                }
                self.spots.push((Spot::Create, ui.last()));
                if ui.wide_button("Cancel", Look::Quiet) {
                    self.asked = Some(Ask::Back);
                }
                self.spots.push((Spot::Back, ui.last()));
            });
        });
    }

    fn name_and_place(&mut self, ui: &mut Ui, area: Rect) {
        let s = self.style;
        ui.panel(area, "2. Name and place", false, |ui| {
            ui.space(PAD);
            ui.padded(|ui| {
                ui.note("Name");
                let id = ui.id("name");
                if self.new.is_new {
                    ui.give_keyboard(id);
                }
                let w = ui.rest().w;
                let entered = ui.text_box("name", &self.new.name, w);
                // Followed letter by letter: the folder below shows what it becomes.
                if let Some(text) = entered.or_else(|| ui.typed_in("name")) {
                    if text != self.new.name {
                        self.new.is_typed = !text.trim().is_empty();
                        self.new.name = text;
                        self.new.look_again();
                    }
                }
                self.spots.push((Spot::Name, ui.last()));
                ui.space(PAD);
                ui.note("Folder");
                let row = ui.place(None, BAR);
                ui.fill(row, s.field);
                let button = ui.width("[..]");
                let parent = self.new.parent.as_deref().map(|p| self.places.short(p));
                let room = row.w - button - 3.0 * PAD;
                let parent = end_of(ui, &parent.unwrap_or_else(|| "none yet".to_string()), room);
                ui.text(Rect::new(row.x + PAD, row.y, room, BAR), &parent, s.text);
                let at = Rect::new(row.x + row.w - button - PAD, row.y + 1.0, button, ROW);
                ui.inside(at, |ui| {
                    if ui.small_on("..", true) {
                        self.asked = Some(Ask::PickPlace);
                    }
                    self.spots.push((Spot::PickPlace, ui.last()));
                });
                ui.space(GAP);
                self.what_it_makes(ui);
            });
        });
    }

    /// `Makes lantern_run_2`, and why it is called that.
    fn what_it_makes(&mut self, ui: &mut Ui) {
        let s = self.style;
        if let Some(why) = self.new.no_place.clone() {
            let words = format!("{why} Pick a folder with [..].");
            return ui.paragraph(&words, s.danger);
        }
        let Some((_, free)) = &self.new.free else {
            return ui.note("Type a name.");
        };
        let name = end_of(ui, &free.name, ui.rest().w - 60.0);
        ui.mixed(&[("Makes ", s.dim), (&name, s.text)]);
        ui.row(ROW, |ui| {
            ui.label_as("ok", s.good);
            ui.at_x(40.0);
            ui.label("This folder is free.");
        });
        if let Some(used) = &free.used {
            ui.row(ROW, |ui| {
                ui.at_x(40.0);
                ui.note(&format!("{used} is already used."));
            });
        }
    }

    /// Time, tile and view. A demo brings its own.
    fn more_choices(&mut self, ui: &mut Ui, area: Rect) {
        const ROOM: usize = 18;
        let settings = |s: &Sample| s.about.as_ref().and_then(|a| a.settings.clone());
        let demo: Option<ProjectData> = self.sample().and_then(settings);
        let is_demo = self.sample().is_some();
        let time = demo.as_ref().map_or(self.new.time, |d| d.gameplay_loop);
        let tile = demo.as_ref().map_or(TILES[self.new.tile], |d| d.world_cell);
        let view = demo.as_ref().map_or(VIEWS[self.new.view], |d| d.view);
        ui.panel(area, "More choices", false, |ui| {
            ui.space(12.0);
            ui.padded(|ui| {
                ui.name_letters(Some(9));
                ui.enabled(!is_demo, |ui| {
                    let mut line =
                        |ui: &mut Ui, name: &str, shown: &str, all: Vec<String>, spot| {
                            let at = all.iter().position(|item| item == shown);
                            let items: Vec<Item> = all.into_iter().map(Item::new).collect();
                            let picked = ui.line(name, |ui| {
                                let picked = ui.dropdown(name, shown, ROOM, &items, at);
                                self.spots.push((spot, ui.last()));
                                picked
                            });
                            ui.space(GAP);
                            picked
                        };
                    let times = TIMES.map(|(_, name)| name.to_string()).to_vec();
                    let now = TIMES.iter().find(|(t, _)| *t == time).map_or("", |(_, name)| name);
                    if let Some(n) = line(ui, "Time", now, times, Spot::Time) {
                        self.new.time = TIMES[n].0;
                    }
                    let tiles = TILES.map(size_name).to_vec();
                    if let Some(n) = line(ui, "Tile", &size_name(tile), tiles, Spot::Tile) {
                        self.new.tile = n;
                    }
                    let views = VIEWS.map(size_name).to_vec();
                    if let Some(n) = line(ui, "View", &size_name(view), views, Spot::View) {
                        self.new.view = n;
                    }
                });
                ui.name_letters(None);
                if is_demo {
                    ui.note("Set by the sample.");
                } else {
                    let words = view_fits(view, Scaling::default());
                    ui.note(&format!("The view {}.", words.replace("black", "has black")));
                }
            });
        });
    }
}
