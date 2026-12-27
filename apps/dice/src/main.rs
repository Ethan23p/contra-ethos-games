//! Dice Merge: the rules from `crates/dice`, drawn and animated with the engine.
//!
//! Drag any of the staged clusters below the board onto it; tap one to rotate
//! it. Its slot restocks once it's placed. A placed turn plays back as a timeline (see `player.rs`), and placing again
//! mid-animation skips to its end, so fast play never waits.
//!
//! Native: `cargo run -p dice-app`, or `-- --snapshot out.png` for a headless
//! strip of a cascading merge (`--snapshot-drag` for the drag preview).

mod config;
mod look;
mod menu;
mod player;

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use dice::{Cluster, Game, Mode, Pos, Rules, Step};
use engine::glam::Vec2;
use engine::{App, Bar, Chart, Frame, Input, Screen, Shapes, Tuner, View};

use config::{Config, Custom, PULL_ODDS};
use look::*;
use menu::{Action, Card, Info, ModeMenu};
use player::{Fx, Player};

const MODE_KEY: &str = "dice-mode";

/// Each mode keeps its own game and best score; Packed's keys predate modes.
fn key(base: &str, mode: Mode) -> String {
    match mode {
        Mode::Packed => base.into(),
        m => format!("{base}-{}", m.name()),
    }
}

fn save_key(mode: Mode) -> String {
    key("dice-game", mode)
}

fn best_key(mode: Mode) -> String {
    key("dice-best", mode)
}

fn load(key: &str) -> Option<String> {
    engine::tune::storage::load(key)
}

fn load_best(mode: Mode) -> f64 {
    load(&best_key(mode)).and_then(|s| s.trim().parse().ok()).unwrap_or(0.0)
}

/// A game is worth picking back up once it's past the opening move.
fn unfinished(game: &Game) -> bool {
    !game.is_over() && game.score() > 0.0
}

enum Hand {
    Idle,
    /// Holding a slot's cluster by its cell `grab`; `finger` is in world units.
    Dragging {
        slot: usize,
        grab: usize,
        finger: Vec2,
        since: f32,
    },
    /// Springing back to its slot after a rejected drop.
    Returning {
        slot: usize,
        pos: Vec2,
        vel: Vec2,
        pitch: f32,
        dist: f32,
    },
}

/// A visual quarter-turn (or a single die's spin) easing out to rest.
struct Turn {
    from: f32,
    start: f32,
    secs: f32,
}

struct DiceApp {
    tuner: Tuner<Config>,
    game: Game,
    player: Player,
    view: View,
    staging: Staging,
    hand: Hand,
    /// Each slot's latest turn.
    turns: Vec<Turn>,
    /// When each slot was last restocked, for the entrance pop.
    entered: Vec<f32>,
    best: f64,
    /// Whether the game and best score are saved; off for headless snapshots.
    persist: bool,
    time: f32,
    menu: ModeMenu,
    /// What the menu shows, refreshed whenever it opens or a game changes.
    info: Info,
    /// The mode in play.
    mode: Mode,
    /// The panel when last looked at, so its changes reach the game and an
    /// unchanged panel leaves a resumed game be.
    synced: Config,
}

impl DiceApp {
    fn new(tuner: Tuner<Config>, menu: ModeMenu, seed: u64) -> Self {
        let mode = Mode::Packed;
        let game = Game::new(tuner.current.rules(mode, &menu.custom), seed);
        let n = game.slots().len();
        let mut app = Self {
            player: Player::new(game.board().clone()),
            game,
            synced: tuner.current.clone(),
            tuner,
            view: View::PIXELS,
            staging: Staging { centers: Vec::new(), half: Vec2::ZERO, pitch: 0.0 },
            hand: Hand::Idle,
            turns: (0..n).map(|_| Turn { from: 0.0, start: 0.0, secs: 0.0 }).collect(),
            entered: vec![0.0; n],
            best: 0.0,
            persist: false,
            time: 0.0,
            menu,
            info: Info { cards: Default::default(), live: mode },
            mode,
        };
        // A stand-in until the first frame lays out the real screen.
        app.hud(Screen::new(Vec2::new(375.0, 812.0), 1.0));
        app.refresh_info();
        app
    }

    /// Saves from here on, picks up the saved game in the last mode played, and
    /// opens on the menu unless that game is under way.
    fn resume(mut self) -> Self {
        self.persist = true;
        self.mode = load(MODE_KEY).and_then(|s| Mode::from_name(&s)).unwrap_or(Mode::Packed);
        self.best = load_best(self.mode);
        match self.saved(self.mode) {
            Some(game) => self.set_game(game),
            None => self.set_game(Game::new(self.rules(self.mode), fresh_seed())),
        }
        if !unfinished(&self.game) {
            self.menu.show();
        }
        self.refresh_info();
        self
    }

    fn rules(&self, mode: Mode) -> Rules {
        self.tuner.current.rules(mode, &self.menu.custom)
    }

    /// A mode's saved game, if there's one to resume.
    fn saved(&self, mode: Mode) -> Option<Game> {
        if !self.persist {
            return None;
        }
        load(&save_key(mode)).and_then(|text| Game::from_save(self.rules(mode), &text))
    }

    fn set_game(&mut self, game: Game) {
        self.game = game;
        self.player = Player::new(self.game.board().clone());
        self.hand = Hand::Idle;
        let n = self.game.slots().len();
        self.turns = (0..n).map(|_| Turn { from: 0.0, start: 0.0, secs: 0.0 }).collect();
        self.entered = vec![self.time; n];
    }

    /// What each mode's card shows.
    fn refresh_info(&mut self) {
        let cards = Mode::ALL.map(|mode| {
            let resume = if mode == self.mode { Some(self.game.clone()) } else { self.saved(mode) }
                .filter(unfinished)
                .map(|g| g.score());
            let best = if mode == self.mode {
                self.best
            } else if self.persist {
                load_best(mode)
            } else {
                0.0
            };
            Card { rules: Custom::describe(&self.rules(mode)), best, resume }
        });
        self.info = Info { cards, live: self.mode };
    }

    /// Gives each slot its animation state: the opening has fewer of them.
    fn fit_slots(&mut self) {
        let n = self.game.slots().len();
        self.turns.resize_with(n, || Turn { from: 0.0, start: 0.0, secs: 0.0 });
        self.entered.resize(n, self.time);
    }

    fn save(&self) {
        if self.persist {
            engine::tune::storage::save(&save_key(self.mode), &self.game.to_save());
        }
    }

    /// Lays out the screen, keeping the view and the slots for input.
    fn hud(&mut self, screen: Screen) -> Hud {
        let slots = self.game.slots();
        // Sized for the largest cluster that can turn up, so sizes hold still.
        let dealt = dice::size_weights(&self.game.rules).iter().rposition(|&w| w > 0.0).map_or(1, |i| i + 1);
        let span = slots.iter().map(Cluster::len).max().unwrap_or(1).max(dealt);
        let hud = Hud::new(screen, slots.len(), span, &self.layout(), &self.tuner.current);
        self.view = hud.view;
        self.staging = hud.staging.clone();
        hud
    }

    /// Plays `mode` (remembered on this device): its unfinished game if
    /// `resume` and it has one, else a new game.
    fn play(&mut self, mode: Mode, resume: bool) {
        if mode == self.mode && resume && unfinished(&self.game) {
            return;
        }
        self.save();
        self.mode = mode;
        if self.persist {
            engine::tune::storage::save(MODE_KEY, mode.name());
            self.best = load_best(mode);
        }
        match self.saved(mode).filter(|g| resume && unfinished(g)) {
            Some(game) => self.set_game(game),
            None => self.new_game(),
        }
        self.refresh_info();
    }

    fn new_game(&mut self) {
        self.synced = self.tuner.current.clone();
        self.set_game(Game::new(self.rules(self.mode), fresh_seed()));
        self.save();
    }

    fn layout(&self) -> Layout {
        Layout::new(self.game.rules.width, self.game.rules.height)
    }

    fn rotate(&mut self, slot: usize) {
        let c = &self.tuner.current;
        let cluster = self.game.slot(slot);
        let heaviest = cluster.cells.iter().map(|d| d.1).max().unwrap_or(1);
        let (from, ms) =
            if cluster.len() == 1 { (-TAU, c.spin_ms) } else { (-FRAC_PI_2, c.rotate_ms * c.slow(heaviest)) };
        self.game.rotate(slot);
        self.turns[slot] = Turn { from, start: self.time, secs: ms / 1000.0 };
        self.save();
    }

    fn turn_angle(&self, slot: usize) -> f32 {
        let t = &self.turns[slot];
        let k = if t.secs > 0.0 { (self.time - t.start) / t.secs } else { 1.0 };
        t.from * (1.0 - ease_out(k))
    }

    /// Where the dragged cluster's grabbed die is drawn: above the finger, lifted in.
    fn grabbed_at(&self, grab_finger: Vec2, since: f32) -> Vec2 {
        let c = &self.tuner.current;
        let k = ease_out((self.time - since) / (c.lift_ms / 1000.0).max(1e-3));
        grab_finger - Vec2::new(0.0, c.lift * self.layout().pitch * k)
    }

    /// Board cell a slot's `grab` cell would land on, and whether it's legal.
    fn target(&self, slot: usize, grab: usize, finger: Vec2, since: f32) -> (Pos, bool) {
        let at = self.layout().cell_at(self.grabbed_at(finger, since));
        (at, self.game.can_place(slot, grab, at))
    }

    fn drop_cluster(&mut self, slot: usize, grab: usize, finger: Vec2, since: f32) {
        let layout = self.layout();
        let (at, ok) = self.target(slot, grab, finger, since);
        let held = self.game.slot(slot).clone();
        if ok {
            let grabbed = self.grabbed_at(finger, since);
            let dropped: HashMap<Pos, Vec2> = held
                .cells_at(grab, at)
                .zip(&held.cells)
                .map(|((p, _), (off, _))| {
                    let rel = cell(*off) - cell(held.cells[grab].0);
                    (p, layout.cell_of(grabbed + rel * layout.pitch))
                })
                .collect();
            let turn = self.game.place(slot, grab, at).expect("checked legal");
            self.fit_slots();
            for step in &turn.steps {
                if let Step::Spawn { index, .. } | Step::Replace { index, .. } = step {
                    self.entered[*index] = self.time;
                    self.turns[*index].secs = 0.0;
                }
            }
            self.player.play(self.time, turn.steps, dropped, &self.tuner.current);
            self.hand = Hand::Idle;
            self.save();
            if self.game.score() > self.best {
                self.best = self.game.score();
                if self.persist {
                    engine::tune::storage::save(&best_key(self.mode), &self.best.to_string());
                }
            }
        } else {
            let cells: Vec<Pos> =
                held.cells_at(grab, at).map(|(p, _)| p).filter(|&p| self.game.board().contains(p)).collect();
            if !cells.is_empty() {
                self.player.shake(self.time, cells);
            }
            let pos = self.cluster_center_from_grab(slot, grab, self.grabbed_at(finger, since), layout.pitch);
            let dist = (pos - self.staging.centers[slot]).length().max(1e-3);
            self.hand = Hand::Returning { slot, pos, vel: Vec2::ZERO, pitch: layout.pitch, dist };
        }
    }

    fn cluster_center_from_grab(&self, slot: usize, grab: usize, grabbed: Vec2, pitch: f32) -> Vec2 {
        let cluster = self.game.slot(slot);
        grabbed - (cell(cluster.cells[grab].0) - mid(cluster)) * pitch
    }

    /// Forgets the best score of the mode in play; the game under way can set
    /// the next one.
    fn reset_best(&mut self) {
        self.best = 0.0;
        if self.persist {
            engine::tune::storage::save(&best_key(self.mode), "0");
        }
        self.refresh_info();
    }

    /// Keeps the game's rules in step with the panel. A new board size starts
    /// a new game; the rest apply mid-game, keeping the game's own board,
    /// gravity and largest cluster.
    fn sync_rules(&mut self) {
        if self.tuner.current == self.synced {
            return;
        }
        let custom = &self.menu.custom;
        let old = self.synced.rules(self.mode, custom);
        let new = self.tuner.current.rules(self.mode, custom);
        self.synced = self.tuner.current.clone();
        if new.restarts(&old) {
            self.new_game();
        } else {
            let g = &self.game.rules;
            self.game.rules = Rules { width: g.width, height: g.height, gravity: g.gravity, largest: g.largest, ..new };
            if new.slots != old.slots {
                self.hand = Hand::Idle;
                self.game.stock();
                self.fit_slots();
                self.save();
            }
        }
        self.refresh_info();
    }

    /// Shows the next pull's odds in the panel: each value's share of the dice
    /// dealt on this board, marked with what it would be if the board's mix
    /// didn't count, and the chance of each cluster size.
    fn chart_odds(&mut self) {
        if !self.menu.dev {
            return;
        }
        let rules = &self.game.rules;
        let odds = self.game.pull_odds();
        let marks =
            (rules.board_match > 0.0).then(|| self.game.pull_odds_by(&Rules { board_match: 0.0, ..rules.clone() }));
        // Values up to the board's top, even when the headroom rules them out.
        let values = odds.len().max(self.game.board().top() as usize);
        let share = |odds: &[f64], i: usize| odds.get(i).copied().unwrap_or(0.0) as f32;
        let bars = (0..values).map(|i| Bar {
            label: (i + 1).to_string(),
            share: share(&odds, i),
            mark: marks.as_ref().map(|m| share(m, i)),
            color: die_color(i as u32 + 1),
        });
        let sizes = dice::size_weights(rules);
        let total: f64 = sizes.iter().sum();
        let names = ["1 die", "2 dice", "3 dice"];
        let parts = names.iter().zip(sizes).map(|(name, w)| (name.to_string(), (w / total) as f32)).collect();
        let chart = Chart { bars: bars.collect(), mark: "without the board", parts };
        self.tuner.set_chart(PULL_ODDS, chart);
    }

    fn draw_cluster(&self, s: &mut Shapes, cluster: &Cluster, center: Vec2, pitch: f32, angle: f32, alpha: f32) {
        let c = &self.tuner.current;
        let r = Vec2::from_angle(angle);
        let size = (pitch - GAP) * c.die_size;
        for &(off, value) in &cluster.cells {
            let p = center + r.rotate((cell(off) - mid(cluster)) * pitch);
            draw_die(s, c, p, size, value, angle, alpha);
        }
    }
}

fn fresh_seed() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

/// The centre of a cluster's bounding box, in its own cell coordinates.
fn mid(cluster: &Cluster) -> Vec2 {
    let max = cluster.cells.iter().fold(Vec2::ZERO, |m, (p, _)| m.max(cell(*p)));
    max * 0.5
}

impl App for DiceApp {
    fn input(&mut self, input: Input, frame: &Frame) {
        let was_open = self.menu.open;
        match self.menu.input(input, frame.screen(), &self.info) {
            Action::Pass => {}
            Action::Taken => {
                // A cluster held while another finger opened the menu goes home.
                if self.menu.open && matches!(self.hand, Hand::Dragging { .. }) {
                    self.hand = Hand::Idle;
                }
                if self.menu.open && !was_open {
                    self.refresh_info();
                }
                return;
            }
            Action::Play { mode, resume } => {
                self.play(mode, resume);
                return;
            }
            Action::Custom => {
                self.refresh_info();
                return;
            }
        }
        let view = self.view;
        let world = |p: Vec2| view.to_world(p);
        match input {
            Input::Tap(p) => {
                if self.game.is_over() && !self.player.busy() {
                    self.new_game();
                } else if let Some(slot) = self.staging.slot_at(world(p))
                    && matches!(self.hand, Hand::Idle)
                    && !self.game.is_over()
                {
                    self.rotate(slot);
                }
            }
            Input::DragStart(p) => {
                let p = world(p);
                // Anywhere in a slot picks up its cluster, by the nearest die.
                if let Some(slot) = self.staging.slot_at(p)
                    && !self.game.is_over()
                {
                    let (cluster, center) = (self.game.slot(slot), self.staging.centers[slot]);
                    let nearest = (0..cluster.len())
                        .min_by(|&a, &b| {
                            let d = |i: usize| {
                                (center + (cell(cluster.cells[i].0) - mid(cluster)) * self.staging.pitch - p).length()
                            };
                            d(a).total_cmp(&d(b))
                        })
                        .unwrap();
                    self.turns[slot].secs = 0.0;
                    self.hand = Hand::Dragging { slot, grab: nearest, finger: p, since: self.time };
                }
            }
            Input::Drag(p) => {
                if let Hand::Dragging { finger, .. } = &mut self.hand {
                    *finger = world(p);
                }
            }
            Input::DragEnd(p) => {
                if let Hand::Dragging { slot, grab, since, .. } = self.hand {
                    self.drop_cluster(slot, grab, world(p), since);
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, dt: f32) {
        self.menu.update(dt);
        if self.menu.open {
            return;
        }
        self.time += dt;
        self.sync_rules();
        self.chart_odds();
        let c = &self.tuner.current;
        if let Hand::Returning { slot, pos, vel, .. } = &mut self.hand {
            let home = self.staging.centers[*slot];
            let (stiffness, damping) = c.snap_spring();
            let accel = -stiffness * (*pos - home) - damping * *vel;
            *vel += accel * dt;
            *pos += *vel * dt;
            if (*pos - home).length() < 0.05 && vel.length() < 0.5 {
                self.hand = Hand::Idle;
            }
        }
        self.player.update(self.time, c);
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        let c = self.tuner.current.clone();
        let now = self.time;
        s.clear = rgb(BG);
        let hud = self.hud(f.screen());
        s.view = self.view;
        let layout = self.layout();
        let die = layout.die(&c);

        hud.score(s, self.game.score(), self.best, &menu::title(self.mode).to_uppercase());

        layout.draw(s);

        // Drop preview.
        if let Hand::Dragging { slot, grab, finger, since } = self.hand {
            let (at, ok) = self.target(slot, grab, finger, since);
            let tint = if ok { ACCENT } else { RED };
            for (p, _) in self.game.slot(slot).cells_at(grab, at) {
                if self.game.board().contains(p) {
                    layout
                        .cell_rect(s, p, Vec2::ZERO, rgba(tint, if ok { 0.28 } else { 0.22 }))
                        .outline(0.5, rgb(tint));
                }
            }
        }
        for e in &self.player.effects {
            if let Fx::Shake { cells } = &e.fx {
                let k = (now - e.start) / (c.shake_ms / 1000.0).max(1e-3);
                if (0.0..1.0).contains(&k) {
                    let nudge = Vec2::new((k * TAU * 2.0).sin() * c.shake * (1.0 - k), 0.0);
                    for &p in cells {
                        layout.cell_rect(s, p, nudge, rgba(RED, 0.22 * (1.0 - k))).outline(0.5, rgba(RED, 1.0 - k));
                    }
                }
            }
        }

        // Settled dice, with any beat or pop on them.
        let hidden = self.player.hidden();
        let merged = self.player.merged(now, &c);
        for (p, d) in self.player.base.dice() {
            if hidden.contains(&p) {
                continue;
            }
            let value = merged.iter().find(|m| m.0 == p).map_or(d.value, |m| m.1);
            let mut scale = 1.0;
            let mut glow = 0.0;
            for e in self.player.effects.iter().filter(|e| now >= e.start) {
                let t = now - e.start;
                match e.fx {
                    Fx::Beat { at, amp } if at == p => {
                        let k = t / (c.ring_ms / 1000.0 * 0.6).max(1e-3);
                        if k < 1.0 {
                            let shape = if k < 0.2 { ease_out(k / 0.2) } else { 1.0 - smooth((k - 0.2) / 0.8) };
                            scale *= 1.0 + (c.beat_scale - 1.0) * amp * shape;
                        }
                    }
                    Fx::Pop { at, impact } if at == p => {
                        let k = t / (c.pop_ms / 1000.0).max(1e-3);
                        if k < 1.0 {
                            let peak = (c.pop_base + c.pop_per_impact * (impact - 1.0)).min(c.pop_cap);
                            scale *= if k < 0.45 {
                                0.6 + (peak - 0.6) * ease_out(k / 0.45)
                            } else {
                                peak + (1.0 - peak) * smooth((k - 0.45) / 0.55)
                            };
                            // Impact grows exponentially with value; past 4 the
                            // glow would swamp the board.
                            glow = (1.0 - k) * c.glow * (1.0 + 0.3 * (impact.min(4.0) - 1.0));
                        }
                    }
                    _ => {}
                }
            }
            let center = layout.center(p);
            if glow > 0.0 {
                s.rounded_rect(center, Vec2::splat(die * scale + glow), die * c.die_corner, rgba(SHINE, 0.35))
                    .soft(glow * 2.0);
            }
            draw_die(s, &c, center, die * scale, value, 0.0, 1.0);
        }
        for m in self.player.movers(now, &c) {
            draw_die(s, &c, layout.at(m.cell), die, m.value, 0.0, 1.0);
        }

        // Rings and score floats ride above the dice.
        for e in self.player.effects.iter().filter(|e| now >= e.start) {
            let t = now - e.start;
            match &e.fx {
                Fx::Ring { at, value, amp } => {
                    let k = t / (c.ring_ms / 1000.0).max(1e-3);
                    if k < 1.0 {
                        let travel = c.ring_travel * (0.6 + 0.4 * amp) * ease_out(k);
                        let color = with_alpha(die_color(*value), (0.55 + 0.45 * amp) * (1.0 - k));
                        let size = die + 2.0 * travel;
                        s.rounded_rect(
                            layout.center(*at),
                            Vec2::splat(size),
                            die * c.die_corner + travel,
                            rgba(INK, 0.0),
                        )
                        .outline(c.ring_width, color);
                    }
                }
                Fx::Float { at, text } => {
                    let k = t / 0.8;
                    if k < 1.0 {
                        let p = layout.center(*at) - Vec2::new(0.0, layout.pitch * 0.6 + 8.0 * ease_out(k));
                        s.text(p, 4.0, text, rgba(TEXT, 1.0 - k * k)).outline(0.4, rgba(INK, 0.5 * (1.0 - k)));
                    }
                }
                _ => {}
            }
        }

        // Hint and staging. The held cluster is drawn last, above the rest.
        hud.hint(s, "DRAG TO PLACE · TAP TO ROTATE");
        let held = match self.hand {
            Hand::Dragging { slot, .. } | Hand::Returning { slot, .. } => Some(slot),
            Hand::Idle => None,
        };
        let pitch = self.staging.pitch;
        if !self.game.is_over() {
            for (i, cluster) in self.game.slots().iter().enumerate().filter(|&(i, _)| Some(i) != held) {
                let k = ease_out((now - self.entered[i]) / (c.entrance_ms / 1000.0).max(1e-3));
                let scale = c.entrance_scale + (1.0 - c.entrance_scale) * k;
                self.draw_cluster(s, cluster, self.staging.centers[i], pitch * scale, self.turn_angle(i), 1.0);
            }
        }
        match self.hand {
            Hand::Returning { slot, pos, pitch: from, dist, .. } => {
                let k = ((pos - self.staging.centers[slot]).length() / dist).min(1.0);
                self.draw_cluster(s, self.game.slot(slot), pos, pitch + (from - pitch) * k, 0.0, 1.0);
            }
            Hand::Dragging { slot, grab, finger, since } => {
                let center = self.cluster_center_from_grab(slot, grab, self.grabbed_at(finger, since), layout.pitch);
                self.draw_cluster(s, self.game.slot(slot), center, layout.pitch, 0.0, 1.0);
            }
            Hand::Idle => {}
        }

        // Game over.
        if self.game.is_over() && !self.player.busy() {
            hud.game_over(s, self.game.score());
        }
        self.menu.draw(s, f.screen(), &self.info);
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
            self.new_game();
        }
        if ui.add_enabled(self.best > 0.0, Button::new("Reset best").min_size(half.into())).clicked() {
            let (mode, best) = (menu::title(self.mode), self.best.round());
            if engine::tune::confirm(&format!(
                "Reset your best score in {mode}? It's {best}, and this can't be undone."
            )) {
                self.reset_best();
            }
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn scripted() -> DiceApp {
    // A two-generation cascade: the new 1 joins three 1s, and their 2 joins two 2s.
    let rows = ["1 2 3 4 5", "6 7 8 9 10", "2 2 . 4 .", ". 1 1 1 .", ". . . 3 3"];
    let mut app = DiceApp::new(Tuner::unsaved(), ModeMenu::unsaved(), 1);
    (app.persist, app.best) = (false, 0.0);
    app.game = Game::with_board(app.game.rules.clone(), 1, dice::Board::parse(&rows));
    app.player = Player::new(app.game.board().clone());
    let mut slots = app.game.slots().to_vec();
    slots[0] = Cluster { cells: vec![(Pos::new(0, 0), 1)] };
    app.game.set_slots(slots);
    // Settled in, past their entrance pop.
    app.entered.fill(-10.0);
    app
}

/// A game in `mode`, a few random legal moves in, settled, with `set`'s values.
#[cfg(not(target_arch = "wasm32"))]
fn played(mode: Mode, custom: Custom, moves: usize, set: &str) -> DiceApp {
    let mut menu = ModeMenu::unsaved();
    menu.custom = custom;
    let mut tuner = Tuner::unsaved();
    tuner.apply_text(set);
    let mut app = DiceApp::new(tuner, menu, 3);
    app.mode = mode;
    app.set_game(Game::new(app.rules(mode), 5));
    let mut pick = 7usize;
    for _ in 0..moves {
        let fits: Vec<(usize, Pos)> = (0..app.game.slots().len())
            .flat_map(|slot| app.game.board().positions().map(move |p| (slot, p)))
            .filter(|&(slot, p)| app.game.can_place(slot, 0, p))
            .collect();
        if fits.is_empty() || app.game.is_over() {
            break;
        }
        pick = pick.wrapping_mul(2654435761).wrapping_add(12345) % 1_000_003;
        let (slot, p) = fits[pick % fits.len()];
        app.game.place(slot, 0, p).unwrap();
    }
    app.player = Player::new(app.game.board().clone());
    app.fit_slots();
    app.entered.fill(-10.0);
    app.refresh_info();
    app
}

fn main() {
    engine::palette::use_palette(PALETTE);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let args: Vec<String> = std::env::args().collect();
        // `--set <file>`: snapshots use these "Copy values" lines.
        let set = args.iter().position(|a| a == "--set").and_then(|i| args.get(i + 1));
        let set = set.map(|path| std::fs::read_to_string(path).expect("the values")).unwrap_or_default();
        if engine::tune::diff_command::<Config>(&args) {
            return;
        }
        let path = |i: usize| args.get(i + 1).map_or("snapshot.png", String::as_str).to_string();
        if let Some(i) = args.iter().position(|a| a == "--snapshot") {
            let mut app = scripted();
            let layout = app.layout();
            app.tuner.current.lift = 0.0;
            app.drop_cluster(0, 0, layout.center(Pos::new(2, 2)), -1.0);
            let times = [0.0, 0.2, 0.35, 0.5, 0.65, 0.9, 1.3];
            engine::headless::snapshot_strip(&mut app, 375, 812, &times, path(i).as_ref());
            println!("wrote {}", path(i));
            return;
        }
        // The menu, folded and with Custom open, then a game in each mode.
        if let Some(i) = args.iter().position(|a| a == "--snapshot-modes") {
            let dir = args.get(i + 1).map_or("modes", String::as_str);
            std::fs::create_dir_all(dir).unwrap();
            let tall = Custom { width: 4, height: 7, gravity: Some(dice::Dir::Left), largest: 2, threshold: 3 };
            let mut shots = vec![];
            for (name, open) in [("menu", false), ("menu-custom", true)] {
                let mut app = played(Mode::Stacked, Custom::default(), 9, &set);
                app.info.cards[0] = Card { resume: Some(1480.0), best: 3120.0, ..app.info.cards[0].clone() };
                app.menu.show();
                if open {
                    app.menu.unfold_custom(Screen::new(Vec2::new(375.0, 812.0), 1.0), &app.info.clone());
                }
                shots.push((name, app));
            }
            shots.push(("packed", played(Mode::Packed, Custom::default(), 14, &set)));
            shots.push(("stacked", played(Mode::Stacked, Custom::default(), 9, &set)));
            shots.push(("custom-4x7-left", played(Mode::Custom, tall, 12, &set)));
            for (name, mut app) in shots {
                let file = format!("{dir}/{name}.png");
                engine::headless::snapshot_strip(&mut app, 375, 812, &[0.5], file.as_ref());
                println!("wrote {file}");
            }
            return;
        }
        // The config panel some moves into a game, open, and the pull odds
        // pinned with it shut, in <file>-pinned.png.
        if let Some(i) = args.iter().position(|a| a == "--snapshot-panel") {
            let mut app = played(Mode::Packed, Custom::default(), 60, &set);
            app.menu.dev = true;
            app.update(0.0);
            engine::headless::snapshot_panel(&mut app, (375.0, 812.0), true, path(i).as_ref());
            app.tuner.pin(PULL_ODDS);
            let pinned = path(i).replace(".png", "-pinned.png");
            engine::headless::snapshot_panel(&mut app, (375.0, 812.0), false, pinned.as_ref());
            println!("wrote {} and {pinned}", path(i));
            return;
        }
        if let Some(i) = args.iter().position(|a| a == "--snapshot-drag") {
            let mut app = scripted();
            let layout = app.layout();
            app.hand = Hand::Dragging { slot: 0, grab: 0, finger: layout.center(Pos::new(4, 3)), since: -1.0 };
            app.tuner.current.lift = 0.0;
            engine::headless::snapshot_strip(&mut app, 375, 812, &[0.0], path(i).as_ref());
            println!("wrote {}", path(i));
            return;
        }
    }
    engine::run(DiceApp::new(Tuner::new(), ModeMenu::new(), fresh_seed()).resume());
}
