//! The menu screen, after the old Dice Merge demo's: the title over a row of
//! logo dice, a Continue banner, a card per mode, and Custom's options folded
//! into its own quieter card. A small button, top right, opens and shuts it.
//!
//! It owns no game state. The app hands it what each card shows ([`Info`]) and
//! acts on what it returns ([`Action`]).

use dice::{Dir, Mode};
use engine::glam::Vec2;
use engine::{Anchor, Input, Phase, Screen, Shapes, View};

use crate::config::Custom;
use crate::look::*;

/// The cards, top to bottom: the demo's order.
pub const ORDER: [Mode; 3] = [Mode::Stacked, Mode::Packed, Mode::Custom];

pub fn title(mode: Mode) -> &'static str {
    match mode {
        Mode::Packed => "Packed",
        Mode::Stacked => "Stacked",
        Mode::Custom => "Custom",
    }
}

/// The die face on a mode's card, which also picks its colour.
fn face(mode: Mode) -> u32 {
    match mode {
        Mode::Stacked => 2,
        Mode::Packed => 3,
        Mode::Custom => 6,
    }
}

/// What one mode's card shows.
#[derive(Clone, Default)]
pub struct Card {
    /// Its rules in a line: "4×4 · gravity up · clusters up to 2 · merge 3".
    pub rules: String,
    pub best: f64,
    /// The score of its unfinished game, if it has one past the first move.
    pub resume: Option<f64>,
}

/// Everything the menu shows that the app knows.
#[derive(Clone)]
pub struct Info {
    /// In `Mode::ALL` order.
    pub cards: [Card; 3],
    /// The mode on the board now.
    pub live: Mode,
}

impl Info {
    fn card(&self, mode: Mode) -> &Card {
        &self.cards[Mode::ALL.iter().position(|&m| m == mode).unwrap()]
    }
}

/// What the menu made of an input.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    /// Not the menu's; the game may use it.
    Pass,
    /// The menu's; the game ignores it.
    Taken,
    /// Play `mode`, picking its unfinished game back up if `resume`.
    Play { mode: Mode, resume: bool },
    /// Custom's options changed.
    Custom,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Row {
    Width,
    Height,
    Gravity,
    Largest,
    Threshold,
}

impl Row {
    const ALL: [Row; 5] = [Row::Width, Row::Height, Row::Gravity, Row::Largest, Row::Threshold];

    fn label(self) -> &'static str {
        match self {
            Row::Width => "Width",
            Row::Height => "Height",
            Row::Gravity => "Gravity",
            Row::Largest => "Cluster size",
            Row::Threshold => "Merge threshold",
        }
    }

    /// The choices, as values the row's field takes.
    fn values(self) -> &'static [usize] {
        match self {
            Row::Width | Row::Height => &[3, 4, 5, 6, 7, 8],
            // Off, then `Dir::ALL`.
            Row::Gravity => &[0, 1, 2, 3, 4],
            Row::Largest => &[1, 2, 3],
            Row::Threshold => &[2, 3, 4, 5],
        }
    }

    fn get(self, c: &Custom) -> usize {
        match self {
            Row::Width => c.width,
            Row::Height => c.height,
            Row::Gravity => c.gravity.map_or(0, |d| Dir::ALL.iter().position(|&a| a == d).unwrap() + 1),
            Row::Largest => c.largest,
            Row::Threshold => c.threshold,
        }
    }

    fn set(self, c: &mut Custom, v: usize) {
        match self {
            Row::Width => c.width = v,
            Row::Height => c.height = v,
            Row::Gravity => c.gravity = v.checked_sub(1).map(|i| Dir::ALL[i]),
            Row::Largest => c.largest = v,
            Row::Threshold => c.threshold = v,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Hit {
    Logo(usize),
    Continue,
    Card(Mode),
    /// A fresh game in a mode whose game is unfinished.
    Fresh(Mode),
    CustomFold,
    Segment(Row, usize),
    StartCustom,
    ResumeCustom,
    Dev,
}

/// A laid-out piece of the menu, in pixels, before scrolling.
struct Item {
    hit: Hit,
    center: Vec2,
    size: Vec2,
}

impl Item {
    fn contains(&self, p: Vec2) -> bool {
        ((p - self.center).abs() - self.size * 0.5).max_element() <= 0.0
    }
}

pub struct ModeMenu {
    /// While open, the game pauses.
    pub open: bool,
    /// Whether the config overlay shows. Per device, shared with Blob Merge.
    pub dev: bool,
    /// Custom's options, remembered per device.
    pub custom: Custom,
    persist: bool,
    custom_open: bool,
    /// How far the screen is scrolled down, in pixels.
    scroll: f32,
    drag_from: Option<(f32, f32)>,
    /// The logo die a pressed finger is on: a press that starts on the logo
    /// spins each die it slides across, instead of scrolling.
    poking: Option<Option<usize>>,
    /// When each logo die was last poked, for its spin.
    spins: [f32; 7],
    time: f32,
}

/// The game's versions, newest first.
const VERSIONS: &str = include_str!("../VERSIONS.md");
const DEV_KEY: &str = "dev-mode";
const CUSTOM_KEY: &str = "dice-custom";
/// Half the menu button's touch target, in ems.
const REACH: f32 = 1.5;
const LOGO: usize = 7;

impl ModeMenu {
    pub fn new() -> Self {
        let load = |key| engine::tune::storage::load(key);
        let dev = load(DEV_KEY).is_some_and(|s| s.trim() == "on");
        let custom = load(CUSTOM_KEY).and_then(|s| Custom::parse(&s)).unwrap_or_default();
        Self { dev, custom, persist: true, ..Self::unsaved() }
    }

    /// Nothing read or remembered (snapshots and tests).
    pub fn unsaved() -> Self {
        Self {
            open: false,
            dev: false,
            custom: Custom::default(),
            persist: false,
            custom_open: false,
            scroll: 0.0,
            drag_from: None,
            poking: None,
            spins: [-10.0; LOGO],
            time: 0.0,
        }
    }

    pub fn show(&mut self) {
        self.open = true;
        self.scroll = 0.0;
    }

    /// Opens Custom's options, scrolled into view (snapshots).
    #[cfg(not(target_arch = "wasm32"))]
    pub fn unfold_custom(&mut self, s: Screen, info: &Info) {
        self.custom_open = true;
        self.scroll = self.max_scroll(&s, info);
    }

    pub fn update(&mut self, dt: f32) {
        self.time += dt;
    }

    fn button(s: &Screen) -> Vec2 {
        s.at(Anchor::TOP_RIGHT, Vec2::new(-2.0, 1.75) * s.em)
    }

    /// The column everything sits in: its left edge and width, in pixels.
    fn column(s: &Screen) -> (f32, f32) {
        let w = (s.size.x - s.em(2.0)).min(s.em(25.0));
        ((s.size.x - w) * 0.5, w)
    }

    /// Lays the menu out top to bottom, before scrolling. Returns the items
    /// and the height of everything.
    fn layout(&self, s: &Screen, info: &Info) -> (Vec<Item>, f32) {
        let (left, w) = Self::column(s);
        let mid = left + w * 0.5;
        let mut items = Vec::new();
        let mut y = s.em(2.75);
        let push = |items: &mut Vec<Item>, hit, center: Vec2, size: Vec2| items.push(Item { hit, center, size });

        // The logo dice, then the title under them.
        let die = s.em(1.75);
        let gap = s.em(0.35);
        for i in 0..LOGO {
            let x = mid + (i as f32 - (LOGO as f32 - 1.0) * 0.5) * (die + gap);
            push(&mut items, Hit::Logo(i), Vec2::new(x, y + die * 0.5), Vec2::splat(die + gap));
        }
        y += die + s.em(4.25);

        if info.card(info.live).resume.is_some() {
            let h = s.em(3.5);
            push(&mut items, Hit::Continue, Vec2::new(mid, y + h * 0.5), Vec2::new(w, h));
            y += h + s.em(0.9);
        }

        for mode in ORDER {
            let custom = mode == Mode::Custom;
            let h = s.em(if custom { 3.75 } else { 5.25 });
            push(
                &mut items,
                if custom { Hit::CustomFold } else { Hit::Card(mode) },
                Vec2::new(mid, y + h * 0.5),
                Vec2::new(w, h),
            );
            if !custom && info.card(mode).resume.is_some() {
                // Top right, beside the mode's name and clear of its rules.
                let chip = Vec2::new(s.em(4.6), s.em(1.75));
                let at = Vec2::new(left + w - s.em(0.7) - chip.x * 0.5, y + s.em(0.7) + chip.y * 0.5);
                push(&mut items, Hit::Fresh(mode), at, chip);
            }
            y += h + s.em(0.75);
        }

        if self.custom_open {
            y -= s.em(0.5);
            let row_h = s.em(2.5);
            let seg = Vec2::new(s.em(2.3), s.em(2.0));
            for row in Row::ALL {
                let values = row.values();
                let right = left + w - s.em(0.75);
                for (i, _) in values.iter().enumerate() {
                    let x = right - (values.len() - i) as f32 * seg.x + seg.x * 0.5;
                    push(&mut items, Hit::Segment(row, i), Vec2::new(x, y + row_h * 0.5), seg);
                }
                y += row_h;
            }
            y += s.em(0.5);
            let h = s.em(3.0);
            let resume = info.card(Mode::Custom).resume.is_some();
            let bw = if resume { (w - s.em(2.0)) * 0.5 } else { w - s.em(1.5) };
            push(&mut items, Hit::StartCustom, Vec2::new(left + s.em(0.75) + bw * 0.5, y + h * 0.5), Vec2::new(bw, h));
            if resume {
                let x = left + w - s.em(0.75) - bw * 0.5;
                push(&mut items, Hit::ResumeCustom, Vec2::new(x, y + h * 0.5), Vec2::new(bw, h));
            }
            y += h + s.em(1.5);
        }

        let h = s.em(3.0);
        push(&mut items, Hit::Dev, Vec2::new(mid, y + h * 0.5), Vec2::new(s.em(12.0), h));
        // Its lower part holds the version.
        y += h + s.em(2.0);
        (items, y)
    }

    /// The logo die under `p` (a screen point), if any.
    fn logo_at(&self, p: Vec2, s: &Screen, info: &Info) -> Option<usize> {
        let at = p + Vec2::new(0.0, self.scroll);
        self.layout(s, info).0.iter().find_map(|i| match i.hit {
            Hit::Logo(n) if i.contains(at) => Some(n),
            _ => None,
        })
    }

    fn max_scroll(&self, s: &Screen, info: &Info) -> f32 {
        (self.layout(s, info).1 - s.size.y).max(0.0)
    }

    /// Feed every input through this first.
    pub fn input(&mut self, input: Input, s: Screen, info: &Info) -> Action {
        let on_button = |p: Vec2| (p - Self::button(&s)).abs().max_element() <= s.em(REACH);
        if !self.open {
            return match input {
                Input::Tap(p) if on_button(p) => {
                    self.show();
                    Action::Taken
                }
                _ => Action::Pass,
            };
        }
        match input {
            // The logo answers the finger itself, not its gestures.
            Input::Pointer(p) => match p.phase {
                Phase::Down => {
                    let die = self.logo_at(p.pos, &s, info);
                    self.poking = die.map(|i| {
                        self.spins[i] = self.time;
                        Some(i)
                    });
                }
                Phase::Move => {
                    if let Some(last) = self.poking {
                        let die = self.logo_at(p.pos, &s, info);
                        if let Some(i) = die.filter(|&i| Some(i) != last) {
                            self.spins[i] = self.time;
                        }
                        self.poking = Some(die);
                    }
                }
                Phase::Up | Phase::Cancel => self.poking = None,
            },
            Input::DragStart(p) if self.logo_at(p, &s, info).is_none() => self.drag_from = Some((p.y, self.scroll)),
            Input::Drag(p) => {
                if let Some((y0, from)) = self.drag_from {
                    self.scroll = (from + y0 - p.y).clamp(0.0, self.max_scroll(&s, info));
                }
            }
            Input::DragEnd(_) => self.drag_from = None,
            Input::Tap(p) if on_button(p) => {
                // Back to the game on the board.
                self.open = false;
            }
            Input::Tap(p) => {
                let at = p + Vec2::new(0.0, self.scroll);
                let (items, _) = self.layout(&s, info);
                // Later items sit on top, like a card's New game chip.
                if let Some(item) = items.iter().rev().find(|i| i.contains(at)) {
                    return self.act(item.hit, info, &s);
                }
            }
            _ => {}
        }
        Action::Taken
    }

    fn act(&mut self, hit: Hit, info: &Info, s: &Screen) -> Action {
        let play = |me: &mut Self, mode, resume| {
            me.open = false;
            Action::Play { mode, resume }
        };
        match hit {
            // Spun on the press already.
            Hit::Logo(_) => {}
            Hit::Continue => return play(self, info.live, true),
            Hit::Card(mode) => return play(self, mode, info.card(mode).resume.is_some()),
            Hit::Fresh(mode) => return play(self, mode, false),
            Hit::CustomFold => {
                self.custom_open = !self.custom_open;
                if self.custom_open {
                    // Bring the options into view.
                    self.scroll = self.max_scroll(s, info);
                } else {
                    self.scroll = self.scroll.min(self.max_scroll(s, info));
                }
            }
            Hit::Segment(row, i) => {
                row.set(&mut self.custom, row.values()[i]);
                if self.persist {
                    engine::tune::storage::save(CUSTOM_KEY, &self.custom.to_string());
                }
                return Action::Custom;
            }
            Hit::StartCustom => return play(self, Mode::Custom, false),
            Hit::ResumeCustom => return play(self, Mode::Custom, true),
            Hit::Dev => {
                self.dev = !self.dev;
                if self.persist {
                    engine::tune::storage::save(DEV_KEY, if self.dev { "on" } else { "off" });
                }
            }
        }
        Action::Taken
    }

    /// Draws the button, and the menu screen while open. Call this last.
    pub fn draw(&self, s: &mut Shapes, sc: Screen, info: &Info) {
        let view = s.view;
        s.view = View::PIXELS;
        if self.open {
            self.draw_screen(s, &sc, info);
        }
        let at = Self::button(&sc);
        let line = Vec2::new(sc.em(1.1), sc.em(0.13));
        for k in [-1.0, 0.0, 1.0] {
            s.rounded_rect(at + Vec2::new(0.0, k * sc.em(0.34)), line, line.y, rgba(TEXT, 0.6));
        }
        s.view = view;
    }

    fn draw_screen(&self, s: &mut Shapes, sc: &Screen, info: &Info) {
        s.rect(sc.size * 0.5, sc.size, rgb(BG));
        let (items, _) = self.layout(sc, info);
        let up = Vec2::new(0.0, self.scroll);
        let (left, w) = Self::column(sc);
        let left_text = |s: &mut Shapes, x: f32, y: f32, size: f32, text: &str, color| {
            let tw = s.text_width(size, text);
            s.text(Vec2::new(x + tw * 0.5, y), size, text, color);
        };

        for item in &items {
            let c = item.center - up;
            let size = item.size;
            match item.hit {
                Hit::Logo(i) => {
                    let die = sc.em(1.75);
                    let k = (self.time - self.spins[i]) / 0.44;
                    let angle = if (0.0..1.0).contains(&k) { std::f32::consts::TAU * ease_out(k) } else { 0.0 };
                    if i + 1 < LOGO {
                        draw_face(s, c, die, i as u32 + 1, die_color(i as u32 + 1), angle);
                    } else {
                        // The seventh die: a value the game never deals.
                        let wobble = if (0.0..1.0).contains(&k) { (k * 18.0).sin() * 0.25 * (1.0 - k) } else { 0.0 };
                        s.rounded_rect(c, Vec2::splat(die), die * 0.2, rgba(SHINE, 0.25)).soft(die * 0.5);
                        s.rounded_rect(c, Vec2::splat(die), die * 0.2, rgb(SURFACE))
                            .outline(sc.em(0.08), rgba(SHINE, 0.6))
                            .rotate(wobble);
                        s.text(c, die * 0.6, "?", rgb(SHINE)).rotate(wobble);
                    }
                    if i == 0 {
                        let title = Vec2::new(sc.size.x * 0.5, c.y + die * 0.5 + sc.em(2.25));
                        s.text(title, sc.em(2.75), "Dice Merge", rgb(TEXT));
                    }
                }
                Hit::Continue => {
                    s.rounded_rect(c, size, sc.em(0.9), rgba(ACCENT, 0.12)).outline(sc.em(0.08), rgba(ACCENT, 0.45));
                    let x = c.x - size.x * 0.5 + sc.em(1.0);
                    left_text(s, x, c.y - sc.em(0.55), sc.em(1.1), "Continue", rgb(ACCENT));
                    let score = info.card(info.live).resume.unwrap_or(0.0);
                    let line = format!("{} · {} pts", title(info.live), score.round());
                    left_text(s, x, c.y + sc.em(0.65), sc.em(0.75), &line, rgb(DIM));
                    chevron(s, Vec2::new(c.x + size.x * 0.5 - sc.em(1.25), c.y), sc.em(0.5), 0.0, rgb(ACCENT));
                }
                Hit::Card(mode) => {
                    let color = die_color(face(mode));
                    let corner = sc.em(1.0);
                    s.rounded_rect(c + Vec2::new(0.0, sc.em(0.35)), size, corner, rgba(INK, 0.5)).soft(sc.em(0.6));
                    s.rounded_rect(c, size, corner, color);
                    // A die's bevel: dark below, a lighter rim on top.
                    s.rounded_rect(
                        c + Vec2::new(0.0, size.y * 0.5 - sc.em(0.25)),
                        Vec2::new(size.x - corner, sc.em(0.12)),
                        0.0,
                        rgba(INK, 0.18),
                    );
                    let tile = Vec2::new(c.x - size.x * 0.5 + sc.em(0.9) + sc.em(1.6), c.y);
                    s.rounded_rect(tile, Vec2::splat(sc.em(3.25)), sc.em(0.85), rgba(INK, 0.28));
                    draw_face(s, tile, sc.em(2.1), face(mode), rgb(TEXT), 0.0);
                    let card = info.card(mode);
                    let x = tile.x + sc.em(2.4);
                    left_text(s, x, c.y - sc.em(1.25), sc.em(1.4), title(mode), rgb(INK));
                    left_text(s, x, c.y + sc.em(0.35), sc.em(0.72), &card.rules, rgba(INK, 0.8));
                    let mut meta = format!("BEST {}", card.best.round());
                    if card.resume.is_some() {
                        meta.push_str(" · IN PROGRESS");
                    }
                    left_text(s, x, c.y + sc.em(1.5), sc.em(0.62), &meta, rgba(INK, 0.6));
                }
                Hit::Fresh(_) => {
                    s.rounded_rect(c, size, sc.em(0.5), rgba(INK, 0.15)).outline(sc.em(0.07), rgba(INK, 0.4));
                    s.text(c, sc.em(0.6), "NEW GAME", rgb(INK));
                }
                Hit::CustomFold => {
                    // Quieter than the presets: an outline, in the dim role.
                    s.rounded_rect(c, size, sc.em(0.9), rgba(SURFACE, 0.5)).outline(sc.em(0.07), rgb(LINE));
                    let x = c.x - size.x * 0.5 + sc.em(1.0);
                    left_text(s, x, c.y - sc.em(0.55), sc.em(1.05), "Custom", rgb(DIM));
                    left_text(s, x, c.y + sc.em(0.7), sc.em(0.62), &info.card(Mode::Custom).rules, rgba(DIM, 0.8));
                    let turn = if self.custom_open { std::f32::consts::FRAC_PI_2 } else { 0.0 };
                    chevron(s, Vec2::new(c.x + size.x * 0.5 - sc.em(1.25), c.y), sc.em(0.42), turn, rgb(DIM));
                }
                Hit::Segment(row, i) => {
                    let values = row.values();
                    if i == 0 {
                        left_text(s, left + sc.em(1.0), c.y, sc.em(0.8), row.label(), rgb(TEXT));
                        let track = Vec2::new(values.len() as f32 * size.x + sc.em(0.3), size.y + sc.em(0.3));
                        let tc = Vec2::new(c.x - size.x * 0.5 + track.x * 0.5 - sc.em(0.15), c.y);
                        s.rounded_rect(tc, track, sc.em(0.6), rgb(CELL)).outline(sc.em(0.06), rgb(LINE));
                    }
                    let on = row.get(&self.custom) == values[i];
                    if on {
                        s.rounded_rect(c, size - Vec2::splat(sc.em(0.1)), sc.em(0.45), rgb(SURFACE))
                            .outline(sc.em(0.06), rgba(TEXT, 0.35));
                    }
                    let ink = if on { rgb(TEXT) } else { rgb(DIM) };
                    match (row, values[i]) {
                        (Row::Gravity, 0) => {
                            s.text(c, sc.em(0.7), "OFF", ink);
                        }
                        (Row::Gravity, v) => arrow(s, c, sc.em(0.95), Dir::ALL[v - 1], ink),
                        (_, v) => {
                            s.text(c, sc.em(0.85), &v.to_string(), ink);
                        }
                    }
                }
                Hit::StartCustom | Hit::ResumeCustom => {
                    let start = item.hit == Hit::StartCustom;
                    let fill = if start { rgb(SURFACE) } else { rgba(SURFACE, 0.0) };
                    s.rounded_rect(c, size, sc.em(0.7), fill).outline(sc.em(0.07), rgb(LINE));
                    let label = if start { "START CUSTOM GAME" } else { "RESUME" };
                    s.text(c, sc.em(0.8), label, rgb(if start { TEXT } else { DIM }));
                }
                Hit::Dev => {
                    left_text(s, c.x - size.x * 0.5 + sc.em(1.0), c.y, sc.em(0.8), "DEV MODE", rgb(DIM));
                    let track = Vec2::new(sc.em(2.6), sc.em(1.4));
                    let tc = Vec2::new(c.x + size.x * 0.5 - sc.em(1.0) - track.x * 0.5, c.y);
                    s.rounded_rect(tc, track, track.y * 0.5, rgba(TEXT, if self.dev { 0.6 } else { 0.15 }));
                    let side = if self.dev { 1.0 } else { -1.0 };
                    let knob = tc + Vec2::new(side * (track.x - track.y) * 0.5, 0.0);
                    s.circle(knob, track.y * 0.38, rgb(if self.dev { SURFACE } else { TEXT }));
                    let version = format!("VERSION {}", engine::version::current(VERSIONS));
                    s.text(c + Vec2::new(0.0, size.y * 0.5 + sc.em(0.6)), sc.em(0.65), &version, rgb(DIM));
                }
            }
        }
        let _ = w;
    }
}

/// A die face for the menu: a flat colour with ink pips.
fn draw_face(s: &mut Shapes, center: Vec2, size: f32, value: u32, color: [f32; 4], angle: f32) {
    s.rounded_rect(center, Vec2::splat(size), size * 0.2, color).rotate(angle);
    let r = Vec2::from_angle(angle);
    for &(x, y) in pips(value) {
        s.circle(center + r.rotate(Vec2::new(x, y) * size * 0.25), size * 0.065, rgba(INK, 0.7));
    }
}

/// A ">" of two bars, turned by `angle`.
fn chevron(s: &mut Shapes, center: Vec2, size: f32, angle: f32, color: [f32; 4]) {
    let bar = Vec2::new(size * 0.85, size * 0.22);
    let r = Vec2::from_angle(angle);
    for k in [-1.0f32, 1.0] {
        let tilt = -k * std::f32::consts::FRAC_PI_4;
        let off = r.rotate(Vec2::new(0.0, k * size * 0.3));
        s.rounded_rect(center + off, bar, bar.y * 0.5, color).rotate(angle + tilt);
    }
}

/// An arrow pointing in `dir`: a shaft and a chevron head.
fn arrow(s: &mut Shapes, center: Vec2, size: f32, dir: Dir, color: [f32; 4]) {
    let step = dir.step();
    let d = Vec2::new(step.x as f32, step.y as f32);
    let angle = d.y.atan2(d.x);
    let shaft = Vec2::new(size * 0.8, size * 0.14);
    s.rounded_rect(center - d * size * 0.05, shaft, shaft.y * 0.5, color).rotate(angle);
    chevron(s, center + d * size * 0.2, size * 0.55, angle, color);
}

#[cfg(test)]
mod tests {
    use super::*;

    fn screen() -> Screen {
        Screen::new(Vec2::new(375.0, 812.0), 1.0)
    }

    fn info(resume: bool) -> Info {
        let card = Card { rules: String::new(), best: 0.0, resume: resume.then_some(120.0) };
        Info { cards: [card.clone(), card.clone(), card], live: Mode::Packed }
    }

    fn at(m: &ModeMenu, hit: Hit, info: &Info) -> Vec2 {
        let (items, _) = m.layout(&screen(), info);
        items.iter().find(|i| i.hit == hit).expect("laid out").center - Vec2::new(0.0, m.scroll)
    }

    #[test]
    fn versions_step_one_at_a_time() {
        assert_eq!(engine::version::check(VERSIONS), Ok(()));
    }

    #[test]
    fn the_button_opens_and_shuts_it() {
        let mut m = ModeMenu::unsaved();
        let info = info(false);
        let button = ModeMenu::button(&screen());
        assert_eq!(m.input(Input::Tap(Vec2::new(100.0, 400.0)), screen(), &info), Action::Pass);
        assert_eq!(m.input(Input::Tap(button), screen(), &info), Action::Taken);
        assert!(m.open);
        m.input(Input::Tap(button), screen(), &info);
        assert!(!m.open);
    }

    #[test]
    fn a_card_plays_its_mode_resuming_an_unfinished_game() {
        for resume in [false, true] {
            let mut m = ModeMenu::unsaved();
            let info = info(resume);
            m.show();
            let p = at(&m, Hit::Card(Mode::Stacked), &info) - Vec2::new(100.0, 0.0);
            assert_eq!(m.input(Input::Tap(p), screen(), &info), Action::Play { mode: Mode::Stacked, resume });
            assert!(!m.open);
        }
        let mut m = ModeMenu::unsaved();
        let info = info(true);
        m.show();
        let p = at(&m, Hit::Fresh(Mode::Packed), &info);
        assert_eq!(m.input(Input::Tap(p), screen(), &info), Action::Play { mode: Mode::Packed, resume: false });
    }

    #[test]
    fn custom_unfolds_and_its_options_change() {
        let mut m = ModeMenu::unsaved();
        let info = info(false);
        m.show();
        let fold = at(&m, Hit::CustomFold, &info);
        m.input(Input::Tap(fold), screen(), &info);
        assert!(m.custom_open);
        let p = at(&m, Hit::Segment(Row::Width, 5), &info);
        assert_eq!(m.input(Input::Tap(p), screen(), &info), Action::Custom);
        assert_eq!(m.custom.width, 8);
        let p = at(&m, Hit::Segment(Row::Gravity, 2), &info);
        m.input(Input::Tap(p), screen(), &info);
        assert_eq!(m.custom.gravity, Some(Dir::Up));
        let p = at(&m, Hit::StartCustom, &info);
        assert_eq!(m.input(Input::Tap(p), screen(), &info), Action::Play { mode: Mode::Custom, resume: false });
    }

    #[test]
    fn a_finger_sliding_over_the_logo_spins_each_die_it_crosses() {
        use engine::Pointer;
        let mut m = ModeMenu::unsaved();
        let info = info(false);
        m.show();
        m.time = 5.0;
        let press =
            |m: &mut ModeMenu, phase, pos| m.input(Input::Pointer(Pointer { id: 1, phase, pos }), screen(), &info);
        let [first, second, third] = [0, 1, 2].map(|i| at(&m, Hit::Logo(i), &info));
        press(&mut m, Phase::Down, first);
        press(&mut m, Phase::Move, second);
        m.input(Input::DragStart(first), screen(), &info);
        press(&mut m, Phase::Move, third);
        assert_eq!(m.spins[..3], [5.0, 5.0, 5.0], "every die crossed spun");
        assert_eq!(m.scroll, 0.0, "and the screen didn't scroll");
        press(&mut m, Phase::Up, third);
        assert!(m.spins[3..].iter().all(|&t| t < 0.0));
    }

    #[test]
    fn everything_fits_or_scrolls_into_reach() {
        let mut m = ModeMenu::unsaved();
        let info = info(true);
        m.show();
        m.custom_open = true;
        m.scroll = m.max_scroll(&screen(), &info);
        let dev = at(&m, Hit::Dev, &info);
        assert!(dev.y < screen().size.y, "dev mode reachable at {dev}");
    }
}
