// examples/ui_kit/main.rs — a page with every part of the UI kit.
//
//     cargo run --example ui_kit
//
// The first page is docs/ui/04-ui-kit.png, part for part. F2 and F3 show the
// parts that picture has no room for. All of them work, by mouse and by
// keyboard: press Tab.

mod page;

use bristlebit::engine::{Engine, GameState, RenderContext, UpdateContext};
use bristlebit::input::Key;
use bristlebit::kit::KitState;
use bristlebit::renderer::font::bundled_ui_font;
use bristlebit::renderer::{Font, UiPainter, UiSpace};
use page::Page;

struct Shown {
    kit: KitState,
    font: Box<dyn Font>,
    page: Page,
    space: UiSpace,
}

impl GameState for Shown {
    fn update(&mut self, ctx: UpdateContext) {
        for (key, n) in [(Key::F1, 0), (Key::F2, 1), (Key::F3, 2)] {
            if ctx.input.just_pressed(key) {
                self.page.number = n;
                self.kit.blur();
            }
        }
        // Someone who has pressed nothing yet has no part with the keyboard.
        if !self.kit.has_focus() && ctx.input.just_pressed(Key::Tab) {
            self.kit.focus_first();
            return;
        }
        let typing = self.kit.takes_text();
        self.kit.waiting.gather(ctx.input, ctx.mouse, self.space, typing, ctx.delta_time);
        self.kit.waiting.gather_gamepad(ctx.gamepad);
    }

    fn render(&mut self, ctx: RenderContext) {
        let display = ctx.renderer.display_scale();
        self.space = UiSpace::from_surface(ctx.renderer, display.os_scale_factor.max(1.0));
        let mut painter = UiPainter::new(ctx.renderer, self.space);
        self.kit.begin(true);
        self.page.draw(&mut painter, self.font.as_mut(), &mut self.kit);
        self.kit.finish(&mut painter, self.font.as_mut());
    }

    fn is_still(&self) -> bool {
        self.kit.wakes_in().is_none()
    }
}

fn main() -> std::io::Result<()> {
    let mut engine = Engine::new(180, 57, "Bristlebit UI kit")?;
    let font = bundled_ui_font().map_err(std::io::Error::other)?;
    engine.push_state(Box::new(Shown {
        kit: KitState::default(),
        font: Box::new(font),
        page: Page::new(),
        space: UiSpace::identity((0.0, 0.0)),
    }));
    engine.run()?;
    Ok(())
}
