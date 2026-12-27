//! How blobs look: identical neighbours drawn as one goo, glimmer on the
//! peak, and the hand-rolled effects (pop, exclude, nova, spawn).

use std::collections::HashMap;
use std::f32::consts::{PI, TAU};
use std::sync::RwLock;

use blob::{Rng, Value};
use engine::glam::Vec2;
use engine::palette::{self, mix, role, spectrum};
use engine::{Goo, Shapes, number};

use crate::config::Config;

/// The palette Blob Merge draws in. The page's `<meta name="palette">` names it too.
pub const PALETTE: &str = "chasm";

// The roles Blob Merge draws in. Colours come from the current palette
// (`palettes/`), never from here.
pub const BG: &str = role::BACKGROUND;
pub const LINE: &str = role::LINE;
pub const DIM: &str = role::DIM;
pub const TEXT: &str = role::TEXT;
pub const GOLD: &str = role::GOLD;
const SHINE: &str = role::SHINE;
/// Digits: light or dark, whichever reads best on the blob.
const DIGITS: [&str; 2] = [role::TEXT, role::INK];
pub const RED: &str = role::DANGER;

/// A role's colour in the current palette.
pub fn rgb(role: &str) -> [f32; 4] {
    palette::color(role)
}

/// A role's colour in the current palette, at `alpha`.
pub fn rgba(role: &str, alpha: f32) -> [f32; 4] {
    palette::rgba(role, alpha)
}

/// How groups are coloured this game. Groups have no order, so each game draws
/// its own assignment: of the palette's slices when it has them (each group
/// follows its slice dark to light and back as values double, `spectrum::wave`),
/// else of the shared piece colours, lightening toward text as values grow.
struct Ramps {
    seed: u64,
    half_period: f32,
    smooth: bool,
    saturation: f32,
    /// The palette and saturation `runs` were walked for.
    walked: Option<(String, f32)>,
    /// Per group: the slice it follows and that slice's runs.
    runs: Vec<Vec<(usize, f32)>>,
    /// Per group with a slice: its base colour, the palette colour at the
    /// slice's middle. The ramp lies over it at `overlay` opacity.
    bases: Vec<usize>,
    overlay: f32,
    /// Per group, without slices: a position in the piece colours.
    pieces: Vec<usize>,
}

static RAMPS: RwLock<Ramps> = RwLock::new(Ramps {
    seed: 0,
    half_period: 5.0,
    smooth: true,
    saturation: 0.85,
    walked: None,
    runs: Vec::new(),
    bases: Vec::new(),
    overlay: 1.0,
    pieces: Vec::new(),
});

fn ramps() -> std::sync::RwLockWriteGuard<'static, Ramps> {
    RAMPS.write().unwrap_or_else(|e| e.into_inner())
}

/// Draws the groups' colours for a game from `seed`.
pub fn draw_group_colours(seed: u64) {
    let mut r = ramps();
    r.seed = seed;
    r.walked = None;
}

/// Takes the value-colour settings from the config; cheap to call every frame.
pub fn set_ramps(c: &Config) {
    let mut r = ramps();
    r.half_period = c.ramp_half_period;
    r.smooth = c.ramp_smooth;
    r.overlay = c.ramp_overlay;
    if r.saturation != c.ramp_saturation {
        r.saturation = c.ramp_saturation;
        r.walked = None;
    }
}

/// Walks the current palette's slices for this game's draw, if not yet done.
fn walk(r: &mut Ramps, t: &palette::Theme) {
    if r.walked.as_ref().is_some_and(|(name, sat)| *name == t.palette.name && *sat == r.saturation) {
        return;
    }
    let groups = blob::GROUPS as usize;
    r.pieces = palette::varied(role::PIECES, groups, r.seed);
    let slices = &t.palette.slices;
    r.runs = if slices.is_empty() {
        Vec::new()
    } else {
        // A shuffle of the slices, repeating past their count.
        let mut rng = Rng::new(r.seed ^ 0x51ce);
        let mut order: Vec<usize> = Vec::new();
        while order.len() < groups {
            let mut deck: Vec<usize> = (0..slices.len()).collect();
            for i in (1..deck.len()).rev() {
                deck.swap(i, rng.below(i + 1));
            }
            order.extend(deck);
        }
        order.truncate(groups);
        r.bases = order.iter().map(|&i| slices[i].flat(t, r.saturation, 0.5)).collect();
        order.iter().map(|&i| slices[i].runs(t, r.saturation)).collect()
    };
    r.walked = Some((t.palette.name.clone(), r.saturation));
}

pub fn blob_color(group: u8, value: Value) -> [f32; 4] {
    let t = palette::current();
    let mut r = ramps();
    walk(&mut r, &t);
    let g = group as usize;
    if let Some(runs) = r.runs.get(g) {
        let at = spectrum::wave_doublings(value.exp(), r.half_period);
        let ramp = if r.smooth {
            spectrum::smooth_along(&t, runs, at)
        } else {
            // The run whose stretch holds `at`: halfway between run middles.
            let i = runs.windows(2).take_while(|w| at > (w[0].1 + w[1].1) * 0.5).count();
            t.palette.swatches[runs[i].0].color()
        };
        let base = t.palette.swatches[r.bases[g]].color();
        return mix(base, ramp, r.overlay.clamp(0.0, 1.0));
    }
    // No slices: the piece colour, lightening toward text a step per doubling.
    let k = (value.exp() as f32 * 0.07).min(0.6);
    let pos = r.pieces.get(g).copied().unwrap_or(g);
    mix(t.nth(role::PIECES, pos), t.color(TEXT), k)
}

/// One blob as it draws this frame.
pub struct Drawn {
    pub id: u32,
    pub group: u8,
    pub value: Value,
    pub pos: Vec2,
    /// Drawn radius, effects included.
    pub r: f32,
    pub merging: Option<u32>,
}

/// The goo style for a blob. Gold marks the peak.
pub fn style(c: &Config, group: u8, value: Value, gold: bool, r: f32) -> Goo {
    let mut g =
        Goo { fill: blob_color(group, value), blend: r * c.blend, link_radius: r * c.link_width, ..Goo::default() };
    if gold && c.glimmer {
        g.sheen = c.glimmer_strength;
        g.sheen_color = rgb(SHINE);
    }
    g
}

/// A goo group: indices into the drawn blobs, and its tethers between them.
type Group = (Vec<usize>, Vec<(usize, usize)>);

/// Groups that draw as one goo: identical blobs within the blend of each
/// other, blobs merging together, and bonded pairs (with their tethers).
fn groups(blobs: &[Drawn], bonds: &[(u32, u32)], blend: f32) -> Vec<Group> {
    let mut parent: Vec<usize> = (0..blobs.len()).collect();
    fn root(p: &mut [usize], mut i: usize) -> usize {
        while p[i] != i {
            p[i] = p[p[i]];
            i = p[i];
        }
        i
    }
    let join = |p: &mut Vec<usize>, a: usize, b: usize| {
        let (ra, rb) = (root(p, a), root(p, b));
        p[ra.max(rb)] = ra.min(rb);
    };
    let index: HashMap<u32, usize> = blobs.iter().enumerate().map(|(i, b)| (b.id, i)).collect();
    for i in 0..blobs.len() {
        for j in i + 1..blobs.len() {
            let (a, b) = (&blobs[i], &blobs[j]);
            if a.group != b.group || a.value != b.value {
                continue;
            }
            let near = a.pos.distance(b.pos) - a.r - b.r < blend * (a.r + b.r) * 0.5;
            let merging = a.merging.is_some() && a.merging == b.merging;
            if near || merging {
                join(&mut parent, i, j);
            }
        }
    }
    let links: Vec<(usize, usize)> = bonds.iter().filter_map(|(x, y)| Some((*index.get(x)?, *index.get(y)?))).collect();
    for &(a, b) in &links {
        join(&mut parent, a, b);
    }
    let mut out: Vec<Group> = Vec::new();
    let mut slot: HashMap<usize, usize> = HashMap::new();
    for i in 0..blobs.len() {
        let r = root(&mut parent, i);
        let k = *slot.entry(r).or_insert_with(|| {
            out.push((Vec::new(), Vec::new()));
            out.len() - 1
        });
        out[k].0.push(i);
    }
    for (a, b) in links {
        let k = slot[&root(&mut parent, a)];
        let local = |i: usize| out[k].0.iter().position(|&m| m == i).unwrap();
        let link = (local(a), local(b));
        out[k].1.push(link);
    }
    out
}

/// Where the sheen band sits at `time`: it sweeps across in the first part
/// of each period and waits past the far edge for the rest, so the jump back
/// to the start always happens out of sight.
fn sweep(time: f32, period: f32, extent: f32) -> f32 {
    let u = (time / period.max(0.1)).fract();
    let e = extent + 1.0;
    const PASS: f32 = 0.4;
    if u < PASS {
        let x = u / PASS;
        -e + 2.0 * e * x * x * (3.0 - 2.0 * x)
    } else {
        e
    }
}

/// The field's blobs as goo, their values on top, and glimmer on the peak.
pub fn draw_field(s: &mut Shapes, c: &Config, blobs: &[Drawn], bonds: &[(u32, u32)], peak: Option<Value>, time: f32) {
    for (members, links) in groups(blobs, bonds, c.blend) {
        let first = &blobs[members[0]];
        let gold = Some(first.value) == peak;
        let mut st = style(c, first.group, first.value, gold, c.radius * c.drawn);
        if gold {
            let extent =
                members.iter().map(|&i| (blobs[i].pos.distance(first.pos) + blobs[i].r) / first.r).fold(1.0, f32::max);
            st.sheen_at = sweep(time, c.glimmer_period, extent);
        }
        let circles: Vec<(Vec2, f32)> = members.iter().map(|&i| (blobs[i].pos, blobs[i].r)).collect();
        s.goo(&circles, &links, &st);
    }
    for b in blobs {
        // Merging blobs fade their numbers as they flow together.
        let fade = if b.merging.is_some() { 0.3 } else { 1.0 };
        number(s, c, b.pos, b.r, blob_color(b.group, b.value), b.value, Some(b.value) == peak && c.glimmer, fade);
    }
    if c.glimmer {
        for b in blobs.iter().filter(|b| Some(b.value) == peak) {
            sparkles(s, b.id, b.pos, b.r, time, c.sparkles.max(0) as u32, c.glint_rate, c.glimmer_strength);
        }
    }
}

/// A lone blob, as in the launcher or the queue.
#[allow(clippy::too_many_arguments)]
pub fn draw_one(s: &mut Shapes, c: &Config, pos: Vec2, r: f32, group: u8, value: Value, gold: bool, time: f32) {
    let mut st = style(c, group, value, gold, r);
    if gold {
        st.sheen_at = sweep(time, c.glimmer_period, 1.0);
    }
    s.goo(&[(pos, r)], &[], &st);
    number(s, c, pos, r, blob_color(group, value), value, gold && c.glimmer, 1.0);
}

/// How the pool's `count` blobs split into centred rows, a blob `pitch` apart
/// within `width` (a pitch per blob): as few rows as fit, as even as they go, the longer ones first.
pub fn pool_rows(count: usize, width: f32, pitch: f32) -> Vec<usize> {
    let fit = ((width / pitch.max(1e-3)) as usize).max(1);
    let rows = count.div_ceil(fit);
    (0..rows).map(|i| count / rows + usize::from(i < count % rows)).collect()
}

/// The pool's values, lowest first, as plain blobs in no group's colour.
/// `rows` is from [`pool_rows`]; `top` is the middle of the first row's top edge.
pub fn draw_pool(s: &mut Shapes, c: &Config, pool: &[Value], rows: &[usize], top: Vec2, r: f32, pitch: f32) {
    // A grey from the background toward the text: every hue can be a group's.
    let mut fill = mix(rgb(BG), rgb(TEXT), 0.25);
    fill[3] = c.pool_opacity;
    let mut values = pool.iter();
    for (row, &n) in rows.iter().enumerate() {
        for (k, &value) in values.by_ref().take(n).enumerate() {
            let at = top + Vec2::new((k as f32 - (n as f32 - 1.0) * 0.5) * pitch, r + row as f32 * pitch);
            s.goo(&[(at, r)], &[], &Goo { fill, ..Goo::default() });
            number(s, c, at, r, fill, value, false, c.pool_opacity);
        }
    }
}

/// A blob's value in light or dark digits, whichever reads best on the blob,
/// with its outline and drop shadow in the other one, or gold on the peak.
/// The number fits the blob less the padding. Glyph outlines sit outside the
/// stroke.
#[allow(clippy::too_many_arguments)]
pub fn number(s: &mut Shapes, c: &Config, pos: Vec2, r: f32, fill: [f32; 4], value: Value, gold: bool, fade: f32) {
    let text = number::abbreviate(value);
    let size = s.text_size_in_circle(&text, r * (1.0 - c.digit_padding)).min(r * c.digit_max).max(0.0);
    let ink = palette::legible_on(fill, &DIGITS);
    let other = if ink == DIGITS[0] { DIGITS[1] } else { DIGITS[0] };
    let edge = if gold { GOLD } else { other };
    if c.digit_shadow > 0.0 {
        let at = pos + Vec2::new(c.digit_shadow_x, c.digit_shadow_y) * size;
        let width = if c.digit_outline > 0.0 { size * c.digit_outline_width } else { 0.0 };
        let color = rgba(edge, c.digit_shadow * fade);
        // The shadow takes the outline's footprint too, so it reads as one piece.
        s.text(at, size, &text, color).outline(width, color);
    }
    let digits = s.text(pos, size, &text, rgba(ink, 0.95 * fade));
    if c.digit_outline > 0.0 {
        digits.outline(size * c.digit_outline_width, rgba(edge, c.digit_outline * fade));
    }
}

/// How far through the warning a blob is after `t` s outside the rim, 0 to 1,
/// or `None` while it could still be a launch crossing in.
pub fn warning(c: &Config, t: f32) -> Option<f32> {
    (t >= c.warn_after).then(|| ((t - c.warn_after) / (c.grace - c.warn_after).max(1e-3)).min(1.0))
}

/// A ring that closes on a blob outside the rim, reaching it as the grace ends.
pub fn warning_ring(s: &mut Shapes, c: &Config, pos: Vec2, r: f32, t: f32) {
    let Some(k) = warning(c, t).filter(|_| c.warn_ring > 0.0) else { return };
    let fade = ((t - c.warn_after) / 0.25).min(1.0);
    let size = r * (1.0 + (c.warn_ring_size - 1.0) * (1.0 - k));
    s.circle(pos, size, rgba(BG, 0.0)).outline(r * c.warn_ring_width, rgba(RED, c.warn_ring * fade * (0.5 + 0.5 * k)));
}

/// The seconds left, large over the field; each one lands bright and dims.
pub fn countdown(s: &mut Shapes, c: &Config, centre: Vec2, left: f32) {
    if left > c.warn_from as f32 || c.warn_count <= 0.0 {
        return;
    }
    let beat = left.fract();
    let beat = if beat == 0.0 { 1.0 } else { beat };
    let text = (left.ceil() as u32).to_string();
    s.text(centre, c.rim * 0.9, &text, rgba(RED, c.warn_count * (0.5 + 0.5 * beat)));
}

/// A red glow in from the screen's edges, `reach` px deep. Drawn in pixels.
pub fn edge_glow(s: &mut Shapes, size: Vec2, reach: f32, alpha: f32) {
    // Two depths layered, since one linear falloff ends in a visible line.
    for (reach, alpha) in [(reach, alpha * 0.5), (reach * 0.45, alpha * 0.5)] {
        let color = rgba(RED, alpha);
        // Each strip fades over its own width, and overruns the corners so its
        // ends don't fade with it.
        let (across, down) = (Vec2::new(size.x + 2.0 * reach, reach), Vec2::new(reach, size.y + 2.0 * reach));
        s.rect(Vec2::new(size.x * 0.5, 0.0), across, color).soft(reach);
        s.rect(Vec2::new(size.x * 0.5, size.y), across, color).soft(reach);
        s.rect(Vec2::new(0.0, size.y * 0.5), down, color).soft(reach);
        s.rect(Vec2::new(size.x, size.y * 0.5), down, color).soft(reach);
    }
}

fn hash(a: u32, b: u32, c: u32) -> f32 {
    let mut x = (a as u64) << 40 ^ (b as u64) << 20 ^ c as u64;
    x = x.wrapping_add(0x9e37_79b9_7f4a_7c15);
    x = (x ^ (x >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// Glints that twinkle on a blob. Each slot lives a cycle at a time and moves
/// only between cycles, while it's dark, so nothing ever pops. `rate` is
/// glints per second for one slot; the others run a little slower, so they
/// never fall into step.
#[allow(clippy::too_many_arguments)]
fn sparkles(s: &mut Shapes, id: u32, pos: Vec2, r: f32, time: f32, count: u32, rate: f32, strength: f32) {
    for slot in 0..count {
        let period = (1.0 + 0.25 * slot as f32) / rate.max(0.01);
        let t = time / period + hash(id, slot, 0);
        let (n, u) = (t.floor(), t.fract());
        const LIT: f32 = 0.45;
        if u >= LIT {
            continue;
        }
        let w = (PI * u / LIT).sin().powi(2);
        let n = n as i64 as u32;
        let at = pos + Vec2::from_angle(hash(id, slot, n * 2 + 1) * TAU) * r * (0.2 + 0.55 * hash(id, slot, n * 2 + 2));
        star(s, at, r * 0.4 * w, 0.8 * u, rgba(SHINE, strength.min(1.0) * w));
    }
}

/// A four-point glint: two crossed slivers and a soft core.
pub fn star(s: &mut Shapes, at: Vec2, size: f32, angle: f32, color: [f32; 4]) {
    if size <= 0.01 {
        return;
    }
    for k in [0.0, PI * 0.5] {
        s.rect(at, Vec2::new(size * 2.0, size * 0.16), color).corner(size * 0.08).soft(size * 0.1).rotate(angle + k);
    }
    s.circle(at, size * 0.35, color).soft(size * 0.5);
}

/// An excluded blob `k` of the way through leaving: it deflates as it greys out.
pub fn leaving(s: &mut Shapes, c: &Config, at: Vec2, r: f32, group: u8, value: Value, k: f32) {
    let color = grey(blob_color(group, value), k);
    let mut st = style(c, group, value, false, r);
    st.fill = [color[0], color[1], color[2], 1.0 - k * k];
    s.goo(&[(at, r * (1.0 - k * k).max(0.0))], &[], &st);
}

/// The last blob of a nova during its freeze, `k` of the way to bursting: it
/// swells and brightens.
pub fn charging(s: &mut Shapes, c: &Config, at: Vec2, r: f32, group: u8, value: Value, k: f32) {
    let r = r * (1.0 + 0.25 * k * k);
    let glow = gold();
    s.circle(at, r * (1.1 + 0.5 * k), [glow[0], glow[1], glow[2], c.nova_glow * (0.25 + 0.5 * k)]).soft(r * 0.8);
    let mut st = style(c, group, value, false, r);
    st.fill = mix(st.fill, shine(), 0.75 * k * k * c.nova_glow);
    s.goo(&[(at, r)], &[], &st);
    number(s, c, at, r, blob_color(group, value), value, false, 1.0 - k * k * c.nova_glow);
}

/// A nova's rays: slivers of light turning around `at`, out to `reach`.
pub fn rays(s: &mut Shapes, at: Vec2, reach: f32, turn: f32, alpha: f32) {
    const COUNT: usize = 14;
    if alpha <= 0.0 || reach <= 0.0 {
        return;
    }
    for k in 0..COUNT {
        let angle = turn + TAU * k as f32 / COUNT as f32;
        // Long and short by turns, so it reads as a burst and not a wheel.
        let long = reach * if k % 2 == 0 { 1.0 } else { 0.62 };
        let color = if k % 2 == 0 { gold() } else { shine() };
        // Layered lengths fade each ray toward its tip.
        for (part, width) in [(1.0, 0.035), (0.7, 0.05), (0.42, 0.06)] {
            let (len, wide) = (long * part, reach * width);
            let color = [color[0], color[1], color[2], alpha * 0.45];
            s.rect(at + Vec2::from_angle(angle) * len * 0.5, Vec2::new(len, wide), color)
                .corner(wide * 0.5)
                .soft(wide * 0.8)
                .rotate(angle);
        }
    }
}

/// The stroke crossing out an excluded blob, `k` of the way across it.
pub fn strike(s: &mut Shapes, at: Vec2, r: f32, k: f32, alpha: f32) {
    if k <= 0.0 || alpha <= 0.0 {
        return;
    }
    let dir = Vec2::from_angle(-PI * 0.25);
    let (from, len) = (at - dir * r * 1.3, r * 2.6 * k.min(1.0));
    let mid = from + dir * len * 0.5;
    s.rect(mid, Vec2::new(len + r * 0.1, r * 0.34), rgba(BG, alpha)).corner(r * 0.17).rotate(-PI * 0.25);
    s.rect(mid, Vec2::new(len, r * 0.18), rgba(TEXT, alpha)).corner(r * 0.09).rotate(-PI * 0.25);
}

/// How far a shake `amount` strong moves things, `t` s after it starts.
pub fn shake(amount: f32, t: f32) -> Vec2 {
    if amount <= 0.0 || t <= 0.0 {
        return Vec2::ZERO;
    }
    amount * (-7.0 * t).exp() * Vec2::new((71.0 * t).sin(), (89.0 * t).sin())
}

/// How a blob came to be, for its entrance.
#[derive(Clone, Copy)]
pub enum Birth {
    /// Made by a merge: it lands big and wobbles to size.
    Pop,
    /// Seeded: it grows in after `delay`.
    Spawn { delay: f32 },
}

impl Birth {
    /// Drawn size as a fraction of full, `t` seconds after birth.
    pub fn scale(self, t: f32, wobble: f32) -> f32 {
        match self {
            Birth::Pop => 1.0 + wobble * (-7.0 * t).exp() * (22.0 * t).cos(),
            Birth::Spawn { delay } => {
                let x = ((t - delay) / 0.34).clamp(0.0, 1.0);
                // Ease out with a little overshoot.
                let (c1, c3) = (1.70158, 2.70158);
                1.0 + c3 * (x - 1.0).powi(3) + c1 * (x - 1.0).powi(2)
            }
        }
    }

    pub fn done(self, t: f32) -> bool {
        match self {
            Birth::Pop => t > 1.0,
            Birth::Spawn { delay } => t > delay + 0.4,
        }
    }
}

/// A droplet thrown off by a merge, an exclusion or a nova.
pub struct Drop {
    pos: Vec2,
    vel: Vec2,
    r: f32,
    color: [f32; 4],
    born: f32,
    life: f32,
    /// Drawn as a glint rather than a droplet.
    glint: bool,
}

pub struct Drops(pub Vec<Drop>);

impl Drops {
    /// `count` droplets from `at`, at speeds in `speed`, sized as a fraction
    /// of `r`.
    #[allow(clippy::too_many_arguments)]
    pub fn burst(
        &mut self,
        rng: &mut Rng,
        at: Vec2,
        r: f32,
        count: usize,
        speed: (f32, f32),
        size: (f32, f32),
        color: [f32; 4],
        now: f32,
        life: f32,
    ) {
        let turn = rng.unit() as f32 * TAU;
        for k in 0..count {
            let a = turn + TAU * (k as f32 + 0.6 * rng.unit() as f32) / count.max(1) as f32;
            let dir = Vec2::from_angle(a);
            let v = speed.0 + (speed.1 - speed.0) * rng.unit() as f32;
            self.0.push(Drop {
                pos: at + dir * r * 0.6,
                vel: dir * v,
                r: r * (size.0 + (size.1 - size.0) * rng.unit() as f32),
                color,
                born: now,
                life: life * (0.75 + 0.5 * rng.unit() as f32),
                glint: false,
            });
        }
    }

    /// `count` glints flung out from `at`, some gold and some bright.
    pub fn glints(&mut self, rng: &mut Rng, at: Vec2, r: f32, count: usize, now: f32) {
        let first = self.0.len();
        self.burst(rng, at, r, count, (180.0, 1100.0), (0.2, 0.5), gold(), now, 1.1);
        for (k, d) in self.0[first..].iter_mut().enumerate() {
            d.glint = true;
            if k % 2 == 0 {
                d.color = shine();
            }
        }
    }

    pub fn step(&mut self, dt: f32, now: f32) {
        for d in &mut self.0 {
            d.pos += d.vel * dt;
            d.vel *= (-4.0 * dt).exp();
        }
        self.0.retain(|d| now - d.born < d.life);
    }

    /// While the game is `frozen`, what the freeze's own events threw stays
    /// hidden; it flies when the game moves again.
    pub fn draw(&self, s: &mut Shapes, now: f32, frozen: bool) {
        for d in self.0.iter().filter(|d| !frozen || d.born < now) {
            let k = ((now - d.born) / d.life).clamp(0.0, 1.0);
            let mut color = d.color;
            color[3] *= (1.0 - k).min(0.3) / 0.3;
            if d.glint {
                // Twinkles as it goes.
                let twinkle = 0.65 + 0.35 * (now * 30.0 + d.r * 40.0).sin();
                star(s, d.pos, d.r * (1.0 - k) * twinkle * 1.6, 2.5 * k, color);
                continue;
            }
            let goo = Goo { fill: color, ..Goo::default() };
            s.goo(&[(d.pos, d.r * (1.0 - k).powf(0.6))], &[], &goo);
        }
    }
}

/// Fades a colour `k` of the way toward the dim role (an excluded or departing blob).
pub fn grey(color: [f32; 4], k: f32) -> [f32; 4] {
    mix(color, rgb(DIM), k)
}

pub fn gold() -> [f32; 4] {
    rgb(GOLD)
}

pub fn shine() -> [f32; 4] {
    rgb(SHINE)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pool_rows_hold_every_value_and_stay_even() {
        assert_eq!(pool_rows(3, 100.0, 10.0), [3]);
        assert_eq!(pool_rows(10, 100.0, 10.0), [10]);
        assert_eq!(pool_rows(11, 100.0, 10.0), [6, 5]);
        assert_eq!(pool_rows(26, 100.0, 10.0), [9, 9, 8]);
        // Narrower than one blob still places them all.
        assert_eq!(pool_rows(2, 5.0, 10.0), [1, 1]);
    }
}
