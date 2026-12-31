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
mod table;
mod zoo;

use dice::{Cluster, Game, Mode, Pos, Rules};
use engine::glam::Vec2;
use engine::{App, Bar, Chart, Frame, Input, Screen, Shapes, Tuner};

use config::{Config, Custom, PLAY, PULL_ODDS, ZOO};
use look::*;
use menu::{Action, Card, Info, ModeMenu};
use table::{Hand, Table};
use zoo::Zoo;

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

struct DiceApp {
    tuner: Tuner<Config>,
    table: Table,
    best: f64,
    /// Whether the game and best score are saved; off for headless snapshots.
    persist: bool,
    menu: ModeMenu,
    /// What the menu shows, refreshed whenever it opens or a game changes.
    info: Info,
    /// The mode in play.
    mode: Mode,
    /// The panel when last looked at, so its changes reach the game and an
    /// unchanged panel leaves a resumed game be.
    synced: Config,
    /// The implementation zoo, there while its view is picked.
    zoo: Option<Zoo>,
}

impl DiceApp {
    fn new(tuner: Tuner<Config>, menu: ModeMenu, seed: u64) -> Self {
        let mode = Mode::Packed;
        let game = Game::new(tuner.current.rules(mode, &menu.custom), seed);
        let mut app = Self {
            table: Table::new(game),
            synced: tuner.current.clone(),
            tuner,
            best: 0.0,
            persist: false,
            menu,
            info: Info { cards: Default::default(), live: mode },
            mode,
            zoo: None,
        };
        // A stand-in until the first frame lays out the real screen.
        app.table.lay_out(Screen::new(Vec2::new(375.0, 812.0), 1.0), Edges::GAME, &app.tuner.current);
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
            Some(game) => self.table.set_game(game),
            None => self.table.set_game(Game::new(self.rules(self.mode), fresh_seed())),
        }
        if !unfinished(&self.table.game) {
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

    /// What each mode's card shows.
    fn refresh_info(&mut self) {
        let cards = Mode::ALL.map(|mode| {
            let resume = if mode == self.mode { Some(self.table.game.clone()) } else { self.saved(mode) }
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

    fn save(&self) {
        if self.persist {
            engine::tune::storage::save(&save_key(self.mode), &self.table.game.to_save());
        }
    }

    /// Plays `mode` (remembered on this device): its unfinished game if
    /// `resume` and it has one, else a new game.
    fn play(&mut self, mode: Mode, resume: bool) {
        if mode == self.mode && resume && unfinished(&self.table.game) {
            return;
        }
        self.save();
        self.mode = mode;
        if self.persist {
            engine::tune::storage::save(MODE_KEY, mode.name());
            self.best = load_best(mode);
        }
        match self.saved(mode).filter(|g| resume && unfinished(g)) {
            Some(game) => self.table.set_game(game),
            None => self.new_game(),
        }
        self.refresh_info();
    }

    fn new_game(&mut self) {
        self.synced = self.tuner.current.clone();
        self.table.set_game(Game::new(self.rules(self.mode), fresh_seed()));
        self.save();
    }

    /// A cluster just went down: saves the game, and the best score if it's one.
    fn placed(&mut self) {
        self.save();
        if self.table.game.score() > self.best {
            self.best = self.table.game.score();
            if self.persist {
                engine::tune::storage::save(&best_key(self.mode), &self.best.to_string());
            }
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
                self.table.hand = Hand::Idle;
                self.zoo = Some(zoo::open(&self.tuner.current));
            }
            (Some(_), false) => self.zoo = None,
            _ => {}
        }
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
            let g = &self.table.game.rules;
            self.table.game.rules =
                Rules { width: g.width, height: g.height, gravity: g.gravity, largest: g.largest, ..new };
            if new.slots != old.slots {
                self.table.hand = Hand::Idle;
                self.table.game.stock();
                self.table.fit_slots();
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
        let rules = &self.table.game.rules;
        let odds = self.table.game.pull_odds();
        let marks = (rules.board_match > 0.0)
            .then(|| self.table.game.pull_odds_by(&Rules { board_match: 0.0, ..rules.clone() }));
        // Values up to the board's top, even when the headroom rules them out.
        let values = odds.len().max(self.table.game.board().top() as usize);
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
}

fn fresh_seed() -> u64 {
    web_time::SystemTime::now().duration_since(web_time::UNIX_EPOCH).map_or(1, |d| d.as_nanos() as u64)
}

impl App for DiceApp {
    fn input(&mut self, input: Input, frame: &Frame) {
        let was_open = self.menu.open;
        match self.menu.input(input, frame.screen(), &self.info) {
            Action::Pass => {}
            Action::Taken => {
                // A cluster held while another finger opened the menu goes home.
                if self.menu.open && matches!(self.table.hand, Hand::Dragging { .. }) {
                    self.table.hand = Hand::Idle;
                }
                if self.menu.open && !was_open {
                    self.refresh_info();
                }
                return;
            }
            Action::Play { mode, resume } => {
                self.tuner.view = PLAY;
                self.play(mode, resume);
                return;
            }
            Action::Custom => {
                self.refresh_info();
                return;
            }
        }
        if let Some(zoo) = &mut self.zoo {
            zoo.input(input, frame.screen().em, &mut self.tuner);
            return;
        }
        let view = self.table.view;
        let world = |p: Vec2| view.to_world(p);
        match input {
            Input::Tap(p) => {
                if self.table.game.is_over() && !self.table.player.busy() {
                    self.new_game();
                } else if let Some(slot) = self.table.staging.slot_at(world(p))
                    && matches!(self.table.hand, Hand::Idle)
                    && !self.table.game.is_over()
                {
                    self.table.rotate(slot, &self.tuner.current);
                    self.save();
                }
            }
            Input::DragStart(p) => self.table.grab(world(p)),
            Input::Drag(p) => self.table.drag(world(p)),
            Input::DragEnd(p) => {
                if self.table.drop_held(world(p), &self.tuner.current) {
                    self.placed();
                }
            }
            _ => {}
        }
    }

    fn update(&mut self, dt: f32) {
        self.menu.update(dt);
        self.pick_view();
        if self.menu.open {
            if let Some(zoo) = &mut self.zoo {
                zoo.still();
            }
            return;
        }
        if let Some(zoo) = &mut self.zoo {
            // The game waits, as it does behind the menu.
            zoo.update(&self.tuner.current, dt);
            return;
        }
        self.sync_rules();
        self.chart_odds();
        self.table.update(&self.tuner.current, dt);
    }

    fn frame(&mut self, f: &Frame, s: &mut Shapes) {
        self.pick_view();
        s.clear = rgb(BG);
        if let Some(zoo) = &mut self.zoo {
            zoo.frame(f, &mut self.tuner, s);
            self.menu.draw(s, f.screen(), &self.info);
            return;
        }
        let c = &self.tuner.current;
        let hud = self.table.lay_out(f.screen(), Edges::GAME, c);
        s.view = self.table.view;
        hud.score(s, self.table.game.score(), self.best, &menu::title(self.mode).to_uppercase());
        self.table.draw_board(s, c);
        // The held cluster passes over the hint.
        hud.hint(s, "DRAG TO PLACE · TAP TO ROTATE");
        self.table.draw_staging(s, c);

        // Game over.
        if self.table.game.is_over() && !self.table.player.busy() {
            hud.game_over(s, self.table.game.score());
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
            self.tuner.view = PLAY;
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
    app.table.game = Game::with_board(app.table.game.rules.clone(), 1, dice::Board::parse(&rows));
    app.table.player = player::Player::new(app.table.game.board().clone());
    let mut slots = app.table.game.slots().to_vec();
    slots[0] = Cluster { cells: vec![(Pos::new(0, 0), 1)] };
    app.table.game.set_slots(slots);
    app.table.fit_slots();
    // Settled in, past their entrance pop.
    app.table.entered.fill(-10.0);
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
    app.table.set_game(Game::new(app.rules(mode), 5));
    let mut pick = 7usize;
    for _ in 0..moves {
        let fits: Vec<(usize, Pos)> = (0..app.table.game.slots().len())
            .flat_map(|slot| app.table.game.board().positions().map(move |p| (slot, p)))
            .filter(|&(slot, p)| app.table.game.can_place(slot, 0, p))
            .collect();
        if fits.is_empty() || app.table.game.is_over() {
            break;
        }
        pick = pick.wrapping_mul(2654435761).wrapping_add(12345) % 1_000_003;
        let (slot, p) = fits[pick % fits.len()];
        app.table.game.place(slot, 0, p).unwrap();
    }
    app.table.player = player::Player::new(app.table.game.board().clone());
    app.table.fit_slots();
    app.table.entered.fill(-10.0);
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
            let layout = app.table.layout();
            app.tuner.current.lift = 0.0;
            app.table.hand = Hand::Dragging { slot: 0, grab: 0, finger: Vec2::ZERO, since: -1.0 };
            app.table.drop_held(layout.center(Pos::new(2, 2)), &app.tuner.current);
            app.placed();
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
        // The zoo at each `--at` time, side by side; a tall `--size` shows more
        // of the page.
        if let Some(i) = args.iter().position(|a| a == "--snapshot-zoo") {
            let after = |name: &str| args.iter().position(|a| a == name).and_then(|i| args.get(i + 1));
            let size = after("--size").and_then(|s| s.split_once('x'));
            let (w, h) = size.and_then(|(w, h)| Some((w.parse().ok()?, h.parse().ok()?))).unwrap_or((390, 844));
            let times = after("--at").map_or("1.5", String::as_str);
            let times: Vec<f32> = times.split(',').filter_map(|t| t.parse().ok()).collect();
            let mut app = DiceApp::new(Tuner::unsaved(), ModeMenu::unsaved(), 1);
            app.tuner.apply_text(&set);
            app.tuner.view = ZOO;
            engine::headless::snapshot_strip(&mut app, w, h, &times, path(i).as_ref());
            println!("wrote {}", path(i));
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
            let layout = app.table.layout();
            app.table.hand = Hand::Dragging { slot: 0, grab: 0, finger: layout.center(Pos::new(4, 3)), since: -1.0 };
            app.tuner.current.lift = 0.0;
            engine::headless::snapshot_strip(&mut app, 375, 812, &[0.0], path(i).as_ref());
            println!("wrote {}", path(i));
            return;
        }
    }
    engine::run(DiceApp::new(Tuner::new(), ModeMenu::new(), fresh_seed()).resume());
}
