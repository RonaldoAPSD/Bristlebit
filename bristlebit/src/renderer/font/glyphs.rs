// renderer/font/glyphs.rs — which characters the built-in 8×8 font has, and
// where each one sits in its texture.
//
// The one place that knows the texture's layout. `WgpuBackend` builds the
// texture from `atlas_pixels` and finds a character with `cell_uv`;
// `BitmapFont` finds the same cell in pixels with `cell_origin`.
//
// ── WHY (R130, step 1-3) ──────────────────────────────────────────────────────
//
// The texture used to hold ASCII only, and a character was looked up as
// `ch as usize % 128`. Anything else wrapped round onto an unrelated letter:
// "é" (233) drew as "i" (105), and "─" (U+2500) as an empty cell. Now each
// block of characters the font8x8 library has gets its own slots, and a
// character it does not have draws as a hollow box, so a gap in the font is
// visible instead of misleading.

use font8x8::legacy::{
    BASIC_LEGACY, BLOCK_LEGACY, BOX_LEGACY, GREEK_LEGACY, HIRAGANA_LEGACY, LATIN_LEGACY,
};

/// A glyph's width and height in the texture, in pixels.
pub const GLYPH_PX: usize = 8;
/// Glyphs per row, and rows. The texture is square and its size a power of
/// two, so a glyph's edges are exact fractions of it and a stretched glyph
/// never picks up a sliver of its neighbour. One tall column, as before,
/// would be too tall for old graphics cards at this many characters.
const COLUMNS: usize = 32;
/// The texture's width and height, in pixels.
pub const ATLAS_PX: usize = COLUMNS * GLYPH_PX;

/// The blocks of characters, in slot order: the first character of each and
/// its pictures. Read by position, not through the library's own lookup,
/// which has two Latin characters filed under the wrong name.
const BLOCKS: [(char, &[[u8; 8]]); 6] = [
    ('\u{0}', &BASIC_LEGACY),       // ASCII
    ('\u{A0}', &LATIN_LEGACY),      // accented letters, ¿ ¡ × °
    ('\u{390}', &GREEK_LEGACY),     // Greek
    ('\u{2500}', &BOX_LEGACY),      // lines and corners
    ('\u{2580}', &BLOCK_LEGACY),    // blocks and shades
    ('\u{3040}', &HIRAGANA_LEGACY), // Hiragana
];

/// Signs that no block has, drawn here: shapes that maps are made of (R247), and the
/// dashes and quotes that people and the engine's own messages write (R262). The lowest
/// bit is the pixel at the left, as in the library's.
const SIGNS: [(char, [u8; 8]); 14] = [
    ('■', [0x00, 0x7E, 0x7E, 0x7E, 0x7E, 0x7E, 0x7E, 0x00]),
    ('▲', [0x00, 0x18, 0x18, 0x3C, 0x3C, 0x7E, 0x7E, 0x00]),
    ('►', [0x00, 0x06, 0x1E, 0x7E, 0x7E, 0x1E, 0x06, 0x00]),
    ('▼', [0x00, 0x7E, 0x7E, 0x3C, 0x3C, 0x18, 0x18, 0x00]),
    ('◄', [0x00, 0x60, 0x78, 0x7E, 0x7E, 0x78, 0x60, 0x00]),
    ('○', [0x00, 0x3C, 0x66, 0x42, 0x42, 0x66, 0x3C, 0x00]),
    ('●', [0x00, 0x3C, 0x7E, 0x7E, 0x7E, 0x7E, 0x3C, 0x00]),
    ('–', [0x00, 0x00, 0x00, 0x7E, 0x00, 0x00, 0x00, 0x00]),
    ('—', [0x00, 0x00, 0x00, 0xFF, 0x00, 0x00, 0x00, 0x00]),
    ('…', [0x00, 0x00, 0x00, 0x00, 0x00, 0xDB, 0xDB, 0x00]),
    ('‘', [0x18, 0x0C, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ('’', [0x18, 0x18, 0x0C, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ('“', [0x66, 0x33, 0x33, 0x00, 0x00, 0x00, 0x00, 0x00]),
    ('”', [0x66, 0x66, 0x33, 0x00, 0x00, 0x00, 0x00, 0x00]),
];

/// What a character the font does not have looks like: a hollow box.
const MISSING: [u8; 8] = [0x7E, 0x42, 0x42, 0x42, 0x42, 0x42, 0x7E, 0x00];

/// The slot of `ch`, or `None` if the font does not have it.
fn slot(ch: char) -> Option<usize> {
    let mut before = 0;
    for (first, pictures) in BLOCKS {
        if let Some(i) = (ch as usize).checked_sub(first as usize) {
            if i < pictures.len() {
                return Some(before + i);
            }
        }
        before += pictures.len();
    }
    SIGNS.iter().position(|(sign, _)| *sign == ch).map(|i| before + i)
}

/// Whether the game's font can draw `ch`. Anything else is a hollow box.
pub fn has(ch: char) -> bool {
    slot(ch).is_some()
}

/// The hollow box's slot: the one after every block and the signs.
fn missing_slot() -> usize {
    BLOCKS.iter().map(|(_, pictures)| pictures.len()).sum::<usize>() + SIGNS.len()
}

/// The top-left pixel of `ch`'s cell in the texture; the hollow box's cell
/// for a character the font does not have.
pub fn cell_origin(ch: char) -> (usize, usize) {
    let slot = slot(ch).unwrap_or_else(missing_slot);
    (slot % COLUMNS * GLYPH_PX, slot / COLUMNS * GLYPH_PX)
}

/// `cell_origin` as the shader wants it: the cell's offset and size as
/// fractions of the texture.
pub fn cell_uv(ch: char) -> ([f32; 2], [f32; 2]) {
    let (x, y) = cell_origin(ch);
    let size = 1.0 / COLUMNS as f32;
    ([x as f32 / ATLAS_PX as f32, y as f32 / ATLAS_PX as f32], [size, size])
}

/// The whole texture as RGBA: white where a glyph has ink, else clear.
pub fn atlas_pixels() -> Vec<u8> {
    let mut pixels = vec![0u8; ATLAS_PX * ATLAS_PX * 4];
    let blocks = BLOCKS.iter().flat_map(|(_, p)| p.iter());
    let pictures = blocks.chain(SIGNS.iter().map(|(_, picture)| picture)).chain([&MISSING]);
    for (slot, picture) in pictures.enumerate() {
        let (left, top) = (slot % COLUMNS * GLYPH_PX, slot / COLUMNS * GLYPH_PX);
        for (y, row) in picture.iter().enumerate() {
            for x in (0..GLYPH_PX).filter(|x| (row >> x) & 1 != 0) {
                let at = ((top + y) * ATLAS_PX + left + x) * 4;
                pixels[at..at + 4].fill(255);
            }
        }
    }
    pixels
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The cell `ch` draws from, one string per row.
    fn drawn(ch: char) -> Vec<String> {
        let pixels = atlas_pixels();
        let (left, top) = cell_origin(ch);
        let ink = |x, y| pixels[((top + y) * ATLAS_PX + left + x) * 4] != 0;
        let row = |y| (0..GLYPH_PX).map(|x| if ink(x, y) { '#' } else { '.' }).collect();
        (0..GLYPH_PX).map(row).collect()
    }

    #[test]
    fn r130_characters_outside_ascii_draw_as_themselves() {
        assert_ne!(drawn('é'), drawn('i'), "é used to wrap round to i");
        assert_ne!(drawn('é'), drawn('e'), "the accent is there");
        // Every pixel of a full block, and a line that crosses its cell.
        assert_eq!(drawn('█'), vec!["########"; 8]);
        assert!(drawn('─').contains(&"########".to_string()), "{:?}", drawn('─'));
        for ch in ['ñ', 'Ç', 'ü', '×', '³', '´', 'Ω', 'λ', '│', '╬', '░', '▀', 'あ']
        {
            assert_ne!(drawn(ch), drawn('\u{FFFF}'), "{ch} draws as a missing character");
            assert_ne!(drawn(ch), drawn(' '), "{ch} draws as an empty cell");
        }
    }

    #[test]
    fn r130_a_character_the_font_lacks_is_a_hollow_box() {
        let hollow = drawn('日');
        assert_eq!(hollow[0], ".######.");
        assert_eq!(hollow[1], ".#....#.");
        for ch in ['☃', '😀', '\u{80}', '\u{10FFFF}'] {
            assert_eq!(drawn(ch), hollow, "{ch:?}");
        }
    }

    /// R262: the engine's own warnings have a long dash in them.
    #[test]
    fn r262_every_sign_has_a_picture_of_its_own() {
        for (n, (sign, _)) in SIGNS.iter().enumerate() {
            assert!(has(*sign));
            assert_ne!(drawn(*sign), drawn('☃'), "{sign}");
            assert!(SIGNS[..n].iter().all(|(other, _)| drawn(*other) != drawn(*sign)), "{sign}");
        }
        assert_eq!(drawn('—')[3], "########");
        assert_eq!(drawn('►')[1], ".##.....");
        assert!(!has('☃'));
    }

    #[test]
    fn every_ascii_character_keeps_its_picture() {
        for (i, picture) in BASIC_LEGACY.iter().enumerate() {
            let ch = char::from(i as u8);
            let want: Vec<String> = picture
                .iter()
                .map(|row| (0..8).map(|x| if row >> x & 1 != 0 { '#' } else { '.' }).collect())
                .collect();
            assert_eq!(drawn(ch), want, "{ch:?}");
        }
    }

    #[test]
    fn every_slot_fits_and_the_fractions_are_exact() {
        assert!(missing_slot() < COLUMNS * COLUMNS);
        let (offset, size) = cell_uv('A');
        let (x, y) = cell_origin('A');
        assert_eq!(offset.map(|v| v * ATLAS_PX as f32), [x as f32, y as f32]);
        assert_eq!(size.map(|v| v * ATLAS_PX as f32), [8.0, 8.0]);
    }
}
