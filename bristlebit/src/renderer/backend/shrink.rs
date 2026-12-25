// renderer/backend/shrink.rs — the world of a game in a picture of its own, which is then
// shrunk into the window (step 1-21).
//
// A view of 640 by 360 is 2.25 times bigger in a window of 1440 by 900. Drawn straight
// there, some pixels of the art would be two pixels wide and others three, and which
// ones changes with every step of the camera: the picture shimmers. So it is drawn three
// times bigger first, where all are the same. `fs_shrink` (shader.wgsl) then gives each
// pixel of the window the average of exactly what it covers.

use super::vertex::SpriteInstance;
use super::GlobalsUniform;
use crate::renderer::{CELL_H, CELL_W};

pub(super) struct Shrink {
    pub(super) pipeline: wgpu::RenderPipeline,
    /// Where things are in the picture.
    pub(super) globals: GlobalsUniform,
    sampler: wgpu::Sampler,
    format: wgpu::TextureFormat,
    pub(super) picture: Option<Picture>,
}

pub(super) struct Picture {
    size: (u32, u32),
    pub(super) view: wgpu::TextureView,
    pub(super) bind_group: wgpu::BindGroup,
}

impl Shrink {
    pub fn new(
        device: &wgpu::Device,
        pipeline: wgpu::RenderPipeline,
        globals: GlobalsUniform,
        format: wgpu::TextureFormat,
    ) -> Self {
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Shrink { pipeline, globals, sampler, format, picture: None }
    }

    /// Makes the picture in this size, if it is not there yet.
    pub fn make(
        &mut self,
        device: &wgpu::Device,
        layout: &wgpu::BindGroupLayout,
        size: (u32, u32),
    ) {
        if self.picture.as_ref().is_some_and(|p| p.size != size) {
            self.picture = None;
        }
        let (format, sampler) = (self.format, &self.sampler);
        self.picture.get_or_insert_with(|| {
            let texture = device.create_texture(&wgpu::TextureDescriptor {
                label: Some("World"),
                size: wgpu::Extent3d { width: size.0, height: size.1, depth_or_array_layers: 1 },
                mip_level_count: 1,
                sample_count: 1,
                dimension: wgpu::TextureDimension::D2,
                format,
                usage: wgpu::TextureUsages::RENDER_ATTACHMENT
                    | wgpu::TextureUsages::TEXTURE_BINDING,
                view_formats: &[],
            });
            let view = texture.create_view(&wgpu::TextureViewDescriptor::default());
            let bind_group = device.create_bind_group(&wgpu::BindGroupDescriptor {
                label: Some("World"),
                layout,
                entries: &[
                    wgpu::BindGroupEntry {
                        binding: 0,
                        resource: wgpu::BindingResource::TextureView(&view),
                    },
                    wgpu::BindGroupEntry {
                        binding: 1,
                        resource: wgpu::BindingResource::Sampler(sampler),
                    },
                ],
            });
            Picture { size, view, bind_group }
        });
    }

    /// Lets go of the picture: up to 33 MB on the graphics card on a 4K screen.
    pub fn rest(&mut self) {
        self.picture = None;
    }
}

/// All of a view of `width` by `height` pixels.
pub(super) fn whole_view(width: usize, height: usize) -> SpriteInstance {
    SpriteInstance {
        position: [0.0, 0.0],
        size: [width as f32 / CELL_W as f32, height as f32 / CELL_H as f32],
        uv_offset: [0.0, 0.0],
        uv_size: [1.0, 1.0],
        color_fg: [1.0; 4],
        color_bg: [0.0; 4],
        mode: 1,
        rotation: 0.0,
    }
}
