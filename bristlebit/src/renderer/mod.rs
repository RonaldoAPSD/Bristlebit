// renderer/mod.rs — The Wgpu-backed renderer.

pub mod assets;
pub mod backend;
mod behind;
pub mod color;
mod draw_surface;
pub mod font;
pub mod texture;

// geometry.rs (7D-3, docs/bristlebit-master-plan.md §5.4): the coordinate-space
// free functions (`ScreenMapping`, `compute_layout`, etc.)
// that used to live at the bottom of this file — see that file's own
// header comment for why they moved. `ScreenMapping` is re-exported below
// (`mouse.rs` and the editor's test harness construct one directly); the
// rest stay crate-internal, reached through the plain `use` just below.
mod geometry;
pub use geometry::ScreenMapping;
use geometry::{
    compute_layout, compute_view_layout, detail_for, pixel_size_to_cells, screen_cell_to_pixel,
    snap_rect_to_scale, uv_rect_for,
};

// ui_space.rs/ui_painter.rs (7D-3, docs/bristlebit-master-plan.md §5.4): the
// points<->logical<->physical coordinate-space conversion and the
// theme-agnostic drawing choke point built on top of `DrawSurface` — see
// each file's own header comment. Public: the editor (a different crate)
// builds a `UiSpace` every frame and draws every chrome pixel through a
// `UiPainter`, and Phase 9-3's planned script-facing pixel HUD is meant to
// reuse both unchanged.
pub mod ui_painter;
pub mod ui_space;

// draw_log.rs (7D-3, docs/bristlebit-master-plan.md §5.4): `NullRenderer`'s
// opt-in draw-op recording — see that file's own header comment for why a
// headless test needs it to verify physical-pixel snapping without a GPU.
pub mod draw_log;

mod output;
mod overlay; // Step 9.6-3: fill_world_cell
#[path = "text.rs"]
mod text;
mod view;

use output::{Gpu, Output};
use std::io;
use std::sync::Arc;
use winit::window::Window;

pub use assets::AssetManager;
pub use backend::WgpuBackend;
pub use behind::{background, Behind, Under};
pub use color::{Color, DEFAULT_BG, DEFAULT_FG};
pub use draw_surface::{DisplayScale, DrawSurface, NullRenderer, TextRun};
pub use font::{
    glyph_atlas_side_for, ui_font_from_env, BitmapFont, Font, GlyphInfo, TtfFont, UiFontKind,
};
pub use texture::{Texture, TextureId};
pub use ui_painter::UiPainter;
pub use ui_space::UiSpace;
pub use view::{Scaling, View};

// `pub` since Phase 7 Part 1e (docs/bristlebit-phase7-plan.md, E2) — the
// editor previously re-derived this exact pixel size as duplicated local
// magic-number literals (`8.0`/`16.0`) in three different files instead of
// importing it from here. This is the one allowed additive change to this
// crate for that step.
pub const CELL_W: usize = 8;
pub const CELL_H: usize = 16;

/// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): the fallback initial guess
/// for `WindowInit`'s requested window size (`engine.rs`), used only before
/// a window — and therefore a real DPI reading — exists. Every other use of
/// "how many physical pixels per cell" goes through `Renderer::scale`
/// (DPI-derived, integer, re-read on `new`/resize/`ScaleFactorChanged`) —
/// see that field's own doc comment for why a fixed constant was the R21
/// bug, not the fix.
pub(crate) const INITIAL_SCALE_GUESS: f32 = 2.0;

/// 7B-2 follow-up (found live testing this phase, docs/bristlebit-master-plan.md
/// §5.2): the floor `Renderer::scale` is clamped to. On a standard
/// 100%-scale display, `window.scale_factor()` is `1.0`, which used to mean
/// cells rendered at their literal native `CELL_W`×`CELL_H` (8×16) physical
/// pixels — correct per R21's "land on a whole physical pixel" fix, but
/// tiny and hard to read on any modern display, since the pre-7B-2 code
/// had *always* rendered at a fixed 2x (`16×32`) regardless of real DPI.
/// Flooring at `2.0` restores that comfortable default for the common
/// (non-HiDPI) case while still scaling *up* correctly above it on a
/// genuinely HiDPI display (150%/200%+ rounds to 2 or higher already, so
/// this floor only changes anything at 100%/125%, which both used to round
/// to 1). A real user-facing UI scale *setting* — choosing a value other
/// than "whatever this floor computes" — is 7D-3 (Phase 7D), not this.
pub(crate) const MIN_UI_SCALE: f32 = 2.0;

pub struct Renderer {
    pub width: usize,
    pub height: usize,
    pub pixel_width: usize,
    pub pixel_height: usize,

    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): our own integer
    /// render scale — physical pixels per un-scaled `CELL_W`/`CELL_H`
    /// pixel. DPI-derived (`window.scale_factor().round().max(MIN_UI_SCALE)`),
    /// not a fixed constant, so cells always land on a whole physical pixel
    /// regardless of the display's actual scale factor; re-read on
    /// `new`/resize/`ScaleFactorChanged` via `recompute_layout`. See
    /// `MIN_UI_SCALE`'s own doc comment for why the floor isn't `1.0`.
    scale: f32,
    /// The window's raw, un-rounded `scale_factor()` (7D-3,
    /// docs/bristlebit-master-plan.md §5.4) — `scale` above is `this.round()`
    /// floored at `MIN_UI_SCALE`, deliberately lossy so the render/cell
    /// grid always lands on a whole physical pixel; `os_scale_factor` keeps
    /// the real value around too, since `UiScaleChoice::Auto` (the
    /// editor's UI-scale preference, `bristlebit-editor/src/editor/prefs.rs`)
    /// needs the display's actual DPI reading, not `scale`'s already-
    /// rounded-and-floored one, to derive a sensible default. Read via
    /// `display_scale()` (`DrawSurface`); kept in sync with `scale` by
    /// `recompute_layout`.
    os_scale_factor: f32,
    /// The current physical<->cell-space mapping — see `ScreenMapping`'s
    /// own doc comment. Kept in sync with `width`/`height`/`scale` by
    /// `recompute_layout`; never computed anywhere else.
    mapping: ScreenMapping,
    /// The size in pixels of the game being played, which then fills the
    /// window however big that is (`compute_view_layout`, step 1-8). `None`
    /// for the editor and the start screen, which show more in a bigger one.
    /// While it is set, `width` and `height` are the whole text cells in it,
    /// and `pixel_width` and `pixel_height` are exactly this.
    view: Option<View>,
    /// How many times bigger the world is drawn before it is shrunk to `scale`
    /// (view.rs). `None` if it is drawn as it is.
    detail: Option<u32>,

    /// The window, or a picture without one.
    output: Output,
    gpu: Gpu,

    backend: WgpuBackend,

    /// A 1×1 opaque white texture, built once here rather than fetched
    /// through `AssetManager` (Phase 7 Part 1a, docs/bristlebit-phase7-plan.md)
    /// — `fill_rect_px` needs one unconditionally and `Renderer` has no
    /// `AssetManager` reference to ask (that lives on `Engine`/`RenderContext`
    /// separately), so owning a tiny built-in copy here avoids threading one
    /// through every pixel-primitive call site. `Texture` is cheap to clone
    /// (a 1-element `Vec<u32>`), so callers get an owned copy without a
    /// second `NEXT_ID` allocation.
    white_texture: Texture,

    /// This process's active UI font, the pixel size `draw_str` renders it
    /// at, and which of the two it is — see `ui_font_from_env`'s own doc
    /// comment (7B-5, docs/bristlebit-master-plan.md §5.2). `Box<dyn Font>`
    /// rather than a concrete type for the same reason `EditorState::font`
    /// already is (mod.rs, Phase 7 Part 2c): a caller never branches on
    /// which implementation it got — except `draw_str` itself, which reads
    /// `ui_font_kind` (not by downcasting `ui_font`) to pick its draw path;
    /// see that method's own doc comment for why.
    ui_font: Box<dyn Font>,
    ui_font_px: f32,
    ui_font_kind: UiFontKind,

    /// Chrome textures (theme atlases) loaded via `theme::Theme::load`
    /// (7D-1, master plan §5.4) — deliberately separate from the game's own
    /// `AssetManager` (which lives on `Engine`/`RenderContext`, cleared on
    /// every project switch): a theme's chrome atlas is an editor-wide
    /// resource, not a per-project asset, and must survive exactly the
    /// clears that evict the game's own textures.
    pub ui_assets: AssetManager,
}

impl Renderer {
    /// 7B-1 (docs/bristlebit-master-plan.md §5.2): takes an already-created
    /// `Window` instead of a `title`/`&EventLoop` pair and building one
    /// itself — winit 0.30's `ApplicationHandler` split removed
    /// `WindowBuilder`/direct-from-`EventLoop` window creation entirely; a
    /// window can only be created via `ActiveEventLoop::create_window`
    /// inside a `resumed()` callback. `Engine::new` (`engine.rs`) does that
    /// creation (title, size, `INITIAL_SCALE_GUESS` all applied there now)
    /// and hands the result in here, so this constructor's own job —
    /// everything from wgpu initialization down — is unchanged.
    ///
    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): no longer takes
    /// `width`/`height` — the grid size a caller *requested* (what
    /// `WindowInit` sized the window to ask for) isn't necessarily what
    /// the window manager or the display's real DPI actually produced.
    /// Cell width/height/`scale`/`ScreenMapping` are derived from the
    /// window's own real `inner_size()`/`scale_factor()` instead, via
    /// `recompute_layout` — the same source of truth `try_handle_resize`
    /// already used for every resize after the first; this just applies
    /// it at construction too instead of trusting a caller's guess.
    /// `Engine::new` reads `renderer.width`/`height` back afterward for
    /// its own copies rather than the `width`/`height` it originally
    /// passed to `WindowInit`.
    pub fn new(window: Arc<Window>) -> io::Result<Self> {
        let (gpu, output) = Output::window(window)?;
        Ok(Self::on(gpu, output))
    }

    /// Draws into a picture of this many pixels and needs no window. For tests and
    /// screenshots; `take_picture` gives it out.
    pub fn for_picture(width: u32, height: u32) -> Result<Self, String> {
        let (gpu, output) = Output::picture(width, height)?;
        Ok(Self::on(gpu, output))
    }

    fn on(gpu: Gpu, output: Output) -> Self {
        // 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): scale/width/height/
        // mapping are all derived from the real window here, not trusted
        // from a caller — see this function's own doc comment. Floors at
        // `MIN_UI_SCALE`, not `1.0` — see that constant's own doc comment.
        let size = output.size();
        let os_scale_factor = output.os_scale_factor();
        let scale = os_scale_factor.round().max(MIN_UI_SCALE);
        let ((pixel_width, pixel_height), (width, height), mapping) =
            compute_layout(size.0, size.1, scale);

        let backend =
            WgpuBackend::new(pixel_width, pixel_height, &gpu.device, &gpu.queue, gpu.format);
        let (ui_font, ui_font_px, ui_font_kind) = ui_font_from_env();

        Renderer {
            width,
            height,
            pixel_width,
            pixel_height,
            scale,
            os_scale_factor,
            mapping,
            view: None,
            detail: None,
            output,
            gpu,
            backend,
            white_texture: Texture::solid(0xFFFFFFFF),
            ui_font,
            ui_font_px,
            ui_font_kind,
            ui_assets: AssetManager::new(),
        }
    }

    pub fn backend_name(&self) -> &str {
        self.backend.name()
    }

    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): replaces the old
    /// single-axis, DPI-blind `scale_factor()` (width-only ratio between
    /// physical size and `pixel_width`) — see `ScreenMapping`'s own doc
    /// comment for what this carries instead and why.
    pub fn screen_mapping(&self) -> ScreenMapping {
        self.mapping
    }

    /// `DrawSurface::display_scale` — see that trait method's own doc
    /// comment (7D-3, docs/bristlebit-master-plan.md §5.4).
    pub fn display_scale(&self) -> DisplayScale {
        // `self.scale` is already a whole number, except for a game in a window
        // smaller than its view, which draws nothing that asks for this.
        DisplayScale {
            render_scale: (self.scale as u32).max(1),
            os_scale_factor: self.os_scale_factor,
        }
    }

    pub fn draw_char(&mut self, x: usize, y: usize, ch: char, fg: Color, bg: Color) {
        self.backend.draw_char(x, y, ch, fg, bg);
    }

    pub fn draw_char_scaled_pixels(
        &mut self,
        px: i32,
        py: i32,
        ch: char,
        fg: Color,
        bg: Color,
        scale: f32,
    ) {
        self.backend.draw_char_scaled_pixels(px as f32, py as f32, ch, fg, bg, scale);
    }

    /// Per-axis twin of `draw_char_scaled_pixels` (Step 9-5) — what a world
    /// glyph in a non-8×16 world cell, and the editor canvas, draw with.
    #[allow(clippy::too_many_arguments)]
    pub fn draw_char_sized_pixels(
        &mut self,
        px: i32,
        py: i32,
        ch: char,
        fg: Color,
        bg: Color,
        size: [f32; 2],
    ) {
        self.backend.draw_char_sized_pixels(px as f32, py as f32, ch, fg, bg, size);
    }

    pub fn upload_texture(&mut self, texture: &Texture) {
        self.backend.upload_texture(&self.gpu.device, &self.gpu.queue, texture);
    }

    /// R27 (7B-3, docs/bristlebit-master-plan.md §5.2): whether `id` is
    /// already GPU-resident — see `draw_text_px`'s own doc comment for why
    /// this matters.
    pub fn has_texture(&self, id: u64) -> bool {
        self.backend.has_texture(id)
    }

    /// `rect` is in logical pixels, `f32` (7D-3, docs/bristlebit-master-plan.md
    /// §5.4 — was `Option<(u32, u32, u32, u32)>`): a panel's own pixel rect
    /// (`UiRect`) is `f32` and not necessarily a whole logical pixel after a
    /// drag/resize, so rounding to `u32` here — before the backend's own
    /// physical-scale multiply — used to throw away up to a logical pixel of
    /// precision on top of whatever the caller passed in (part of R66's
    /// viewport-seam mismatch, §3 in the master plan). The backend still
    /// rounds to a whole PHYSICAL pixel once (`WgpuBackend::render`), which
    /// is the only rounding a scissor rect can ever need.
    pub fn set_scissor(&mut self, rect: Option<bristlebit_sim::math::Rect>) {
        self.backend.set_scissor(rect);
    }

    pub fn draw_texture(&mut self, px: i32, py: i32, texture: &Texture, scale: f32) {
        self.backend.upload_texture(&self.gpu.device, &self.gpu.queue, texture);
        // Preserves the exact size/rotation/tint this always had before the
        // backend gained real per-axis size, rotation, and tint (Step 2c).
        let size = [
            texture.width as f32 * scale / CELL_W as f32,
            texture.height as f32 * scale / CELL_H as f32,
        ];
        self.backend.draw_texture(px as f32, py as f32, texture, size, 0.0, Color::White, None);
    }

    /// Draw a glyph at a world-space position, through `camera`. A thin
    /// wrapper over `draw_char_scaled_pixels` — `world_pos` is converted to
    /// screen cells via `camera.world_to_screen`, then to the same
    /// pixel-snapped convention `draw_char_scaled_pixels` already uses (the
    /// editor's zoomed viewport does the identical conversion by hand in
    /// `editor/ui/canvas.rs::grid_to_pixel`).
    pub fn draw_char_world(
        &mut self,
        camera: &crate::camera::Camera,
        world_pos: bristlebit_sim::math::Vec2,
        ch: char,
        fg: Color,
        bg: Color,
    ) {
        let (px, py) = screen_cell_to_pixel(camera.world_to_screen(world_pos));
        // Step 9-5: one world cell spans `zoom × cell_scale` glyph cells.
        let s = camera.cells_per_unit();
        self.draw_char_sized_pixels(px, py, ch, fg, bg, [s.x, s.y]);
    }

    /// Draw a texture at a world-space position, through `camera`. `size` is
    /// in world units — e.g. a 1.0×1.0 sprite occupies exactly one grid cell
    /// at zoom 1.0, the same footprint a glyph would. `world_pos` is the
    /// sprite's top-left corner before rotation (matching `Transform`'s
    /// position convention), and `rotation` is applied about its center
    /// (Step 2b's shader change). `src` is an optional pixel-space sub-rect
    /// of `texture` to sample (`SpriteSource::Texture::src`, Step 3b) —
    /// `None` samples the whole texture.
    pub fn draw_texture_world(
        &mut self,
        camera: &crate::camera::Camera,
        world_pos: bristlebit_sim::math::Vec2,
        texture: &Texture,
        size: bristlebit_sim::math::Vec2,
        rotation: f32,
        tint: Color,
        src: Option<bristlebit_sim::math::Rect>,
    ) {
        self.backend.upload_texture(&self.gpu.device, &self.gpu.queue, texture);
        let (px, py) = screen_cell_to_pixel(camera.world_to_screen(world_pos));
        // Step 9-5: world units -> glyph cells, per axis.
        let s = camera.cells_per_unit();
        let cell_size = [size.x * s.x, size.y * s.y];
        let uv_rect = src.map(|r| {
            [
                r.x / texture.width as f32,
                r.y / texture.height as f32,
                r.w / texture.width as f32,
                r.h / texture.height as f32,
            ]
        });
        self.backend
            .draw_texture(px as f32, py as f32, texture, cell_size, rotation, tint, uv_rect);
    }

    /// Solid filled rectangle in pixels (Phase 7 Part 1a,
    /// docs/bristlebit-phase7-plan.md). Backed by the 1×1 white texture, scaled
    /// to size and tinted — the same instanced path glyphs and sprites use,
    /// so it batches with them rather than forcing its own draw call.
    /// `rect` is in the same pixel-snapped convention as
    /// `draw_char_scaled_pixels`/`draw_texture` (pre-`SCALE` — physical
    /// pixels before the window's own display scaling).
    pub fn fill_rect_px(&mut self, rect: bristlebit_sim::math::Rect, color: Color) {
        let white = self.white_texture.clone();
        self.draw_texture_px(rect, &white, None, color);
    }

    /// Texture sub-rect blit in pixels (Phase 7 Part 1a). `dest` and `src` are both in
    /// pixels; `src` is an optional pixel-space sub-rect of `texture`
    /// (`None` samples the whole thing, matching `draw_texture_world`'s own
    /// `src` convention).
    ///
    /// `dest` is snapped to the PHYSICAL pixel grid (7D-3,
    /// docs/bristlebit-master-plan.md §5.4), not just rounded to a whole
    /// logical pixel the way this used to (`dest.x.round()`) — a UI-points
    /// chrome fill can land at a fractional logical
    /// position whenever `ui_scale`/`render_scale` aren't in a whole-number
    /// ratio (e.g. 3 points per unscaled pixel on a 2x-DPI display is 1.5
    /// logical pixels), and rounding to the nearest LOGICAL pixel there
    /// would still leave the actual drawn quad off the real, physical pixel
    /// grid the GPU rasterizes to. Snapping both edges independently
    /// (`snap_rect_to_scale`) rather than origin-then-size is what keeps
    /// two quads sharing a logical edge
    /// landing on the same physical pixel instead of drifting apart by a
    /// pixel of rounding error and leaving a seam.
    pub fn draw_texture_px(
        &mut self,
        dest: bristlebit_sim::math::Rect,
        texture: &Texture,
        src: Option<bristlebit_sim::math::Rect>,
        tint: Color,
    ) {
        self.backend.upload_texture(&self.gpu.device, &self.gpu.queue, texture);
        let dest = snap_rect_to_scale(dest, self.grid());
        let size = pixel_size_to_cells(dest.w, dest.h);
        let uv_rect = src.map(|r| uv_rect_for(texture.width, texture.height, r));
        self.backend.draw_texture(dest.x, dest.y, texture, size, 0.0, tint, uv_rect);
    }

    pub fn draw_rect_outline(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        fg: Color,
        bg: Color,
    ) {
        let [x, y, w, h] = [x, y, w, h].map(|v| i64::try_from(v).unwrap_or(i64::MAX));
        crate::ui::outline(self, x, y, w, h, fg, bg);
    }

    pub fn draw_rect_filled(
        &mut self,
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        ch: char,
        fg: Color,
        bg: Color,
    ) {
        let [x, y, w, h] = [x, y, w, h].map(|v| i64::try_from(v).unwrap_or(i64::MAX));
        crate::ui::fill(self, x, y, w, h, ch, fg, bg); // stops at the screen's edge (R165)
    }

    pub fn present(&mut self) -> io::Result<()> {
        // 7B-1 (docs/bristlebit-master-plan.md §5.2): get_current_texture()
        // returns CurrentSurfaceTexture directly now, not
        // Result<SurfaceTexture, SurfaceError> — same branches as before
        // (reconfigure-and-retry-next-frame for Outdated/Lost, skip the
        // frame for a transient condition, surface a real error otherwise),
        // plus two new variants wgpu 30 added: Timeout and Occluded (the
        // window minimized or fully behind another) — both are exactly the
        // "skip this frame, try again later" case Outdated/Lost's
        // reconfigure branch already isn't (those need `configure()`
        // first; these don't, the surface itself is still fine).
        let frame = match &self.output {
            Output::Picture { texture } => {
                let texture = texture.clone();
                self.draw_on(&texture);
                return Ok(());
            }
            Output::Window { surface, config, .. } => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(frame) => frame,
                wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
                wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                    surface.configure(&self.gpu.device, config);
                    return Ok(());
                }
                wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                    return Ok(());
                }
                wgpu::CurrentSurfaceTexture::Validation => {
                    return Err(io::Error::new(
                        io::ErrorKind::Other,
                        "wgpu surface validation error",
                    ));
                }
            },
        };
        self.draw_on(&frame.texture);
        // 7B-1: SurfaceTexture::present() replaced by Queue::present() in
        // wgpu 30.
        self.gpu.queue.present(frame);
        Ok(())
    }

    /// Draws the frame on `target`: the window's, or a picture.
    fn draw_on(&mut self, target: &wgpu::Texture) {
        // 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): per-axis now (was a
        // single scalar from the old scale_factor()) — scissor rects still
        // arrive from panels in logical pixels and need both the scale
        // *and* the letterbox origin to land on the right physical pixels.
        let scale_x = self.mapping.cell_px.0 / CELL_W as f32;
        let scale_y = self.mapping.cell_px.1 / CELL_H as f32;
        self.backend.set_render_scale(scale_x, scale_y, self.mapping.origin_px);

        // The target's own size — the authoritative
        // render-target dimensions wgpu will validate scissor rects against,
        // not one we remember (which could in principle be one resize event
        // stale) or a value re-derived from cell counts (see the backend's
        // render() for why that rounds past the real surface and panics).
        let surface_size = target.size();
        let view = target.create_view(&wgpu::TextureViewDescriptor::default());

        // 7B-2 (R21): only the picture is drawn on, and the rest keeps the background
        // colour. `backend.render` cuts this to the target's real size.
        self.backend.render(
            &self.gpu.device,
            &self.gpu.queue,
            &view,
            (surface_size.width, surface_size.height),
            self.detail,
        );
    }

    /// Waits until the graphics card has drawn everything, to measure how long that takes.
    pub fn finish(&self) {
        let _ = self.gpu.device.poll(wgpu::PollType::wait_indefinitely());
    }

    /// What `present` has drawn, for a renderer without a window.
    pub fn take_picture(&self) -> Option<Texture> {
        self.output.read(&self.gpu)
    }

    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): shared by
    /// `try_handle_resize` and `handle_scale_factor_changed` — both need
    /// the exact same "re-derive everything from the window's current
    /// physical size and scale" logic, just triggered by different events.
    /// Returns whether the cell grid (`width`/`height`) actually changed —
    /// `mapping`/`pixel_width`/`pixel_height` can change (a DPI change at
    /// the same cell count still moves the letterbox origin) without the
    /// grid itself changing, which callers that only care about the grid
    /// (e.g. `Engine::width`/`height`) don't need to react to.
    fn recompute_layout(&mut self) -> bool {
        let size = self.output.size();
        self.os_scale_factor = self.output.os_scale_factor();
        let (new_w, new_h);
        if let Some(view) = self.view {
            (self.scale, self.mapping) = compute_view_layout(size.0, size.1, view);
            let most = self.gpu.device.limits().max_texture_dimension_2d;
            self.detail = detail_for(self.scale, view.size, most);
            (self.pixel_width, self.pixel_height) = (view.size.0 as usize, view.size.1 as usize);
            (new_w, new_h) = (self.pixel_width / CELL_W, self.pixel_height / CELL_H);
        } else {
            self.detail = None;
            self.scale = self.os_scale_factor.round().max(MIN_UI_SCALE);
            ((self.pixel_width, self.pixel_height), (new_w, new_h), self.mapping) =
                compute_layout(size.0, size.1, self.scale);
        }
        self.backend.resize(self.pixel_width, self.pixel_height);
        let changed = (new_w, new_h) != (self.width, self.height);
        (self.width, self.height) = (new_w, new_h);
        changed
    }

    /// Gives a renderer without a window another size.
    pub fn resize_picture(&mut self, width: u32, height: u32) {
        if matches!(self.output, Output::Picture { .. }) {
            self.output.resize(&self.gpu, (width.max(1), height.max(1)));
            self.recompute_layout();
        }
    }

    pub fn try_handle_resize(&mut self) -> bool {
        let size = self.output.size();
        if size.0 > 0 && size.1 > 0 {
            self.output.resize(&self.gpu, size);
            return self.recompute_layout();
        }
        false
    }

    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): called from
    /// `Engine`'s `WindowEvent::ScaleFactorChanged` handler — e.g. the
    /// window moved to a monitor with a different DPI scale factor. Unlike
    /// `try_handle_resize`, the surface itself doesn't necessarily need
    /// reconfiguring (physical size may be unchanged), just the cell
    /// grid/mapping derived from it.
    pub fn handle_scale_factor_changed(&mut self) -> bool {
        self.recompute_layout()
    }
}

/// R26 (7B-3, docs/bristlebit-master-plan.md §5.2): `Renderer` is the real
/// (only) implementor — see `TextureEvictor`'s own doc comment
/// (renderer/assets.rs) for why `AssetManager::clear` depends on the trait
/// rather than this concrete type directly.
impl assets::TextureEvictor for Renderer {
    fn evict_texture(&mut self, id: u64) {
        self.backend.evict_texture(id);
    }
}

// Tests split into tests.rs (7B-2, docs/bristlebit-master-plan.md §5.2) — see
// that file's own header comment — once this file crossed the project's
// 750-line hard limit (CLAUDE.md). The pure coordinate-space free functions
// this file used to define below this point (`compute_layout`,
// `screen_cell_to_pixel`, `pixel_size_to_cells`, `uv_rect_for`) moved to `geometry.rs` at 7D-3
// (docs/bristlebit-master-plan.md §5.4), along with their own tests — this
// module still reaches them via the plain `use geometry::{...}` near the
// top of this file, and `tests` below (a child module of this one) sees
// them the same way through `use super::*`.
#[cfg(test)]
#[path = "tests.rs"]
mod tests;
