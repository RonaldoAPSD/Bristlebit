// editor/ui/panels/inspector.rs — the Inspector: everything about the object that
// is selected, or the tile of the ground, in the rows where it is changed. The
// ground has a look, a body and a tag. An object has all there is, and a name; a
// player is an object like the others (step 1-19).
//
// It looks as in docs/ui/01-map.png and 10-ascii-map.png, and is built from the
// UI kit (step 1-11). `show_inspector` gets a COPY of what is selected and the
// parts change that copy. The editor then compares the two and makes one undo
// step of the difference (input/inspector_edit.rs). So nothing here knows about
// undo, and each part is one line.
//
// Fields the pictures show for things that do not exist yet are left out: ways
// of moving (2-5), teams (4-1), events (3-5), and "changed from" with its Undo
// (3-2). What the pictures leave out but exists today has a place where it fits:
// a node graph where Events will be, and who controls an actor.

use bristlebit::kit::style::{INDENT, PAD};
use bristlebit::kit::{Hsv, Icon, Id, Item, Picture, Ui};
use bristlebit::renderer::color::Color;
use bristlebit_sim::level::{layer_order, ActorRecord, ObjectRecord, TileRecord};
use bristlebit_sim::math::Rect;
use bristlebit_sim::orders::MAX_PLAYERS;
use bristlebit_sim::scripting::color_to_name;
use bristlebit_sim::tileset::SpriteRef;

use super::super::frame::InspectorField as Field;
use crate::editor::sprites::SpriteAssets;

mod colours;
mod layers;

/// What the Inspector is showing, as a copy to change.
#[derive(Debug, Clone)]
pub enum Subject {
    Object(Box<ObjectRecord>),
    Ground(TileRecord),
    /// A named spawn point. It has nothing to change here.
    Spawn(String),
}

/// What there is to choose from.
pub struct Choices<'a> {
    pub sprites: &'a SpriteAssets,
    pub anim_time: f32,
    /// What it stands on, for the picture of it.
    pub ground: Option<SpriteRef>,
    pub scripts: &'a [String],
    pub levels: &'a [String],
    pub layers: &'a [String],
    /// The solid tile that is in the cell of this object, by its name. A door on a wall
    /// stays shut, and nothing else shows that there are two things.
    pub stands_in: Option<String>,
    /// Whether the level of its exit and its script are not in the project (R245).
    pub gone: (bool, bool),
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
    /// A key asked for this field: it gets the keyboard in the next frame.
    pub wanted: Option<Field>,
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

/// The colours offered first: the ones levels are made of. The tile editor has the
/// same.
pub const OFFERED: [Color; 16] = [
    Color::Rgb(0, 0, 0),
    Color::Rgb(29, 43, 83),
    Color::Rgb(126, 37, 83),
    Color::Rgb(0, 135, 81),
    Color::Rgb(171, 82, 54),
    Color::Rgb(95, 87, 79),
    Color::Rgb(194, 195, 199),
    Color::Rgb(255, 241, 232),
    Color::Rgb(255, 0, 77),
    Color::Rgb(255, 163, 0),
    Color::Rgb(255, 236, 39),
    Color::Rgb(0, 228, 54),
    Color::Rgb(41, 173, 255),
    Color::Rgb(131, 118, 156),
    Color::Rgb(255, 119, 168),
    Color::Rgb(255, 204, 170),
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
        Subject::Object(o) => form.object(ui, o),
        Subject::Ground(t) => form.ground(ui, t),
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
        let holds = |field: Field| match field {
            Field::Tag => name == "Tag",
            Field::Exit => name == "Exit",
            Field::Script => name == "Script",
            _ => false,
        };
        if self.memory.wanted.is_some_and(holds) {
            ui.unfold(name);
        }
        ui.section(name, summary, open, |ui| add(self, ui));
    }

    /// A text field. Its new text goes through `set_text`, which is also what
    /// the editor uses for text that was being typed when something else was
    /// selected.
    fn text(&mut self, ui: &mut Ui, field: Field, value: &str, room: usize, into: &mut Subject) {
        let id = ui.id("text");
        if self.memory.wanted.take_if(|wanted| *wanted == field).is_some() {
            ui.give_keyboard(id);
        }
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

    /// A tile of the ground: what it looks like, and what bumps into it.
    fn ground(&mut self, ui: &mut Ui, t: &mut TileRecord) {
        self.section(ui, "Look", "", true, |f, ui| {
            let TileRecord { glyph, fg, bg, sprite, clip, .. } = t;
            f.look(ui, LookOf { glyph, fg, bg, sprite, clip });
        });
        self.section(ui, "Body", "", true, |f, ui| {
            f.ticks(ui, &mut t.solid, &mut t.trigger);
            f.layer(ui, &mut t.collider_layer, &[]);
        });
        let mut s = Subject::Ground(t.clone());
        self.tag(ui, &t.tag, &mut s);
        if let Subject::Ground(new) = s {
            *t = new;
        }
        ui.space(8.0);
        ui.padded(|ui| {
            let dim = ui.style.dim;
            ui.paragraph(
                "This is ground. For a script, an exit or a name: right-click it with Select, \
                 and choose Make Object.",
                dim,
            );
        });
    }

    fn object(&mut self, ui: &mut Ui, o: &mut Box<ObjectRecord>) {
        ui.space(4.0);
        // As far in as the rows of the parts below it.
        ui.indent(PAD + INDENT, |ui| {
            ui.line("name", |ui| on_object(o, |s, o| self.text(ui, Field::Name, &o.name, 17, s)));
        });
        ui.space(4.0);
        self.section(ui, "Look", "", true, |f, ui| {
            let ObjectRecord { glyph, fg, bg, sprite, clip, .. } = &mut **o;
            f.look(ui, LookOf { glyph, fg, bg, sprite, clip });
            f.draw_order(ui, o);
        });
        self.section(ui, "Body", "", true, |f, ui| {
            f.ticks(ui, &mut o.solid, &mut o.trigger);
            if let Some(wall) = &f.choices.stands_in {
                let color = ui.style.accent;
                ui.label_as(&format!("Stands in a solid tile: {wall}"), color);
            }
            ui.checkbox("Camera follow", &mut o.camera_follow);
            f.here(ui, Field::CameraFollow);
            f.size(ui, &mut o.size);
            f.layer(ui, &mut o.collider_layer, o.collider_mask.names());
            f.hits(ui, &o.collider_layer, &mut o.collider_mask);
        });
        self.section(ui, "Turns", "", true, |f, ui| f.turns(ui, o));
        if o.actor.is_some() {
            self.section(ui, "Stats", "", true, |f, ui| f.stats(ui, o));
        }
        on_object(o, |s, o| self.tag(ui, &o.tag, s));
        let exit = o.next_level.clone().unwrap_or_default();
        let (level, spawn) = exit.split_once('#').unwrap_or((&exit, ""));
        let marked = |name: &str, gone: bool| match gone {
            true => format!("{name}: gone"),
            false => name.to_string(),
        };
        let gone = self.choices.gone;
        let shown = marked(if level.is_empty() { NONE } else { short(level) }, gone.0);
        self.section(ui, "Exit", &shown, false, |f, ui| f.exit(ui, o, level, spawn));
        let script = o.script.clone();
        let shown = marked(script.as_deref().map_or(NONE, short), gone.1);
        self.section(ui, "Script", &shown, false, |f, ui| f.script(ui, &mut o.script));
        let shown = o.graph.as_ref().map_or(NONE.into(), |g| match g.nodes.len() {
            1 => "1 node".to_string(),
            n => format!("{n} nodes"),
        });
        self.section(ui, "Graph", &shown, false, |f, ui| {
            ui.row(32.0, |ui| {
                let pressed = match o.graph {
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

    fn tag(&mut self, ui: &mut Ui, tag: &str, into: &mut Subject) {
        let shown = if tag.is_empty() { NONE } else { tag };
        self.section(ui, "Tag", shown, false, |f, ui| {
            ui.line("tag", |ui| f.text(ui, Field::Tag, tag, 15, into));
        });
    }

    // ── Look ───────────────────────────────────────────────────────────────

    fn look(&mut self, ui: &mut Ui, look: LookOf) {
        let LookOf { glyph, fg, bg, sprite, clip } = look;
        let assets = self.choices.sprites;
        let frame = clip.as_ref().and_then(|c| assets.clip_frame(c, self.choices.anim_time));
        let image = frame.or_else(|| sprite.as_ref().and_then(|s| assets.resolve(s)));
        if let Some((texture, src)) = image {
            // Both ways it can be drawn, side by side.
            let back = if *bg == Color::Reset { Color::Black } else { *bg };
            ui.space(4.0);
            ui.row(64.0, |ui| {
                ui.gap(10.0);
                ui.image(64.0, 64.0, Icon::Letter(*glyph, *fg), back);
                let ground = self.choices.ground.as_ref().and_then(|s| assets.resolve(s));
                let ground = ground.map(|(texture, src)| Picture { texture, src });
                let square = ui.image(64.0, 64.0, ground.map_or(Icon::None, Icon::Picture), back);
                ui.picture_in(square, &Picture { texture, src });
            });
            ui.space(8.0);
        }
        self.glyph(ui, glyph);
        self.sprite(ui, sprite);
        self.colours(ui, ("colour", Field::Fg, *fg), ("behind", Field::Bg, *bg));
        let clips: Vec<String> = assets.clips.keys().cloned().collect();
        ui.line("clip", |ui| {
            if let Some(new) = self.pick(ui, Field::Clip, clip.as_deref(), &clips, 13, |c| c) {
                *clip = new;
            }
        });
    }

    /// What is drawn over what: the ground of Main and its objects are 10, a
    /// player is 15, and Foreground is 20.
    fn draw_order(&mut self, ui: &mut Ui, o: &mut ObjectRecord) {
        ui.line("draw order", |ui| {
            let range = (-1000.0, 1000.0);
            if let Some(v) = ui.number("order", f64::from(o.order()), range, 1.0, 4) {
                let v = v.round() as i32;
                o.draw_order = (v != layer_order(o.layer)).then_some(v);
            }
            self.here(ui, Field::DrawOrder);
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

    fn sprite(&mut self, ui: &mut Ui, sprite: &mut Option<SpriteRef>) {
        let sets = &self.choices.sprites.tilesets;
        let name = |s: &SpriteRef| format!("{}:{}", s.tileset, s.region);
        let all: Vec<String> = sets
            .iter()
            .flat_map(|(set, loaded)| {
                loaded.data.regions.iter().map(move |r| format!("{set}:{}", r.name))
            })
            .collect();
        let now = sprite.as_ref().map(name);
        ui.line("sprite", |ui| {
            // The picture's name is what tells it apart; the sheet is in the list.
            let region = |s: &'_ str| s.split_once(':').map_or(s, |(_, r)| r).to_string();
            let shown = now.as_deref().map(region);
            let picked = self.pick_as(ui, Field::Sprite, now.as_deref(), shown, &all, 13);
            if let Some(new) = picked {
                *sprite = new.and_then(|s| {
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

    fn ticks(&mut self, ui: &mut Ui, solid: &mut bool, trigger: &mut bool) {
        ui.row(26.0, |ui| {
            ui.checkbox("Solid", solid);
            self.here(ui, Field::Solid);
            let second = ui.letters(15);
            ui.at_x(second);
            ui.checkbox("Trigger", trigger);
            self.here(ui, Field::Trigger);
        });
    }

    fn size(&mut self, ui: &mut Ui, size: &mut (f32, f32)) {
        ui.line("size", |ui| {
            let range = (0.05, 64.0);
            if let Some(v) = ui.number("w", f64::from(size.0), range, 0.05, 4) {
                size.0 = v as f32;
            }
            self.here(ui, Field::ColliderW);
            ui.label(" x ");
            if let Some(v) = ui.number("h", f64::from(size.1), range, 0.05, 4) {
                size.1 = v as f32;
            }
            self.here(ui, Field::ColliderH);
        });
    }

    // ── Turns and stats ────────────────────────────────────────────────────

    fn turns(&mut self, ui: &mut Ui, t: &mut ObjectRecord) {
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
            let who: Vec<Option<u8>> =
                std::iter::once(None).chain((0..MAX_PLAYERS).map(Some)).collect();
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

    fn stats(&mut self, ui: &mut Ui, t: &mut Box<ObjectRecord>) {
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
                on_object(t, |s, _| self.text(ui, field, &shown, room, s));
            });
        }
        if self.memory.adding {
            ui.line("new", |ui| {
                let id = ui.id("text");
                // It is there for as long as it is typed in.
                self.memory.adding = ui.is_open_for(id);
                on_object(t, |s, _| self.text(ui, Field::ActorStatAdd, "", 15, s));
            });
            // Only a name was typed: its value comes next, in the row it has got now
            // (R254).
            let now = t.actor.iter().flat_map(|a| &a.stats);
            let is_new = |(name, value): &(&String, &f64)| {
                **value == 0.0 && !stats.iter().any(|(old, _)| old == *name)
            };
            if let Some((name, _)) = now.into_iter().find(is_new) {
                ui.named(name, |ui| {
                    let id = ui.id("text");
                    ui.give_keyboard(id);
                });
            }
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

    fn exit(&mut self, ui: &mut Ui, t: &mut Box<ObjectRecord>, level: &str, spawn: &str) {
        let now = (!level.is_empty()).then_some(level);
        let levels = self.choices.levels;
        ui.line("level", |ui| {
            if let Some(new) = self.pick(ui, Field::Exit, now, levels, 15, short) {
                t.next_level = new.map(|l| join_exit(&l, spawn));
            }
        });
        self.say_if_gone(ui, self.choices.gone.0);
        if now.is_some() {
            ui.line("arrive at", |ui| {
                on_object(t, |s, _| self.text(ui, Field::ExitSpawn, spawn, 15, s));
            });
        }
    }

    fn say_if_gone(&self, ui: &mut Ui, gone: bool) {
        if gone {
            let color = ui.style.danger;
            ui.label_as("This file is gone.", color);
        }
    }

    fn script(&mut self, ui: &mut Ui, script: &mut Option<String>) {
        let scripts = self.choices.scripts;
        ui.line("file", |ui| {
            if let Some(new) = self.pick(ui, Field::Script, script.as_deref(), scripts, 15, short) {
                *script = new;
            }
        });
        self.say_if_gone(ui, self.choices.gone.1);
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
            // Said, because nothing opens when it is clicked (R261).
            ui.note("none in this project");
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
        if self.memory.wanted.take_if(|wanted| *wanted == field).is_some() {
            ui.open_list("pick");
        }
        let picked = ui.dropdown("pick", shown.as_deref().unwrap_or(""), room, &items, at);
        self.here(ui, field);
        picked.map(|n| names[n].clone())
    }
}

/// What an object and a tile have that can be seen.
struct LookOf<'a> {
    glyph: &'a mut char,
    fg: &'a mut Color,
    bg: &'a mut Color,
    sprite: &'a mut Option<SpriteRef>,
    clip: &'a mut Option<String>,
}

/// Runs `add` on an object as a `Subject`, which is what `set_text` takes.
fn on_object(o: &mut Box<ObjectRecord>, add: impl FnOnce(&mut Subject, &ObjectRecord)) {
    let before = o.clone();
    let mut s = Subject::Object(before.clone());
    add(&mut s, &before);
    if let Subject::Object(new) = s {
        *o = new;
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

/// Puts typed text into `field`. `Err` says why it makes no sense; then nothing
/// is changed.
pub fn set_text(subject: &mut Subject, field: Field, text: &str) -> Result<(), String> {
    let text = text.trim();
    match (subject, field) {
        (Subject::Ground(t), Field::Tag) => t.tag = text.to_string(),
        (Subject::Object(o), Field::Tag) => o.tag = text.to_string(),
        (Subject::Object(_), Field::Name) if text.is_empty() => {
            return Err("an object needs a name".to_string());
        }
        (Subject::Object(o), Field::Name) => o.name = text.to_string(),
        (Subject::Object(t), Field::ExitSpawn) => {
            if let Some(exit) = &mut t.next_level {
                let level = exit.split('#').next().unwrap_or_default().to_string();
                *exit = join_exit(&level, text);
            }
        }
        (Subject::Object(t), Field::ActorStat(n)) => {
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
        (Subject::Object(t), Field::ActorStatAdd) if !text.is_empty() => {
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
        let mut t = ObjectRecord { name: "Rat".into(), ..ObjectRecord::new(1.0, 1.0, 1) };
        let mut a = ActorRecord::default();
        a.stats.insert("hp".into(), 6.0);
        a.stats.insert("atk".into(), 1.5);
        t.actor = Some(a);
        Subject::Object(Box::new(t))
    }
    fn stats(s: &Subject) -> Vec<(String, f64)> {
        let Subject::Object(t) = s else { panic!("an object") };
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
            Subject::Object(t) => t.next_level.clone(),
            _ => None,
        };
        assert_eq!(exit(&s), None, "no exit, nothing to arrive at");
        if let Subject::Object(t) = &mut s {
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
