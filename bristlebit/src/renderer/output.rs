// renderer/output.rs — where the picture goes: into a window, or into a picture in
// memory.
//
// The second one needs no window and no screen. With it a test can look at the pixels
// of a game on a 4K screen, whatever screen this computer has (step 1-21), and
// `examples/picture.rs` makes screenshots.

use std::io;
use std::sync::Arc;
use winit::window::Window;

use super::Texture;

/// What `Renderer` draws with, once a graphics card has been found.
pub(super) struct Gpu {
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub format: wgpu::TextureFormat,
}

pub(super) enum Output {
    Window {
        window: Arc<Window>,
        surface: wgpu::Surface<'static>,
        config: wgpu::SurfaceConfiguration,
    },
    Picture {
        texture: wgpu::Texture,
    },
}

/// R29 (7B-1, docs/bristlebit-master-plan.md §5.2): shows a native error
/// dialog then exits — the two places in `open` that used to be
/// bare `.expect()` panics on unsupported hardware. A panic's message goes
/// to stderr, which a user launching the built exe directly (no attached
/// console — the common case) never sees; this makes the failure visible
/// before the process disappears.
fn fatal_gpu_error(message: &str) -> ! {
    crate::message::show_error("Bristlebit — Graphics Error", message);
    std::process::exit(1);
}

fn adapter_for(
    instance: &wgpu::Instance,
    surface: Option<&wgpu::Surface<'static>>,
) -> Result<wgpu::Adapter, String> {
    pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
        power_preference: wgpu::PowerPreference::LowPower,
        compatible_surface: surface,
        force_fallback_adapter: false,
        // Limit-bucketing mitigates GPU fingerprinting for untrusted
        // content (e.g. a browser embedding wgpu) — not applicable to
        // a native desktop app that owns its own process.
        apply_limit_buckets: false,
    }))
    .map_err(|e| format!("No compatible graphics adapter was found.\n\n{e}"))
}

fn device_of(adapter: &wgpu::Adapter) -> Result<(wgpu::Device, wgpu::Queue), String> {
    pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
        label: None,
        required_features: wgpu::Features::empty(),
        // Ask for what the engine uses, not for a modern card: one
        // small uniform, one texture and no compute work, which any
        // OpenGL ES 3.0 driver has (R163). Texture size is the
        // exception, since big sprite sheets are common: that is
        // whatever this card can do.
        required_limits:
            wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
        experimental_features: wgpu::ExperimentalFeatures::disabled(),
        memory_hints: wgpu::MemoryHints::default(),
        trace: wgpu::Trace::Off,
    }))
    .map_err(|e| format!("Failed to create a graphics device.\n\n{e}"))
}

impl Output {
    /// Gets a window ready to be drawn in.
    pub fn window(window: Arc<Window>) -> io::Result<(Gpu, Output)> {
        // The display is only used by OpenGL on Linux, which is what a
        // computer without a Vulkan driver falls back to. Without it, that
        // fallback cannot draw to our window and the engine never starts (R163).
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_with_display_handle(Box::new(Arc::clone(&window)))
        });

        // wgpu 0.19+ accepts Arc<Window> as SurfaceTarget
        let surface = instance
            .create_surface(Arc::clone(&window))
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e.to_string()))?;

        let adapter =
            adapter_for(&instance, Some(&surface)).unwrap_or_else(|e| fatal_gpu_error(&e));
        let (device, queue) = device_of(&adapter).unwrap_or_else(|e| fatal_gpu_error(&e));

        let caps = surface.get_capabilities(&adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb()) // Prefer non-SRGB for linear behavior
            .unwrap_or(caps.formats[0]);

        let size = window.inner_size();
        let config = wgpu::SurfaceConfiguration {
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT,
            format,
            // New in wgpu 30 — `Auto` matches this project's pre-30
            // behavior (whatever color space the surface's own format
            // implies) exactly, so this is not a visible change.
            color_space: wgpu::SurfaceColorSpace::Auto,
            width: size.width,
            height: size.height,
            present_mode: wgpu::PresentMode::Fifo,
            alpha_mode: caps.alpha_modes[0],
            view_formats: vec![],
            desired_maximum_frame_latency: 2,
        };
        surface.configure(&device, &config);
        Ok((Gpu { device, queue, format }, Output::Window { window, surface, config }))
    }

    /// A picture of `width` by `height` pixels. `Err` on a computer without a graphics
    /// card or a driver that stands in for one.
    pub fn picture(width: u32, height: u32) -> Result<(Gpu, Output), String> {
        let instance = wgpu::Instance::new(wgpu::InstanceDescriptor {
            backends: wgpu::Backends::all(),
            ..wgpu::InstanceDescriptor::new_without_display_handle()
        });
        let (device, queue) = device_of(&adapter_for(&instance, None)?)?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = Self::picture_texture(&device, format, width, height);
        Ok((Gpu { device, queue, format }, Output::Picture { texture }))
    }

    fn picture_texture(
        device: &wgpu::Device,
        format: wgpu::TextureFormat,
        width: u32,
        height: u32,
    ) -> wgpu::Texture {
        device.create_texture(&wgpu::TextureDescriptor {
            label: Some("Picture"),
            size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        })
    }

    /// How many pixels there are to draw on.
    pub fn size(&self) -> (u32, u32) {
        match self {
            Output::Window { window, .. } => window.inner_size().into(),
            Output::Picture { texture } => (texture.width(), texture.height()),
        }
    }

    /// The system's display scaling: 1.5 for 150%.
    pub fn os_scale_factor(&self) -> f32 {
        match self {
            Output::Window { window, .. } => window.scale_factor() as f32,
            Output::Picture { .. } => 1.0,
        }
    }

    /// The window has another size now, or a picture is to have another.
    pub fn resize(&mut self, gpu: &Gpu, (width, height): (u32, u32)) {
        match self {
            Output::Window { surface, config, .. } => {
                (config.width, config.height) = (width, height);
                surface.configure(&gpu.device, config);
            }
            Output::Picture { texture } => {
                *texture = Self::picture_texture(&gpu.device, gpu.format, width, height);
            }
        }
    }

    /// The pixels of a picture that has been drawn. `None` for a window.
    pub fn read(&self, gpu: &Gpu) -> Option<Texture> {
        let Output::Picture { texture } = self else { return None };
        let (width, height) = (texture.width(), texture.height());
        // The card copies rows of a multiple of 256 bytes.
        let row = (width * 4).next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
        let buffer = gpu.device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("Picture to read"),
            size: u64::from(row) * u64::from(height),
            usage: wgpu::BufferUsages::MAP_READ | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let mut encoder = gpu.device.create_command_encoder(&Default::default());
        encoder.copy_texture_to_buffer(
            texture.as_image_copy(),
            wgpu::TexelCopyBufferInfo {
                buffer: &buffer,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: Some(height),
                },
            },
            texture.size(),
        );
        gpu.queue.submit([encoder.finish()]);
        buffer.slice(..).map_async(wgpu::MapMode::Read, |_| {});
        gpu.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let bytes = buffer.slice(..).get_mapped_range().ok()?.to_vec();
        let mut picture = Texture::blank(width, height, 0);
        for (line, to) in bytes.chunks(row as usize).zip(picture.pixels.chunks_mut(width as usize))
        {
            for (pixel, to) in line.chunks_exact(4).zip(to) {
                *to = u32::from_le_bytes([pixel[0], pixel[1], pixel[2], pixel[3]]);
            }
        }
        Some(picture)
    }
}
