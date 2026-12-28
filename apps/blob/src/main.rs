//! Blob Merge: the game from `crates/blob`, drawn as goo (see `look`), with
//! every force, rule and look constant live in the config panel.
//!
//! Move or drag to aim the launcher around the ring; release (or click) to
//! launch.
//!
//! Native: `cargo run -p blob-app`, or `-- --snapshot out.png` for a headless
//! strip of a seeded field taking a few launches.

mod config;
mod look;
mod stage;
mod zoo;

#[cfg(not(target_arch = "wasm32"))]
use blob::Value;
use blob::{BigUint, Game, Rng};
use engine::glam::Vec2;
use engine::number::abbreviate_past;
use engine::{Anchor, App, Frame, Input, Menu, Phase, Reply, Screen, Shapes, Tuner, View};

use config::{Config, PLAY, ZOO};
use look::{BG, DIM, TEXT, rgb};
use stage::{SCORE_DIGITS, Stage};
use zoo::Zoo;

/// Height of the readout at the top, in ems; the pool's blobs hang below it.
const READOUT: f32 = 3.5;
/// The pool's least distance to the screen's sides, in ems, and how far apart
/// its blobs sit × their size. Eleven, the pool from 2k to 512k, fit one row on
/// a phone 360 px wide.
const POOL_MARGIN: f32 = 0.5;
const POOL_PITCH: f32 = 1.12;
const SAVE_KEY: &str = "blob-game";
/// The saved game's colour draw (`look::draw_group_colours`).
const COLOURS_KEY: &str = "blob-colours";
const BEST_KEY: &str = "blob-best";
/// How often a game in play is saved, s.
const SAVE_EVERY: f32 = 0.5;

struct BlobApp {
    tuner: Tuner<Config>,
    stage: Stage,
    /// Seeds each new game, and the draw of its colours.
    rng: Rng,
    colour_rng: Rng,
    view: View,
    /// Whether a press started on the game, so its release launches.
    pressed: bool,
    /// The seed of this game's colour draw.
    colours: u64,
    menu: Menu,
    /// Height of the whole band in ems, easing as the pool gains or loses a row.
    band: f32,
    /// The highest score reached on this device.
    best: BigUint,
    /// Whether the game is saved as it goes; off for headless snapshots.
    persist: bool,
    /// When it was last saved, on the stage's clock.
    saved: f32,
    /// The implementation zoo, there while its view is picked.
    zoo: Option<Zoo>,
}

impl BlobApp {
    fn new(tuner: Tuner<Config>, seed: u64) -> Self {
        let mut app = Self {
            stage: Stage::new(&tuner.current, seed),
            tuner,
            rng: Rng::new(seed),
            colour_rng: Rng::new(seed ^ 0x5eed),
            view: View::PIXELS,
            pressed: false,
            colours: 0,
            menu: Menu::new(Anchor::TOP, Vec2::new(0.0, 1.75), engine::version::current(VERSIONS)),
            band: 0.0,
            best: BigUint::ZERO,
            persist: false,
            saved: 0.0,
            zoo: None,
        };
        app.reset();
        app
    }

    /// Picks up the saved game, if there's one, and saves from here on.
    fn resume(mut self) -> Self {
        self.persist = true;
        let rules = self.tuner.current.rules();
        let saved = engine::tune::storage::load(SAVE_KEY).and_then(|text| Game::from_save(rules, &text));
        if let Some(game) = saved {
            self.stage = Stage::with(game, self.rng.next_u64());
            // It was already there, so nothing grows in.
            self.stage.born.clear();
            if let Some(seed) = engine::tune::storage::load(COLOURS_KEY).and_then(|t| t.trim().parse().ok()) {
                self.colours = seed;
                look::draw_group_colours(seed);
            }
        }
        // Without a best yet, the game under way is the best so far.
        let best = engine::tune::storage::load(BEST_KEY).and_then(|t| t.trim().parse().ok());
        self.best = best.unwrap_or_else(|| self.stage.game.score.clone());
        self
    }

    fn save(&mut self) {
        self.saved = self.stage.time;
        if self.persist {
            engine::tune::storage::save(SAVE_KEY, &self.stage.game.to_save());
            engine::tune::storage::save(COLOURS_KEY, &self.colours.to_string());
            engine::tune::storage::save(BEST_KEY, &self.best.to_string());
        }
    }

    /// Forgets the best score; the game under way can set the next one.
    fn reset_best(&mut self) {
        self.best = BigUint::ZERO;
        self.save();
    }

    fn reset(&mut self) {
        // The launcher stays where the player left it.
        let aim = self.stage.aim;
        self.stage = Stage::new(&self.tuner.current, self.rng.next_u64());
        self.stage.aim = aim;
        self.colours = self.colour_rng.next_u64();
        look::draw_group_colours(self.colours);
        self.save();
    }

    /// A release launches; once the game is over, it starts the next after a
    /// moment.
    fn release(&mut self) {
        match self.stage.ended {
            Some(t) if self.stage.time - t > 1.0 => self.reset(),
            Some(_) => {}
            None => self.stage.launch(&self.tuner.current),
        }
    }

    fn aim_at(&mut self, screen: Vec2) {
        let d = self.view.to_world(screen) - self.stage.game.field.centre;
        if d.length() > 1e-3 {
            self.stage.aim = d.y.atan2(d.x);
        }
    }

    /// Opens or shuts the zoo as the panel's View card says. The panel is how
    /// to leave the zoo, so with Dev mode off there's only the game.
    fn pick_view(&mut self) {
        if !self.menu.dev && self.persist {
            self.tuner.view = PLAY;
        }
        match (&self.zoo, self.tuner.view == ZOO) {
            (None, true) => {
                self.pressed = false;
                self.zoo = Some(Zoo::new(&self.tuner.current));
            }
            (Some(_), false) => self.zoo = None,
            _ => {}
        }
    }

    /// Fits the ring, and the launcher blob on it, into the screen below the
    /// band, with a little room to spare.
    fn fit(&self, screen: &Screen, centre: Vec2) -> View {
        let c = &self.tuner.current;
        let top = screen.em(self.band);
        let area = screen.size - Vec2::new(0.0, top + screen.em(0.5));
        View::fit_area(Vec2::splat(2.0 * (c.ring + c.radius * 1.4)), centre, Vec2::new(0.0, top), area)
    }
}

impl App for BlobApp {
    fn input(&mut self, input: Input, frame: &Frame) {
        match self.menu.input(input, frame.screen()) {
            Reply::Pass => {}
            Reply::Taken => {
                self.pressed = false;
                return;
            }
            Reply::NewGame => {
                self.pressed = false;
                self.tuner.view = PLAY;
                self.reset();
                return;
            }
        }
        if let Some(zoo) = &mut self.zoo {
            zoo.input(input, frame.screen().em, &mut self.tuner);
            return;
        }
        if let Input::Pointer(p) = input {
            match p.phase {
                Phase::Down => {
                    self.pressed = true;
                    self.aim_at(p.pos);
                }
                Phase::Move => self.aim_at(p.pos),
                Phase::Up => {
                    if std::mem::take(&mut self.pressed) {
                        self.aim_at(p.pos);
                        self.release();
                    }
                }
                Phase::Cancel => self.pressed = false,
            }
        }
    }

    fn update(&mut self, dt: f32) {
        self.pick_view();
        // What a step throws takes its colour now, before the frame is drawn.
        look::set_ramps(&self.tuner.current);
        if self.menu.open {
            self.stage.still();
            if let Some(zoo) = &mut self.zoo {
                zoo.still();
            }
            return;
        }
        if let Some(zoo) = &mut self.zoo {
            // The game waits, as it does behind the menu.
            self.stage.still();
            zoo.update(&self.tuner.current, dt);
            return;
        }
        let (score, over) = (self.stage.game.score.clone(), self.stage.ended.is_some());
        self.stage.update(&self.tuner.current, dt);
        // Only on scoring, so a best just reset stays gone until then.
        if self.stage.game.score > score && self.stage.game.score > self.best {
            self.best = self.stage.game.score.clone();
        }
        let ended = self.stage.ended.is_some();
        if (ended && !over) || (!ended && self.stage.time - self.saved >= SAVE_EVERY) {
            self.save();
        }
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        self.pick_view();
        look::set_ramps(&self.tuner.current);
        let c = self.tuner.current.clone();
        let screen = f.screen();
        s.clear = rgb(BG);
        if let Some(zoo) = &mut self.zoo {
            zoo.frame(f, &mut self.tuner, s);
            self.menu.draw(s, screen);
            return;
        }
        let pool = self.stage.game.pool();
        let pitch = c.pool_size * POOL_PITCH;
        let shown = if c.pool_opacity > 0.0 { pool.len() } else { 0 };
        let rows = look::pool_rows(shown, screen.size.x / screen.em - 2.0 * POOL_MARGIN + pitch - c.pool_size, pitch);
        // However big the blobs are set, the field keeps some of the screen.
        let band = (READOUT + rows.len() as f32 * pitch).min(screen.size.y / screen.em * 0.6);
        // The first frame has nothing to ease from.
        let ease = if self.band > 0.0 { 1.0 - (-6.0 * f.dt).exp() } else { 1.0 };
        self.band += (band - self.band) * ease;
        self.view = self.fit(&screen, self.stage.centre(f.alpha));
        self.stage.draw(s, &c, self.view, screen, View::PIXELS, screen.em(self.band), f.alpha);

        // The band: a plain readout on the left, the next blob on the right.
        s.view = View::PIXELS;
        let left = |s: &Shapes, size: f32, text: &str, y: f32| {
            screen.at(Anchor::TOP_LEFT, Vec2::new(screen.em(1.0) + s.text_width(size, text) * 0.5, screen.em(y)))
        };
        let g = &self.stage.game;
        let score = abbreviate_past(&g.score, SCORE_DIGITS);
        let line = if g.combo > 1 { format!("{score}  ×{}", g.combo) } else { score };
        let size = screen.em(1.4);
        s.text(left(s, size, &line, 1.4), size, &line, rgb(TEXT));
        let top = screen.at(Anchor::TOP, Vec2::new(0.0, screen.em(READOUT)));
        look::draw_pool(s, &c, &pool, &rows, top, screen.em(c.pool_size * 0.5), screen.em(pitch));
        let size = screen.em(0.7);
        if self.best > BigUint::ZERO {
            let best = format!("BEST {}", abbreviate_past(&self.best, SCORE_DIGITS));
            s.text(left(s, size, &best, 2.75), size, &best, rgb(DIM));
        }
        if let Some(&(g, v)) = g.queue.get(1) {
            let next = screen.at(Anchor::TOP_RIGHT, Vec2::new(-screen.em(2.0), screen.em(1.75)));
            look::draw_one(s, &c, next, screen.em(1.0), g, v, Some(v) == self.stage.shown_peak(), self.stage.time);
            let size = screen.em(0.8);
            s.text(next - Vec2::new(screen.em(1.6) + s.text_width(size, "NEXT") * 0.5, 0.0), size, "NEXT", rgb(DIM));
        }

        self.stage.draw_ended(s, screen, View::PIXELS, &self.best);
        if let Some(t) = self.stage.ended
            && self.stage.time - t > 1.0
        {
            let mid = screen.size * 0.5;
            s.text(mid + Vec2::new(0.0, screen.em(4.0)), screen.em(0.8), "TAP TO PLAY AGAIN", rgb(DIM));
        }
        self.menu.draw(s, screen);
        s.view = self.view;
    }

    fn config(&mut self) -> Option<&mut dyn engine::tune::Config> {
        Some(&mut self.tuner)
    }

    fn overlay(&self) -> bool {
        self.menu.dev
    }

    fn config_widget_top(&self) -> bool {
        true
    }

    fn config_actions(&mut self, ui: &mut engine::egui::Ui) {
        use engine::egui::Button;
        let half = [(ui.available_width() - ui.spacing().item_spacing.x) / 2.0, 0.0];
        if ui.add(Button::new("New game").min_size(half.into())).clicked() {
            self.tuner.view = PLAY;
            self.reset();
        }
        if ui.add_enabled(self.best > BigUint::ZERO, Button::new("Reset best").min_size(half.into())).clicked() {
            let best = abbreviate_past(&self.best, SCORE_DIGITS);
            if engine::tune::confirm(&format!("Reset your best score? It's {best}, and this can't be undone.")) {
                self.reset_best();
            }
        }
    }
}

/// The game's versions, newest first.
const VERSIONS: &str = include_str!("../VERSIONS.md");

/// The values `--snapshot-digits` shows, as doublings: dark and light digits,
/// the last value written out, the first abbreviated ones, and one past 2^64.
#[cfg(not(target_arch = "wasm32"))]
const DIGIT_VALUES: [u32; 9] = [1, 3, 6, 8, 11, 13, 14, 17, 70];

/// The opening on the In-dev profile, its two launches made: the second novas.
#[cfg(not(target_arch = "wasm32"))]
fn nova_scene() -> BlobApp {
    let mut app = BlobApp::new(Tuner::unsaved(), 7);
    app.tuner.current = Config::in_dev();
    for _ in 0..2 {
        app.stage.launch(&app.tuner.current);
        for _ in 0..60 {
            app.update(1.0 / 120.0);
        }
    }
    app
}

/// Two 4096s about to merge on the In-dev profile, which puts 2 out of the pool.
#[cfg(not(target_arch = "wasm32"))]
fn exclusion_scene() -> BlobApp {
    let mut app = BlobApp::new(Tuner::unsaved(), 7);
    app.tuner.current = Config::in_dev();
    let f = &mut app.stage.game.field;
    *f = blob::Field::new();
    for (g, v, x, y) in [
        (0, 4096, -22.0, 0.0),
        (0, 4096, 22.0, 0.0),
        (1, 2, -40.0, -44.0),
        (0, 2, 44.0, 42.0),
        (1, 2, 0.0, 84.0),
        (1, 8, 0.0, -44.0),
        (0, 16, 46.0, -42.0),
        (1, 64, 0.0, 42.0),
        (0, 512, -46.0, 42.0),
    ] {
        f.add(g, v, Vec2::new(x, y));
    }
    app.stage.born.clear();
    app
}

#[cfg(not(target_arch = "wasm32"))]
fn until_freeze(app: &mut BlobApp) {
    for _ in 0..1200 {
        if app.stage.freeze.on() {
            return;
        }
        app.update(1.0 / 120.0);
    }
    panic!("nothing froze the game in 10 s");
}

fn fresh_seed() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

fn main() {
    engine::palette::use_palette(look::PALETTE);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        if engine::tune::diff_command::<Config>(&args) {
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-goo") {
            // Close up: a bonded trio merging, a tethered pair, and the peak.
            let path = args.get(i + 1).map_or("goo.png", String::as_str).to_string();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            let c = &mut app.tuner.current;
            (c.mode, c.ring, c.rim) = (0, 120.0, 90.0);
            app.reset();
            let f = &mut app.stage.game.field;
            *f = blob::Field::new();
            for (g, v, x, y) in [
                (0, 8, -30.0, -20.0),
                (0, 8, 22.0, -20.0),
                (0, 8, -4.0, 26.0),
                (1, 4, 30.0, 62.0),
                (1, 4, 82.0, 50.0),
                (2, 32, -62.0, 52.0),
                (2, 4, -20.0, 80.0),
                (1, 16, 70.0, -40.0),
            ] {
                f.add(g, v, Vec2::new(x, y));
            }
            app.stage.born.clear();
            let times = [0.02, 0.15, 0.32, 0.6, 1.1];
            engine::headless::snapshot_strip(&mut app, 520, 600, &times, path.as_ref());
            println!("wrote {path}");
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-pool") {
            // The pool in the band at the opening, before the floor rises, and
            // late: one file each, `<file>-<log2 of the peak>.png`.
            let path = std::path::PathBuf::from(args.get(i + 1).map_or("pool.png", String::as_str));
            let size = args.iter().position(|a| a == "--size").and_then(|i| args.get(i + 1)?.split_once('x'));
            let size = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?)));
            let (w, h) = size.unwrap_or((390, 760));
            for exp in [3, 9, 12, 23, 40] {
                let mut app = BlobApp::new(Tuner::unsaved(), 7);
                app.best = 123_456u32.into();
                app.stage.game.field.add(0, Value::pow2(exp), Vec2::new(30.0, 40.0));
                app.stage.game.record = app.stage.game.record.max(exp);
                let name = format!("{}-{exp}.png", path.file_stem().unwrap_or_default().to_string_lossy());
                engine::headless::snapshot_strip(&mut app, w, h, &[0.5], &path.with_file_name(&name));
                println!("wrote {name}");
            }
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-digits") {
            // Very close up, so the digits are drawn far above their atlas size:
            // light and dark digits with their shadows, and abbreviated values.
            let path = args.get(i + 1).map_or("digits.png", String::as_str).to_string();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            let c = &mut app.tuner.current;
            (c.mode, c.ring, c.rim, c.well, c.centre_follow, c.exclude) = (0, 90.0, 86.0, 0.0, 0.0, false);
            app.reset();
            let f = &mut app.stage.game.field;
            *f = blob::Field::new();
            for (k, v) in DIGIT_VALUES.into_iter().enumerate() {
                let (col, row) = ((k % 3) as f32 - 1.0, (k / 3) as f32 - 1.0);
                f.add(k as u8 % 6, Value::pow2(v), Vec2::new(col * 54.0, row * 54.0 - 16.0));
            }
            app.stage.born.clear();
            engine::headless::snapshot_strip(&mut app, 900, 900, &[0.02], path.as_ref());
            println!("wrote {path}");
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-flair") {
            // The In-dev profile's nova, then its exclusion, each from the
            // freeze on: `<file>-nova.png` and `<file>-exclusion.png`.
            let path = args.get(i + 1).map_or("flair.png", String::as_str).trim_end_matches(".png").to_string();
            for (name, mut app) in [("nova", nova_scene()), ("exclusion", exclusion_scene())] {
                until_freeze(&mut app);
                let hold = app.stage.freeze.length;
                let times = [0.03, hold * 0.5, hold * 0.95, hold + 0.06, hold + 0.2, hold + 0.5];
                let path = format!("{path}-{name}.png");
                engine::headless::snapshot_strip(&mut app, 375, 640, &times, path.as_ref());
                println!("wrote {path}");
            }
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-zoo") {
            // The zoo at each `--at` time, side by side; a tall `--size` shows
            // more of the page.
            let path = args.get(i + 1).map_or("zoo.png", String::as_str).to_string();
            let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let size = after("--size").and_then(|s| s.split_once('x'));
            let (w, h) = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((390, 844));
            let times = after("--at").map_or("1.5", String::as_str);
            let times: Vec<f32> = times.split(',').filter_map(|t| t.parse().ok()).collect();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            app.tuner.view = ZOO;
            engine::headless::snapshot_strip(&mut app, w, h, &times, path.as_ref());
            println!("wrote {path}");
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-menu") {
            let path = args.get(i + 1).map_or("menu.png", String::as_str).to_string();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            app.menu.open = true;
            engine::headless::snapshot_strip(&mut app, 375, 812, &[0.5], path.as_ref());
            println!("wrote {path}");
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-warn") {
            // No well, so two strays sit outside the rim and run down the grace.
            let path = args.get(i + 1).map_or("warn.png", String::as_str).to_string();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            let c = &mut app.tuner.current;
            (c.well, c.centre_follow) = (0.0, 0.0);
            app.reset();
            let f = &mut app.stage.game.field;
            *f = blob::Field::new();
            for (g, v, x, y) in [
                (0, 8, -40.0, -30.0),
                (1, 4, 24.0, -36.0),
                (2, 16, -10.0, 34.0),
                (1, 2, 62.0, 30.0),
                (0, 32, 150.0, -60.0),
                (2, 4, -120.0, 110.0),
            ] {
                f.add(g, v, Vec2::new(x, y));
            }
            app.stage.born.clear();
            app.stage.still();
            let times = [0.5, 1.2, 3.0, 4.0, 5.2, 6.2];
            engine::headless::snapshot_strip(&mut app, 375, 640, &times, path.as_ref());
            println!("wrote {path}");
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot") {
            let path = args.get(i + 1).map_or("snapshot.png", String::as_str).to_string();
            let mut app = BlobApp::new(Tuner::unsaved(), 7);
            for (k, aim) in [0.3f32, 2.4, 4.2, 5.5].into_iter().enumerate() {
                for _ in 0..(30 + 20 * k) {
                    app.update(1.0 / 120.0);
                }
                app.stage.aim = aim;
                app.stage.launch(&app.tuner.current);
            }
            // The last launch, from the left, in flight.
            app.stage.aim = std::f32::consts::PI;
            app.stage.launch(&app.tuner.current);
            let times = [0.0, 0.08, 0.16, 0.3, 0.6, 1.5];
            engine::headless::snapshot_strip(&mut app, 300, 510, &times, path.as_ref());
            println!("wrote {path}");
            return;
        }
    }
    engine::run(BlobApp::new(Tuner::new(), fresh_seed()).resume());
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_step_one_at_a_time() {
        assert_eq!(engine::version::check(VERSIONS), Ok(()));
    }

    /// Launches at the centre until the score rises past where it was.
    fn play_until_scoring(app: &mut BlobApp) {
        let score = app.stage.game.score.clone();
        for step in 0..6000 {
            if step % 120 == 0 {
                app.stage.launch(&app.tuner.current);
            }
            app.update(1.0 / 120.0);
            if app.stage.game.score > score {
                return;
            }
        }
        panic!("nothing merged");
    }

    #[test]
    fn best_follows_the_score_and_outlives_the_game() {
        let mut app = BlobApp::new(Tuner::unsaved(), 7);
        play_until_scoring(&mut app);
        let best = app.stage.game.score.clone();
        assert_eq!(app.best, best);
        app.reset();
        assert_eq!((&app.stage.game.score, &app.best), (&BigUint::ZERO, &best));
    }

    #[test]
    fn best_stays_reset_until_the_next_points() {
        let mut app = BlobApp::new(Tuner::unsaved(), 7);
        play_until_scoring(&mut app);
        app.reset_best();
        app.stage.game.field = blob::Field::new();
        app.update(1.0 / 120.0);
        assert_eq!(app.best, BigUint::ZERO);
        play_until_scoring(&mut app);
        assert_eq!(app.best, app.stage.game.score);
    }

    const DT: f32 = 1.0 / 120.0;

    fn positions(app: &BlobApp) -> Vec<Vec2> {
        app.stage.game.field.blobs.iter().map(|b| b.pos).collect()
    }

    #[test]
    fn flair_still_being_tried_ships_off_and_is_on_in_dev() {
        let (c, d) = (Config::default(), Config::in_dev());
        let trying = |c: &Config| {
            let sparks = c.nova_sparks as f32;
            [c.nova_dim, c.nova_rays, c.nova_glow, c.nova_flash, c.exclude_dim, c.exclude_flash, sparks]
        };
        assert!(trying(&c).iter().all(|v| *v == 0.0) && trying(&d).iter().all(|v| *v > 0.0));
        assert!(d.rules() == c.rules() && d.physics() == c.physics(), "in-dev only changes the look");
    }

    #[test]
    fn freeze_a_nova_holds_the_game_for_its_length() {
        let mut app = nova_scene();
        until_freeze(&mut app);
        let (time, field) = (app.stage.time, positions(&app));
        let steps = (app.stage.freeze.length / DT) as usize - 1;
        for _ in 0..steps {
            app.update(DT);
        }
        assert_eq!((app.stage.time, positions(&app)), (time, field.clone()));
        for _ in 0..10 {
            app.update(DT);
        }
        assert!(app.stage.time > time && positions(&app) != field, "it moves on");
    }

    #[test]
    fn freeze_an_exclusion_holds_the_game_once_for_all_that_leave() {
        let mut app = exclusion_scene();
        until_freeze(&mut app);
        let gone = app.stage.flashes.iter().filter(|(f, _)| matches!(f, stage::Flash::Exclude { .. })).count();
        let named = app.stage.flashes.iter().filter(|(f, _)| matches!(f, stage::Flash::Left { .. })).count();
        assert_eq!((gone, named), (3, 1));
        assert_eq!(app.stage.freeze.length, app.tuner.current.exclude_freeze);
    }

    #[test]
    fn freeze_keeps_launches_made_during_it() {
        let mut app = nova_scene();
        until_freeze(&mut app);
        let before = app.stage.game.queue.clone();
        for k in 0..3 {
            app.stage.aim = k as f32;
            app.stage.launch(&app.tuner.current);
        }
        assert_eq!(app.stage.game.queue, before, "nothing leaves while frozen");
        let launched = |app: &mut BlobApp| {
            let ids: Vec<u32> = app.stage.game.field.blobs.iter().map(|b| b.id).collect();
            app.update(DT);
            app.stage.game.field.blobs.iter().filter(|b| !ids.contains(&b.id)).count()
        };
        let total: usize = (0..90).map(|_| launched(&mut app)).sum();
        assert!(app.stage.held.is_empty());
        assert!(total >= 3, "all three left, got {total}");
    }

    #[test]
    fn freeze_never_starts_as_shipped() {
        let mut app = nova_scene();
        app.tuner.current = Config::default();
        app.reset();
        for k in 0..600 {
            if k % 60 == 0 {
                app.stage.launch(&app.tuner.current);
            }
            app.update(DT);
            assert!(!app.stage.freeze.on());
        }
    }
}
