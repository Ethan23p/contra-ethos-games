//! The implementation zoo's sections (`exhibits`), on the page the games share
//! ([`engine::zoo`]). Every one is a [`Table`], the same one the game is played
//! on, with exactly the config panel's current values. Only the position it
//! starts from is staged, along with the moves made on it: a finger shows
//! where it's touched.

mod exhibits;

use engine::glam::Vec2;
use engine::zoo::{self, Field, Pace};
use engine::{Shapes, View};

use crate::config::Config;
use crate::look::{BG, Edges, Hud, TEXT, rgba};
use crate::table::{Hand, Table};
use exhibits::{Exhibit, SECTIONS, Show};

pub type Zoo = zoo::Zoo<Exhibit>;

pub fn open(c: &Config) -> Zoo {
    Zoo::new(SECTIONS, c)
}

/// How long a lifted finger takes to fade, s.
const FINGER_FADE: f32 = 0.25;

/// A section's table, and the finger on it.
pub struct Scene {
    pub table: Table,
    /// Where the finger last was, in world units, and when.
    touch: Option<(Vec2, f32)>,
}

impl Scene {
    fn new(table: Table) -> Self {
        Self { table, touch: None }
    }

    fn touch(&mut self, at: Vec2) {
        self.touch = Some((at, self.table.time));
    }
}

/// What's left clear around the board, in ems. Points rise over the top row.
fn edges(show: Show) -> Edges {
    match show {
        Show::Board { top } => Edges { top, bottom: 0.0 },
        _ => Edges { top: 0.5, bottom: 0.5 },
    }
}

impl Exhibit {
    fn lay_out(&self, table: &Table, field: Field, c: &Config) -> Hud {
        let (layout, slots) = (table.layout(), table.game.slots());
        let span = slots.iter().map(|k| k.len()).max().unwrap_or(1);
        match self.show {
            Show::Staging => Hud::staging_only(field.screen, slots.len(), span, &layout, c),
            Show::Board { .. } => {
                let c = Config { staging_min: 0.5, ..c.clone() };
                Hud::new(field.screen, edges(self.show), slots.len(), span, &layout, &c)
            }
            Show::Both => Hud::new(field.screen, edges(self.show), slots.len(), 3, &layout, c),
        }
    }

    /// Lays the table out as its field will show it. World units don't depend
    /// on how large that is.
    fn settle(&self, table: &mut Table, c: &Config) {
        let screen = zoo::screen(zoo::PHONE * engine::EM, zoo::Exhibit::height(self));
        let hud = self.lay_out(table, Field { screen, pixels: View::PIXELS }, c);
        (table.view, table.staging) = (hud.view, hud.staging);
    }
}

impl zoo::Exhibit for Exhibit {
    type Config = Config;
    type Stage = Scene;

    fn name(&self) -> &'static str {
        self.name
    }

    fn note(&self) -> &'static str {
        self.note
    }

    fn toggles(&self) -> &'static [&'static str] {
        self.toggles
    }

    fn height(&self) -> f32 {
        self.height
    }

    fn stage(&self, c: &Config) -> Scene {
        let mut table = (self.start)(c);
        // It was all there before the loop began, so nothing pops in.
        table.entered.fill(f32::NEG_INFINITY);
        self.settle(&mut table, c);
        Scene::new(table)
    }

    fn advance(&self, scene: &mut Scene, c: &Config, from: f32, to: f32) {
        self.settle(&mut scene.table, c);
        (self.play)(scene, c, from, to);
        scene.table.update(c, to - from);
    }

    fn draw(&self, scene: &Scene, s: &mut Shapes, c: &Config, field: Field, _alpha: f32) {
        let table = &scene.table;
        let hud = self.lay_out(table, field, c);
        s.view = View { scale: hud.view.scale, offset: hud.view.offset + field.pixels.offset };
        if !matches!(self.show, Show::Staging) {
            table.draw_board(s, c);
        }
        if !matches!(self.show, Show::Board { .. }) {
            table.draw_staging(s, c);
        }
        if let Some((at, when)) = scene.touch {
            let held = matches!(table.hand, Hand::Dragging { .. });
            let k = if held { 1.0 } else { 1.0 - (table.time - when) / FINGER_FADE };
            if k > 0.0 {
                let em = field.screen.em / s.view.scale;
                s.circle(at, 1.1 * em, rgba(TEXT, 0.3 * k)).outline(0.12 * em, rgba(BG, 0.7 * k));
            }
        }
    }

    fn pace(c: &Config) -> Pace {
        Pace { secs: c.zoo_loop, speed: c.zoo_speed, width: c.zoo_card }
    }

    fn spare() -> Config {
        Config::spare()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::player::Fx;
    use engine::Tuner;
    use engine::zoo::Exhibit as _;

    const DT: f32 = 1.0 / 120.0;

    /// Plays an exhibit through one loop, `seen` looking at every step.
    fn play(e: &Exhibit, c: &Config, mut seen: impl FnMut(&Scene, f32)) {
        let mut scene = e.stage(c);
        let mut clock = 0.0;
        while clock < c.zoo_loop {
            e.advance(&mut scene, c, clock, clock + DT);
            clock += DT;
            seen(&scene, clock);
        }
    }

    /// Shipped, then every toggle on the page on, and off.
    fn configs() -> [Config; 3] {
        let all = |on| {
            let mut t = Tuner::<Config>::unsaved();
            for e in SECTIONS {
                t.switch(e.toggles, on, &Config::spare());
            }
            t.current
        };
        [Config::default(), all(true), all(false)]
    }

    #[test]
    fn exhibits_show_what_they_name() {
        for (i, c) in configs().iter().enumerate() {
            for e in SECTIONS {
                let (mut merges, mut shakes, mut spins, mut restocks) = (0, 0, 0, 0);
                let (mut pops, mut shaken, mut last) = (Vec::new(), Vec::new(), None);
                play(e, c, |s, t| {
                    for fx in &s.table.player.effects {
                        let seen = match fx.fx {
                            Fx::Pop { .. } => &mut pops,
                            Fx::Shake { .. } => &mut shaken,
                            _ => continue,
                        };
                        if !seen.contains(&fx.start) {
                            seen.push(fx.start);
                        }
                    }
                    (merges, shakes) = (pops.len(), shaken.len());
                    let entered: f32 = s.table.entered.iter().filter(|t| t.is_finite()).sum();
                    restocks += (last.is_some_and(|l| l != entered)) as usize;
                    last = Some(entered);
                    spins += (s.table.entered.iter().all(|t| !t.is_finite()) && s.touch.is_some_and(|x| x.1 + DT >= t))
                        as usize;
                });
                let name = format!("{} on config {i} ({pops:?})", e.name);
                let expect = match e.name {
                    "Merge" => 2,
                    // With no time taken by anything, they all land together.
                    "Cascade" | "Fall" if i == 2 => 1,
                    "Cascade" => 4,
                    "Fall" => 3,
                    // Side by side, and the light ones land first if weight counts.
                    "Weight" => 1 + (i < 2) as usize,
                    _ => 0,
                };
                assert_eq!(merges, expect, "{name}: merges");
                assert_eq!(shakes, if e.name == "Rejected drop" { 2 } else { 0 }, "{name}: rejections");
                match e.name {
                    "Drag and drop" => assert_eq!(restocks, 2, "{name}: placed"),
                    "New pieces" => assert_eq!(restocks, 7, "{name}: restocks"),
                    "Rotate" => assert!(spins >= 6, "{name}: taps"),
                    _ => {}
                }
            }
        }
    }

    #[test]
    fn everything_happens_before_a_section_restarts() {
        for c in configs() {
            for e in SECTIONS {
                let mut last = 0.0;
                play(e, &c, |s, t| {
                    if s.table.player.busy() || !matches!(s.table.hand, Hand::Idle) {
                        last = t;
                    }
                });
                assert!(last < c.zoo_loop - 0.4, "{}: the last at {last} s", e.name);
            }
        }
    }

    /// What a loop draws, a few times a second.
    fn frames(e: &Exhibit, c: &Config) -> Vec<Vec<u8>> {
        let mut frames = Vec::new();
        let field = Field { screen: zoo::screen(390.0, e.height), pixels: View::PIXELS };
        let mut k = 0;
        play(e, c, |scene, _| {
            if k % 6 == 0 {
                let mut s = Shapes::default();
                e.draw(scene, &mut s, c, field, 0.0);
                frames.push(s.bytes().to_vec());
            }
            k += 1;
        });
        frames
    }

    #[test]
    fn loops_play_the_same_every_time() {
        for e in SECTIONS {
            assert!(frames(e, &Config::default()) == frames(e, &Config::default()), "{}", e.name);
        }
    }

    #[test]
    fn every_toggle_changes_what_its_section_shows() {
        for e in SECTIONS {
            let mut t = Tuner::<Config>::unsaved();
            t.switch(e.toggles, true, &Config::spare());
            let all = frames(e, &t.current);
            for id in e.toggles {
                t.switch(&[id], false, &Config::spare());
                assert!(frames(e, &t.current) != all, "{}: {id}", e.name);
                t.switch(&[id], true, &Config::spare());
            }
            assert!(frames(e, &t.current) == all, "{}: back as it was", e.name);
        }
    }

    #[test]
    fn every_toggle_comes_on_from_every_profile() {
        for e in SECTIONS {
            let mut t = Tuner::<Config>::unsaved();
            t.switch(e.toggles, false, &Config::spare());
            assert!(e.toggles.iter().all(|id| !t.is_on(id)), "{}", e.name);
            t.switch(e.toggles, true, &Config::spare());
            assert!(e.toggles.iter().all(|id| t.is_on(id)), "{}", e.name);
        }
    }
}
