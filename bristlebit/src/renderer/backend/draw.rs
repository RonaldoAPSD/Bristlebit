// renderer/backend/draw.rs — WgpuBackend's per-frame drawing/frame-lifecycle
// API (split out of backend.rs at R76, docs/bristlebit-master-plan.md §3.2 —
// backend.rs was 810 real lines, over CLAUDE.md's 750-line limit; this is
// purely a file split, no behavior change). backend.rs itself keeps
// `WgpuBackend`'s struct definition and the setup/texture-upload half of its
// impl (`new`/`update_globals`/`ensure_batch`/`has_texture`/
// `upload_texture`) — this file is everything a caller reaches for after
// that: clearing and filling one frame's draw list, then submitting it to
// the GPU. Splitting along this exact seam isn't new here — backend.rs
// already carried its impl as two separate `impl WgpuBackend` blocks (this
// file is the second one, moved as-is) precisely because "build the
// pipeline once" and "draw with it every frame" were already two distinct
// halves of the type's own API.

use super::shrink::whole_view;
use super::vertex::{Batch, SpriteInstance};
use super::{default_bg_clear_color, GlobalsUniform, WgpuBackend};
use crate::renderer::color::{Color, DEFAULT_BG, DEFAULT_FG};
use crate::renderer::font::glyphs;
use crate::renderer::texture::Texture;
use crate::renderer::{CELL_H, CELL_W};
use bristlebit_sim::math::Rect;

impl WgpuBackend {
    /// The name F3's debug bar shows. It used to say "WGPU ASCII" or
    /// "WGPU Sprites" after the project's visual style — a label only,
    /// nothing drew differently — and that setting is gone (after Step
    /// 9.5-5: a level mixes glyphs and sprites freely).
    pub fn name(&self) -> &str {
        "WGPU"
    }

    pub fn clear(&mut self) {
        self.instances.clear();
        self.batches.clear();
        self.current_scissor = None;
        self.text_from = None;
        self.soft_letters = false;
    }

    /// What is drawn from here on goes straight on the window, over the world. `soft` if
    /// that is not a whole number of times bigger than the view: a letter of the
    /// engine's own font then has soft edges, or some of its lines would be thicker than
    /// others.
    pub fn begin_text(&mut self, soft: bool) {
        if self.text_from.is_none() {
            self.text_from = Some(self.batches.len());
            self.soft_letters = soft;
        }
    }

    /// Whether the world is done.
    pub fn draws_text(&self) -> bool {
        self.text_from.is_some()
    }

    /// How the shader draws a letter.
    fn letter_mode(&self) -> u32 {
        if self.soft_letters {
            2
        } else {
            0
        }
    }

    pub fn draw_char(&mut self, x: usize, y: usize, ch: char, fg: Color, bg: Color) {
        self.ensure_batch(self.font_texture_id);

        let fg_rgba = fg.to_rgba(DEFAULT_FG);
        let bg_rgba = bg.to_rgba(DEFAULT_BG);
        let (uv_offset, uv_size) = glyphs::cell_uv(ch);

        self.instances.push(SpriteInstance {
            position: [x as f32, y as f32],
            size: [1.0, 1.0],
            uv_offset,
            uv_size,
            color_fg: fg_rgba,
            color_bg: bg_rgba,
            mode: self.letter_mode(),
            rotation: 0.0,
        });
    }

    /// `px`/`py` are `f32` (7D-3, docs/bristlebit-master-plan.md §5.4, was
    /// `i32`) — `Renderer::draw_char_scaled_pixels` (its one pre-7D-3
    /// caller, always a whole logical pixel already) casts when calling
    /// this.
    pub fn draw_char_scaled_pixels(
        &mut self,
        px: f32,
        py: f32,
        ch: char,
        fg: Color,
        bg: Color,
        scale: f32,
    ) {
        self.draw_char_sized_pixels(px, py, ch, fg, bg, [scale, scale]);
    }

    /// `draw_char_scaled_pixels` with a separate scale per axis, in glyph
    /// cells — Step 9-5 (docs/bristlebit-master-plan.md §5.8): a project whose
    /// world cell isn't 8×16 draws a world glyph stretched to that cell
    /// (16×16 is `[2, 1]` at zoom 1, a uniformly doubled, still crisp
    /// glyph). The shader always took a per-axis instance size; only this
    /// entry point was uniform.
    pub fn draw_char_sized_pixels(
        &mut self,
        px: f32,
        py: f32,
        ch: char,
        fg: Color,
        bg: Color,
        size: [f32; 2],
    ) {
        self.ensure_batch(self.font_texture_id);

        let fg_rgba = fg.to_rgba(DEFAULT_FG);
        let bg_rgba = bg.to_rgba(DEFAULT_BG);
        let (uv_offset, uv_size) = glyphs::cell_uv(ch);
        // 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): was a hardcoded
        // `/ 8.0` / `/ 16.0` literal pair duplicating CELL_W/CELL_H.
        let cell_x = px / CELL_W as f32;
        let cell_y = py / CELL_H as f32;

        self.instances.push(SpriteInstance {
            position: [cell_x, cell_y],
            size,
            uv_offset,
            uv_size,
            color_fg: fg_rgba,
            color_bg: bg_rgba,
            mode: self.letter_mode(),
            rotation: 0.0,
        });
    }

    /// `size` is the instance's on-screen size in cell units (post-zoom —
    /// same convention as `draw_char_scaled_pixels`'s `scale`, but per-axis
    /// so non-square sprites and world-space sizing (Step 2c) are possible).
    /// `rotation` is radians, about the instance's own center (Step 2b).
    /// `uv_rect` is a normalized `[x, y, w, h]` (0..1) sub-rect of the
    /// texture to sample — `None` samples the whole thing. This is what
    /// `SpriteSource::Texture::src` (Step 3b) backs, e.g. for sprite sheets.
    /// `px`/`py` are `f32` (7D-3, docs/bristlebit-master-plan.md §5.4, was
    /// `i32`) — `Renderer::draw_texture_px` snaps its own `dest` to the
    /// physical pixel grid and needs the exact, possibly-fractional
    /// logical-pixel result of that snap to reach the GPU unrounded;
    /// `Renderer::draw_texture`/`draw_texture_world` (world-space, cell-
    /// quantized already) cast their whole-logical-pixel positions here.
    pub fn draw_texture(
        &mut self,
        px: f32,
        py: f32,
        texture: &Texture,
        size: [f32; 2],
        rotation: f32,
        tint: Color,
        uv_rect: Option<[f32; 4]>,
    ) {
        self.ensure_batch(texture.id);

        // 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): was a hardcoded
        // `/ 8.0` / `/ 16.0` literal pair duplicating CELL_W/CELL_H.
        let cell_x = px / CELL_W as f32;
        let cell_y = py / CELL_H as f32;
        let (uv_offset, uv_size) = match uv_rect {
            Some([x, y, w, h]) => ([x, y], [w, h]),
            None => ([0.0, 0.0], [1.0, 1.0]),
        };

        self.instances.push(SpriteInstance {
            position: [cell_x, cell_y],
            size,
            uv_offset,
            uv_size,
            // Reset means "no tint" here, i.e. white — DEFAULT_FG (the
            // ASCII text default) would incorrectly darken every sprite.
            color_fg: tint.to_rgba(0xFFFFFF),
            color_bg: [0.0, 0.0, 0.0, 0.0], // Background not used for sprites
            mode: 1,
            rotation,
        });
    }

    /// `f32` logical pixels (7D-3, docs/bristlebit-master-plan.md §5.4, was
    /// `Option<(u32, u32, u32, u32)>`) — see `Renderer::set_scissor`'s own
    /// doc comment.
    pub fn set_scissor(&mut self, rect: Option<Rect>) {
        self.current_scissor = rect;
    }

    /// Draws the frame on `target`, which has `target_size` pixels: the *actual* size of
    /// the window's picture, because wgpu ends the program when a scissor rect reaches
    /// out of it. Where the picture goes in it, `set_render_scale` has said. Everything
    /// outside keeps the background colour, instead of every cell stretching to fill
    /// what is left over (R21).
    ///
    /// With `detail` the world is drawn that many times bigger in a picture of its own
    /// first, and shrunk from there (shrink.rs).
    pub fn render(
        &mut self,
        device: &wgpu::Device,
        queue: &wgpu::Queue,
        target: &wgpu::TextureView,
        target_size: (u32, u32),
        detail: Option<u32>,
    ) {
        // Finalize last batch range
        if let Some(last) = self.batches.last_mut() {
            last.instance_range.end = self.instances.len() as u32;
        }
        let shrunk = self.instances.len() as u32;
        self.instances.push(whole_view(self.width, self.height));

        // Dynamically resize instance buffer if needed
        if self.instances.len() > self.instance_buffer_capacity {
            self.instance_buffer_capacity = self.instances.len().next_power_of_two();
            self.instance_buffer = device.create_buffer(&wgpu::BufferDescriptor {
                label: Some("Instance Buffer (Resized)"),
                size: (std::mem::size_of::<SpriteInstance>() * self.instance_buffer_capacity)
                    as u64,
                usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
                mapped_at_creation: false,
            });
        }
        queue.write_buffer(&self.instance_buffer, 0, bytemuck::cast_slice(&self.instances));

        let mut encoder = device.create_command_encoder(&wgpu::CommandEncoderDescriptor {
            label: Some("WgpuBackend Encoder"),
        });
        let (width, height) = (self.width as f32, self.height as f32);
        let world = self.text_from.unwrap_or(self.batches.len());

        // The world, at a whole number of times its own size.
        if let Some(times) = detail {
            let size = (self.width as u32 * times, self.height as u32 * times);
            self.shrink.globals.show(queue, [0.0, 0.0, width, height]);
            self.shrink.make(device, &self.texture_bind_group_layout, size);
            let on = Pass {
                globals: &self.shrink.globals,
                size,
                area: [0, 0, size.0, size.1],
                origin: (0.0, 0.0),
                scale: (times as f32, times as f32),
            };
            let picture = self.shrink.picture.as_ref().map(|p| &p.view);
            if let Some(view) = picture {
                let mut rp = begin(&mut encoder, view);
                self.draw_batches(&mut rp, &self.batches[..world], &on);
            }
        } else {
            self.shrink.rest();
        }

        // The window. The edges of what it shows of our pixels go beyond the picture
        // when there are bars.
        let (origin, scale) = (self.render_origin, self.render_scale);
        self.globals.show(
            queue,
            [
                -origin.0 / scale.0,
                -origin.1 / scale.1,
                (target_size.0 as f32 - origin.0) / scale.0,
                (target_size.1 as f32 - origin.1) / scale.1,
            ],
        );
        let edge = |origin: f32, size: f32, most: u32| (origin + size).ceil().min(most as f32);
        let on = Pass {
            globals: &self.globals,
            size: target_size,
            area: [
                origin.0 as u32,
                origin.1 as u32,
                edge(origin.0, width * scale.0, target_size.0) as u32,
                edge(origin.1, height * scale.1, target_size.1) as u32,
            ],
            origin,
            scale,
        };
        {
            let mut rp = begin(&mut encoder, target);
            let mut batches = &self.batches[..];
            if let Some(picture) = detail.and(self.shrink.picture.as_ref()) {
                self.prepare(&mut rp, &self.shrink.pipeline, &on);
                on.cut(&mut rp, None);
                rp.set_bind_group(0, &picture.bind_group, &[]);
                rp.draw_indexed(0..6, 0, shrunk..shrunk + 1);
                batches = &self.batches[world..];
            }
            self.draw_batches(&mut rp, batches, &on);
        }
        queue.submit(std::iter::once(encoder.finish()));
        self.instances.pop();
    }

    fn prepare(&self, rp: &mut wgpu::RenderPass, pipeline: &wgpu::RenderPipeline, on: &Pass) {
        rp.set_pipeline(pipeline);
        rp.set_bind_group(1, &on.globals.bind_group, &[]);
        rp.set_vertex_buffer(0, self.vertex_buffer.slice(..));
        rp.set_vertex_buffer(1, self.instance_buffer.slice(..));
        rp.set_index_buffer(self.index_buffer.slice(..), wgpu::IndexFormat::Uint16);
    }

    fn draw_batches(&self, rp: &mut wgpu::RenderPass, batches: &[Batch], on: &Pass) {
        self.prepare(rp, &self.pipeline, on);
        for batch in batches {
            if let Some(bind_group) = self.texture_cache.get(&batch.texture_id) {
                on.cut(rp, batch.scissor);
                rp.set_bind_group(0, bind_group, &[]);
                rp.draw_indexed(0..6, 0, batch.instance_range.clone());
            }
        }
    }

    /// In logical pixels.
    pub fn resize(&mut self, width: usize, height: usize) {
        self.width = width;
        self.height = height;
    }
    pub fn width(&self) -> usize {
        self.width
    }
    pub fn height(&self) -> usize {
        self.height
    }

    /// Step 9.6-3: give the instance just pushed an alpha below 1 — a
    /// see-through quad (`Renderer::fill_world_cell`). The pipeline blends
    /// by alpha already; every other draw stays fully opaque.
    pub fn set_last_alpha(&mut self, alpha: f32) {
        if let Some(last) = self.instances.last_mut() {
            last.color_fg[3] = alpha.clamp(0.0, 1.0);
        }
    }

    /// Step 9.6-3: no background behind the glyph just pushed — the shader
    /// discards a background with alpha 0, so whatever is under the cell
    /// shows through (an overlay mark over a highlight).
    pub fn clear_last_bg(&mut self) {
        if let Some(last) = self.instances.last_mut() {
            last.color_bg = [0.0, 0.0, 0.0, 0.0];
        }
    }

    /// Drop `id` from the uploaded-texture cache, so the next
    /// `upload_texture` call for it re-uploads from scratch instead of
    /// silently skipping (Phase 7 Part 2d, docs/bristlebit-phase7-plan.md) —
    /// `upload_texture`'s cache check is a permanent "already have it,"
    /// which is correct for textures loaded once from a file but wrong for
    /// `GlyphAtlas`'s texture, whose pixels change in place every time a
    /// new glyph gets rasterized and packed into it. `GlyphAtlas::dirty`
    /// (via `Font::take_dirty`) tracks when that's happened.
    pub fn invalidate_texture(&mut self, id: u64) {
        self.texture_cache.remove(&id);
        self.texture_budget.remove(id);
    }

    /// R26 (7B-3, docs/bristlebit-master-plan.md §5.2): the GPU-side half of
    /// `AssetManager::clear()` — CPU-side asset bookkeeping clearing on its
    /// own left every previously-uploaded GPU texture resident forever.
    /// Just `invalidate_texture` under a name that reads right at its own
    /// call site (`AssetManager::clear` doesn't know or care that it's the
    /// same underlying operation as a dirty-atlas re-upload).
    pub fn evict_texture(&mut self, id: u64) {
        self.invalidate_texture(id);
    }

    /// 7B-2 (docs/bristlebit-master-plan.md §5.2, R21): per-axis now (was one
    /// scalar) — panels still specify `set_scissor` rects in logical
    /// pixels; converting to physical needs both this scale *and*
    /// `origin_px` (the letterbox offset `scale_factor()` never accounted
    /// for) to land on the right pixels.
    pub fn set_render_scale(&mut self, scale_x: f32, scale_y: f32, origin_px: (f32, f32)) {
        self.render_scale = (scale_x, scale_y);
        self.render_origin = origin_px;
    }
}

/// What is drawn on, and which part of it.
struct Pass<'a> {
    globals: &'a GlobalsUniform,
    size: (u32, u32),
    /// Left, top, right and bottom of the picture in it, in its pixels.
    area: [u32; 4],
    origin: (f32, f32),
    scale: (f32, f32),
}

impl Pass<'_> {
    /// Draws nothing outside `scissor`, which is in logical pixels, and never outside
    /// the picture.
    ///
    /// Panels give a scissor in `f32` (7D-3, docs/bristlebit-master-plan.md §5.4 — was
    /// `u32`, which threw away sub-logical-pixel precision before this ever reached the
    /// ONE rounding step that actually matters, to a whole PHYSICAL pixel, right here).
    fn cut(&self, rp: &mut wgpu::RenderPass, scissor: Option<Rect>) {
        let [mut left, mut top, mut right, mut bottom] = self.area;
        if let Some(r) = scissor {
            let x = (self.origin.0 + r.x * self.scale.0).round() as u32;
            let y = (self.origin.1 + r.y * self.scale.1).round() as u32;
            let (w, h) = (r.w * self.scale.0, r.h * self.scale.1);
            (left, top) = (left.max(x), top.max(y));
            right = right.min(x.saturating_add(w.round() as u32));
            bottom = bottom.min(y.saturating_add(h.round() as u32));
        }
        // An empty one, or one outside, would end the program (a hard panic, not a
        // validation warning), so there is always a pixel left.
        let left = left.min(self.size.0.saturating_sub(1));
        let top = top.min(self.size.1.saturating_sub(1));
        let w = right.min(self.size.0).saturating_sub(left).max(1);
        let h = bottom.min(self.size.1).saturating_sub(top).max(1);
        rp.set_scissor_rect(left, top, w, h);
    }
}

/// Starts drawing on `view`, which gets the background colour first.
///
/// 7B-3 (docs/bristlebit-master-plan.md §5.2): that was black, and PlayState::render
/// painted over it every frame with an explicit width*height blank-glyph fill just to
/// get the real default background (DEFAULT_BG, 0x111111, not pure black) instead.
fn begin<'e>(
    encoder: &'e mut wgpu::CommandEncoder,
    view: &wgpu::TextureView,
) -> wgpu::RenderPass<'e> {
    encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
        label: Some("WgpuBackend Render Pass"),
        color_attachments: &[Some(wgpu::RenderPassColorAttachment {
            view,
            // New in wgpu 30, for indexing a single slice of a 3D
            // texture view — `view` here is always a plain 2D one, so
            // `None` (not applicable).
            depth_slice: None,
            resolve_target: None,
            ops: wgpu::Operations {
                load: wgpu::LoadOp::Clear(default_bg_clear_color()),
                store: wgpu::StoreOp::Store,
            },
        })],
        depth_stencil_attachment: None,
        timestamp_writes: None,
        occlusion_query_set: None,
        // Multiview layer mask (wgpu 30) — this pass never renders
        // to a multiview target.
        multiview_mask: None,
    })
}
