//! Colour palettes. Every colour a game draws comes from a palette, through a role.
//!
//! Four layers, so swapping a palette only touches the first:
//!
//! 1. **Palette:** a `.hex` file exactly as Lospec exports it, in `palettes/`.
//! 2. **Names and tag scores:** each colour is measured in OKLCH. That gives its
//!    canonical name (`chasm.cyan-78`: hue family, then perceptual lightness out of
//!    100) and its scores on the three tags: lightness, chroma and hue. A sidecar
//!    `<name>.tags` file can add nicknames, nudge a score, or pin a role by hand.
//! 3. **Roles:** one vocabulary for all palettes (`palettes/roles`). Each role is a
//!    scoring rule, a target and a weight per tag; the colour that fits best wins.
//! 4. **Derivations:** transparency and mixing two colours ([`mix`], [`with_alpha`]).
//!
//! Code names roles, never colours: `theme.color(role::DANGER)`.
//!
//! **The fewest tags, each carrying a score.** It's easy to blur "a distinct tag"
//! with "a different score on the same tag": `lightness: high` is a score, not a
//! `light` tag, and warm or cool is a region of hue, not a tag. A new tag joins only
//! when lightness, chroma and hue can't express something.

use std::sync::{Arc, RwLock};

mod chip;
mod controls;
mod report;
mod roles;
pub mod spectrum;

pub use chip::chip;
pub(crate) use controls::{controls, header};
pub use report::report;
pub use roles::{Roles, Rule, Tag, Term, Theme};

/// Chroma at which the chroma score reaches 1. sRGB's most vivid colours sit
/// around 0.25–0.32 in OKLCH; palettes rarely go past this.
pub const CHROMA_FULL: f32 = 0.25;
/// Below this OKLCH chroma a colour is named grey: its hue is too faint to name.
pub const GREY_CHROMA: f32 = 0.03;

/// The names of the shared roles, so code can't misspell one. A test checks each
/// is defined in `palettes/roles`.
pub mod role {
    pub const BACKGROUND: &str = "background";
    pub const SURFACE: &str = "surface";
    pub const LINE: &str = "line";
    pub const TEXT: &str = "text";
    pub const DIM: &str = "dim";
    pub const ACCENT: &str = "accent";
    pub const DANGER: &str = "danger";
    pub const GOLD: &str = "gold";
    pub const INK: &str = "ink";
    /// Board cells and other wells set into the background.
    pub const CELL: &str = "cell";
    /// Highlights: a sheen, a glint, a glow.
    pub const SHINE: &str = "shine";
    /// A sequence: the colours of game pieces, dice values and blob groups alike.
    pub const PIECES: &str = "pieces";

    pub const ALL: &[&str] = &[BACKGROUND, SURFACE, LINE, TEXT, DIM, ACCENT, DANGER, GOLD, INK, CELL, SHINE, PIECES];
}

/// The shared role rules, compiled in.
pub const ROLES: &str = include_str!("../../../../palettes/roles");

/// Every palette shipped with the engine: (name, `.hex` text, `.tags` text).
/// The legacy palettes are each game's colours from before the palette system,
/// kept so the move onto roles can be checked without a change on screen.
const BUILTIN: &[(&str, &str, &str)] = &[
    ("chasm", include_str!("../../../../palettes/chasm.hex"), include_str!("../../../../palettes/chasm.tags")),
    (
        "dice-legacy",
        include_str!("../../../../palettes/dice-legacy.hex"),
        include_str!("../../../../palettes/dice-legacy.tags"),
    ),
    (
        "blob-legacy",
        include_str!("../../../../palettes/blob-legacy.hex"),
        include_str!("../../../../palettes/blob-legacy.tags"),
    ),
];

/// The shipped palettes, parsed.
pub fn builtin() -> Vec<Palette> {
    BUILTIN.iter().map(|(name, hex, tags)| Palette::parse(name, hex, tags).expect("shipped palettes parse")).collect()
}

/// A shipped palette's theme under the shared roles.
pub fn theme(name: &str) -> Theme {
    let palette = builtin().into_iter().find(|p| p.name == name).unwrap_or_else(|| panic!("no palette {name:?}"));
    Theme::resolve(palette, &Roles::parse(ROLES).expect("shipped roles parse"))
}

static CURRENT: RwLock<Option<Arc<Theme>>> = RwLock::new(None);

/// Makes the named shipped palette the one everything draws in. Chasm until set.
pub fn use_palette(name: &str) {
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(theme(name)));
}

/// The theme everything draws in now.
pub fn current() -> Arc<Theme> {
    if let Some(t) = CURRENT.read().unwrap_or_else(|e| e.into_inner()).as_ref() {
        return t.clone();
    }
    let t = Arc::new(theme("chasm"));
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(t.clone());
    t
}

/// Pins `role` to the given swatches in the current palette, or back to its
/// rule with `None`, and resolves the roles again. Lasts until the page reloads;
/// copy the pins into the palette's `.tags` file to keep them.
pub fn set_pin(role: &str, picks: Option<Vec<usize>>) {
    let t = current();
    let mut palette = t.palette.clone();
    palette.pins.retain(|(r, _)| r != role);
    if let Some(picks) = picks {
        palette.pins.push((role.to_string(), picks));
    }
    let theme = Theme::resolve(palette, &t.roles);
    *CURRENT.write().unwrap_or_else(|e| e.into_inner()) = Some(Arc::new(theme));
}

/// The current palette's pins as `.tags` lines, by canonical name.
pub fn pins_text() -> String {
    let t = current();
    let p = &t.palette;
    let lines: Vec<String> = p
        .pins
        .iter()
        .map(|(role, picks)| {
            let names: Vec<&str> = picks.iter().map(|&i| p.swatches[i].name.as_str()).collect();
            format!("pin {role} {}", names.join(" "))
        })
        .collect();
    lines.join("\n")
}

/// A role's colour in the current palette, for egui (the config panel).
pub fn egui_color(role: &str, alpha: f32) -> egui::Color32 {
    let [r, g, b, a] = rgba(role, alpha).map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
    egui::Color32::from_rgba_unmultiplied(r, g, b, a)
}

/// A role's colour in the current palette.
pub fn color(role: &str) -> [f32; 4] {
    current().color(role)
}

/// A role's colour in the current palette, at `alpha`.
pub fn rgba(role: &str, alpha: f32) -> [f32; 4] {
    current().rgba(role, alpha)
}

/// The `i`th colour of a sequence role in the current palette, wrapping.
pub fn nth(role: &str, i: usize) -> [f32; 4] {
    current().nth(role, i)
}

/// `n` positions in a sequence role of the current palette, drawn for
/// variety: see [`Theme::varied`].
pub fn varied(role: &str, n: usize, seed: u64) -> Vec<usize> {
    current().varied(role, n, seed)
}

/// A colour in OKLCH: perceptual lightness 0–1, chroma 0–~0.37, hue in degrees.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Oklch {
    pub l: f32,
    pub c: f32,
    pub h: f32,
}

/// A colour's scores on the three tags.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scores {
    /// 0 (black) to 1 (white): OKLCH lightness.
    pub lightness: f32,
    /// 0 (grey) to 1 (most vivid): OKLCH chroma over [`CHROMA_FULL`].
    pub chroma: f32,
    /// Degrees, 0–360: OKLCH hue. Faint for low chroma; rules weigh it by chroma.
    pub hue: f32,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Swatch {
    /// Position in the `.hex` file, from 0.
    pub index: usize,
    pub hex: u32,
    /// Canonical name without the palette prefix, e.g. `cyan-78`.
    pub name: String,
    pub nickname: Option<String>,
    pub oklch: Oklch,
    pub scores: Scores,
}

impl Swatch {
    pub fn color(&self) -> [f32; 4] {
        crate::rgb(self.hex)
    }

    /// `#5fc9e7`.
    pub fn hex_string(&self) -> String {
        format!("#{:06x}", self.hex)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Palette {
    pub name: String,
    pub swatches: Vec<Swatch>,
    /// Roles pinned by hand in the `.tags` file: role and the swatches it takes.
    pub pins: Vec<(String, Vec<usize>)>,
    /// Slices through the spec box from the `.tags` file, in order: the value
    /// ramps of Blob Merge's groups ([`spectrum`]).
    pub slices: Vec<spectrum::Slice>,
}

impl Palette {
    /// Parses a Lospec `.hex` (one `rrggbb` per line) and its `.tags` sidecar,
    /// which may be empty. Sidecar lines, `#` for comments:
    ///
    /// - `grey-32 nickname abyss`
    /// - `cyan-62 lightness 0.55` (also `chroma`, `hue`): overrides a score
    /// - `pin danger magenta-72` or `pin pieces yellow-90 cyan-78 …`
    /// - `slice 1 182 0.44 178 0.69`: a spec-box slice, dark hue and lightness,
    ///   then light hue and lightness, as the gallery's Copy slices gives it
    ///
    /// Colours are referred to by canonical name, nickname or 1-based position.
    pub fn parse(name: &str, hex: &str, tags: &str) -> Result<Self, String> {
        let mut swatches = Vec::new();
        for (n, line) in hex.lines().enumerate() {
            let line = line.trim().trim_start_matches('#');
            if line.is_empty() {
                continue;
            }
            let value = u32::from_str_radix(line, 16)
                .ok()
                .filter(|_| line.len() == 6)
                .ok_or_else(|| format!("{name}.hex line {}: {line:?} isn't rrggbb", n + 1))?;
            let oklch = oklch(value);
            let scores = Scores { lightness: oklch.l, chroma: (oklch.c / CHROMA_FULL).min(1.0), hue: oklch.h };
            let index = swatches.len();
            swatches.push(Swatch { index, hex: value, name: String::new(), nickname: None, oklch, scores });
        }
        if swatches.is_empty() {
            return Err(format!("{name}.hex has no colours"));
        }
        name_swatches(&mut swatches);
        let mut palette = Self { name: name.to_string(), swatches, pins: Vec::new(), slices: Vec::new() };
        for (n, line) in tags.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            palette.apply_tag_line(line).map_err(|e| format!("{name}.tags line {}: {e}", n + 1))?;
        }
        Ok(palette)
    }

    fn apply_tag_line(&mut self, line: &str) -> Result<(), String> {
        let words: Vec<&str> = line.split_whitespace().collect();
        if words[0] == "slice" {
            let slice = spectrum::Slice::parse(&words[2..].join(" ")).ok_or("slice needs n, then four numbers")?;
            self.slices.push(slice);
            return Ok(());
        }
        if words[0] == "pin" {
            let [_, role, colours @ ..] = &words[..] else { return Err("pin needs a role".into()) };
            let picks =
                colours.iter().map(|c| self.find(c).ok_or(format!("no colour {c:?}"))).collect::<Result<_, _>>()?;
            self.pins.push((role.to_string(), picks));
            return Ok(());
        }
        let [colour, key, value] = &words[..] else { return Err(format!("can't read {line:?}")) };
        let i = self.find(colour).ok_or(format!("no colour {colour:?}"))?;
        let number = || value.parse::<f32>().map_err(|_| format!("{value:?} isn't a number"));
        let s = &mut self.swatches[i];
        match *key {
            "nickname" => s.nickname = Some(value.to_string()),
            "lightness" => s.scores.lightness = number()?,
            "chroma" => s.scores.chroma = number()?,
            "hue" => s.scores.hue = number()?,
            _ => return Err(format!("unknown key {key:?}")),
        }
        Ok(())
    }

    /// A swatch by canonical name, nickname, `palette.name` or 1-based position.
    pub fn find(&self, key: &str) -> Option<usize> {
        let key = key.strip_prefix(&format!("{}.", self.name)).unwrap_or(key);
        if let Ok(n) = key.parse::<usize>() {
            return (1..=self.swatches.len()).contains(&n).then(|| n - 1);
        }
        self.swatches.iter().position(|s| s.name == key || s.nickname.as_deref() == Some(key))
    }

    /// `chasm.cyan-78`.
    pub fn full_name(&self, i: usize) -> String {
        format!("{}.{}", self.name, self.swatches[i].name)
    }
}

/// The named hue families and their centre hues in OKLCH, taken from the sRGB
/// colours they're named for. A colour belongs to the family whose centre is
/// nearest; rules can ask for a hue by family name.
pub const HUES: &[(&str, f32)] = &[
    ("red", 29.0),
    ("orange", 55.0),
    ("yellow", 100.0),
    ("green", 142.0),
    ("teal", 180.0),
    ("cyan", 215.0),
    ("blue", 264.0),
    ("violet", 295.0),
    ("magenta", 330.0),
];

/// Shortest distance between two hues, 0–180 degrees.
pub fn hue_distance(a: f32, b: f32) -> f32 {
    let d = (a - b).rem_euclid(360.0);
    d.min(360.0 - d)
}

pub fn hue_family(oklch: Oklch) -> &'static str {
    if oklch.c < GREY_CHROMA {
        return "grey";
    }
    HUES.iter().min_by(|a, b| hue_distance(oklch.h, a.1).total_cmp(&hue_distance(oklch.h, b.1))).unwrap().0
}

/// Gives each swatch its canonical name; a repeat gets a letter (`cyan-78b`).
fn name_swatches(swatches: &mut [Swatch]) {
    let mut taken: Vec<String> = Vec::new();
    for s in swatches.iter_mut() {
        let base = format!("{}-{}", hue_family(s.oklch), (s.oklch.l * 100.0).round() as u32);
        let mut name = base.clone();
        let mut suffix = b'b';
        while taken.contains(&name) {
            name = format!("{base}{}", suffix as char);
            suffix += 1;
        }
        taken.push(name.clone());
        s.name = name;
    }
}

fn linear(channel: u32) -> f32 {
    let x = channel as f32 / 255.0;
    if x <= 0.04045 { x / 12.92 } else { ((x + 0.055) / 1.055).powf(2.4) }
}

fn linear_rgb(hex: u32) -> [f32; 3] {
    [linear((hex >> 16) & 0xff), linear((hex >> 8) & 0xff), linear(hex & 0xff)]
}

/// OKLab of an sRGB colour: lightness and the two opponent axes.
pub fn oklab(hex: u32) -> [f32; 3] {
    let [r, g, b] = linear_rgb(hex);
    let l = (0.412_221_46 * r + 0.536_332_55 * g + 0.051_445_995 * b).cbrt();
    let m = (0.211_903_5 * r + 0.680_699_5 * g + 0.107_396_96 * b).cbrt();
    let s = (0.088_302_46 * r + 0.281_718_85 * g + 0.629_978_7 * b).cbrt();
    [
        0.210_454_26 * l + 0.793_617_8 * m - 0.004_072_047 * s,
        1.977_998_5 * l - 2.428_592_2 * m + 0.450_593_7 * s,
        0.025_904_037 * l + 0.782_771_77 * m - 0.808_675_77 * s,
    ]
}

pub fn oklch(hex: u32) -> Oklch {
    let [l, a, b] = oklab(hex);
    Oklch { l, c: a.hypot(b), h: b.atan2(a).to_degrees().rem_euclid(360.0) }
}

/// Perceptual difference between two colours: distance in OKLab. About 0.02 is
/// a just-noticeable difference; neighbours in a pixel-art palette sit near 0.1.
pub fn delta_e(a: u32, b: u32) -> f32 {
    let (a, b) = (oklab(a), oklab(b));
    ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
}

/// WCAG relative luminance, 0 (black) to 1 (white).
pub fn luminance(hex: u32) -> f32 {
    let [r, g, b] = linear_rgb(hex);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// WCAG contrast ratio between two colours, 1 to 21. Body text wants 4.5 or more;
/// large text and shapes, 3.
pub fn contrast(a: u32, b: u32) -> f32 {
    let (la, lb) = (luminance(a), luminance(b));
    (la.max(lb) + 0.05) / (la.min(lb) + 0.05)
}

/// A drawing colour as `0xRRGGBB`, for [`contrast`] and friends; alpha is dropped.
pub fn to_hex(color: [f32; 4]) -> u32 {
    let [r, g, b, _] = color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u32);
    (r << 16) | (g << 8) | b
}

/// Of `roles`, the one whose colour reads best on `fill` (highest contrast).
pub fn legible_on<'a>(fill: [f32; 4], roles: &[&'a str]) -> &'a str {
    let fill = to_hex(fill);
    let theme = current();
    roles
        .iter()
        .copied()
        .max_by(|a, b| contrast(theme.hex(a), fill).total_cmp(&contrast(theme.hex(b), fill)))
        .unwrap_or(role::TEXT)
}

/// The colour `k` of the way from `a` to `b`, mixed in sRGB like the renderer blends.
pub fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

pub fn with_alpha(mut color: [f32; 4], alpha: f32) -> [f32; 4] {
    color[3] *= alpha;
    color
}

#[cfg(test)]
mod tests;
