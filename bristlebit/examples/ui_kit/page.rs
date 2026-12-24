// examples/ui_kit/page.rs — the test page itself. It draws on any surface, so
// `bristlebit/tests/ui_kit.rs` runs it without a window.

use bristlebit::kit::{
    Column, Grid, Hsv, Icon, Item, KitState, Look, Mark, News, Picture, Row, Side, Style, Ui,
    PICTURE_ROW,
};
use bristlebit::renderer::{Color, Font, Texture, UiPainter};
use bristlebit_sim::math::Rect;

const MOVES: [&str; 4] = ["Stand still", "Walk about", "Follow a route", "Follow the player"];
const LAYERS: [&str; 5] = ["player", "enemy", "wall", "item", "shot"];
const COLORS: [(u8, u8, u8); 16] = [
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

/// What the parts on the page show. Pressing them changes it.
pub struct Page {
    pub number: usize,
    solid: bool,
    trigger: bool,
    sprites: bool,
    amount: i64,
    volume: f32,
    name: String,
    find: String,
    moves: usize,
    who: usize,
    tab: usize,
    item: Option<usize>,
    // The second page.
    note: String,
    width: f64,
    glyph: char,
    hits: [bool; 5],
    bumps: [[bool; 5]; 5],
    color: Color,
    hsv: Hsv,
    letter: char,
    file: usize,
    cell: (u32, u32),
    picked: Option<usize>,
    // The third page.
    pub window: bool,
    layers: bool,
    tool: usize,
    left: f32,
    top: f32,
    sheet: Texture,
    pub done: String,
}

fn items(names: &[&str]) -> Vec<Item> {
    names.iter().map(|n| Item::new(*n)).collect()
}

/// A little sheet of 8 by 4 pictures, made up here so that the page needs no
/// files.
fn some_pictures() -> Texture {
    let (w, h) = (64u32, 32u32);
    let pixel = |x: u32, y: u32| {
        let (cx, cy) = ((x % 8) as i32 - 4, (y % 8) as i32 - 4);
        let n = x / 8 + y / 8 * 8;
        let inside = cx * cx + cy * cy < 4 + (n as i32 % 4) * 4;
        let (r, g, b) = COLORS[(n as usize % 15) + 1];
        // A texture keeps red in the lowest byte.
        let color = [(u32::from(b) << 16) | (u32::from(g) << 8) | u32::from(r), 0x1c1714];
        0xff00_0000 | color[usize::from(!inside)]
    };
    let mut texture = Texture::blank(w, h, 0);
    texture.pixels = (0..w * h).map(|n| pixel(n % w, n / w)).collect();
    texture
}

impl Page {
    pub fn new() -> Self {
        let mut bumps = [[false; 5]; 5];
        for (a, b) in [(0, 1), (0, 2), (0, 3), (1, 1), (1, 2), (1, 4), (2, 4)] {
            bumps[a][b] = true;
            bumps[b][a] = true;
        }
        Page {
            number: 0,
            solid: true,
            trigger: false,
            sprites: true,
            amount: 2,
            volume: 60.0,
            name: "Elder".into(),
            find: "give".into(),
            moves: 0,
            who: 0,
            tab: 0,
            item: Some(0),
            note: "What happened?\nThe door did not open.".into(),
            width: 0.75,
            glyph: 's',
            hits: [true, false, true, false, false],
            bumps,
            color: Color::Rgb(0, 135, 81),
            hsv: (129.0, 0.53, 0.66),
            letter: 'T',
            file: 0,
            cell: (2, 1),
            picked: Some(0),
            window: false,
            layers: false,
            tool: 0,
            left: 272.0,
            top: 300.0,
            sheet: some_pictures(),
            done: String::new(),
        }
    }

    pub fn draw(&mut self, painter: &mut UiPainter, font: &mut dyn Font, kit: &mut KitState) {
        let screen = painter.screen();
        let ui = &mut Ui::new(painter, font, Style::default(), kit, "page", screen);
        let back = ui.style.back;
        ui.fill(screen, back);
        let bar = Rect::new(0.0, 0.0, screen.w, 28.0);
        let accent = ui.style.accent;
        ui.top_bar(
            bar,
            "BRISTLEBIT UI KIT",
            "One set of parts, for the editor and for games",
            accent,
        );
        ui.named([self.number as u8], |ui| match self.number {
            0 => self.first(ui),
            1 => self.second(ui, screen),
            _ => self.third(ui, screen),
        });
    }

    /// docs/ui/04-ui-kit.png.
    fn first(&mut self, ui: &mut Ui) {
        let at = Rect::new;
        ui.panel(at(8.0, 36.0, 469.0, 118.0), "Buttons", false, |ui| {
            ui.space(13.0);
            ui.padded(|ui| {
                ui.row(34.0, |ui| {
                    ui.gap(10.0);
                    ui.primary("Save");
                    ui.button("Cancel");
                    ui.danger("Delete");
                });
                ui.row(34.0, |ui| {
                    ui.gap(10.0);
                    ui.primary("Focused");
                    ui.enabled(false, |ui| ui.button("Disabled"));
                });
            });
        });
        ui.panel(at(8.0, 162.0, 469.0, 106.0), "Choices", false, |ui| {
            ui.space(11.0);
            ui.padded(|ui| {
                let second = ui.letters(17);
                ui.row(28.0, |ui| {
                    ui.checkbox("Solid", &mut self.solid);
                    ui.at_x(second);
                    ui.checkbox("Trigger", &mut self.trigger);
                });
                ui.row(28.0, |ui| {
                    if ui.radio("Sprites", self.sprites) {
                        self.sprites = true;
                    }
                    ui.at_x(second);
                    if ui.radio("ASCII", !self.sprites) {
                        self.sprites = false;
                    }
                });
            });
        });
        ui.panel(at(8.0, 276.0, 469.0, 148.0), "Numbers", false, |ui| {
            ui.space(13.0);
            ui.padded(|ui| {
                ui.stepper("Amount", &mut self.amount, 0, 99);
                ui.space(6.0);
                ui.name_letters(Some(8));
                ui.line("Volume", |ui| {
                    ui.slider("volume", &mut self.volume, 100.0);
                    let one = ui.letters(1);
                    ui.space(one);
                    ui.label(&format!("{:.0}", self.volume));
                });
                ui.space(6.0);
                ui.line("Import", |ui| {
                    ui.progress(0.4);
                    let one = ui.letters(1);
                    ui.space(one);
                    ui.label("40%");
                });
            });
        });
        ui.panel(at(485.0, 36.0, 470.0, 118.0), "Text", false, |ui| {
            ui.space(11.0);
            ui.indent(8.0, |ui| {
                if let Some(new) = ui.text_box("name", &self.name, 224.0) {
                    self.name = new;
                }
                ui.space(2.0);
                ui.search_box("Find", &mut self.find, 224.0);
            });
        });
        ui.panel(at(485.0, 162.0, 470.0, 192.0), "Dropdown", false, |ui| {
            ui.space(11.0);
            ui.indent(8.0, |ui| {
                if let Some(n) = ui.dropdown_box("moves", 234.0, &items(&MOVES), self.moves) {
                    self.moves = n;
                }
            });
        });
        ui.panel(at(485.0, 362.0, 470.0, 154.0), "Tree", false, |ui| {
            ui.space(10.0);
            for (branch, names) in
                [("People", ["Elder", "Shopkeeper"]), ("Things", ["Sign", "Door"])]
            {
                if ui.branch(branch, names.len(), branch == "People") {
                    for (n, text) in names.iter().enumerate() {
                        let n = n + if branch == "People" { 0 } else { 2 };
                        let icon = Icon::Letter('&', ui.style.text);
                        let row = Row { icon, text, indent: 20.0, ..Row::default() };
                        if ui.pick_row(text, row, self.who == n, 26.0).clicked {
                            self.who = n;
                        }
                    }
                }
            }
        });
        ui.panel(at(963.0, 36.0, 469.0, 190.0), "Tabs and table", false, |ui| {
            ui.space(10.0);
            ui.tabs(&mut self.tab, &["Items", "Enemies", "Skills"]);
            ui.space(2.0);
            let columns = [
                Column { name: "Name", letters: 13, right: false },
                Column { name: "Gold", letters: 4, right: true },
                Column { name: "Effect", letters: 20, right: false },
            ];
            let cells = [
                ["Potion", "10", "Heals the user"],
                ["Blue potion", "25", "Restores magic"],
                ["Key", "0", "Opens a chest"],
            ];
            ui.table("items", 110.0, &columns, cells.len(), &mut self.item, |row, column| {
                cells[row][column].to_string()
            });
        });
        ui.panel(at(963.0, 234.0, 469.0, 116.0), "Messages", false, |ui| {
            ui.space(10.0);
            ui.padded(|ui| {
                ui.message(News::Good, "Saved Town", None);
                ui.message(News::Bad, "Elder: page 2 has no commands", None);
            });
        });
        ui.panel(at(963.0, 358.0, 469.0, 116.0), "Dialog", false, |ui| {
            ui.space(13.0);
            ui.padded(|ui| {
                ui.label("Save changes to Town first?");
                ui.space(6.0);
                ui.row(28.0, |ui| {
                    ui.gap(10.0);
                    ui.primary("Save");
                    ui.button("Do not save");
                    ui.button("Cancel");
                });
            });
        });
        ui.panel(at(8.0, 524.0, 936.0, 368.0), "What you would write", false, |ui| {
            ui.space(10.0);
            ui.padded(code);
        });
        ui.panel(at(952.0, 524.0, 480.0, 368.0), "What you would get", false, |ui| {
            ui.space(10.0);
            ui.name_letters(Some(7));
            if ui.branch("Body", 3, true) {
                ui.indent(30.0, |ui| {
                    ui.checkbox("Solid", &mut self.solid);
                    ui.line("moves", |ui| {
                        let now = Some(self.moves);
                        let shown = MOVES[self.moves];
                        if let Some(n) = ui.dropdown("pick", shown, 15, &items(&MOVES), now) {
                            self.moves = n;
                        }
                    });
                    ui.space(6.0);
                    ui.primary("Open events");
                });
            }
        });
    }

    /// Typing, colours, and pictures.
    fn second(&mut self, ui: &mut Ui, screen: Rect) {
        let at = Rect::new;
        ui.panel(at(8.0, 36.0, 344.0, 520.0), "Inspector", true, |ui| {
            ui.headline("SPIDER", "(21,8)");
            ui.space(6.0);
            let s = ui.style;
            ui.section("Look", "", true, |ui| {
                ui.line("glyph", |ui| {
                    if let Some(new) = ui.letter_field("glyph", self.glyph) {
                        self.glyph = new;
                    }
                });
                ui.line("colour", |ui| {
                    ui.swatch("front", self.color);
                    let two = ui.letters(2);
                    ui.space(two);
                    ui.note("behind ");
                    ui.swatch("behind", Color::Reset);
                });
            });
            ui.section("Body", "", true, |ui| {
                ui.row(26.0, |ui| {
                    ui.checkbox("Solid", &mut self.solid);
                    let half = ui.letters(15);
                    ui.at_x(half);
                    ui.checkbox("Trigger", &mut self.trigger);
                });
                ui.line("size", |ui| {
                    if let Some(v) = ui.number("w", self.width, (0.05, 16.0), 0.05, 4) {
                        self.width = v;
                    }
                    ui.label(" x ");
                    ui.number("h", 0.75, (0.05, 16.0), 0.05, 4);
                });
                ui.line("hits", |ui| {
                    let on = |n: usize| self.hits[n];
                    let shown: Vec<&str> = LAYERS
                        .iter()
                        .enumerate()
                        .filter(|(n, _)| on(*n))
                        .map(|(_, l)| *l)
                        .collect();
                    let list: Vec<Item> = LAYERS
                        .iter()
                        .enumerate()
                        .map(|(n, l)| Item::new(*l).mark(Mark::Tick(on(n))))
                        .collect();
                    if let Some(n) = ui.several("layers", &shown.join(", "), 15, &list) {
                        self.hits[n] ^= true;
                    }
                });
            });
            ui.section("Stats", "", true, |ui| {
                ui.line("attack", |ui| {
                    ui.text_field("value", "5", 4);
                });
                ui.row(26.0, |ui| {
                    ui.link("+ Add stat");
                    ui.space(10.0);
                    ui.label_as("changed from 3", s.accent);
                });
            });
            ui.section("Tag", "enemy", false, |ui| {
                ui.line("tag", |ui| ui.text_field("tag", "enemy", 14));
            });
            ui.section("Script", "monster", false, |ui| ui.note("scripts/monster.rhai"));
        });
        ui.panel(at(8.0, 564.0, 344.0, screen.h - 572.0), "Longer text", false, |ui| {
            ui.space(10.0);
            ui.padded(|ui| {
                if let Some(new) = ui.text_area("note", &self.note, 112.0) {
                    self.note = new;
                }
                ui.space(8.0);
                let dim = ui.style.dim;
                ui.paragraph(
                    "Ctrl+Enter ends it. Text that is too long goes on in the next line.",
                    dim,
                );
            });
        });
        ui.panel(at(360.0, 36.0, 720.0, 330.0), "Character", false, |ui| {
            ui.space(8.0);
            ui.padded(|ui| {
                let all: Vec<char> =
                    ('!'..='~').chain("░▒▓█▀▄│─┌┐└┘╔╗╚╝═║○●■▲►▼◄".chars()).collect();
                if let Some(ch) = ui.letters_to_pick("letters", &all, self.letter) {
                    self.letter = ch;
                }
            });
        });
        ui.panel(at(360.0, 374.0, 720.0, screen.h - 382.0), "Colour", false, |ui| {
            ui.space(4.0);
            ui.padded(|ui| {
                ui.heading("In front");
                let all = COLORS.map(|(r, g, b)| Color::Rgb(r, g, b));
                if let Some(c) = ui.swatches("front", &all, self.color) {
                    self.color = c;
                }
                ui.space(8.0);
                ui.heading("Your own colour");
                if ui.colour_picker("own", &mut self.hsv) {
                    self.color = Color::from_hsv(self.hsv.0, self.hsv.1, self.hsv.2);
                }
                ui.space(12.0);
                ui.line("code", |ui| {
                    ui.text_field("code", &format!("#{:06X}", self.color.to_rgb(0)), 7);
                });
                ui.space(12.0);
                ui.heading("What bumps into what");
                let bumps = self.bumps;
                if let Some((a, b)) = ui.check_grid(&LAYERS, &LAYERS, |a, b| bumps[a][b]) {
                    self.bumps[a][b] ^= true;
                    self.bumps[b][a] = self.bumps[a][b];
                }
            });
        });
        let sheet = &self.sheet;
        let picture = |n: usize| Picture {
            texture: sheet,
            src: Rect::new((n % 8 * 8) as f32, (n / 8 % 4 * 8) as f32, 8.0, 8.0),
        };
        let right = screen.w - 1096.0;
        ui.panel(at(1088.0, 36.0, right, 330.0), "A list of ten thousand", false, |ui| {
            let names: Vec<String> = (0..10_000).map(|n| format!("Picture {}", n + 1)).collect();
            ui.list("many", 302.0, PICTURE_ROW, names.len(), &mut self.picked, |n| Row {
                icon: Icon::Picture(picture(n)),
                text: &names[n],
                detail: "8 x 8",
                indent: 0.0,
                ..Row::default()
            });
        });
        ui.panel(at(1088.0, 374.0, right, 200.0), "Files", false, |ui| {
            ui.space(10.0);
            ui.row(130.0, |ui| {
                ui.space(10.0);
                if ui.card(Icon::Picture(picture(3)), "town", "tileset", self.file == 0).clicked {
                    self.file = 0;
                }
                let violet = Color::Rgb(217, 130, 217);
                if ui.card(Icon::Letter('f', violet), "monster", "script", self.file == 1).clicked {
                    self.file = 1;
                }
            });
        });
        ui.panel(at(1088.0, 582.0, right, screen.h - 590.0), "A sheet of pictures", false, |ui| {
            ui.space(10.0);
            ui.padded(|ui| {
                let area = ui.rest();
                let grid = Grid { across: 8, down: 4, cell: (8.0, 8.0), margin: 0.0, spacing: 0.0 };
                let side = (area.w / 8.0).min(area.h / 4.0).floor();
                let area = Rect::new(area.x, area.y, side * 8.0, side * 4.0);
                let (x, y) = self.cell;
                let accent = ui.style.accent;
                let marks = [(x, y, 1, 1, accent), (5, 0, 2, 2, ui.style.good)];
                let (over, r) = ui.sheet("sheet", area, sheet, &grid, &marks);
                if let (true, Some(cell)) = (r.held, over) {
                    self.cell = cell;
                }
            });
        });
    }

    /// Menus, windows, and moving things about.
    fn third(&mut self, ui: &mut Ui, screen: Rect) {
        let at = Rect::new;
        let bar = at(0.0, 28.0, screen.w, 32.0);
        let s = ui.style;
        ui.fill(bar, s.panel);
        ui.inside(bar, |ui| {
            let file = vec![
                Item::new("New Level..."),
                Item::new("Open Level...").key("Ctrl+O"),
                Item::new("Save").key("Ctrl+S"),
                Item::new("Save As...").key("Ctrl+Shift+S").then_line(),
                Item::new("Paste").key("V").off_if(true),
                Item::new("Open a window"),
            ];
            let view = vec![
                Item::new("Hierarchy").key("H").mark(Mark::Tick(true)),
                Item::new("Console").key("F1").mark(Mark::Tick(false)).then_line(),
                Item::new("Sprites").mark(Mark::Choice(self.sprites)),
                Item::new("ASCII").mark(Mark::Choice(!self.sprites)),
            ];
            let names = ["File", "View"];
            if let Some((menu, item)) = ui.menu_bar(32.0, &[("File", file.clone()), ("View", view)])
            {
                self.done = format!("{} > {}", names[menu], item + 1);
                self.window |= (menu, item) == (0, 5);
                if menu == 1 && item > 1 {
                    self.sprites = item == 2;
                }
            }
        });
        ui.inside(at(screen.w - 420.0, 28.0, 420.0, 32.0), |ui| {
            ui.row(32.0, |ui| {
                for (n, name) in ["Map", "Graph", "Script"].iter().enumerate() {
                    if ui.page_tab(name, self.tool == n, 32.0) {
                        self.tool = n;
                    }
                }
            });
        });
        let body = at(8.0, 68.0, screen.w - 16.0, screen.h - 106.0);
        let edge = at(8.0, 68.0, 34.0, 112.0);
        if ui.edge_tab(edge, "Hierarchy") {
            self.done = "Hierarchy".into();
        }
        let rest = at(50.0, body.y, body.w - 42.0, body.h);
        let (left, right) = ui.split("sides", rest, Side::Beside, &mut self.left);
        ui.panel(left, "Drag the gap beside me", false, |ui| {
            ui.space(8.0);
            ui.padded(|ui| {
                ui.row(26.0, |ui| {
                    ui.gap(8.0);
                    for (n, name) in ["List", "Pictures"].iter().enumerate() {
                        if ui.pill(name, self.file == n) {
                            self.file = n;
                        }
                    }
                });
                ui.search("Find", &mut self.find, 14);
                ui.space(8.0);
                ui.wide_button("New project", Look::Primary);
                ui.wide_button("Open a folder", Look::Quiet);
                ui.rule();
            });
            let area = ui.rest();
            ui.scrolled("lines", area, |ui| {
                ui.padded(|ui| {
                    for n in 1..40 {
                        ui.label(&format!("Line {n} of 39"));
                    }
                });
            });
        });
        let (top, bottom) = ui.split("heights", right, Side::Below, &mut self.top);
        ui.panel(top, "Right-click in here for a menu", true, |ui| {
            ui.space(10.0);
            ui.padded(|ui| {
                ui.row(28.0, |ui| {
                    ui.gap(10.0);
                    self.window |= ui.button("Open a window");
                    self.layers |= ui.button("Layers");
                    let r = ui.button_as("Trigger", Look::Quiet);
                    ui.help(r, "Things can walk through it, and it starts an event.");
                });
                ui.space(10.0);
                ui.row(26.0, |ui| {
                    ui.note("Size ");
                    if ui.small("-") {
                        self.amount = (self.amount - 1).max(1);
                    }
                    ui.label(&format!(" {} ", self.amount));
                    if ui.small("+") {
                        self.amount += 1;
                    }
                });
                ui.note(&format!("Last chosen: {}", self.done));
                let news = ui.message(News::Look, "Unsaved work was found.", Some("Look at it"));
                self.window |= news;
            });
            let area = ui.area();
            let id = ui.id("right-click");
            if ui.touch(id, area, false).right_clicked {
                ui.open_menu("menu");
            }
            let menu = ["Add Object...", "Paste", "Play From Here"];
            if let Some(n) = ui.context_menu("menu", "Right-click: empty map", &items(&menu)) {
                self.done = menu[n].into();
            }
        });
        let half = (bottom.w - 8.0) / 2.0;
        ui.drop_place(at(bottom.x, bottom.y, half, bottom.h), &["Drop here:", "left side"], false);
        let second = at(bottom.x + half + 8.0, bottom.y, half, bottom.h);
        ui.drop_place(second, &["Drop here: right side,", "under the Inspector"], true);
        ui.hints(
            at(0.0, screen.h - 30.0, screen.w, 30.0),
            "Moving Watch",
            &[("Drop", "put it there"), ("Esc", "put it back"), ("F1 F2 F3", "the other pages")],
        );
        if self.layers {
            let area = at(top.x + 200.0, top.y + 70.0, 276.0, 112.0);
            let open = ui.sheet_under(area, |ui| {
                ui.space(3.0);
                for name in ["Background", "Main", "Foreground"] {
                    ui.named(name, |ui| {
                        ui.row(26.0, |ui| {
                            ui.space(10.0);
                            ui.label(name);
                            let x = ui.letters(15);
                            ui.at_x(x);
                            ui.checkbox("show", &mut self.solid);
                        });
                    });
                }
            });
            self.layers = open;
        }
        if self.window {
            let area = ui.middle(470.0, 202.0);
            let mut answer = None;
            let closed = ui.window("Save before closing?", area, |ui| {
                ui.label("These have changes:");
                ui.indent(20.0, |ui| {
                    ui.checkbox("Town", &mut self.solid);
                    ui.checkbox("monster script", &mut self.trigger);
                });
                ui.space(14.0);
                ui.row(28.0, |ui| {
                    ui.gap(8.0);
                    for (name, look) in [
                        ("Save", Look::Primary),
                        ("Do not save", Look::Quiet),
                        ("Cancel", Look::Quiet),
                    ] {
                        if ui.button_as(name, look).clicked {
                            answer = Some(name);
                        }
                    }
                });
            });
            if let Some(answer) = answer {
                self.done = answer.into();
            }
            self.window = !closed && answer.is_none();
        }
    }
}

/// The lines of the picture, in the script editor's colours.
fn code(ui: &mut Ui) {
    let (plain, dim) = (ui.style.text, ui.style.dim);
    let text = Color::Rgb(241, 225, 107);
    ui.mixed(&[("ui.section(", plain), ("\"Body\"", text), (", |ui| {", plain)]);
    ui.mixed(&[("    ui.checkbox(", plain), ("\"Solid\"", text), (", &mut tile.solid);", plain)]);
    ui.mixed(&[("    ui.dropdown(", plain), ("\"Moves\"", text), (", &mut tile.moves);", plain)]);
    ui.mixed(&[
        ("    ", plain),
        ("if", dim),
        (" ui.button(", plain),
        ("\"Open events\"", text),
        (") { open_events(tile); }", plain),
    ]);
    ui.label("});");
}
