// editor/ui/panels/inspector.rs — the Inspector: everything about the tile or
// the player that is selected, in the rows where it is changed.
//
// It looks as in docs/ui/01-map.png and 10-ascii-map.png, and is built from the
// UI kit (step 1-11). `show_inspector` gets a COPY of the tile or player and the
// parts change that copy. The editor then compares the two and makes one undo
// step of the difference (input/inspector_edit.rs). So nothing here knows about
// undo, and each part is one line.
//
// Fields the pictures show for things that do not exist yet are left out: ways
// of moving (2-5), teams (4-1), events (3-5), and "changed from" with its Undo
// (3-2). What the pictures leave out but exists today has a place where it fits:
// a node graph where Events will be, and who controls an actor.

use bristlebit::kit::{Hsv, Icon, Id, Item, Mark, Picture, Ui};
use bristlebit::renderer::color::Color;
use bristlebit_sim::level::{ActorRecord, PlayerRecord, TileRecord};
use bristlebit_sim::math::Rect;
use bristlebit_sim::scripting::color_to_name;
use bristlebit_sim::tileset::SpriteRef;

use super::super::frame::InspectorField as Field;
use crate::editor::sprites::SpriteAssets;

/// What the Inspector is showing, as a copy to change.
#[derive(Debug, Clone)]
pub enum Subject {
    Tile(TileRecord),
    Player(PlayerRecord),
    /// A named spawn point. It has nothing to change here.
    Spawn(String),
}

/// What there is to choose from.
pub struct Choices<'a> {
    pub sprites: &'a SpriteAssets,
    pub anim_time: f32,
    /// What the tile stands on, for the picture of it.
    pub ground: Option<SpriteRef>,
    pub scripts: &'a [String],
    pub levels: &'a [String],
    pub layers: &'a [String],
}

/// Something only the editor can do.
#[derive(Debug, Clone, PartialEq)]
pub enum Ask {
    OpenGraph,
    OpenScript(String),
}

/// What one frame of the Inspector came to, besides the changed copy.
#[derive(Default)]
pub struct Answers {
    /// Where each field was drawn.
    pub places: Vec<(Field, Rect)>,
    /// The field that is being typed in.
    pub typing: Option<(Id, Field)>,
    /// Values that made no sense, to be said in the Console.
    pub problems: Vec<String>,
    pub ask: Option<Ask>,
}

/// What the Inspector remembers between frames.
#[derive(Default)]
pub struct Memory {
    pub colour: Option<ColourPick>,
    /// The new stat's row is open.
    pub adding: bool,
}

/// The open colour box.
pub struct ColourPick {
    pub field: Field,
    pub hsv: Hsv,
    pub draft: Color,
    /// Under which swatch.
    pub under: Rect,
}

const NONE: &str = "(none)";
const NOTHING: &str = "none";

/// The palette of colours offered first: the ones levels are made of.
const OFFERED: [(u8, u8, u8); 16] = [
    (0, 0, 0),
    (29, 43, 83),
    (126, 37, 83),
    (0, 135, 81),
    (171, 82, 54),
    (95, 87, 79),
    (194, 195, 199),
    (255, 241, 232),
    (255, 0, 77),
    (255, 163, 0),
    (255, 236, 39),
    (0, 228, 54),
    (41, 173, 255),
    (131, 118, 156),
    (255, 119, 168),
    (255, 204, 170),
];

/// A path shown by its file name only, without its ending.
fn short(path: &str) -> &str {
    let file = path.rsplit(['/', '\\']).next().unwrap_or(path);
    file.rsplit_once('.').map_or(file, |(name, _)| name)
}

/// One frame of the Inspector, below its title. `name` and `place` go in the
/// amber line.
pub fn show_inspector(
    ui: &mut Ui,
    name: &str,
    place: &str,
    subject: &mut Subject,
    choices: &Choices,
    memory: &mut Memory,
) -> Answers {
    let mut form = Form { out: Answers::default(), choices, memory };
    ui.headline(&name.to_uppercase(), place);
    ui.space(6.0);
    let area = ui.rest();
    ui.scrolled("fields", area, |ui| match subject {
        Subject::Tile(t) => form.tile(ui, t),
        Subject::Player(p) => form.player(ui, p),
        Subject::Spawn(name) => {
            ui.section("Spawn", "", true, |ui| {
                ui.line("name", |ui| ui.label(name));
            });
        }
    });
    form.colour_box(ui, subject);
    form.out
}

struct Form<'a> {
    out: Answers,
    choices: &'a Choices<'a>,
    memory: &'a mut Memory,
}

impl Form<'_> {
    /// Notes where the last part went, for the tests and for the mouse.
    fn here(&mut self, ui: &Ui, field: Field) {
        if ui.is_shown(ui.last()) {
            self.out.places.push((field, ui.last()));
        }
    }

    fn section(
        &mut self,
        ui: &mut Ui,
        name: &'static str,
        summary: &str,
        open: bool,
        add: impl FnOnce(&mut Self, &mut Ui),
    ) {
        let head = Rect { h: 26.0, ..ui.rest() };
        if ui.is_shown(head) {
            self.out.places.push((Field::Section(name), head));
        }
        ui.section(name, summary, open, |ui| add(self, ui));
    }

    /// A text field. Its new text goes through `set_text`, which is also what
    /// the editor uses for text that was being typed when something else was
    /// selected.
    fn text(&mut self, ui: &mut Ui, field: Field, value: &str, room: usize, into: &mut Subject) {
        let id = ui.id("text");
        if ui.has_keyboard(id) {
            self.out.typing = Some((id, field));
        }
        let new = ui.text_field("text", value, room);
        self.here(ui, field);
        if let Some(new) = new {
            if let Err(why) = set_text(into, field, &new) {
                self.out.problems.push(why);
            }
        }
    }

    fn tile(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        self.section(ui, "Look", "", true, |f, ui| f.tile_look(ui, t));
        self.section(ui, "Body", "", true, |f, ui| {
            f.ticks(ui, &mut t.solid, &mut t.trigger, &mut t.camera_follow);
            f.layers(ui, &mut t.collider_layer, &mut t.collider_mask);
        });
        self.section(ui, "Turns", "", true, |f, ui| f.turns(ui, t));
        if t.actor.is_some() {
            self.section(ui, "Stats", "", true, |f, ui| f.stats(ui, t));
        }
        let tag = if t.tag.is_empty() { NONE.into() } else { t.tag.clone() };
        self.section(ui, "Tag", &tag, false, |f, ui| {
            ui.line("tag", |ui| on_tile(t, |s, t| f.text(ui, Field::Tag, &t.tag, 15, s)));
        });
        let exit = t.next_level.clone().unwrap_or_default();
        let (level, spawn) = exit.split_once('#').unwrap_or((&exit, ""));
        let shown = if level.is_empty() { NONE } else { short(level) };
        self.section(ui, "Exit", shown, false, |f, ui| f.exit(ui, t, level, spawn));
        let script = t.script.clone();
        let shown = script.as_deref().map_or(NONE, short).to_string();
        self.section(ui, "Script", &shown, false, |f, ui| f.script(ui, &mut t.script));
        let shown = t.graph.as_ref().map_or(NONE.into(), |g| match g.nodes.len() {
            1 => "1 node".to_string(),
            n => format!("{n} nodes"),
        });
        self.section(ui, "Graph", &shown, false, |f, ui| {
            ui.row(32.0, |ui| {
                let pressed = match t.graph {
                    Some(_) => ui.primary("Open"),
                    None => ui.button("+ New graph"),
                };
                f.here(ui, Field::GraphBtn);
                if pressed {
                    f.out.ask = Some(Ask::OpenGraph);
                }
            });
        });
    }

    fn player(&mut self, ui: &mut Ui, p: &mut PlayerRecord) {
        self.section(ui, "Look", "", true, |f, ui| {
            f.glyph(ui, &mut p.glyph);
            f.colours(ui, ("colour", Field::Fg, p.fg), ("behind", Field::Bg, p.bg));
        });
        self.section(ui, "Body", "", true, |f, ui| {
            f.ticks(ui, &mut p.solid, &mut p.trigger, &mut p.camera_follow);
            ui.line("size", |ui| {
                let range = (0.05, 64.0);
                if let Some(v) = ui.number("w", f64::from(p.collider_w), range, 0.05, 4) {
                    p.collider_w = v as f32;
                }
                f.here(ui, Field::ColliderW);
                ui.label(" x ");
                if let Some(v) = ui.number("h", f64::from(p.collider_h), range, 0.05, 4) {
                    p.collider_h = v as f32;
                }
                f.here(ui, Field::ColliderH);
            });
            f.layers(ui, &mut p.collider_layer, &mut p.collider_mask);
        });
        let tag = if p.tag.is_empty() { NONE.into() } else { p.tag.clone() };
        self.section(ui, "Tag", &tag, false, |f, ui| {
            ui.line("tag", |ui| {
                let mut s = Subject::Player(p.clone());
                f.text(ui, Field::Tag, &p.tag, 15, &mut s);
                if let Subject::Player(new) = s {
                    *p = new;
                }
            });
        });
        let shown = p.script.as_deref().map_or(NONE, short).to_string();
        self.section(ui, "Script", &shown, false, |f, ui| f.script(ui, &mut p.script));
    }

    // ── Look ───────────────────────────────────────────────────────────────

    fn tile_look(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        let assets = self.choices.sprites;
        let clip = t.clip.as_ref().and_then(|c| assets.clip_frame(c, self.choices.anim_time));
        let image = clip.or_else(|| t.sprite.as_ref().and_then(|s| assets.resolve(s)));
        if let Some((texture, src)) = image {
            // Both ways it can be drawn, side by side.
            let back = if t.bg == Color::Reset { Color::Black } else { t.bg };
            ui.space(4.0);
            ui.row(64.0, |ui| {
                ui.gap(10.0);
                ui.image(64.0, 64.0, Icon::Letter(t.glyph, t.fg), back);
                let ground = self.choices.ground.as_ref().and_then(|s| assets.resolve(s));
                let ground = ground.map(|(texture, src)| Picture { texture, src });
                let square = ui.image(64.0, 64.0, ground.map_or(Icon::None, Icon::Picture), back);
                ui.picture_in(square, &Picture { texture, src });
            });
            ui.space(8.0);
        }
        self.glyph(ui, &mut t.glyph);
        self.sprite(ui, t);
        self.colours(ui, ("colour", Field::Fg, t.fg), ("behind", Field::Bg, t.bg));
        let clips: Vec<String> = assets.clips.keys().cloned().collect();
        ui.line("clip", |ui| {
            if let Some(new) = self.pick(ui, Field::Clip, t.clip.as_deref(), &clips, 13, |c| c) {
                t.clip = new;
            }
        });
    }

    fn glyph(&mut self, ui: &mut Ui, glyph: &mut char) {
        ui.line("glyph", |ui| {
            if let Some(new) = ui.letter_field("glyph", *glyph) {
                *glyph = new;
            }
            self.here(ui, Field::Glyph);
        });
    }

    fn sprite(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        let sets = &self.choices.sprites.tilesets;
        let name = |s: &SpriteRef| format!("{}:{}", s.tileset, s.region);
        let all: Vec<String> = sets
            .iter()
            .flat_map(|(set, loaded)| {
                loaded.data.regions.iter().map(move |r| format!("{set}:{}", r.name))
            })
            .collect();
        let now = t.sprite.as_ref().map(name);
        ui.line("sprite", |ui| {
            // The picture's name is what tells it apart; the sheet is in the list.
            let region = |s: &'_ str| s.split_once(':').map_or(s, |(_, r)| r).to_string();
            let shown = now.as_deref().map(region);
            let picked = self.pick_as(ui, Field::Sprite, now.as_deref(), shown, &all, 13);
            if let Some(new) = picked {
                t.sprite = new.and_then(|s| {
                    s.split_once(':').map(|(set, region)| SpriteRef::new(set, region))
                });
            }
        });
    }

    /// Two squares of colour in one line.
    fn colours(&mut self, ui: &mut Ui, a: (&str, Field, Color), b: (&str, Field, Color)) {
        ui.line(a.0, |ui| {
            for (n, (name, field, color)) in [a, b].into_iter().enumerate() {
                if n == 1 {
                    ui.space(20.0);
                    ui.note(name);
                    ui.space(11.0);
                }
                let r = ui.swatch(name, color);
                self.here(ui, field);
                if r.clicked {
                    let hsv = color.to_hsv(0xffffff);
                    let pick = ColourPick { field, hsv, draft: color, under: r.rect };
                    self.memory.colour = Some(pick);
                }
                ui.help(r, &color_to_name(color));
            }
        });
    }

    // ── Body ───────────────────────────────────────────────────────────────

    fn ticks(&mut self, ui: &mut Ui, solid: &mut bool, trigger: &mut bool, follow: &mut bool) {
        ui.row(26.0, |ui| {
            ui.checkbox("Solid", solid);
            self.here(ui, Field::Solid);
            let second = ui.letters(15);
            ui.at_x(second);
            ui.checkbox("Trigger", trigger);
            self.here(ui, Field::Trigger);
        });
        ui.checkbox("Camera follow", follow);
        self.here(ui, Field::CameraFollow);
    }

    fn layers(&mut self, ui: &mut Ui, layer: &mut String, mask: &mut Vec<String>) {
        let mut all = self.choices.layers.to_vec();
        for used in mask.iter().chain([&*layer]) {
            // One a level no longer lists is still what this object has.
            if !used.is_empty() && !all.contains(used) {
                all.push(used.clone());
            }
        }
        ui.line("layer", |ui| {
            let now = (!layer.is_empty()).then_some(&**layer);
            let picked = self.pick_as(ui, Field::Layer, now, now.map(str::to_string), &all, 11);
            if let Some(new) = picked {
                *layer = new.unwrap_or_default();
            }
        });
        ui.line("hits", |ui| {
            let on = |l: &String| mask.is_empty() || mask.contains(l);
            let shown = if mask.is_empty() { "everything".into() } else { mask.join(", ") };
            let items: Vec<Item> =
                all.iter().map(|l| Item::new(l.as_str()).mark(Mark::Tick(on(l)))).collect();
            let pressed = ui.several("hits", &shown, 14, &items);
            self.here(ui, Field::Mask);
            if let Some(n) = pressed {
                // Kept in the order the level lists them. All of them is the
                // same as none, which is how a level file says "everything".
                let was: Vec<bool> = all.iter().map(on).collect();
                let new = |n2: usize| was[n2] != (n2 == n);
                *mask = (0..all.len()).filter(|n| new(*n)).map(|n| all[n].clone()).collect();
                if mask.len() == all.len() {
                    mask.clear();
                }
            }
        });
    }

    // ── Turns and stats ────────────────────────────────────────────────────

    fn turns(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        let mut takes = t.actor.is_some();
        ui.checkbox("Takes turns", &mut takes);
        self.here(ui, Field::ActorToggle);
        if takes != t.actor.is_some() {
            t.actor = takes.then(ActorRecord::default);
        }
        let Some(a) = &mut t.actor else { return };
        ui.checkbox("Stopped by walls", &mut a.physics);
        self.here(ui, Field::ActorPhysics);
        ui.line("speed", |ui| {
            let most = f64::from(u32::MAX);
            if let Some(v) = ui.number("speed", f64::from(a.speed), (1.0, most), 10.0, 3) {
                a.speed = v.round() as u32;
            }
            self.here(ui, Field::ActorSpeed);
        });
        ui.line("played by", |ui| {
            // Two players cover a game at one screen. A script can name eight.
            let mut who = vec![None, Some(0), Some(1)];
            if !who.contains(&a.player) {
                who.push(a.player);
            }
            let items: Vec<Item> = who.iter().map(|w| Item::new(player_name(*w))).collect();
            let at = who.iter().position(|w| *w == a.player);
            let shown = player_name(a.player);
            if let Some(n) = ui.dropdown("player", &shown, 15, &items, at) {
                a.player = who[n];
            }
            self.here(ui, Field::ActorController);
        });
        let (awake, asleep) = (a.tint_aware, a.tint_asleep);
        self.colours(ui, ("awake", Field::TintAware, awake), ("asleep", Field::TintAsleep, asleep));
    }

    fn stats(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        let stats: Vec<(String, f64)> = match &t.actor {
            Some(a) => a.stats.iter().map(|(k, v)| (k.clone(), *v)).collect(),
            None => return,
        };
        for (n, (name, value)) in stats.iter().enumerate() {
            let field = Field::ActorStat(u16::try_from(n).unwrap_or(u16::MAX));
            ui.line(name, |ui| {
                let shown = bristlebit::kit::tidy(*value);
                // As narrow as the number, with room to type a longer one.
                let id = ui.id("text");
                let room = shown.len() + if ui.has_keyboard(id) { 6 } else { 0 };
                on_tile(t, |s, _| self.text(ui, field, &shown, room, s));
            });
        }
        if self.memory.adding {
            ui.line("new", |ui| {
                let id = ui.id("text");
                // It is there for as long as it is typed in.
                self.memory.adding = ui.is_open_for(id);
                on_tile(t, |s, _| self.text(ui, Field::ActorStatAdd, "", 15, s));
            });
        } else {
            let pressed = ui.link("+ Add stat");
            self.here(ui, Field::ActorStatAdd);
            if pressed {
                self.memory.adding = true;
                ui.named("new", |ui| {
                    let id = ui.id("text");
                    ui.give_keyboard(id);
                });
            }
        }
    }

    // ── Exit and script ────────────────────────────────────────────────────

    fn exit(&mut self, ui: &mut Ui, t: &mut TileRecord, level: &str, spawn: &str) {
        let now = (!level.is_empty()).then_some(level);
        let levels = self.choices.levels;
        ui.line("level", |ui| {
            if let Some(new) = self.pick(ui, Field::Exit, now, levels, 15, short) {
                t.next_level = new.map(|l| join_exit(&l, spawn));
            }
        });
        if now.is_some() {
            ui.line("arrive at", |ui| {
                on_tile(t, |s, _| self.text(ui, Field::ExitSpawn, spawn, 15, s));
            });
        }
    }

    fn script(&mut self, ui: &mut Ui, script: &mut Option<String>) {
        let scripts = self.choices.scripts;
        ui.line("file", |ui| {
            if let Some(new) = self.pick(ui, Field::Script, script.as_deref(), scripts, 15, short) {
                *script = new;
            }
        });
        if let Some(path) = script.clone() {
            let pressed = ui.link("Open");
            self.here(ui, Field::ScriptOpen);
            if pressed {
                self.out.ask = Some(Ask::OpenScript(path));
            }
        }
    }

    // ── Dropdowns ──────────────────────────────────────────────────────────

    /// A dropdown of `all`, with "none" above them. Returns what was picked.
    #[allow(clippy::option_option)]
    fn pick(
        &mut self,
        ui: &mut Ui,
        field: Field,
        now: Option<&str>,
        all: &[String],
        room: usize,
        show: impl Fn(&str) -> &str,
    ) -> Option<Option<String>> {
        let shown = now.map(|n| show(n).to_string());
        self.pick_as(ui, field, now, shown, all, room)
    }
    #[allow(clippy::option_option)]
    fn pick_as(
        &mut self,
        ui: &mut Ui,
        field: Field,
        now: Option<&str>,
        shown: Option<String>,
        all: &[String],
        room: usize,
    ) -> Option<Option<String>> {
        if all.is_empty() && now.is_none() {
            // Nothing to choose from in this project.
            ui.note(NONE);
            self.here(ui, field);
            return None;
        }
        let mut names = vec![None];
        names.extend(all.iter().map(|n| Some(n.clone())));
        let at = names.iter().position(|n| n.as_deref() == now);
        if at.is_none() {
            // A file that is gone, say. It stays until something else is picked.
            names.push(now.map(str::to_string));
        }
        let items: Vec<Item> =
            names.iter().map(|n| Item::new(n.as_deref().unwrap_or(NOTHING))).collect();
        let at = at.or(Some(names.len() - 1));
        let picked = ui.dropdown("pick", shown.as_deref().unwrap_or(""), room, &items, at);
        self.here(ui, field);
        picked.map(|n| names[n].clone())
    }

    // ── The colour box ─────────────────────────────────────────────────────

    fn colour_box(&mut self, ui: &mut Ui, subject: &mut Subject) {
        let Some(mut pick) = self.memory.colour.take() else { return };
        let Some(before) = colour_of(subject, pick.field) else { return };
        const SIZE: (f32, f32) = (364.0, 326.0);
        let screen = ui.middle(f32::MAX, f32::MAX);
        let x = (pick.under.x + 18.0 - SIZE.0).max(0.0);
        let y = (pick.under.y + 24.0).min(screen.h - SIZE.1).max(0.0);
        let mut done = false;
        let offered = OFFERED.map(|(r, g, b)| Color::Rgb(r, g, b));
        let open = ui.sheet_under(Rect::new(x, y, SIZE.0, SIZE.1), |ui| {
            ui.space(8.0);
            ui.padded(|ui| {
                for (n, line) in offered.chunks(8).enumerate() {
                    if let Some(c) = ui.swatches(["first", "second"][n], line, pick.draft) {
                        pick.draft = c;
                        pick.hsv = c.to_hsv(0xffffff);
                    }
                }
                ui.space(8.0);
                if ui.colour_picker("own", &mut pick.hsv) {
                    pick.draft = Color::from_hsv(pick.hsv.0, pick.hsv.1, pick.hsv.2);
                }
                ui.space(10.0);
                ui.name_letters(Some(6));
                ui.line("code", |ui| {
                    let typed = ui.text_field("code", &color_to_name(pick.draft), 12);
                    self.here(ui, Field::ColourCode);
                    if let Some(text) = typed {
                        match crate::editor::input::parse_colour_input(&text) {
                            Some(c) => {
                                pick.draft = c;
                                pick.hsv = c.to_hsv(0xffffff);
                            }
                            None => self.out.problems.push(format!("'{text}' isn't a colour")),
                        }
                    }
                });
                ui.space(6.0);
                ui.row(28.0, |ui| {
                    ui.gap(8.0);
                    done = ui.primary("Done");
                    self.here(ui, Field::ColourDone);
                    if ui.button("No colour") {
                        pick.draft = Color::Reset;
                    }
                });
                ui.name_letters(None);
            });
        });
        // A drag across the field is one change, made when it ends.
        if pick.draft != before && !ui.is_dragging() {
            set_colour(subject, pick.field, pick.draft);
        }
        if open && !done {
            self.memory.colour = Some(pick);
        }
    }
}

/// Runs `add` on a tile as a `Subject`, which is what `set_text` takes.
fn on_tile(t: &mut TileRecord, add: impl FnOnce(&mut Subject, &TileRecord)) {
    let before = t.clone();
    let mut s = Subject::Tile(before.clone());
    add(&mut s, &before);
    if let Subject::Tile(new) = s {
        *t = new;
    }
}

fn join_exit(level: &str, spawn: &str) -> String {
    if spawn.is_empty() {
        level.to_string()
    } else {
        format!("{level}#{spawn}")
    }
}

/// Who moves an actor (`ActorRecord::player`).
pub fn player_name(player: Option<u8>) -> String {
    match player {
        None => "the computer".to_string(),
        Some(n) => format!("player {}", u32::from(n) + 1),
    }
}

fn colour_mut(subject: &mut Subject, field: Field) -> Option<&mut Color> {
    match (subject, field) {
        (Subject::Tile(t), Field::Fg) => Some(&mut t.fg),
        (Subject::Tile(t), Field::Bg) => Some(&mut t.bg),
        (Subject::Tile(t), Field::TintAware) => t.actor.as_mut().map(|a| &mut a.tint_aware),
        (Subject::Tile(t), Field::TintAsleep) => t.actor.as_mut().map(|a| &mut a.tint_asleep),
        (Subject::Player(p), Field::Fg) => Some(&mut p.fg),
        (Subject::Player(p), Field::Bg) => Some(&mut p.bg),
        _ => None,
    }
}
fn colour_of(subject: &mut Subject, field: Field) -> Option<Color> {
    colour_mut(subject, field).map(|c| *c)
}
fn set_colour(subject: &mut Subject, field: Field, color: Color) {
    if let Some(c) = colour_mut(subject, field) {
        *c = color;
    }
}

/// Puts typed text into `field`. `Err` says why it makes no sense; then nothing
/// is changed.
pub fn set_text(subject: &mut Subject, field: Field, text: &str) -> Result<(), String> {
    let text = text.trim();
    match (subject, field) {
        (Subject::Tile(t), Field::Tag) => t.tag = text.to_string(),
        (Subject::Player(p), Field::Tag) => p.tag = text.to_string(),
        (Subject::Tile(t), Field::ExitSpawn) => {
            if let Some(exit) = &mut t.next_level {
                let level = exit.split('#').next().unwrap_or_default().to_string();
                *exit = join_exit(&level, text);
            }
        }
        (Subject::Tile(t), Field::ActorStat(n)) => {
            let Some(actor) = &mut t.actor else { return Ok(()) };
            let Some(name) = actor.stats.keys().nth(n as usize).cloned() else { return Ok(()) };
            if text.is_empty() {
                actor.stats.remove(&name);
                return Ok(());
            }
            let value = text.replace(',', ".").parse::<f64>().ok().filter(|v| v.is_finite());
            let value = value.ok_or_else(|| format!("'{text}' isn't a number"))?;
            actor.stats.insert(name, value);
        }
        (Subject::Tile(t), Field::ActorStatAdd) if !text.is_empty() => {
            let Some(actor) = &mut t.actor else { return Ok(()) };
            let (name, value) = crate::editor::input::parse_stat_input(text)
                .ok_or_else(|| format!("'{text}' isn't a stat: write a name, or hp = 6"))?;
            actor.stats.insert(name, value.unwrap_or(0.0));
        }
        _ => {}
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn actor() -> Subject {
        let mut t = TileRecord::new(1, 1, 1, 'r', Color::Red, Color::Reset, true, false, "enemy");
        let mut a = ActorRecord::default();
        a.stats.insert("hp".into(), 6.0);
        a.stats.insert("atk".into(), 1.5);
        t.actor = Some(a);
        Subject::Tile(t)
    }
    fn stats(s: &Subject) -> Vec<(String, f64)> {
        let Subject::Tile(t) = s else { panic!("a tile") };
        t.actor.as_ref().unwrap().stats.iter().map(|(k, v)| (k.clone(), *v)).collect()
    }

    #[test]
    fn stats_are_set_added_and_removed_by_typing() {
        let mut s = actor();
        set_text(&mut s, Field::ActorStat(0), " 2,5 ").unwrap(); // in key order: atk
        set_text(&mut s, Field::ActorStat(1), "").unwrap();
        set_text(&mut s, Field::ActorStatAdd, "range = 4").unwrap();
        set_text(&mut s, Field::ActorStatAdd, "luck").unwrap();
        assert_eq!(stats(&s), [("atk".into(), 2.5), ("luck".into(), 0.0), ("range".into(), 4.0)]);
        let before = stats(&s);
        for (field, text) in [
            (Field::ActorStat(0), "lots"),
            (Field::ActorStat(0), "inf"),
            (Field::ActorStatAdd, "hp=lots"),
            (Field::ActorStatAdd, "two words = 1"),
        ] {
            assert!(set_text(&mut s, field, text).is_err(), "{text}");
        }
        set_text(&mut s, Field::ActorStat(99), "1").unwrap();
        assert_eq!(stats(&s), before);
    }

    #[test]
    fn an_exit_keeps_its_level_when_the_spawn_changes() {
        let mut s = actor();
        set_text(&mut s, Field::ExitSpawn, "gate").unwrap();
        let exit = |s: &Subject| match s {
            Subject::Tile(t) => t.next_level.clone(),
            _ => None,
        };
        assert_eq!(exit(&s), None, "no exit, nothing to arrive at");
        if let Subject::Tile(t) = &mut s {
            t.next_level = Some("inn.level#door".into());
        }
        set_text(&mut s, Field::ExitSpawn, "gate").unwrap();
        assert_eq!(exit(&s).as_deref(), Some("inn.level#gate"));
        set_text(&mut s, Field::ExitSpawn, "").unwrap();
        assert_eq!(exit(&s).as_deref(), Some("inn.level"));
    }

    #[test]
    fn names_are_short_and_players_count_from_one() {
        assert_eq!(short("scripts/ai\\monster.rhai"), "monster");
        assert_eq!(short("noending"), "noending");
        assert_eq!(player_name(None), "the computer");
        assert_eq!(player_name(Some(1)), "player 2");
    }
}
