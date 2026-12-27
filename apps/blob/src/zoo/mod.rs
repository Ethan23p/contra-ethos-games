//! The implementation zoo: a page of small playfields, one per effect, each
//! set up so its effect happens and started over every few seconds. Every card
//! is a [`Stage`], the same playfield the game runs, on the config panel's
//! current values, every effect that's on included, so tuning shows here as it
//! happens. Only the starting conditions are staged (`exhibits`), along with
//! the few rules that make them happen; an effect that's off still shows on its
//! own card, marked.

mod exhibits;

use engine::glam::Vec2;
use engine::{Frame, Input, Phase, Screen, Shapes, View};

use crate::config::Config;
use crate::look::{BG, DIM, LINE, TEXT, rgb, rgba};
use crate::stage::Stage;
use exhibits::{Exhibit, SECTIONS};

/// The strip along the top that the menu's button sits on, in ems.
const HEADER: f32 = 3.5;
/// Around the page and between the cards, in ems.
const MARGIN: f32 = 0.75;
/// A section's heading, and the lines under a card's field, in ems.
const HEADING: f32 = 2.6;
const CAPTION: f32 = 2.6;
/// A card's field stands in for a phone's screen this many ems wide, so what's
/// sized in ems (a shake, the edge glow) keeps its proportion to the field.
const PHONE: f32 = 24.0;
/// How long a card takes to fade out before it restarts, and back in, s.
const FADE: f32 = 0.2;

struct Card {
    exhibit: &'static Exhibit,
    stage: Stage,
    /// How far through its loop it is, s.
    clock: f32,
    /// Whether it was on screen last frame. Only those play.
    shown: bool,
}

pub struct Zoo {
    cards: Vec<Card>,
    /// How far down the page is scrolled, and the most it can be, px.
    scroll: f32,
    limit: f32,
    /// How fast it's gliding, px/s, and where it was last frame.
    glide: f32,
    last: f32,
    /// The pointer dragging the page, and where it was.
    drag: Option<(u64, f32)>,
}

impl Zoo {
    pub fn new(c: &Config) -> Self {
        let cards = SECTIONS.iter().flat_map(|(_, exhibits)| exhibits.iter());
        let cards = cards.map(|exhibit| Card { exhibit, stage: exhibit.stage(c), clock: 0.0, shown: true });
        Self { cards: cards.collect(), scroll: 0.0, limit: f32::MAX, glide: 0.0, last: 0.0, drag: None }
    }

    /// Drags and the wheel scroll the page; nothing else answers.
    pub fn input(&mut self, input: Input) {
        match input {
            Input::Scroll(by) => {
                self.scroll -= by.y;
                self.glide = 0.0;
            }
            Input::Pointer(p) => match p.phase {
                Phase::Down if self.drag.is_none() => {
                    self.drag = Some((p.id, p.pos.y));
                    self.glide = 0.0;
                }
                Phase::Move => {
                    if let Some((id, y)) = &mut self.drag
                        && *id == p.id
                    {
                        self.scroll -= p.pos.y - *y;
                        *y = p.pos.y;
                    }
                }
                Phase::Up | Phase::Cancel if self.drag.is_some_and(|(id, _)| id == p.id) => self.drag = None,
                _ => {}
            },
            _ => {}
        }
    }

    /// Paused: nothing left to draw between.
    pub fn still(&mut self) {
        for card in &mut self.cards {
            card.stage.still();
        }
    }

    pub fn update(&mut self, c: &Config, dt: f32) {
        // Slower takes shorter steps, so slow motion stays smooth; faster takes more.
        let steps = c.zoo_speed.ceil().max(1.0);
        let dt = dt * c.zoo_speed / steps;
        for card in self.cards.iter_mut().filter(|card| card.shown) {
            let own = card.exhibit.config(c);
            for _ in 0..steps as usize {
                (card.exhibit.play)(&mut card.stage, &own, card.clock, card.clock + dt);
                card.stage.update(&own, dt);
                card.clock += dt;
                if card.clock >= c.zoo_loop {
                    card.stage = card.exhibit.stage(c);
                    card.clock = 0.0;
                }
            }
        }
    }

    /// Follows a drag, and glides on after a flick.
    fn glide(&mut self, dt: f32) {
        if self.drag.is_some() {
            let speed = (self.scroll - self.last) / dt.max(1e-3);
            self.glide += (speed - self.glide) * (1.0 - (-25.0 * dt).exp());
        } else {
            self.scroll += self.glide * dt;
            self.glide *= (-3.5 * dt).exp();
        }
        self.scroll = self.scroll.clamp(0.0, self.limit);
        self.last = self.scroll;
    }

    pub fn frame(&mut self, f: &Frame, c: &Config, s: &mut Shapes) {
        self.glide(f.dt);
        let screen = f.screen();
        let em = screen.em;
        let gap = MARGIN * em;
        let wide = screen.size.x - 2.0 * gap;
        let columns = ((wide + gap) / (c.zoo_card * em + gap)).floor().max(1.0);
        let width = (wide + gap) / columns - gap;

        s.view = View::PIXELS;
        let left = |s: &mut Shapes, x: f32, y: f32, size: f32, text: &str, color: [f32; 4]| {
            let w = s.text_width(size, text);
            s.text(Vec2::new(x + w * 0.5, y), size, text, color);
        };
        let top = HEADER * em - self.scroll;
        let mut y = top;
        left(s, gap, y + 0.6 * em, 1.1 * em, "IMPLEMENTATION ZOO", rgb(TEXT));
        y += 1.6 * em;
        let mut cards = self.cards.iter_mut();
        for (name, exhibits) in SECTIONS {
            left(s, gap, y + 1.4 * em, 0.75 * em, &name.to_uppercase(), rgb(DIM));
            y += HEADING * em;
            for (i, card) in cards.by_ref().take(exhibits.len()).enumerate() {
                let (column, row) = (i % columns as usize, i / columns as usize);
                let tall = width + CAPTION * em;
                let min = Vec2::new(gap + column as f32 * (width + gap), y + row as f32 * (tall + gap));
                card.shown = min.y + tall > HEADER * em && min.y < screen.size.y;
                if card.shown {
                    card.draw(s, c, min, width, em, f.alpha);
                }
            }
            let rows = exhibits.len().div_ceil(columns as usize) as f32;
            y += rows * (width + CAPTION * em + gap);
        }
        // Room at the end for the last card to clear the panel's button.
        self.limit = (y - top + (HEADER + 4.0) * em - screen.size.y).max(0.0);

        // The page slides under the header, where the menu's button is.
        s.rect(
            Vec2::new(screen.size.x * 0.5, HEADER * em * 0.5),
            Vec2::new(screen.size.x, HEADER * em),
            rgba(BG, 0.94),
        );
    }
}

impl Card {
    /// The card with its top left at `min`: the field, `width` square, and its
    /// caption under it.
    fn draw(&self, s: &mut Shapes, c: &Config, min: Vec2, width: f32, em: f32, alpha: f32) {
        let own = self.exhibit.config(c);
        let area = Screen { size: Vec2::splat(width), em: width / PHONE };
        let pixels = View { scale: 1.0, offset: min };
        let scale = width * 0.5 / self.exhibit.reach(&own);
        let view = View { scale, offset: min + area.size * 0.5 - self.stage.centre(alpha) * scale };

        s.clip = Some((min, min + area.size));
        self.stage.draw(s, &own, view, area, pixels, alpha);
        self.stage.draw_ended(s, area, pixels, &self.stage.game.score);
        s.view = pixels;
        // It fades as it starts over, so the jump back reads as one.
        let left = (c.zoo_loop - self.clock) / c.zoo_speed;
        let fade = 1.0 - (left.min(self.clock / c.zoo_speed) / FADE).clamp(0.0, 1.0);
        s.rect(area.size * 0.5, area.size, rgba(BG, fade));
        s.clip = None;

        let edge = 0.06 * em;
        s.rect(area.size * 0.5, area.size, rgba(BG, 0.0)).corner(0.6 * em).outline(edge, rgb(LINE));
        if self.exhibit.off_in_play(c) {
            let size = 0.55 * em;
            let half = s.text_width(size, OFF) * 0.5;
            s.text(Vec2::new(width - half - 0.6 * em, width - 0.85 * em), size, OFF, rgb(DIM));
        }
        // How far through the loop it is, along the field's foot.
        let done = (width - 1.2 * em) * (self.clock / c.zoo_loop).min(1.0);
        s.rect(Vec2::new(0.6 * em + done * 0.5, width - 0.35 * em), Vec2::new(done, 0.1 * em), rgba(TEXT, 0.35));

        for (y, size, text, color) in
            [(0.75, 0.85, self.exhibit.name, rgb(TEXT)), (1.75, 0.65, self.exhibit.note, rgb(DIM))]
        {
            // Never past the card, however narrow it's set.
            let size = (size * em).min(size * em * width / s.text_width(size * em, text));
            let half = s.text_width(size, text) * 0.5;
            s.text(Vec2::new(half, width + y * em), size, text, color);
        }
        s.view = View::PIXELS;
    }
}

/// The mark on a card whose effect the current values leave out.
const OFF: &str = "OFF IN PLAY";

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::Flash;
    use engine::Pointer;

    const DT: f32 = 1.0 / 120.0;

    /// Plays the exhibit `name` in `section` through one loop, `seen` looking
    /// at every step.
    fn play(section: &str, name: &str, c: &Config, mut seen: impl FnMut(&Stage)) {
        let (_, exhibits) = SECTIONS.iter().find(|(s, _)| *s == section).expect("section");
        let e = exhibits.iter().find(|e| e.name == name).expect("exhibit");
        let (own, mut stage) = (e.config(c), e.stage(c));
        for k in 0..(c.zoo_loop / DT) as usize {
            let t = k as f32 * DT;
            (e.play)(&mut stage, &own, t, t + DT);
            stage.update(&own, DT);
            seen(&stage);
        }
    }

    fn all() -> impl Iterator<Item = (&'static str, &'static Exhibit)> {
        SECTIONS.iter().flat_map(|(s, exhibits)| exhibits.iter().map(move |e| (*s, e)))
    }

    #[test]
    fn exhibits_show_what_they_name() {
        let c = Config { zoo_alone: true, ..Config::default() };
        for (section, e) in all() {
            let (mut novas, mut left, mut frozen, mut merges, mut ended) = (0, 0, false, 0, false);
            play(section, e.name, &c, |s| {
                // Each flash is seen once, on the step it starts.
                for (f, _) in s.flashes.iter().filter(|(_, t)| *t == s.time && !s.freeze.on()) {
                    match f {
                        Flash::Nova { .. } => novas += 1,
                        Flash::Exclude { .. } => left += 1,
                        Flash::Ring { .. } => merges += 1,
                        _ => {}
                    }
                }
                if s.freeze.on() && s.freeze.elapsed == 0.0 {
                    frozen = true;
                    novas += s.flashes.iter().filter(|(f, t)| matches!(f, Flash::Nova { .. }) && *t == s.time).count();
                    left +=
                        s.flashes.iter().filter(|(f, t)| matches!(f, Flash::Exclude { .. }) && *t == s.time).count();
                }
                ended |= s.ended.is_some();
            });
            let name = format!("{section}: {}", e.name);
            assert_eq!(novas > 0, section == "Nova", "{name}: {novas} novas");
            assert_eq!(left > 0, section == "Exclusion", "{name}: {left} excluded");
            assert_eq!(ended, section == "Overflow", "{name}");
            assert_eq!(frozen, e.shows("nova_freeze") || e.shows("exclude_freeze"), "{name}");
            if section == "Merging" && e.name != "Goo" {
                assert!(merges > 0, "{name}");
            }
        }
    }

    #[test]
    fn exhibits_run_the_chain_and_every_exclusion() {
        let c = Config::default();
        let mut most = 0;
        play("Merging", "Chain", &c, |s| most = most.max(s.game.combo));
        assert_eq!(most, 7, "six merges in a row, 2 and 2 up to 128");
        let mut least = u32::MAX;
        play("Exclusion", "Leaving", &c, |s| {
            least = s.game.field.blobs.iter().map(|b| b.value.exp()).min().unwrap_or(0)
        });
        assert_eq!(least, 13, "the 2s left, then the 4s");
    }

    #[test]
    fn loops_play_the_same_every_time() {
        let c = Config::default();
        for (section, e) in all() {
            let run = || {
                let mut positions = Vec::new();
                play(section, e.name, &c, |s| positions = s.game.field.blobs.iter().map(|b| b.pos).collect());
                positions
            };
            assert_eq!(run(), run(), "{section}: {}", e.name);
        }
    }

    #[test]
    fn an_effect_off_in_play_borrows_in_dev_and_says_so() {
        let (shipped, dev) = (Config::default(), Config::in_dev());
        let rays = all().find(|(_, e)| e.name == "Rays").unwrap().1;
        assert_eq!(rays.config(&shipped).nova_rays, dev.nova_rays);
        assert!(rays.off_in_play(&shipped) && !rays.off_in_play(&dev));
        assert_eq!(rays.config(&shipped).nova_shake, 0.0, "only its own effect");
        let tuned = Config { nova_rays: 0.2, ..dev };
        assert_eq!(rays.config(&tuned).nova_rays, 0.2, "tuning shows at once");
    }

    #[test]
    fn an_effect_turned_off_is_off_on_every_other_card() {
        // Each effect in turn, off while all the rest are on.
        for id in ["glimmer", "nova_dim", "nova_wave", "exclude_strike", "exclude_label", "warn_ring"] {
            let mut c = Config::in_dev();
            match id {
                "glimmer" => c.glimmer = false,
                "nova_dim" => c.nova_dim = 0.0,
                "nova_wave" => c.nova_wave = 0.0,
                "exclude_strike" => c.exclude_strike = 0.0,
                "exclude_label" => c.exclude_label = false,
                _ => c.warn_ring = 0.0,
            }
            let effects = |c: &Config| {
                let flags = [c.glimmer, c.exclude_label, c.show_bonds].map(|on| on as u8 as f32);
                let nova = [c.nova_freeze, c.nova_dim, c.nova_rays, c.nova_glow, c.nova_flash, c.nova_wave];
                let exclude = [c.exclude_freeze, c.exclude_dim, c.exclude_flash, c.exclude_strike, c.exclude_shake];
                let rest = [c.nova_shake, c.nova_sparks as f32, c.exclude_shards as f32, c.warn_ring, c.warn_edge];
                [&flags[..], &nova, &exclude, &rest, &[c.warn_count]].concat()
            };
            for (section, e) in all() {
                let same = effects(&e.config(&c)) == effects(&c);
                assert_eq!(same, !e.off_in_play(&c), "{id} off, on {section}: {}", e.name);
            }
            assert_eq!(all().filter(|(_, e)| e.off_in_play(&c)).count(), 1, "{id}: only its own card is marked");
        }
    }

    #[test]
    fn each_effect_alone_leaves_the_others_out() {
        let c = Config { zoo_alone: true, ..Config::in_dev() };
        let rays = all().find(|(_, e)| e.name == "Rays").unwrap().1.config(&c);
        assert!(rays.nova_rays > 0.0 && rays.nova_freeze > 0.0);
        assert_eq!([rays.nova_shake, rays.nova_dim, rays.nova_glow], [0.0; 3]);
    }

    #[test]
    fn cards_restart_on_the_set_loop() {
        let c = Config { zoo_loop: 2.0, ..Config::default() };
        let mut zoo = Zoo::new(&c);
        for _ in 0..180 {
            zoo.update(&c, DT);
        }
        assert!(zoo.cards.iter().all(|card| (card.clock - 1.5).abs() < 0.01));
        for _ in 0..180 {
            zoo.update(&c, DT);
        }
        assert!(zoo.cards.iter().all(|card| (card.clock - 1.0).abs() < 0.02 && card.stage.time < 1.1));
    }

    #[test]
    fn only_cards_on_screen_play_and_drags_scroll() {
        let c = Config::default();
        let mut zoo = Zoo::new(&c);
        let f = Frame { time: 0.0, dt: 1.0 / 60.0, size: Vec2::new(390.0, 800.0), scale: 1.0, alpha: 0.0 };
        zoo.frame(&f, &c, &mut Shapes::default());
        assert!(zoo.cards[0].shown && !zoo.cards.last().unwrap().shown);
        zoo.update(&c, DT);
        assert!(zoo.cards[0].clock > 0.0 && zoo.cards.last().unwrap().clock == 0.0);
        let mut to = |phase, y| zoo.input(Input::Pointer(Pointer { id: 1, phase, pos: Vec2::new(100.0, y) }));
        to(Phase::Down, 700.0);
        to(Phase::Move, 400.0);
        to(Phase::Up, 400.0);
        assert_eq!(zoo.scroll, 300.0);
        zoo.input(Input::Scroll(Vec2::new(0.0, -1e9)));
        zoo.frame(&f, &c, &mut Shapes::default());
        assert!(zoo.scroll == zoo.limit && zoo.cards.last().unwrap().shown, "it stops at the last card");
    }
}
