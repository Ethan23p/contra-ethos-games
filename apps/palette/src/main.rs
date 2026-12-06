//! The palette gallery, at play.contra-ethos.com/palette/: every colour of the
//! palette with its canonical name, each role's choice with the runners-up and
//! their fits, and the piece colours as dice and as blobs. Drag to scroll, tap
//! the title to switch palettes when there's more than one.
//!
//! The Slices page is the palette's spec box (hue across, lightness up, after
//! CENSOR) with six slices through it. Drag a slice's ends; each slice shows
//! the gradient it cuts as blob values climb, flat (palette colours only) and
//! smooth (blended). It works on any palette, and the config panel copies the
//! slices as text.
//!
//! The gallery draws itself in the palette it shows, through the same roles the
//! games use, so it's also the first consumer of the palette system.
//!
//! Native: `cargo run -p palette-app`, or `-- --snapshot out.png` for a tall
//! headless render of the whole page.

use engine::glam::Vec2;
use engine::palette::spectrum::{self, BOX_FLOOR, Slice};
use engine::palette::{self, Theme, role};
use engine::{App, Frame, Input, Schema, Screen, Shapes, Tunable, Tuner};

/// The Slices page's tunables.
#[derive(Clone, Debug, PartialEq)]
struct Config {
    /// How saturated the spec box's points are, as a share of the most sRGB can show.
    saturation: f32,
    /// Doublings from dark to light along a slice (value 2 is dark).
    half_period: f32,
    /// The highest value shown, as a power of two.
    top: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self { saturation: 0.85, half_period: 5.0, top: 12 }
    }
}

impl Tunable for Config {
    const KEY: &'static str = "palette";

    fn schema(s: &mut Schema<Self>) {
        s.group("Slices")
            .float("saturation", "Spec box saturation", "×", 0.05..=1.0, 0.01, |c| &mut c.saturation)
            .float("half_period", "Dark to light over", "doublings", 0.5..=16.0, 0.1, |c| &mut c.half_period)
            .int("top", "Values up to", "2^n", 3..=20, |c| &mut c.top);
    }
}

/// The slices a palette without its own starts with: one per group, roughly vertical, spread
/// around the hue wheel.
const DEFAULT_SLICES: [((f32, f32), (f32, f32)); 6] = [
    ((20.0, 0.59), (20.0, 0.92)),
    ((110.0, 0.62), (110.0, 0.94)),
    ((175.0, 0.57), (185.0, 0.92)),
    ((225.0, 0.59), (225.0, 0.91)),
    ((275.0, 0.55), (275.0, 0.89)),
    ((325.0, 0.51), (330.0, 0.85)),
];

#[derive(Clone, Copy, PartialEq)]
enum Page {
    Colours,
    Slices,
}

/// The spec box as last drawn: palette indices on a grid, for one theme and saturation.
struct BoxCache {
    theme: usize,
    saturation: f32,
    cells: Vec<usize>,
}

const BOX_COLS: usize = 90;
const BOX_ROWS: usize = 45;

struct Gallery {
    themes: Vec<Theme>,
    current: usize,
    page: Page,
    tuner: Tuner<Config>,
    /// Slices per palette, by theme index.
    slices: Vec<Vec<Slice>>,
    cache: Option<BoxCache>,
    /// The spec box on screen: top-left and size, physical pixels.
    box_rect: (Vec2, Vec2),
    /// The end being dragged: slice, light end?
    held: Option<(usize, bool)>,
    /// The page tabs' tap areas: centre and half size.
    tabs: [(Vec2, Vec2); 2],
    scroll: f32,
    /// Where the page scrolls to at most, from the last frame's layout.
    max_scroll: f32,
    drag: Option<(f32, f32)>,
    /// The title's tap area, physical pixels: centre and half size.
    title: (Vec2, Vec2),
}

impl Gallery {
    fn new(tuner: Tuner<Config>) -> Self {
        let themes: Vec<Theme> = palette::builtin().iter().map(|p| palette::theme(&p.name)).collect();
        let slices = themes.iter().map(load_slices).collect();
        Self {
            themes,
            current: 0,
            page: Page::Colours,
            tuner,
            slices,
            cache: None,
            box_rect: (Vec2::ZERO, Vec2::ZERO),
            held: None,
            tabs: [(Vec2::ZERO, Vec2::ZERO); 2],
            scroll: 0.0,
            max_scroll: 0.0,
            drag: None,
            title: (Vec2::ZERO, Vec2::ZERO),
        }
    }

    fn slices_text(&self) -> String {
        let name = &self.themes[self.current].palette.name;
        let lines: Vec<String> = self.slices[self.current]
            .iter()
            .enumerate()
            .map(|(i, s)| format!("slice {} {}", i + 1, s.text()))
            .collect();
        format!("# {name}: dark hue, dark lightness, light hue, light lightness\n{}", lines.join("\n"))
    }

    fn save_slices(&self) {
        let key = format!("palette-slices-{}", self.themes[self.current].palette.name);
        let text: Vec<String> = self.slices[self.current].iter().map(Slice::text).collect();
        engine::tune::storage::save(&key, &text.join("\n"));
    }

    /// Where an end sits on screen.
    fn end_at(&self, slice: &Slice, light: bool) -> Vec2 {
        let (top_left, size) = self.box_rect;
        let e = if light { slice.light } else { slice.dark };
        top_left + Vec2::new(e.hue / 360.0 * size.x, (1.0 - (e.lightness - BOX_FLOOR) / (1.0 - BOX_FLOOR)) * size.y)
    }

    /// The end nearest `p`, if any is within `reach`.
    fn end_near(&self, p: Vec2, reach: f32) -> Option<(usize, bool)> {
        let mut best = None;
        let mut nearest = reach;
        for (i, s) in self.slices[self.current].iter().enumerate() {
            for light in [false, true] {
                let d = self.end_at(s, light).distance(p);
                if d < nearest {
                    nearest = d;
                    best = Some((i, light));
                }
            }
        }
        best
    }

    fn move_end(&mut self, (i, light): (usize, bool), p: Vec2) {
        let (top_left, size) = self.box_rect;
        let local = (p - top_left) / size;
        let hue = (local.x.clamp(0.0, 1.0) * 360.0).clamp(0.0, 359.9);
        let lightness = BOX_FLOOR + (1.0 - local.y.clamp(0.0, 1.0)) * (1.0 - BOX_FLOOR);
        let s = &mut self.slices[self.current][i];
        let e = if light { &mut s.light } else { &mut s.dark };
        e.hue = hue;
        e.lightness = lightness;
    }
}

/// A palette's slices: as last dragged on this device, else as shipped.
fn load_slices(t: &Theme) -> Vec<Slice> {
    let saved = engine::tune::storage::load(&format!("palette-slices-{}", t.palette.name));
    let parsed: Vec<Slice> = saved.iter().flat_map(|t| t.lines()).filter_map(Slice::parse).collect();
    if parsed.len() == DEFAULT_SLICES.len() { parsed } else { default_slices(t) }
}

/// The slices a palette ships in its `.tags` file, filled out to six from the starting set.
fn default_slices(t: &Theme) -> Vec<Slice> {
    let mut slices = t.palette.slices.clone();
    slices.truncate(DEFAULT_SLICES.len());
    slices.extend(DEFAULT_SLICES[slices.len()..].iter().map(|&(d, l)| Slice::new(d, l)));
    slices
}

/// Text left-aligned at `x`, scaled down if needed so it ends before `right`.
fn left_text(s: &mut Shapes, x: f32, y: f32, size: f32, right: f32, text: &str, color: [f32; 4]) {
    let width = s.text_width(size, text);
    let size = if x + width > right && width > 0.0 { size * (right - x) / width } else { size };
    let width = s.text_width(size, text);
    s.text(Vec2::new(x + width * 0.5, y), size, text, color);
}

fn heading(s: &mut Shapes, t: &Theme, sc: &Screen, x: f32, y: f32, text: &str) {
    left_text(s, x, y, sc.em(0.8), sc.size.x, text, t.color(role::DIM));
}

impl App for Gallery {
    fn input(&mut self, input: Input, f: &Frame) {
        let inside = |(centre, half): (Vec2, Vec2), p: Vec2| ((p - centre).abs() - half).max_element() <= 0.0;
        let reach = f.screen().em(1.6);
        match input {
            Input::Pointer(engine::Pointer { phase: engine::Phase::Down, pos, .. }) if self.page == Page::Slices => {
                // Grab an end on touch, before the drag slop, so it follows the finger at once.
                self.held = self.end_near(pos, reach);
            }
            Input::DragStart(p) => {
                if self.page == Page::Slices {
                    self.held = self.held.or_else(|| self.end_near(p, reach));
                }
                if self.held.is_none() {
                    self.drag = Some((p.y, self.scroll));
                }
            }
            Input::Drag(p) => {
                if let Some(end) = self.held {
                    self.move_end(end, p);
                } else if let Some((from, start)) = self.drag {
                    self.scroll = (start + from - p.y).clamp(0.0, self.max_scroll);
                }
            }
            Input::DragEnd(_) => {
                if self.held.take().is_some() {
                    self.save_slices();
                }
                self.drag = None;
            }
            Input::Tap(p) => {
                self.held = None;
                if inside(self.title, p) && self.themes.len() > 1 {
                    self.current = (self.current + 1) % self.themes.len();
                } else if inside(self.tabs[0], p) {
                    self.page = Page::Colours;
                    self.scroll = 0.0;
                } else if inside(self.tabs[1], p) {
                    self.page = Page::Slices;
                    self.scroll = 0.0;
                }
            }
            _ => {}
        }
    }

    fn config(&mut self) -> Option<&mut dyn engine::tune::Config> {
        Some(&mut self.tuner)
    }

    fn config_actions(&mut self, ui: &mut engine::egui::Ui) {
        let wide = [ui.available_width(), 1.875 * engine::EM];
        if ui.add(engine::egui::Button::new("Copy slices").min_size(wide.into())).clicked() {
            ui.ctx().copy_text(self.slices_text());
        }
        if ui.add(engine::egui::Button::new("Reset slices").min_size(wide.into())).clicked() {
            self.slices[self.current] = default_slices(&self.themes[self.current]);
            self.save_slices();
        }
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        match self.page {
            Page::Colours => self.colours_page(f, s),
            Page::Slices => self.slices_page(f, s),
        }
    }
}

impl Gallery {
    /// The title (tap to switch palettes) and the page tabs. Returns y below them.
    fn header(&mut self, s: &mut Shapes, sc: &Screen, mut y: f32) -> f32 {
        let t = &self.themes[self.current];
        let pad = sc.em(1.0);
        let right = sc.size.x - pad;
        let title = sc.em(2.2);
        y += title * 0.6;
        left_text(s, pad, y, title, right, &t.palette.name, t.color(role::TEXT));
        let tw = s.text_width(title, &t.palette.name);
        self.title = (Vec2::new(pad + tw * 0.5, y), Vec2::new(tw * 0.5 + pad, title * 0.6));
        // Tabs at the right of the title.
        let size = sc.em(0.85);
        let mut x = right;
        for (k, (name, page)) in [("slices", Page::Slices), ("colours", Page::Colours)].into_iter().enumerate() {
            let w = s.text_width(size, name) + sc.em(1.2);
            let centre = Vec2::new(x - w * 0.5, y);
            let on = self.page == page;
            let fill = if on { t.color(role::SURFACE) } else { t.rgba(role::SURFACE, 0.0) };
            s.rounded_rect(centre, Vec2::new(w, sc.em(1.8)), sc.em(0.9), fill)
                .outline(sc.em(0.06), t.color(role::LINE));
            s.text(centre, size, name, t.color(if on { role::TEXT } else { role::DIM }));
            self.tabs[1 - k] = (centre, Vec2::new(w * 0.5, sc.em(1.1)));
            x -= w + sc.em(0.4);
        }
        y + title * 0.75
    }

    fn colours_page(&mut self, f: &Frame, s: &mut Shapes) {
        let sc = f.screen();
        let y0 = sc.em(1.0) - self.scroll;
        let after = self.header(s, &sc, y0);
        let t = &self.themes[self.current];
        let pad = sc.em(1.0);
        let width = sc.size.x - 2.0 * pad;
        let right = sc.size.x - pad;
        s.clear = t.color(role::BACKGROUND);
        let mut y = after;
        let count = format!("{} colours · palette gallery", t.palette.swatches.len());
        left_text(s, pad, y, sc.em(0.8), right, &count, t.color(role::DIM));
        y += sc.em(2.0);

        // Colours, as chips.
        heading(s, t, &sc, pad, y, "COLOURS");
        y += sc.em(1.4);
        let cols = ((width / sc.em(4.75)).floor() as usize).clamp(3, 8);
        let cell = width / cols as f32;
        let chip = cell * 0.72;
        for (i, _) in t.palette.swatches.iter().enumerate() {
            let (cx, cy) = (i % cols, i / cols);
            let at = Vec2::new(pad + (cx as f32 + 0.5) * cell, y + chip * 0.5 + cy as f32 * chip * 1.6);
            palette::chip(s, t, i, at, chip);
        }
        let rows = t.palette.swatches.len().div_ceil(cols);
        y += rows as f32 * chip * 1.6 + sc.em(1.0);

        // Roles: the choice, the runners-up with their fits, the rule.
        heading(s, t, &sc, pad, y, "ROLES");
        y += sc.em(1.6);
        let swatch = sc.em(2.0);
        for rule in t.roles.rules.iter().filter(|r| r.count.is_none()) {
            let chosen = t.swatch(&rule.name);
            s.rounded_rect(
                Vec2::new(pad + swatch * 0.5, y + swatch * 0.5),
                Vec2::splat(swatch),
                swatch * 0.14,
                chosen.color(),
            )
            .outline(sc.em(0.06), t.rgba(role::LINE, 1.0));
            let x = pad + swatch + sc.em(0.6);
            left_text(s, x, y + sc.em(0.55), sc.em(1.0), right, &rule.name, t.color(role::TEXT));
            let how = if t.pinned(&rule.name) { "pinned" } else { "" };
            let line = format!("{} {how}", t.palette.full_name(chosen.index));
            left_text(s, x, y + sc.em(1.55), sc.em(0.7), right, &line, t.color(role::DIM));
            // Runners-up: small swatches with their fit, at the right.
            let ranking = t.ranking(&rule.name);
            let small = sc.em(1.1);
            for (k, &(i, fit)) in ranking.iter().filter(|r| r.0 != chosen.index).take(2).enumerate() {
                let at = Vec2::new(right - small * 0.5 - (1 - k) as f32 * small * 2.6, y + small * 0.55);
                s.rounded_rect(at, Vec2::splat(small), small * 0.2, t.palette.swatches[i].color());
                s.text(at + Vec2::new(0.0, small * 1.05), sc.em(0.55), &format!("{fit:.2}"), t.color(role::DIM));
            }
            let own = ranking.iter().find(|r| r.0 == chosen.index).map_or(0.0, |r| r.1);
            let at = Vec2::new(right - small * 0.5 - 2.0 * small * 2.6, y + small * 0.55);
            s.text(at, sc.em(0.8), &format!("{own:.2}"), t.color(role::TEXT));
            y += swatch + sc.em(0.5);
            left_text(s, pad, y, sc.em(0.62), right, &rule.source, t.rgba(role::DIM, 0.85));
            y += sc.em(1.5);
        }

        // Pieces: the sequence as dice faces and as blobs.
        for rule in t.roles.rules.iter().filter(|r| r.count.is_some()) {
            y += sc.em(0.5);
            heading(s, t, &sc, pad, y, &rule.name.to_uppercase());
            y += sc.em(0.9);
            left_text(s, pad, y, sc.em(0.62), right, &rule.source, t.rgba(role::DIM, 0.85));
            y += sc.em(1.2);
            let picks = t.picks(&rule.name);
            let per_row = 6;
            let step = width / per_row as f32;
            let die = step * 0.78;
            for (n, &i) in picks.iter().enumerate() {
                let at = Vec2::new(
                    pad + (n % per_row) as f32 * step + step * 0.5,
                    y + die * 0.5 + (n / per_row) as f32 * step,
                );
                let c = t.palette.swatches[i].color();
                s.rounded_rect(at + Vec2::new(0.0, die * 0.06), Vec2::splat(die), die * 0.18, t.rgba(role::INK, 0.5))
                    .soft(die * 0.12);
                s.rounded_rect(at, Vec2::splat(die), die * 0.18, c);
                s.text(at, die * 0.45, &(n + 1).to_string(), t.rgba(role::INK, 0.85));
            }
            y += picks.len().div_ceil(per_row) as f32 * step + sc.em(0.4);
            for (n, &i) in picks.iter().enumerate() {
                let at = Vec2::new(
                    pad + (n % per_row) as f32 * step + step * 0.5,
                    y + die * 0.5 + (n / per_row) as f32 * step,
                );
                let c = t.palette.swatches[i].color();
                s.circle(at, die * 0.5, c);
                let digits = (1u32 << n.min(30)).to_string();
                let size = die * if digits.len() >= 3 { 0.36 } else { 0.5 };
                s.text(at, size, &digits, t.color(role::TEXT)).outline(size * 0.1, t.rgba(role::INK, 0.7));
            }
            y += picks.len().div_ceil(per_row) as f32 * step;
        }

        y += pad + self.scroll;
        self.max_scroll = (y - sc.size.y).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
    }

    fn slices_page(&mut self, f: &Frame, s: &mut Shapes) {
        let sc = f.screen();
        let pad = sc.em(1.0);
        let width = sc.size.x - 2.0 * pad;
        let right = sc.size.x - pad;
        let c = self.tuner.current.clone();
        let mut y = self.header(s, &sc, pad - self.scroll);
        let t = &self.themes[self.current];
        s.clear = t.color(role::BACKGROUND);
        let note = "spec box: hue across, lightness up · drag a slice's ends";
        left_text(s, pad, y, sc.em(0.8), right, note, t.color(role::DIM));
        y += sc.em(1.4);

        // The spec box, cached per palette and saturation.
        let stale = self.cache.as_ref().is_none_or(|b| b.theme != self.current || b.saturation != c.saturation);
        if stale {
            let mut cells = Vec::with_capacity(BOX_COLS * BOX_ROWS);
            for row in 0..BOX_ROWS {
                let l = BOX_FLOOR + (1.0 - (row as f32 + 0.5) / BOX_ROWS as f32) * (1.0 - BOX_FLOOR);
                for col in 0..BOX_COLS {
                    let h = (col as f32 + 0.5) / BOX_COLS as f32 * 360.0;
                    cells.push(t.nearest(spectrum::box_point(h, l, c.saturation)));
                }
            }
            self.cache = Some(BoxCache { theme: self.current, saturation: c.saturation, cells });
        }
        let box_size = Vec2::new(width, (width * 0.55).min(sc.size.y * 0.45));
        self.box_rect = (Vec2::new(pad, y), box_size);
        let cell = box_size / Vec2::new(BOX_COLS as f32, BOX_ROWS as f32);
        let cells = &self.cache.as_ref().map(|b| b.cells.clone()).unwrap_or_default();
        for row in 0..BOX_ROWS {
            // One rect per run of equal cells along the row.
            let mut col = 0;
            while col < BOX_COLS {
                let i = cells[row * BOX_COLS + col];
                let start = col;
                while col < BOX_COLS && cells[row * BOX_COLS + col] == i {
                    col += 1;
                }
                let w = (col - start) as f32 * cell.x;
                let at = Vec2::new(pad + start as f32 * cell.x + w * 0.5, y + (row as f32 + 0.5) * cell.y);
                // A hair of overlap hides seams between rows.
                s.rect(at, Vec2::new(w + 1.5, cell.y + 1.5), t.palette.swatches[i].color());
            }
        }
        for d in (0..=360).step_by(60) {
            let x = pad + d as f32 / 360.0 * width;
            s.text(
                Vec2::new(x.clamp(pad + sc.em(0.6), right - sc.em(0.6)), y + box_size.y + sc.em(0.6)),
                sc.em(0.6),
                &if d == 0 { "hue 0".to_string() } else { d.to_string() },
                t.color(role::DIM),
            );
        }

        // The slices over the box.
        let slices = self.slices[self.current].clone();
        let ink = t.color(role::INK);
        let text = t.color(role::TEXT);
        for (n, sl) in slices.iter().enumerate() {
            let (a, b) = (self.end_at(sl, false), self.end_at(sl, true));
            let held = self.held.is_some_and(|h| h.0 == n);
            let mid = (a + b) * 0.5;
            let along = b - a;
            let angle = along.y.atan2(along.x);
            let thick = sc.em(if held { 0.28 } else { 0.18 });
            s.rect(mid, Vec2::new(along.length(), thick + sc.em(0.12)), ink).rotate(angle);
            s.rect(mid, Vec2::new(along.length(), thick), text).rotate(angle);
            let r = sc.em(0.55);
            s.circle(a, r, ink).outline(sc.em(0.12), text);
            s.circle(b, r, text).outline(sc.em(0.08), ink);
            s.text(b - Vec2::new(0.0, sc.em(1.1)), sc.em(0.8), &(n + 1).to_string(), text).outline(sc.em(0.1), ink);
        }
        y += box_size.y + sc.em(1.8);

        // Each slice's gradient as values climb: flat, then smooth.
        let values: Vec<u32> = (1..=c.top.clamp(1, 20) as u32).map(|k| 1u32 << k).collect();
        let label = sc.em(3.2);
        let step = (width - label) / values.len() as f32;
        let r = (step * 0.45).min(sc.em(1.3));
        for (n, sl) in slices.iter().enumerate() {
            let runs = sl.runs(t, c.saturation);
            let names: Vec<&str> = runs.iter().map(|&(i, _)| t.palette.swatches[i].name.as_str()).collect();
            left_text(s, pad, y, sc.em(0.8), right, &format!("{}  {}", n + 1, names.join(" · ")), text);
            y += sc.em(1.0) + r;
            for (k, kind) in ["flat", "smooth"].iter().enumerate() {
                left_text(s, pad, y, sc.em(0.7), pad + label - sc.em(0.3), kind, t.color(role::DIM));
                for (j, &v) in values.iter().enumerate() {
                    let at = Vec2::new(pad + label + (j as f32 + 0.5) * step, y);
                    let p = spectrum::wave(v, c.half_period);
                    let fill = if k == 0 {
                        t.palette.swatches[sl.flat(t, c.saturation, p)].color()
                    } else {
                        spectrum::smooth_along(t, &runs, p)
                    };
                    s.circle(at, r, fill);
                    let digits = if v >= 10_000 { format!("{}k", v / 1024) } else { v.to_string() };
                    let size = r * if digits.len() >= 4 {
                        0.55
                    } else if digits.len() == 3 {
                        0.7
                    } else {
                        0.95
                    };
                    let digit = palette::legible_on(fill, &[role::TEXT, role::INK]);
                    s.text(at, size, &digits, t.color(digit));
                }
                y += 2.0 * r + sc.em(0.35);
            }
            y += sc.em(0.6);
        }

        y += pad + self.scroll;
        self.max_scroll = (y - sc.size.y).max(0.0);
        self.scroll = self.scroll.min(self.max_scroll);
    }
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--snapshot") {
            let path = args.get(i + 1).map_or("snapshot.png", String::as_str);
            let mut app = Gallery::new(Tuner::unsaved());
            if args.iter().any(|a| a == "--slices") {
                app.page = Page::Slices;
            }
            engine::headless::snapshot_strip(&mut app, 390, 1780, &[0.0], path.as_ref());
            println!("wrote {path}");
            return;
        }
    }
    engine::run(Gallery::new(Tuner::new()));
}
