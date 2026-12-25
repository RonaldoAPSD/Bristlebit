// editor/start_screen/home.rs — the page with the projects, as in
// docs/ui/05-start-screen.png: at the left what can be begun, in the middle the
// recent projects and the samples, at the right the project that is marked.
//
// In a narrow window the three columns become one that scrolls. In a low one the
// pictures go first, then the samples, which are under New project as well.
//
// What the picture shows beyond this comes with the steps that add it: looks (2-1),
// unsaved work and the version a project was made with (5-9), updates (7-6).

use bristlebit::kit::style::{BAR, GAP, INDENT, LINE, PAD, ROW};
use bristlebit::kit::{Look, Row, Style, Ui};
use bristlebit::renderer::{Texture, UiPainter};
use bristlebit_sim::math::Rect;

use super::super::guides::Guide;
use super::super::project_settings::TIMES;
use super::super::projects::about::About;
use super::super::projects::dates;
use super::super::projects::places::Places;
use super::super::projects::recent::RecentProject;
use super::parts::end_of;
use super::{Ask, Sample, Spot, StartScreen};

/// One project in the list, and the picture in it.
const PROJECT: f32 = 92.0;
const SMALL_PICTURE: (f32, f32) = (112.0, 72.0);
/// A sample: its picture, and all of it.
const SAMPLE_PICTURE: f32 = 112.0;
const SAMPLE: f32 = 172.0;
/// As wide as `Roguelike, ASCII` needs.
const SAMPLE_WIDTH: f32 = 172.0;
const SAMPLES: f32 = BAR + GAP + SAMPLE + 16.0;
/// With less room than this there is one column.
const THREE_COLUMNS: f32 = 820.0;
/// With less than this the big pictures are left out.
const HIGH: f32 = 560.0;
const BIG_PICTURE: f32 = 214.0;
/// The details of a project without its picture: facts, two lines about what is
/// wrong, and four buttons.
const DETAILS: f32 = BAR + 8.0 + 3.0 * ROW + 3.0 * ROW + GAP + 4.0 * (44.0 + GAP) + GAP;

/// A picture to draw once the parts are there: the kit does not know levels.
pub(super) struct Shot {
    pub of: Of,
    pub at: Rect,
    /// What of it can be seen.
    pub seen: Rect,
}
#[derive(Clone, Copy)]
pub(super) enum Of {
    Project(usize),
    Sample(usize),
}

/// One frame of the page.
struct Home<'a> {
    style: Style,
    places: &'a Places,
    projects: &'a [RecentProject],
    /// Those that are shown, by their places in `projects`.
    found: Vec<usize>,
    about: &'a std::collections::BTreeMap<String, About>,
    samples: &'a [Sample],
    find: &'a mut String,
    marked: &'a mut Option<String>,
    logo: Option<&'a [Texture; 2]>,
    /// Physical pixels per unit, for the logo.
    scale: f32,
    to_list: bool,
    list_is_free: bool,
    asked: Option<Ask>,
    shots: Vec<Shot>,
    spots: Vec<(Spot, Rect)>,
}

impl StartScreen {
    pub(super) fn draw_home(&mut self, painter: &mut UiPainter, area: Rect) {
        let found = self.found();
        let mut home = Home {
            style: Style::from_theme(&self.theme),
            places: &self.places,
            projects: &self.list.projects,
            found,
            about: &self.about,
            samples: &self.samples,
            find: &mut self.find,
            marked: &mut self.marked,
            logo: self.logo.as_ref(),
            scale: self.space.ui_scale(),
            to_list: std::mem::take(&mut self.to_list),
            // Whoever has pressed nothing else has the list: the arrows and Enter
            // work at once, and again after a click beside everything.
            list_is_free: !self.kit.has_focus() && self.question.is_none(),
            asked: None,
            shots: Vec::new(),
            spots: Vec::new(),
        };
        let mut ui = Ui::new(painter, self.font.as_mut(), home.style, &mut self.kit, "start", area);
        if area.w >= THREE_COLUMNS {
            home.columns(&mut ui, area);
        } else {
            home.one_column(&mut ui, area);
        }
        let Home { asked, shots, mut spots, .. } = home;
        painter.clip(None);
        self.spots.append(&mut spots);
        if self.asked.is_none() && self.question.is_none() {
            self.asked = asked;
        }
        self.draw_shots(painter, &shots);
    }

    pub(super) fn draw_shots(&self, painter: &mut UiPainter, shots: &[Shot]) {
        for Shot { of, at, seen } in shots {
            let picture = match of {
                Of::Project(n) => {
                    let project = self.list.projects.get(*n);
                    project.and_then(|p| self.about.get(&p.folder)?.picture.as_ref())
                }
                Of::Sample(n) => self.samples.get(*n).and_then(Sample::shown),
            };
            if let Some(picture) = picture {
                picture.draw(painter.surface(), self.space, *at, *seen);
            }
        }
    }
}

impl Sample {
    /// The picture of the running game, or else of its first level.
    pub(super) fn shown(&self) -> Option<&super::Preview> {
        self.picture.as_ref().or(self.about.as_ref()?.picture.as_ref())
    }
}

impl Home<'_> {
    fn columns(&mut self, ui: &mut Ui, area: Rect) {
        let (left, right) = match area.w {
            w if w >= 1380.0 => (272.0, 344.0),
            w if w >= 1000.0 => (240.0, 280.0),
            _ => (232.0, 256.0),
        };
        let middle = area.w - left - right - 2.0 * GAP;
        let column = |x: f32, w: f32| Rect::new(area.x + x, area.y, w, area.h);

        let at = column(0.0, left);
        let logo = area.h >= 480.0;
        let start = if logo { 310.0 } else { BAR + PAD + 2.0 * (44.0 + GAP) + PAD };
        self.start(ui, Rect::new(at.x, at.y, at.w, start), logo);
        self.learn(ui, Rect::new(at.x, at.y + start + GAP, at.w, (at.h - start - GAP).max(0.0)));

        let at = column(left + GAP, middle);
        let samples = at.h - SAMPLES - GAP >= BAR + 38.0 + 2.0 * PROJECT;
        let list = if samples { at.h - SAMPLES - GAP } else { at.h };
        self.recent(ui, Rect::new(at.x, at.y, at.w, list));
        if samples {
            self.samples(ui, Rect::new(at.x, at.y + list + GAP, at.w, SAMPLES));
        }
        self.details(ui, column(left + middle + 2.0 * GAP, right), area.h >= HIGH, false);
    }

    fn one_column(&mut self, ui: &mut Ui, area: Rect) {
        ui.scrolled("page", area, |ui| {
            // Beside the bar that shows how far it is scrolled.
            let w = area.w - GAP;
            let next = |ui: &mut Ui, h: f32| {
                let at = ui.rest();
                ui.space(h + GAP);
                Rect::new(at.x, at.y, w, h)
            };
            let list = (area.h - 80.0).clamp(BAR + 38.0 + PROJECT, 340.0);
            let at = next(ui, list);
            self.recent(ui, at);
            let at = next(ui, DETAILS);
            self.details(ui, at, false, true);
            let at = next(ui, BAR + PAD + 2.0 * (44.0 + GAP) + PAD);
            self.start(ui, at, false);
            let at = next(ui, SAMPLES);
            self.samples(ui, at);
            let at = next(ui, BAR + PAD + 30.0 * Guide::ALL.len() as f32 + PAD);
            self.learn(ui, at);
        });
    }

    fn start(&mut self, ui: &mut Ui, area: Rect, logo: bool) {
        ui.panel(area, "Start", false, |ui| {
            if let (true, Some([hedgehog, name])) = (logo, self.logo) {
                // Pixel art: every pixel of it is a whole number of the screen's.
                let whole = |size: f32| (size * self.scale).round().max(1.0) / self.scale;
                let middle = area.x + area.w / 2.0;
                let mut put = |texture: &Texture, pixel: f32, y: f32| {
                    // The files are drawn eight times as big as the pixels are.
                    let (w, h) = (texture.width as f32 / 8.0, texture.height as f32 / 8.0);
                    let (w, h) = (w * whole(pixel), h * whole(pixel));
                    let at = Rect::new((middle - w / 2.0).round(), area.y + y, w, h);
                    let src = Rect::new(0.0, 0.0, texture.width as f32, texture.height as f32);
                    let picture = bristlebit::kit::Picture { texture, src };
                    ui.picture_in(at, &picture);
                };
                put(hedgehog, 2.5, 40.0);
                put(name, if area.w > 230.0 { 2.0 } else { 1.5 }, 142.0);
                ui.space(176.0);
            } else {
                ui.space(PAD);
            }
            ui.padded(|ui| {
                if ui.wide_button("New project", Look::Primary) {
                    self.asked = Some(Ask::New(None));
                }
                self.spots.push((Spot::New, ui.last()));
                if ui.wide_button("Open a folder", Look::Quiet) {
                    self.asked = Some(Ask::PickProject);
                }
                self.spots.push((Spot::PickProject, ui.last()));
            });
        });
    }

    fn learn(&mut self, ui: &mut Ui, area: Rect) {
        ui.panel(area, "Learn", false, |ui| {
            ui.space(PAD - 2.0);
            let body = ui.rest();
            // All of them fit in one column, where the page itself scrolls.
            ui.scrolled("guides", body, |ui| {
                for guide in Guide::ALL {
                    // In a narrow column the room is for the words.
                    let indent = if area.w >= 260.0 { INDENT } else { 0.0 };
                    let row = Row { text: guide.name(), indent, ..Row::default() };
                    let r = ui.pick_row(guide.name(), row, false, 30.0);
                    if r.clicked {
                        self.asked = Some(Ask::Learn(guide));
                    }
                    self.spots.push((Spot::Learn(guide), r.rect));
                }
            });
        });
    }

    fn recent(&mut self, ui: &mut Ui, area: Rect) {
        ui.panel(area, "Recent projects", false, |ui| {
            ui.space(8.0);
            ui.padded(|ui| {
                let room = ((ui.rest().w / ui.letters(1)) as usize).saturating_sub(9).min(26);
                if ui.search("Find", self.find, room) {
                    let find = self.find.trim().to_lowercase();
                    let fits = |text: &str| text.to_lowercase().contains(&find);
                    self.found = (0..self.projects.len())
                        .filter(|n| {
                            fits(&self.projects[*n].name) || fits(&self.projects[*n].folder)
                        })
                        .collect();
                }
                self.spots.push((Spot::Find, ui.last()));
            });
            ui.space(4.0);
            let list = ui.rest();
            self.spots.push((Spot::List, list));
            if self.found.is_empty() {
                let words = if self.projects.is_empty() {
                    "No projects yet. Make one with New project, or open a copy of a sample."
                } else {
                    "No project is called that."
                };
                ui.space(PAD);
                ui.padded(|ui| ui.paragraph(words, self.style.dim));
                return;
            }
            let id = ui.id("projects");
            if self.to_list || self.list_is_free {
                ui.give_keyboard(id);
            }
            self.rows(ui, list);
        });
    }

    fn rows(&mut self, ui: &mut Ui, area: Rect) {
        let is_marked = |n: &usize| Some(&self.projects[*n].folder) == self.marked.as_ref();
        // What is marked is always one of those that show, or Enter would open one
        // that nobody sees.
        let mut at = Some(self.found.iter().position(is_marked).unwrap_or(0));
        let (projects, found, about, places) =
            (self.projects, &self.found, self.about, self.places);
        let (shots, spots, s) = (&mut self.shots, &mut self.spots, self.style);
        let count = found.len();
        let opened =
            ui.list_of("projects", area, PROJECT, count, &mut at, |ui, n, r, on, hover| {
                let project = &projects[found[n]];
                spots.push((Spot::Row(n), ui.seen(r)));
                project_row(ui, r, project, about.get(&project.folder), places, (on, hover), s);
                let at = Rect::new(r.x + PAD, r.y + PAD, SMALL_PICTURE.0, SMALL_PICTURE.1);
                shots.push(Shot { of: Of::Project(found[n]), at, seen: ui.seen(at) });
            });
        *self.marked = at.map(|n| projects[found[n]].folder.clone());
        if let Some(n) = opened {
            self.asked = Some(Ask::Open(projects[found[n]].folder.clone()));
        }
    }

    fn samples(&mut self, ui: &mut Ui, area: Rect) {
        // With less room there are fewer of them, and never names nobody can read.
        let all = self.samples.len();
        let fit = ((area.w - GAP) / (SAMPLE_WIDTH + GAP)) as usize;
        let count = all.min(fit.max(1));
        let title = if count == all {
            "Samples: open a copy and take it apart"
        } else {
            "Samples: all of them are under New project"
        };
        ui.panel(area, title, false, |ui| {
            ui.space(GAP);
            if self.samples.is_empty() {
                ui.padded(|ui| {
                    ui.paragraph(
                        "The samples are not here. They belong in a folder called demos, beside \
                         the program.",
                        self.style.dim,
                    )
                });
                return;
            }
            let w = ((area.w - GAP * (count as f32 + 1.0)) / count as f32).floor();
            for (n, sample) in self.samples.iter().enumerate().take(count) {
                let x = area.x + GAP + (w + GAP) * n as f32;
                let at = Rect::new(x, ui.rest().y, w, SAMPLE);
                let r = ui.press(ui.id(sample.demo.folder), at);
                let s = self.style;
                ui.fill(at, s.field);
                let picture = Rect::new(at.x, at.y, at.w, SAMPLE_PICTURE);
                self.shots.push(Shot { of: Of::Sample(n), at: picture, seen: ui.seen(picture) });
                let line = |n: f32| {
                    let y = at.y + SAMPLE_PICTURE + 1.0 + 27.0 * n;
                    Rect::new(at.x + PAD, y, at.w - PAD - 4.0, ROW)
                };
                ui.text(line(0.0), sample.demo.name, s.text);
                ui.text(line(1.0), sample.demo.kind, s.dim);
                if r.hover || r.focused {
                    ui.outline(
                        Rect::new(at.x - LINE, at.y - LINE, at.w + 2.0 * LINE, at.h + 2.0 * LINE),
                        s.accent,
                    );
                }
                if r.clicked {
                    // The first of the list is the empty project.
                    self.asked = Some(Ask::New(Some(n + 1)));
                }
                self.spots.push((Spot::Sample(n), at));
            }
        });
    }

    /// The project that is marked, and what can be done with it.
    fn details(&mut self, ui: &mut Ui, area: Rect, with_picture: bool, in_page: bool) {
        let marked = self.marked.clone().filter(|_| !self.found.is_empty());
        let project =
            marked.and_then(|m| self.projects.iter().enumerate().find(|(_, p)| p.folder == m));
        let title = project.map_or("No project", |(_, p)| p.name.as_str());
        let s = self.style;
        // Named the same for every project, or the keyboard would be lost with the
        // next one.
        ui.fill(area, s.panel);
        let bar = Rect::new(area.x, area.y, area.w, BAR);
        ui.fill(bar, s.title);
        ui.text(Rect::new(bar.x + PAD, bar.y, bar.w - 2.0 * PAD, BAR), title, s.text);
        let Some((n, project)) = project else { return };
        let about = self.about.get(&project.folder);
        let is_there = about.is_none_or(|a| a.is_there);
        let body = Rect::new(area.x, area.y + BAR, area.w, area.h - BAR);
        let all = |ui: &mut Ui| {
            if with_picture {
                let at = ui.place(None, BIG_PICTURE);
                ui.fill(at, s.field);
                in_place_of_picture(ui, at, about, s);
                self.shots.push(Shot { of: Of::Project(n), at, seen: ui.seen(at) });
            }
            ui.space(8.0);
            ui.indent(INDENT + PAD, |ui| {
                // Closer together where a date would not fit beside its name.
                ui.name_letters((area.w < 300.0).then_some(8));
                facts(ui, about);
                ui.name_letters(None);
            });
            ui.padded(|ui| {
                if !is_there {
                    ui.paragraph(
                        "The folder is not there. Is it on a drive that is not connected?",
                        s.danger,
                    );
                } else if let Some(why) = about.and_then(|a| a.problem.as_deref()) {
                    ui.paragraph(why, s.danger);
                }
                ui.space(GAP);
                let folder = &project.folder;
                for (label, look, spot, ask, works) in [
                    ("Open", Look::Primary, Spot::Open, Ask::Open(folder.clone()), is_there),
                    ("Play", Look::Quiet, Spot::Play, Ask::Play(folder.clone()), is_there),
                    ("Show folder", Look::Quiet, Spot::Show, Ask::Show(folder.clone()), is_there),
                    (
                        "Remove from list",
                        Look::Quiet,
                        Spot::Remove,
                        Ask::Remove(folder.clone()),
                        true,
                    ),
                ] {
                    if ui.enabled(works, |ui| ui.wide_button(label, look)) {
                        self.asked = Some(ask);
                    }
                    self.spots.push((spot, ui.last()));
                }
            });
        };
        // In one column the page itself scrolls, and this panel has room for all.
        if in_page {
            ui.inside(body, all)
        } else {
            ui.scrolled("details", body, all)
        }
    }
}

/// The rows of a project's details that are known.
fn facts(ui: &mut Ui, about: Option<&About>) {
    let Some(about) = about.filter(|a| a.is_there) else { return };
    let time = about.settings.as_ref().and_then(|settings| {
        TIMES.iter().find(|(time, _)| *time == settings.gameplay_loop).map(|(_, name)| *name)
    });
    let levels = about.levels.to_string();
    let saved = about.saved.map(dates::in_words);
    for (name, text) in
        [("time", time), ("levels", Some(levels.as_str())), ("saved", saved.as_deref())]
    {
        if let Some(text) = text {
            ui.line(name, |ui| ui.label(text));
        }
    }
}

/// What stands where there is no picture: a question mark for a project that cannot
/// be read.
fn in_place_of_picture(ui: &mut Ui, at: Rect, about: Option<&About>, s: Style) {
    let words = match about {
        None => "",
        Some(a) if !a.is_there || a.problem.is_some() && a.picture.is_none() => "?",
        Some(a) if a.picture.as_ref().is_none_or(|p| p.is_empty()) => "empty",
        _ => "",
    };
    ui.text_middle(at, words, s.dim);
}

fn project_row(
    ui: &mut Ui,
    r: Rect,
    project: &RecentProject,
    about: Option<&About>,
    places: &Places,
    (on, hover): (bool, bool),
    s: Style,
) {
    if on || hover {
        ui.fill(r, if on { s.accent } else { s.title });
    }
    ui.fill(Rect::new(r.x, r.y + r.h - LINE, r.w, LINE), s.back);
    let picture = Rect::new(r.x + PAD, r.y + PAD, SMALL_PICTURE.0, SMALL_PICTURE.1);
    ui.fill(picture, s.field);
    in_place_of_picture(ui, picture, about, s);

    let (text, dim) = if on { (s.on_accent, s.on_accent) } else { (s.text, s.dim) };
    let red = if on { s.on_accent } else { s.danger };
    let x = picture.x + picture.w + 14.0;
    let line = |n: f32| Rect::new(x, r.y + 20.0 + 26.0 * n, (r.x + r.w - PAD - x).max(0.0), ROW);
    ui.text(line(0.0), &project.name, text);
    let when = std::time::UNIX_EPOCH + std::time::Duration::from_secs(project.opened);
    let (right, color) = match about {
        Some(a) if !a.is_there => ("folder not found".to_string(), red),
        Some(a) if a.problem.is_some() => ("can't be read".to_string(), red),
        _ if project.opened == 0 => (String::new(), dim),
        _ => (dates::in_words(when), dim),
    };
    let w = ui.width(&right).min(line(1.0).w * 0.6);
    ui.text_right(line(1.0), &right, color);
    let room = (line(1.0).w - w - PAD).max(0.0);
    let folder = end_of(ui, &places.short(std::path::Path::new(&project.folder)), room);
    ui.text(Rect::new(x, line(1.0).y, room, ROW), &folder, dim);
}
