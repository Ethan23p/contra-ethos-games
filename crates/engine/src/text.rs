//! Text as signed distance fields. The glyph atlas is baked at build time
//! (`atlas.rs`, run by `build.rs`), so it costs the page load nothing. The
//! shape shader draws glyphs exactly like shapes, so text gets the same crisp
//! edges, outlines and glow at any size.

use std::collections::HashMap;
use std::sync::LazyLock;

use glam::Vec2;

pub(crate) const FONT_BYTES: &[u8] = include_bytes!("../assets/Fredoka-SemiBold.ttf");

#[allow(clippy::type_complexity)]
mod baked {
    include!(concat!(env!("OUT_DIR"), "/atlas.rs"));
}
pub(crate) use baked::SPREAD;
use baked::{CAP_HEIGHT, GLYPHS, RASTER_PX};

#[derive(Clone, Copy, Debug)]
pub(crate) struct Glyph {
    /// Atlas rectangle, normalised: [u0, v0, u1, v1].
    pub uv: [f32; 4],
    /// Cell size in atlas pixels, padding included.
    pub size: Vec2,
    /// Cell top-left relative to the pen on the baseline, y down, atlas pixels.
    pub offset: Vec2,
    pub advance: f32,
}

pub(crate) struct Font {
    glyphs: HashMap<char, Glyph>,
    /// Height of a capital or a digit above the baseline, atlas pixels.
    pub cap_height: f32,
    pub atlas: &'static [u8],
    pub atlas_size: (u32, u32),
}

pub(crate) static FONT: LazyLock<Font> = LazyLock::new(Font::load);

impl Font {
    fn load() -> Self {
        let glyphs = GLYPHS
            .iter()
            .map(|&(ch, uv, size, offset, advance)| {
                (ch, Glyph { uv, size: Vec2::from(size), offset: Vec2::from(offset), advance })
            })
            .collect();
        let atlas = include_bytes!(concat!(env!("OUT_DIR"), "/atlas.bin"));
        Self { glyphs, cap_height: CAP_HEIGHT, atlas, atlas_size: baked::ATLAS_SIZE }
    }

    pub fn glyph(&self, ch: char) -> Option<&Glyph> {
        self.glyphs.get(&ch).or_else(|| self.glyphs.get(&'?'))
    }

    /// Width of `text` set at font size `px`.
    pub fn width(&self, text: &str, px: f32) -> f32 {
        text.chars().filter_map(|c| self.glyph(c)).map(|g| g.advance).sum::<f32>() * px / RASTER_PX
    }

    /// Atlas pixels to screen pixels at font size `px`.
    pub fn scale(px: f32) -> f32 {
        px / RASTER_PX
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_holds_digits() {
        let font = &*FONT;
        for c in '0'..='9' {
            let g = font.glyph(c).unwrap();
            assert!(g.size.x > 2.0 * SPREAD && g.advance > 0.0, "{c}");
        }
        // Digits are tabular, so numbers don't jiggle as they change.
        assert_eq!(font.width("1", 10.0), font.width("8", 10.0));
    }
}
