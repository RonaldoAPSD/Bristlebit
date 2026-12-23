// engine/icon.rs — the picture in the window's title bar and on the taskbar.
//
// The engine holds no picture of its own: whoever makes the `Engine` passes
// some in (`bristlebit-app/src/main.rs` passes the hedgehog). An exported
// game passes none, so a player never sees the engine's logo on its window.
//
// Pixel art must not be resized by a fraction, or its squares blur. So the
// caller passes the same icon drawn at several sizes, and this file picks
// the one nearest to what the screen needs instead of scaling a single one.

use std::io;

use winit::window::{Icon, Window};

/// The title bar's icon size at 100% display scaling, in pixels.
const TITLE_BAR_SIZE: f64 = 16.0;
/// The taskbar's icon size at 100% display scaling, in pixels.
const TASKBAR_SIZE: f64 = 32.0;

/// One decoded icon: always square, four bytes (RGBA) per pixel.
struct IconImage {
    size: u32,
    rgba: Vec<u8>,
}

/// Decodes one PNG. An icon that is not square is refused, because `size`
/// below stands for both its width and its height.
fn decode(png: &[u8]) -> io::Result<IconImage> {
    let bad = |message: String| io::Error::new(io::ErrorKind::InvalidData, message);
    let image = image::load_from_memory_with_format(png, image::ImageFormat::Png)
        .map_err(|e| bad(format!("window icon: {e}")))?
        .into_rgba8();
    let (width, height) = image.dimensions();
    if width != height {
        return Err(bad(format!("window icon is {width}x{height}, but must be square")));
    }
    Ok(IconImage { size: width, rgba: image.into_raw() })
}

/// The smallest icon at least `wanted` pixels wide, or the largest there is
/// when they are all smaller. Shrinking a slightly larger icon loses less
/// than stretching a smaller one. `None` only for an empty list.
fn best_for(icons: &[IconImage], wanted: f64) -> Option<&IconImage> {
    icons
        .iter()
        .filter(|icon| f64::from(icon.size) >= wanted)
        .min_by_key(|icon| icon.size)
        .or_else(|| icons.iter().max_by_key(|icon| icon.size))
}

/// Puts the best-fitting of `pngs` on `window`. Windows keeps two icons per
/// window, a small one for the title bar and a big one for the taskbar, and
/// winit sets them with separate calls. Other systems have only one, and
/// show it large, so they get the taskbar's.
pub(super) fn apply(window: &Window, pngs: &[&[u8]]) -> io::Result<()> {
    let icons = pngs.iter().map(|png| decode(png)).collect::<io::Result<Vec<_>>>()?;
    let scale = window.scale_factor();
    let pick = |points: f64| -> io::Result<Option<Icon>> {
        best_for(&icons, points * scale)
            .map(|icon| Icon::from_rgba(icon.rgba.clone(), icon.size, icon.size))
            .transpose()
            .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e.to_string()))
    };

    #[cfg(windows)]
    {
        use winit::platform::windows::WindowExtWindows;
        window.set_window_icon(pick(TITLE_BAR_SIZE)?);
        window.set_taskbar_icon(pick(TASKBAR_SIZE)?);
    }
    #[cfg(not(windows))]
    {
        let _ = TITLE_BAR_SIZE;
        window.set_window_icon(pick(TASKBAR_SIZE)?);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sized(sizes: &[u32]) -> Vec<IconImage> {
        sizes.iter().map(|&size| IconImage { size, rgba: Vec::new() }).collect()
    }

    fn picked(sizes: &[u32], wanted: f64) -> Option<u32> {
        best_for(&sized(sizes), wanted).map(|icon| icon.size)
    }

    #[test]
    fn picks_the_exact_size_or_the_next_one_up() {
        let sizes = [64, 16, 24, 48, 32];
        assert_eq!(picked(&sizes, 16.0), Some(16));
        assert_eq!(picked(&sizes, 20.0), Some(24)); // 125% scaling
        assert_eq!(picked(&sizes, 48.0), Some(48));
    }

    #[test]
    fn falls_back_to_the_largest_and_copes_with_none() {
        assert_eq!(picked(&[16, 32], 96.0), Some(32));
        assert_eq!(picked(&[], 16.0), None);
    }

    /// The real files, so a damaged or wrongly sized icon fails here rather
    /// than leaving the window without a picture.
    #[test]
    fn the_branding_icons_decode_at_the_size_in_their_name() {
        for size in [16, 24, 32, 48, 64] {
            let path =
                format!("{}/../branding/icon/bristlebit-{size}.png", env!("CARGO_MANIFEST_DIR"));
            let icon = decode(&std::fs::read(&path).unwrap()).unwrap();
            assert_eq!(icon.size, size);
            assert_eq!(icon.rgba.len(), (size * size * 4) as usize);
        }
    }

    #[test]
    fn a_file_that_is_not_a_png_is_an_error() {
        assert!(decode(b"not a png").is_err());
    }
}
