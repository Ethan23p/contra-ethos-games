//! The palette gallery, at play.contra-ethos.com/palette/: every colour of the
//! palette with its canonical name, each role's choice with the runners-up and
//! their fits, and the piece colours as dice and as blobs. View only; drag to
//! scroll, tap the title to switch palettes when there's more than one.
//!
//! The gallery draws itself in the palette it shows, through the same roles the
//! games use, so it's also the first consumer of the palette system.
//!
//! Native: `cargo run -p palette-app`, or `-- --snapshot out.png` for a tall
//! headless render of the whole page.

use engine::glam::Vec2;
use engine::palette::{self, Theme, role};
use engine::{App, Frame, Input, Screen, Shapes};

struct Gallery {
    themes: Vec<Theme>,
    current: usize,
    scroll: f32,
    /// Where the page scrolls to at most, from the last frame's layout.
    max_scroll: f32,
    drag: Option<(f32, f32)>,
    /// The title's tap area, physical pixels: centre and half size.
    title: (Vec2, Vec2),
}

impl Gallery {
    fn new() -> Self {
        let themes = palette::builtin().iter().map(|p| palette::theme(&p.name)).collect();
        Self { themes, current: 0, scroll: 0.0, max_scroll: 0.0, drag: None, title: (Vec2::ZERO, Vec2::ZERO) }
    }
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
    fn input(&mut self, input: Input, _: &Frame) {
        match input {
            Input::DragStart(p) => self.drag = Some((p.y, self.scroll)),
            Input::Drag(p) => {
                if let Some((from, start)) = self.drag {
                    self.scroll = (start + from - p.y).clamp(0.0, self.max_scroll);
                }
            }
            Input::DragEnd(_) => self.drag = None,
            Input::Tap(p) => {
                let (centre, half) = self.title;
                if ((p - centre).abs() - half).max_element() <= 0.0 && self.themes.len() > 1 {
                    self.current = (self.current + 1) % self.themes.len();
                }
            }
            _ => {}
        }
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        let t = &self.themes[self.current];
        let sc = f.screen();
        let pad = sc.em(1.0);
        let width = sc.size.x - 2.0 * pad;
        let right = sc.size.x - pad;
        s.clear = t.color(role::BACKGROUND);
        let mut y = pad - self.scroll;

        // Title.
        let title = sc.em(2.2);
        y += title * 0.6;
        left_text(s, pad, y, title, right, &t.palette.name, t.color(role::TEXT));
        let tw = s.text_width(title, &t.palette.name);
        self.title = (Vec2::new(pad + tw * 0.5, y), Vec2::new(tw * 0.5 + pad, title * 0.6));
        y += title * 0.75;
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
}

fn main() {
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--snapshot") {
            let path = args.get(i + 1).map_or("snapshot.png", String::as_str);
            let mut app = Gallery::new();
            engine::headless::snapshot_strip(&mut app, 390, 1780, &[0.0], path.as_ref());
            println!("wrote {path}");
            return;
        }
    }
    engine::run(Gallery::new());
}
