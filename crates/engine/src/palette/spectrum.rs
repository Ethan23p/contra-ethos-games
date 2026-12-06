//! The spec box and slices through it: a palette's own gradients.
//!
//! The spec box (after CENSOR's) lays hue across and OKLCH lightness up, and
//! paints each point with the palette colour nearest to the most saturated
//! colour there (scaled by `saturation`). A limited palette carves it into
//! regions, and a line through the box crosses them in order: that run is a
//! gradient the palette already holds.
//!
//! A [`Slice`] is such a line, from a dark end to a light end, each a hue and a
//! lightness. Read it two ways:
//! - [`Slice::flat`]: only the palette's colours, each where the line crosses
//!   its region;
//! - [`Slice::smooth`]: the same colours blended in OKLab, each pure at the
//!   middle of its stretch.
//!
//! [`wave`] maps a value to a place on a slice: dark at the start, light half a
//! period later, dark again a period on.

use super::{Theme, oklab};

/// The lightness the spec box starts at. Below it a dark palette is all one colour.
pub const BOX_FLOOR: f32 = 0.2;

/// One end of a slice: a hue in degrees and an OKLCH lightness, 0–1.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct End {
    pub hue: f32,
    pub lightness: f32,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Slice {
    pub dark: End,
    pub light: End,
}

/// An OKLab point from OKLCH.
fn lab(l: f32, c: f32, h: f32) -> [f32; 3] {
    let h = h.to_radians();
    [l, c * h.cos(), c * h.sin()]
}

/// OKLab to sRGB, each channel 0–1, unclamped.
pub fn srgb_of(lab: [f32; 3]) -> [f32; 3] {
    let [l, a, b] = lab;
    let l_ = (l + 0.396_337_78 * a + 0.215_803_76 * b).powi(3);
    let m_ = (l - 0.105_561_346 * a - 0.063_854_17 * b).powi(3);
    let s_ = (l - 0.089_484_18 * a - 1.291_485_5 * b).powi(3);
    let lin = [
        4.076_741_7 * l_ - 3.307_711_6 * m_ + 0.230_969_94 * s_,
        -1.268_438 * l_ + 2.609_757_4 * m_ - 0.341_319_38 * s_,
        -0.004_196_086_3 * l_ - 0.703_418_6 * m_ + 1.707_614_7 * s_,
    ];
    lin.map(|c| if c <= 0.003_130_8 { 12.92 * c } else { 1.055 * c.max(0.0).powf(1.0 / 2.4) - 0.055 })
}

/// The most chroma sRGB can show at this lightness and hue.
pub fn max_chroma(l: f32, h: f32) -> f32 {
    let (mut lo, mut hi) = (0.0, 0.4);
    for _ in 0..16 {
        let c = (lo + hi) * 0.5;
        let inside = srgb_of(lab(l, c, h)).iter().all(|&x| (-1e-4..=1.0 + 1e-4).contains(&x));
        if inside { lo = c } else { hi = c }
    }
    lo
}

/// The OKLab point the spec box shows at hue `h` and lightness `l`.
pub fn box_point(h: f32, l: f32, saturation: f32) -> [f32; 3] {
    lab(l, max_chroma(l, h) * saturation, h)
}

impl Theme {
    /// The palette colour nearest an OKLab point.
    pub fn nearest(&self, point: [f32; 3]) -> usize {
        let d = |hex: u32| {
            let o = oklab(hex);
            (0..3).map(|i| (o[i] - point[i]).powi(2)).sum::<f32>()
        };
        (0..self.palette.swatches.len())
            .min_by(|&a, &b| d(self.palette.swatches[a].hex).total_cmp(&d(self.palette.swatches[b].hex)))
            .unwrap_or(0)
    }
}

/// How finely a slice is walked to find its runs.
const WALK: usize = 240;

impl Slice {
    pub fn new(dark: (f32, f32), light: (f32, f32)) -> Self {
        Self { dark: End { hue: dark.0, lightness: dark.1 }, light: End { hue: light.0, lightness: light.1 } }
    }

    /// The point `s` of the way along, as (hue, lightness). Hue takes the short way round.
    pub fn at(&self, s: f32) -> (f32, f32) {
        let dh = (self.light.hue - self.dark.hue + 540.0).rem_euclid(360.0) - 180.0;
        (
            (self.dark.hue + dh * s).rem_euclid(360.0),
            self.dark.lightness + (self.light.lightness - self.dark.lightness) * s,
        )
    }

    /// The palette colour (an index) the slice crosses `s` of the way along.
    pub fn flat(&self, t: &Theme, saturation: f32, s: f32) -> usize {
        let (h, l) = self.at(s.clamp(0.0, 1.0));
        t.nearest(box_point(h, l, saturation))
    }

    /// The colours the slice crosses, in order, each with the middle of its stretch (0–1).
    pub fn runs(&self, t: &Theme, saturation: f32) -> Vec<(usize, f32)> {
        let mut runs: Vec<(usize, f32, f32)> = Vec::new();
        for i in 0..=WALK {
            let s = i as f32 / WALK as f32;
            let c = self.flat(t, saturation, s);
            match runs.last_mut() {
                Some(last) if last.0 == c => last.2 = s,
                _ => runs.push((c, s, s)),
            }
        }
        runs.into_iter().map(|(c, a, b)| (c, (a + b) * 0.5)).collect()
    }

    /// The slice's colour `s` of the way along, blended in OKLab between the
    /// colours it crosses.
    pub fn smooth(&self, t: &Theme, saturation: f32, s: f32) -> [f32; 4] {
        smooth_along(t, &self.runs(t, saturation), s)
    }

    /// As a line of text: `dark-hue dark-lightness light-hue light-lightness`.
    pub fn text(&self) -> String {
        format!("{:.0} {:.2} {:.0} {:.2}", self.dark.hue, self.dark.lightness, self.light.hue, self.light.lightness)
    }

    pub fn parse(text: &str) -> Option<Self> {
        let n: Vec<f32> = text.split_whitespace().filter_map(|w| w.parse().ok()).collect();
        (n.len() == 4).then(|| Self::new((n[0], n[1]), (n[2], n[3])))
    }
}

/// The blend at `s` along precomputed [`Slice::runs`].
pub fn smooth_along(t: &Theme, runs: &[(usize, f32)], s: f32) -> [f32; 4] {
    let color = |i: usize| t.palette.swatches[i].color();
    let (Some(first), Some(last)) = (runs.first(), runs.last()) else { return [0.0, 0.0, 0.0, 1.0] };
    if s <= first.1 {
        return color(first.0);
    }
    for w in runs.windows(2) {
        let ((c0, m0), (c1, m1)) = (w[0], w[1]);
        if s <= m1 {
            let k = (s - m0) / (m1 - m0).max(1e-6);
            let (a, b) = (oklab(t.palette.swatches[c0].hex), oklab(t.palette.swatches[c1].hex));
            let [r, g, bl] = srgb_of(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k));
            return [r.clamp(0.0, 1.0), g.clamp(0.0, 1.0), bl.clamp(0.0, 1.0), 1.0];
        }
    }
    color(last.0)
}

/// Where value `v` (a power of two, 2 and up) sits on a slice, 0–1: dark at 2,
/// light `half_period` doublings later, dark again as many doublings on.
pub fn wave(v: u32, half_period: f32) -> f32 {
    wave_doublings(v.max(1).ilog2(), half_period)
}

/// [`wave`] for the value 2^`doublings`, so values past any integer type
/// still have a place on it.
pub fn wave_doublings(doublings: u32, half_period: f32) -> f32 {
    let steps = doublings.max(1) as f32 - 1.0;
    (1.0 - (std::f32::consts::PI * steps / half_period.max(0.1)).cos()) * 0.5
}
