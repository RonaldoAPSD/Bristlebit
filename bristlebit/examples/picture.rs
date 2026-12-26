// examples/picture.rs — a screenshot of a level, at any size, without a window.
//
//     cargo run --example picture -- demos/rpg/town.level town.png 1366x768
//     cargo run --example picture -- demos/rpg/title.level t.png 1920x1080 30 Enter 60 W 10
//
// After the size comes what happens before the picture is taken: a number is that many
// ticks, and anything else is a key that is pressed. A key with a `+` is held down, and
// one with a `-` is let go. `time` as the last word also says how long a frame takes to
// draw, the graphics card included.

use bristlebit::audio::AudioEngine;
use bristlebit::prelude::*;
use bristlebit::sim::{run_frame, Devices, StepClock};

fn key(name: &str) -> Key {
    let all = [
        ("Enter", Key::Enter),
        ("Escape", Key::Escape),
        ("Space", Key::Space),
        ("Up", Key::Up),
        ("Down", Key::Down),
        ("Left", Key::Left),
        ("Right", Key::Right),
        ("F3", Key::F3),
        ("W", Key::W),
        ("A", Key::A),
        ("S", Key::S),
        ("D", Key::D),
        ("E", Key::E),
        ("I", Key::I),
        ("X", Key::X),
        ("Z", Key::Z),
        ("N", Key::N),
    ];
    let found = all.iter().find(|(n, _)| n.eq_ignore_ascii_case(name));
    found.unwrap_or_else(|| panic!("no key called {name}")).1
}

fn main() -> Result<(), String> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [level, out, size, script @ ..] = &args[..] else {
        return Err("picture <level> <out.png> <1366x768> [ticks | key]...".into());
    };
    let (w, h) = size.split_once('x').ok_or("the size is like 1366x768")?;
    let (w, h): (u32, u32) = (w.parse().map_err(|_| "size")?, h.parse().map_err(|_| "size")?);
    let level = LevelData::load(level).map_err(|e| e.to_string())?;
    let folder = ProjectData::folder_of(&level.path);
    let settings = ProjectData::load(&folder).map(|p| p.play_settings()).unwrap_or_default();

    let mut session = PlaySession::new(level, settings, Launch::ExportedGame);
    let mut renderer = Renderer::for_picture(w, h)?;
    renderer.set_view(session.view());
    let (mut input, mut audio) = (InputManager::new(), AudioEngine::silent());
    let (mut mouse, mut gamepad) = (MouseState::new(), GamepadState::unplugged());
    let mut clock = StepClock::new();
    let mut frames = |n: u32, session: &mut PlaySession, input: &mut InputManager| {
        for _ in 0..n {
            let mut devices =
                Devices { input, mouse: &mut mouse, gamepad: &mut gamepad, audio: &mut audio };
            run_frame(session, &mut devices, &mut clock, 1.0 / 60.0, (80, 24));
            session.take_transition();
        }
    };
    session.on_start(&mut EventBus::new(), 80, 24);
    frames(2, &mut session, &mut input);
    for word in script.iter().filter(|word| *word != "time") {
        if let Ok(ticks) = word.parse() {
            frames(ticks, &mut session, &mut input);
        } else if let Some(name) = word.strip_prefix('+') {
            input.handle_pressed(key(name));
        } else if let Some(name) = word.strip_prefix('-') {
            input.handle_released(key(name));
        } else {
            input.handle_pressed(key(word));
            frames(2, &mut session, &mut input);
            input.handle_released(key(word));
            frames(2, &mut session, &mut input);
        }
    }

    let mut assets = AssetManager::new();
    let mut draw = |renderer: &mut Renderer| {
        renderer.clear();
        session.render(RenderContext {
            renderer: &mut *renderer,
            assets: &mut assets,
            mouse: &MouseState::new(),
            delta_time: 0.0,
            elapsed: 0.0,
        });
        renderer.present().map_err(|e| e.to_string())
    };
    draw(&mut renderer)?;
    if script.last().is_some_and(|word| word == "time") {
        const FRAMES: usize = 300;
        let mut times = Vec::new();
        for _ in 0..FRAMES {
            let start = std::time::Instant::now();
            draw(&mut renderer)?;
            renderer.finish();
            times.push(start.elapsed().as_secs_f64() * 1000.0);
        }
        times.sort_by(f64::total_cmp);
        println!("{size}: {:.2} ms, slowest of 100: {:.2}", times[FRAMES / 2], times[297]);
    }
    let picture = renderer.take_picture().ok_or("no picture")?;
    let bytes: Vec<u8> = picture.pixels.iter().flat_map(|p| p.to_le_bytes()).collect();
    image::save_buffer(out, &bytes, w, h, image::ColorType::Rgba8).map_err(|e| e.to_string())
}
