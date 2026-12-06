//! The glyph atlas, baked when the engine is built (see `build.rs`): the
//! embedded font is rasterised finely, each glyph turned into a signed
//! distance field, averaged down to atlas resolution, and the fields packed
//! into one single-channel atlas. Doing it at build time costs the page load
//! nothing, so the fields can be as fine as looks best.
//!
//! This file is shared: `build.rs` includes it to bake, and the engine's tests
//! include it to check it. It uses only `std` and fontdue.

/// Size the glyphs are drawn at in the atlas. Text stays sharp well above
/// this, because the field is interpolated, not the pixels.
pub const RASTER_PX: f32 = 64.0;
/// Glyphs are rasterised this many times finer than the atlas, and their
/// distance fields averaged down to it. A field taken straight from a 64 px
/// bitmap follows the bitmap's pixel steps, which show as jagged edges once
/// text is drawn large; from a finer bitmap the edge is smooth to a fraction
/// of an atlas pixel.
pub const SUPERSAMPLE: usize = 8;
/// How far, in atlas pixels, the field reaches either side of a glyph's edge.
/// This bounds the widest outline or glow text can have, at RASTER_PX.
pub const SPREAD: f32 = 8.0;
const ATLAS_WIDTH: usize = 1024;

/// Every character the atlas holds.
pub fn charset() -> impl Iterator<Item = char> {
    (' '..='~').chain(['×', '·', '…', '–'])
}

/// One glyph's place in the atlas.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Baked {
    pub ch: char,
    /// Atlas rectangle, normalised: [u0, v0, u1, v1].
    pub uv: [f32; 4],
    /// Cell size in atlas pixels, padding included.
    pub size: [f32; 2],
    /// Cell top-left relative to the pen on the baseline, y down, atlas pixels.
    pub offset: [f32; 2],
    pub advance: f32,
}

pub struct Atlas {
    pub glyphs: Vec<Baked>,
    /// Height of a capital or a digit above the baseline, atlas pixels.
    pub cap_height: f32,
    pub pixels: Vec<u8>,
    pub size: (u32, u32),
}

pub fn bake(font_bytes: &[u8]) -> Atlas {
    let font = fontdue::Font::from_bytes(font_bytes, fontdue::FontSettings::default()).expect("embedded font");
    let (pad, ss) = (SPREAD as usize, SUPERSAMPLE);

    let mut fields = Vec::new();
    for ch in charset() {
        let (m, coverage) = font.rasterize(ch, RASTER_PX * ss as f32);
        // Atlas cells: the glyph's fine bitmap padded by SPREAD atlas pixels,
        // rounded up to whole atlas pixels.
        let (w, h) = (m.width.div_ceil(ss) + 2 * pad, m.height.div_ceil(ss) + 2 * pad);
        let field = distance_field(&coverage, m.width, m.height, pad, w, h);
        let fine = |v: i32| v as f32 / ss as f32;
        let offset = [fine(m.xmin) - SPREAD, -fine(m.ymin + m.height as i32) - SPREAD];
        fields.push((ch, w, h, field, offset, m.advance_width / ss as f32));
    }

    // Shelf packing, tallest first so rows waste little.
    fields.sort_by_key(|f| (std::cmp::Reverse(f.2), f.0));
    let (mut x, mut y, mut row) = (0, 0, 0);
    let mut placed = Vec::with_capacity(fields.len());
    for (ch, w, h, field, offset, advance) in fields {
        if x + w > ATLAS_WIDTH {
            (x, y, row) = (0, y + row + 1, 0);
        }
        placed.push((ch, x, y, w, h, field, offset, advance));
        x += w + 1;
        row = row.max(h);
    }
    let height = y + row;

    let mut pixels = vec![0u8; ATLAS_WIDTH * height];
    let mut glyphs = Vec::new();
    let (aw, ah) = (ATLAS_WIDTH as f32, height as f32);
    for (ch, x, y, w, h, field, offset, advance) in placed {
        for row in 0..h {
            pixels[(y + row) * ATLAS_WIDTH + x..][..w].copy_from_slice(&field[row * w..][..w]);
        }
        let uv = [x as f32 / aw, y as f32 / ah, (x + w) as f32 / aw, (y + h) as f32 / ah];
        glyphs.push(Baked { ch, uv, size: [w as f32, h as f32], offset, advance });
    }

    // Tabular digits: each takes the widest digit's advance and sits centred
    // in it, so a changing number doesn't shift its neighbours.
    let widest = glyphs.iter().filter(|g| g.ch.is_ascii_digit()).map(|g| g.advance).fold(0.0, f32::max);
    for g in glyphs.iter_mut().filter(|g| g.ch.is_ascii_digit()) {
        g.offset[0] += (widest - g.advance) * 0.5;
        g.advance = widest;
    }

    let cap_height = font.metrics('8', RASTER_PX).height as f32;
    Atlas { glyphs, cap_height, pixels, size: (ATLAS_WIDTH as u32, height as u32) }
}

/// Turns a fine coverage bitmap (`w` × `h`, SUPERSAMPLE times the atlas
/// resolution) into an `aw` × `ah` atlas cell holding its distance field,
/// padded by `pad` atlas pixels. Encoded so 0.5 is the edge and each unit of
/// 1/255 is SPREAD*2/255 atlas pixels (inside is brighter).
fn distance_field(coverage: &[u8], w: usize, h: usize, pad: usize, aw: usize, ah: usize) -> Vec<u8> {
    let ss = SUPERSAMPLE;
    let (fw, fh, fpad) = (aw * ss, ah * ss, pad * ss);
    let mut mask = vec![false; fw * fh];
    for y in 0..h {
        for x in 0..w {
            mask[(y + fpad) * fw + x + fpad] = coverage[y * w + x] >= 128;
        }
    }
    let inside = |x: usize, y: usize| mask[y * fw + x];
    let to_inside = squared_edt(fw, fh, inside);
    let to_outside = squared_edt(fw, fh, |x, y| !inside(x, y));

    // Each atlas pixel averages the signed distance over its fine pixels.
    let mut field = vec![0u8; aw * ah];
    for (i, out) in field.iter_mut().enumerate() {
        let (ax, ay) = (i % aw, i / aw);
        let mut sum = 0.0;
        for y in ay * ss..(ay + 1) * ss {
            for x in ax * ss..(ax + 1) * ss {
                let j = y * fw + x;
                // Half a pixel puts the edge between the last inside and first outside pixel.
                sum += if inside(x, y) { 0.5 - to_outside[j].sqrt() } else { to_inside[j].sqrt() - 0.5 };
            }
        }
        let d = sum / (ss * ss * ss) as f32;
        *out = ((0.5 - d / (2.0 * SPREAD)).clamp(0.0, 1.0) * 255.0).round() as u8;
    }
    field
}

/// Squared Euclidean distance from every pixel to the nearest pixel where
/// `feature` holds (Felzenszwalb and Huttenlocher, separable in x and y).
fn squared_edt(w: usize, h: usize, feature: impl Fn(usize, usize) -> bool) -> Vec<f32> {
    const FAR: f32 = 1e20;
    let mut grid: Vec<f32> = (0..w * h).map(|i| if feature(i % w, i / w) { 0.0 } else { FAR }).collect();
    let n = w.max(h);
    let (mut f, mut d, mut v, mut z) = (vec![0.0; n], vec![0.0; n], vec![0usize; n], vec![0.0; n + 1]);
    for x in 0..w {
        for y in 0..h {
            f[y] = grid[y * w + x];
        }
        edt_1d(&f[..h], &mut d, &mut v, &mut z);
        for y in 0..h {
            grid[y * w + x] = d[y];
        }
    }
    for y in 0..h {
        f[..w].copy_from_slice(&grid[y * w..][..w]);
        edt_1d(&f[..w], &mut d, &mut v, &mut z);
        grid[y * w..][..w].copy_from_slice(&d[..w]);
    }
    grid
}

/// One-dimensional squared distance transform: the lower envelope of parabolas.
fn edt_1d(f: &[f32], d: &mut [f32], v: &mut [usize], z: &mut [f32]) {
    let n = f.len();
    let sq = |q: usize| (q * q) as f32;
    let mut k = 0;
    v[0] = 0;
    z[0] = f32::NEG_INFINITY;
    z[1] = f32::INFINITY;
    for q in 1..n {
        let intersect = |p: usize| ((f[q] + sq(q)) - (f[p] + sq(p))) / (2.0 * (q - p) as f32);
        // z[0] is -inf, so this never runs past the first parabola.
        let mut s = intersect(v[k]);
        while s <= z[k] {
            k -= 1;
            s = intersect(v[k]);
        }
        k += 1;
        v[k] = q;
        z[k] = s;
        z[k + 1] = f32::INFINITY;
    }
    k = 0;
    for (q, out) in d.iter_mut().enumerate().take(n) {
        while z[k + 1] < q as f32 {
            k += 1;
        }
        let dq = q as f32 - v[k] as f32;
        *out = dq * dq + f[v[k]];
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn edt_matches_brute_force() {
        let (w, h) = (13, 9);
        let feature = |x: usize, y: usize| (x == 3 && y == 2) || (x == 10 && y == 7);
        let fast = squared_edt(w, h, feature);
        for y in 0..h {
            for x in 0..w {
                let brute = [(3.0, 2.0), (10.0, 7.0)]
                    .iter()
                    .map(|&(fx, fy): &(f32, f32)| (x as f32 - fx).powi(2) + (y as f32 - fy).powi(2))
                    .fold(f32::MAX, f32::min);
                assert_eq!(fast[y * w + x], brute, "at ({x}, {y})");
            }
        }
    }
}
