// renderer/texture.rs — Texture management for Sprites2D mode.

use image::GenericImageView;
use std::path::Path;

use std::sync::atomic::{AtomicU64, Ordering};

/// The kinds of picture that can be used, by the end of the file's name: in the
/// editor, in a preview and in an exported game alike. This is the one list of
/// them. Cargo.toml names the same kinds for the `image` crate, and a test below
/// fails when the two are not the same.
pub const IMAGE_EXTENSIONS: [&str; 5] = ["png", "jpg", "jpeg", "bmp", "gif"];

static NEXT_ID: AtomicU64 = AtomicU64::new(1);

/// A stable runtime handle for a loaded texture, backed by `Texture::id`.
/// Resolving one (`AssetManager::get`) is a plain integer `HashMap` lookup —
/// the point (Phase 3, docs/bristlebit-refactor-plan.md) is a cleaner, typed
/// alternative to passing raw path strings around at every draw call.
///
/// Deliberately NOT `Serialize`/`Deserialize`: ids are assigned at runtime
/// (`NEXT_ID`) and aren't stable across process restarts or save/load, so a
/// persisted `Sprite` must keep storing the texture's *path* (portable,
/// re-resolvable) — a `TextureId` is a render-time convenience derived from
/// that path, never the thing on disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct TextureId(pub u64);

/// A simple RGBA texture stored in CPU memory as a flat Vec<u32>.
/// Colors are stored as 0xRRGGBBAA for easier GPU upload.
#[derive(Clone)]
pub struct Texture {
    pub id: u64,
    pub width: u32,
    pub height: u32,
    pub pixels: Vec<u32>,
}

impl Texture {
    /// Load a texture from a file: one of `IMAGE_EXTENSIONS`.
    pub fn load<P: AsRef<Path>>(path: P) -> Result<Self, String> {
        let image = image::open(path).map_err(|e| match e {
            image::ImageError::Unsupported(e) => {
                format!("{e}. Bristlebit reads PNG, JPEG, BMP and GIF pictures")
            }
            e => e.to_string(),
        })?;
        Ok(Self::from_image(image))
    }

    /// The same for a file that is built into the program.
    pub fn from_file_bytes(bytes: &[u8]) -> Result<Self, String> {
        Ok(Self::from_image(image::load_from_memory(bytes).map_err(|e| e.to_string())?))
    }

    fn from_image(img: image::DynamicImage) -> Self {
        let (width, height) = img.dimensions();
        let mut pixels = Vec::with_capacity((width * height) as usize);

        for y in 0..height {
            for x in 0..width {
                let p = img.get_pixel(x, y);
                // Store as 0xAABBGGRR so little-endian bytes are [R, G, B, A]
                // This matches wgpu::TextureFormat::Rgba8Unorm expectations.
                let rgba = ((p[3] as u32) << 24)
                    | ((p[2] as u32) << 16)
                    | ((p[1] as u32) << 8)
                    | (p[0] as u32);
                pixels.push(rgba);
            }
        }

        Texture { id: NEXT_ID.fetch_add(1, Ordering::Relaxed), width, height, pixels }
    }

    /// Create a 1x1 solid color texture.
    pub fn solid(color: u32) -> Self {
        Texture {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width: 1,
            height: 1,
            pixels: vec![color],
        }
    }

    /// Create a blank `width`x`height` texture with every pixel set to
    /// `fill` — the CPU-side backing store for Phase 7 Part 2's
    /// `GlyphAtlas` (docs/bristlebit-phase7-plan.md, `renderer/font/atlas.rs`),
    /// which rasterizes and packs individual glyph bitmaps into it after
    /// construction. `fill` is typically fully transparent (`0x0000_0000`
    /// in this crate's byte order — see `Texture::load`'s own comment on
    /// it), so any region never packed into reads back as empty.
    pub fn blank(width: u32, height: u32, fill: u32) -> Self {
        Texture {
            id: NEXT_ID.fetch_add(1, Ordering::Relaxed),
            width,
            height,
            pixels: vec![fill; (width as usize) * (height as usize)],
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The list and the features of the `image` crate say the same. If a crate of
    /// the editor brought another decoder in, the editor would show a picture that
    /// the exported game cannot, and this fails.
    #[test]
    fn every_kind_of_picture_on_the_list_can_be_read_and_no_other() {
        for format in image::ImageFormat::all() {
            let listed = format.extensions_str().iter().any(|e| IMAGE_EXTENSIONS.contains(e));
            assert_eq!(format.reading_enabled(), listed, "{format:?}");
        }
    }

    #[test]
    fn each_of_them_loads_and_another_kind_says_which_ones_do() {
        let dir = std::env::temp_dir().join(format!("bristlebit-pictures-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        for kind in IMAGE_EXTENSIONS {
            let path = dir.join(format!("a.{kind}"));
            image::RgbImage::from_pixel(8, 8, image::Rgb([200, 200, 200])).save(&path).unwrap();
            let texture = Texture::load(&path).unwrap_or_else(|e| panic!("{kind}: {e}"));
            assert_eq!((texture.width, texture.height), (8, 8), "{kind}");
            // JPEG keeps a colour only nearly.
            assert!((195..=205).contains(&(texture.pixels[0] & 0xFF)), "{kind}");
        }
        std::fs::write(dir.join("a.webp"), "RIFF").unwrap();
        let why = Texture::load(dir.join("a.webp")).err().unwrap();
        assert!(why.contains("PNG, JPEG, BMP and GIF"), "{why}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
