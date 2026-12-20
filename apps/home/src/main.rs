//! The game select screen at the root of play.contra-ethos.com: the site's name
//! in the top left, then each game's title on its own line. Tapping a title
//! opens that game. Behind them, a halftone ([`halftone`]).
//!
//! Native: `cargo run -p home`, or `cargo run -p home -- --snapshot out.png`.

mod halftone;

use engine::glam::Vec2;
use engine::palette::{self, role};
use engine::{Anchor, App, Frame, Input, Phase, Screen, Shapes, Tuner, View};
use halftone::Halftone;

/// The site's palette.
const PALETTE: &str = "chasm";

/// Each game's title and where it's served, relative to the site root.
const GAMES: [(&str, &str); 2] = [("Dice Merge", "dice/"), ("Blob Merge", "blob/")];

/// The margin from the screen's edges, in ems.
const MARGIN: f32 = 1.5;
/// The site name's size, in ems.
const HEADING: f32 = 1.25;
/// A title's size at most, in ems; it shrinks to fit a narrow screen.
const TITLE: f32 = 3.0;
/// The gap between titles, as a share of their size.
const GAP: f32 = 0.6;

/// How quickly a title eases into and out of its hover look, in seconds.
const HOVER_TIME: f32 = 0.06;
/// How far a hovered title moves right, in ems.
const HOVER_SHIFT: f32 = 0.5;

fn mix(a: [f32; 4], b: [f32; 4], k: f32) -> [f32; 4] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A title's line on screen, in pixels.
struct Line {
    center: Vec2,
    size: Vec2,
}

impl Line {
    fn contains(&self, p: Vec2) -> bool {
        ((p - self.center).abs() - self.size * 0.5).max_element() <= 0.0
    }
}

struct Home {
    tuner: Tuner<Halftone>,
    /// Whether the config panel's button shows: the games' Dev mode, per device.
    dev: bool,
    /// Where each title sits, from the last frame.
    lines: Vec<Line>,
    /// The title under a pressed pointer.
    pressed: Option<usize>,
    /// The title under the mouse, while it isn't pressed.
    hovered: Option<usize>,
    /// How far each title has eased into its hover look, 0 to 1.
    hover: [f32; GAMES.len()],
}

impl Home {
    fn new(tuner: Tuner<Halftone>, dev: bool) -> Self {
        Self { tuner, dev, lines: Vec::new(), pressed: None, hovered: None, hover: [0.0; GAMES.len()] }
    }

    fn hit(&self, p: Vec2) -> Option<usize> {
        self.lines.iter().position(|l| l.contains(p))
    }

    fn layout(screen: Screen, s: &Shapes) -> (f32, Vec<Line>) {
        let left = screen.em(MARGIN);
        let widest = GAMES.iter().map(|(t, _)| s.text_width(1.0, t)).fold(0.0, f32::max);
        let size = screen.em(TITLE).min((screen.size.x - 2.0 * left) / widest);
        let step = size * (1.0 + GAP);
        let first = screen.at(Anchor::CENTER, Vec2::ZERO).y - step * (GAMES.len() - 1) as f32 * 0.5;
        let lines = GAMES
            .iter()
            .enumerate()
            .map(|(i, (title, _))| {
                let w = s.text_width(size, title);
                // The touch target is the whole line's height, gap included.
                Line { center: Vec2::new(left + w * 0.5, first + step * i as f32), size: Vec2::new(w, step) }
            })
            .collect();
        (size, lines)
    }
}

impl App for Home {
    fn input(&mut self, input: Input, _: &Frame) {
        match input {
            Input::Pointer(p) => match p.phase {
                Phase::Down => self.pressed = self.hit(p.pos),
                // Only the mouse hovers; a finger's moves are part of a press.
                Phase::Move if p.id == 0 => self.hovered = self.hit(p.pos),
                Phase::Move => {}
                _ => self.pressed = None,
            },
            Input::Leave => self.hovered = None,
            Input::Tap(p) => {
                if let Some(i) = self.hit(p) {
                    engine::open(GAMES[i].1);
                }
            }
            _ => {}
        }
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        let screen = f.screen();
        s.clear = palette::color(role::BACKGROUND);
        s.view = View::PIXELS;
        self.tuner.current.draw(s, screen, f.time);

        let heading = "contra-ethos games";
        let size = screen.em(HEADING);
        let margin = screen.em(MARGIN);
        let top_left = screen.at(Anchor::TOP_LEFT, Vec2::splat(margin));
        let center = top_left + Vec2::new(s.text_width(size, heading) * 0.5, size * 0.5);
        s.text(center, size, heading, palette::color(role::DIM));

        let (size, lines) = Self::layout(screen, s);
        for (i, line) in lines.iter().enumerate() {
            // Hovered, a title eases a little to the right and into the accent; pressed, it turns gold.
            let target = if self.hovered == Some(i) || self.pressed == Some(i) { 1.0 } else { 0.0 };
            let h = &mut self.hover[i];
            *h += (target - *h) * (1.0 - (-f.dt / HOVER_TIME).exp());
            let k = *h * *h * (3.0 - 2.0 * *h);
            let color = if self.pressed == Some(i) {
                palette::color(role::GOLD)
            } else {
                mix(palette::color(role::TEXT), palette::color(role::ACCENT), k)
            };
            let center = line.center + Vec2::new(screen.em(HOVER_SHIFT) * k, 0.0);
            s.text(center, size, GAMES[i].0, color);
        }
        self.lines = lines;
    }

    fn config(&mut self) -> Option<&mut dyn engine::tune::Config> {
        Some(&mut self.tuner)
    }

    fn overlay(&self) -> bool {
        self.dev
    }
}

fn main() {
    palette::use_palette(PALETTE);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if let Some(i) = args.iter().position(|a| a == "--snapshot") {
            let path = args.get(i + 1).map_or("snapshot.png", String::as_str);
            // `--size 1280x720` for a desktop window; a phone by default.
            let size = args.iter().position(|a| a == "--size").and_then(|i| args.get(i + 1));
            let (w, h) = size
                .and_then(|s| s.split_once('x'))
                .map_or((390, 844), |(w, h)| (w.parse().unwrap_or(390), h.parse().unwrap_or(844)));
            let mut app = Home::new(Tuner::unsaved(), false);
            // The first frame has had no time to ease in; the second shows Dice Merge hovered.
            app.hovered = Some(0);
            engine::headless::snapshot_strip(&mut app, w, h, &[0.0, 4.0], path.as_ref());
            println!("wrote {path}");
            return;
        }
    }
    // Dev mode is switched in either game's menu and shared through this key.
    let dev = engine::tune::storage::load("dev-mode").is_some_and(|s| s.trim() == "on");
    engine::run(Home::new(Tuner::new(), dev));
}
