//! The implementation zoo's sections (`exhibits`), on the page the games share
//! ([`engine::zoo`]). Every one is a [`Stage`], the same playfield the game runs,
//! on exactly the config panel's current values. Only the starting conditions
//! are staged, along with the few rules that make them happen.

mod exhibits;

use engine::zoo::{self, Field, Pace};
use engine::{Shapes, View};

use crate::config::Config;
use crate::stage::Stage;
use exhibits::{Exhibit, SECTIONS};

pub type Zoo = zoo::Zoo<Exhibit>;

pub fn open(c: &Config) -> Zoo {
    Zoo::new(SECTIONS, c)
}

impl zoo::Exhibit for Exhibit {
    type Config = Config;
    type Stage = Stage;

    fn name(&self) -> &'static str {
        self.name
    }

    fn note(&self) -> &'static str {
        self.note
    }

    fn toggles(&self) -> &'static [&'static str] {
        self.toggles
    }

    fn stage(&self, current: &Config) -> Stage {
        (self.start)(&self.config(current))
    }

    fn advance(&self, stage: &mut Stage, current: &Config, from: f32, to: f32) {
        let own = self.config(current);
        (self.play)(stage, &own, from, to);
        stage.update(&own, to - from);
    }

    fn still(stage: &mut Stage) {
        stage.still();
    }

    fn draw(&self, stage: &Stage, s: &mut Shapes, current: &Config, field: Field, alpha: f32) {
        let own = self.config(current);
        let Field { screen, pixels } = field;
        let scale = screen.size.x * 0.5 / self.reach(&own);
        let view = View { scale, offset: pixels.offset + screen.size * 0.5 - stage.centre(alpha) * scale };
        stage.draw(s, &own, view, screen, pixels, 0.0, alpha);
        stage.draw_ended(s, screen, pixels, &stage.game.score);
    }

    fn pace(c: &Config) -> Pace {
        Pace { secs: c.zoo_loop, speed: c.zoo_speed, width: c.zoo_card }
    }

    fn spare() -> Config {
        Config::in_dev()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::Flash;
    use engine::Tuner;
    use engine::zoo::Exhibit as _;

    const DT: f32 = 1.0 / 120.0;

    fn exhibit(name: &str) -> &'static Exhibit {
        SECTIONS.iter().find(|e| e.name == name).expect("exhibit")
    }

    /// Plays an exhibit through one loop, `seen` looking at every step.
    fn play(e: &Exhibit, c: &Config, mut seen: impl FnMut(&Stage)) {
        let mut stage = e.stage(c);
        for k in 0..(c.zoo_loop / DT) as usize {
            let t = k as f32 * DT;
            e.advance(&mut stage, c, t, t + DT);
            seen(&stage);
        }
    }

    /// Shipped, the In-dev profile, and every toggle on the page off.
    fn configs() -> [Config; 3] {
        let mut t = Tuner::<Config>::unsaved();
        for e in SECTIONS {
            t.switch(e.toggles, false, &Config::in_dev());
        }
        [Config::default(), Config::in_dev(), t.current]
    }

    #[test]
    fn exhibits_show_what_they_name() {
        for (i, c) in configs().iter().enumerate() {
            for e in SECTIONS {
                let (mut novas, mut left, mut frozen, mut merges, mut ended) = (false, false, false, false, false);
                play(e, c, |s| {
                    for (f, _) in &s.flashes {
                        match f {
                            Flash::Nova { .. } => novas = true,
                            Flash::Exclude { .. } => left = true,
                            Flash::Ring { .. } => merges = true,
                            _ => {}
                        }
                    }
                    frozen |= s.freeze.on();
                    ended |= s.ended.is_some();
                });
                let name = format!("{} on config {i}", e.name);
                assert_eq!(novas, e.name == "Nova", "{name}: nova");
                assert_eq!(left, e.name == "Exclusion", "{name}: exclusion");
                assert_eq!(ended, e.name == "Overflow", "{name}: end");
                assert_eq!(frozen, i < 2 && (novas || left), "{name}: freeze");
                let still = ["Goo", "Overflow", "Glimmer", "Values"].contains(&e.name);
                assert_eq!(merges, !still, "{name}: merges");
            }
        }
    }

    #[test]
    fn exhibits_run_the_chain_and_every_exclusion() {
        let c = Config::default();
        let mut most = 0;
        play(exhibit("Chain"), &c, |s| most = most.max(s.game.combo));
        assert_eq!(most, 7, "six merges in a row, 2 and 2 up to 128");
        let mut least = u32::MAX;
        play(exhibit("Exclusion"), &c, |s| least = s.game.field.blobs.iter().map(|b| b.value.exp()).min().unwrap_or(0));
        assert_eq!(least, 13, "the 2s left, then the 4s");
    }

    #[test]
    fn everything_happens_before_a_section_restarts() {
        let c = Config::default();
        for (name, merges) in [("Merge", 3), ("Chain", 6), ("Bonds", 2), ("Exclusion", 2)] {
            let mut last = 0.0;
            let mut starts = Vec::new();
            play(exhibit(name), &c, |s| {
                for (_, t) in s.flashes.iter().filter(|(f, _)| matches!(f, Flash::Ring { .. })) {
                    if !starts.contains(t) {
                        starts.push(*t);
                        last = s.time;
                    }
                }
            });
            assert_eq!(starts.len(), merges, "{name}");
            assert!(last < c.zoo_loop - 0.4, "{name}: the last at {last} s");
        }
    }

    #[test]
    fn loops_play_the_same_every_time() {
        let c = Config::default();
        for e in SECTIONS {
            let run = || {
                let mut positions = Vec::new();
                play(e, &c, |s| positions = s.game.field.blobs.iter().map(|b| b.pos).collect());
                positions
            };
            assert_eq!(run(), run(), "{}", e.name);
        }
    }

    #[test]
    fn every_toggle_comes_on_from_every_profile() {
        for e in SECTIONS {
            let mut t = Tuner::<Config>::unsaved();
            t.switch(e.toggles, false, &Config::in_dev());
            assert!(e.toggles.iter().all(|id| !t.is_on(id)), "{}", e.name);
            t.switch(e.toggles, true, &Config::in_dev());
            assert!(e.toggles.iter().all(|id| t.is_on(id)), "{}", e.name);
            // Nothing the toggles set is changed again by the staging.
            let mut staged = Tuner::<Config>::unsaved();
            staged.current = e.config(&t.current);
            assert!(e.toggles.iter().all(|id| staged.is_on(id)), "{}", e.name);
        }
    }

    #[test]
    fn every_flair_field_has_a_toggle() {
        // What In-dev switches on is what's being tried, so it can be compared.
        let (mut shipped, mut dev) = (Tuner::<Config>::unsaved(), Tuner::<Config>::unsaved());
        dev.current = Config::in_dev();
        let (shipped, dev) = (shipped.to_text(), dev.to_text());
        for (line, _) in dev.lines().zip(shipped.lines()).filter(|(a, b)| a != b) {
            let id = line.split(" = ").next().unwrap();
            assert!(SECTIONS.iter().any(|e| e.toggles.contains(&id)), "{id}");
        }
    }
}
