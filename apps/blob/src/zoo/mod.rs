//! The implementation zoo: a page of small playfields, one per animation, each
//! set up so it happens and started over every few seconds. Every one is a
//! [`Stage`], the same playfield the game runs, on exactly the config panel's
//! current values. The toggles under it are those values too: switching an
//! effect here is an edit to the config, so profiles hold it and the game plays
//! with it. Only the starting conditions are staged (`exhibits`), along with
//! the few rules that make them happen.

mod exhibits;

use engine::glam::Vec2;
use engine::{Frame, Input, Phase, Screen, Shapes, Tuner, View};

use crate::config::Config;
use crate::look::{BG, DIM, LINE, TEXT, rgb, rgba};
use crate::stage::Stage;
use exhibits::{Exhibit, SECTIONS};

/// The strip along the top that the menu's button sits on, in ems.
const HEADER: f32 = 3.5;
/// Around the page, in ems, and between the sections.
const MARGIN: f32 = 0.75;
const GAP: f32 = 1.75;
/// A section's name and note over its field, in ems.
const HEADING: f32 = 2.9;
/// A toggle's height and the narrowest it may get, in ems.
const TOGGLE: Vec2 = Vec2::new(8.0, 2.4);
/// "Enable all" and "Disable all", in ems.
const BUTTON: Vec2 = Vec2::new(5.4, 1.9);
/// How far a press may wander and still be a tap, in ems.
const SLOP: f32 = 0.6;
/// A section's field stands in for a phone's screen this many ems wide, so
/// what's sized in ems (a shake, the edge glow) keeps its proportion to it.
const PHONE: f32 = 24.0;
/// How long a field takes to fade out before it restarts, and back in, s.
const FADE: f32 = 0.2;

struct Section {
    exhibit: &'static Exhibit,
    stage: Stage,
    /// How far through its loop it is, s.
    clock: f32,
    /// Whether it was on screen last frame. Only those play.
    shown: bool,
}

/// Something on the page to tap: its section, the fields it switches, which
/// way (or the other way from now), and where it is, px.
struct Hit {
    section: usize,
    ids: &'static [&'static str],
    to: Option<bool>,
    min: Vec2,
    max: Vec2,
}

/// The pointer on the page.
struct Press {
    id: u64,
    y: f32,
    from: Vec2,
    /// It hasn't wandered, so letting go is a tap.
    tap: bool,
}

pub struct Zoo {
    sections: Vec<Section>,
    /// How far down the page is scrolled, and the most it can be, px.
    scroll: f32,
    limit: f32,
    /// How fast it's gliding, px/s, and where it was last frame.
    glide: f32,
    last: f32,
    press: Option<Press>,
    /// What was where last frame.
    hits: Vec<Hit>,
}

impl Zoo {
    pub fn new(c: &Config) -> Self {
        let section = |exhibit: &'static Exhibit| Section { exhibit, stage: exhibit.stage(c), clock: 0.0, shown: true };
        Self {
            sections: SECTIONS.iter().map(section).collect(),
            scroll: 0.0,
            limit: f32::MAX,
            glide: 0.0,
            last: 0.0,
            press: None,
            hits: Vec::new(),
        }
    }

    /// Drags and the wheel scroll the page, and taps switch effects.
    pub fn input(&mut self, input: Input, em: f32, tuner: &mut Tuner<Config>) {
        match input {
            Input::Scroll(by) => {
                self.scroll -= by.y;
                self.glide = 0.0;
            }
            Input::Pointer(p) => match p.phase {
                Phase::Down if self.press.is_none() => {
                    // A touch that catches a gliding page only stops it.
                    let tap = self.glide.abs() < 4.0 * em;
                    self.press = Some(Press { id: p.id, y: p.pos.y, from: p.pos, tap });
                    self.glide = 0.0;
                }
                Phase::Move => {
                    if let Some(press) = &mut self.press
                        && press.id == p.id
                    {
                        press.tap &= p.pos.distance(press.from) <= SLOP * em;
                        if !press.tap {
                            self.scroll -= p.pos.y - press.y;
                            press.y = p.pos.y;
                        }
                    }
                }
                Phase::Up | Phase::Cancel => {
                    if let Some(press) = self.press.take_if(|press| press.id == p.id)
                        && press.tap
                        && p.phase == Phase::Up
                        && p.pos.y > HEADER * em
                    {
                        self.tap(p.pos, tuner);
                    }
                }
                _ => {}
            },
            _ => {}
        }
    }

    fn tap(&mut self, at: Vec2, tuner: &mut Tuner<Config>) {
        let on = |h: &&Hit| at.cmpge(h.min).all() && at.cmplt(h.max).all();
        let Some(hit) = self.hits.iter().find(on) else { return };
        let to = hit.to.unwrap_or_else(|| !tuner.is_on(hit.ids[0]));
        tuner.switch(hit.ids, to, &Config::in_dev());
        // From the top, so the change shows as soon as it can.
        self.sections[hit.section].restart(&tuner.current);
    }

    /// Paused: nothing left to draw between.
    pub fn still(&mut self) {
        for section in &mut self.sections {
            section.stage.still();
        }
    }

    pub fn update(&mut self, c: &Config, dt: f32) {
        // Slower takes shorter steps, so slow motion stays smooth; faster takes more.
        let steps = c.zoo_speed.ceil().max(1.0);
        let dt = dt * c.zoo_speed / steps;
        for section in self.sections.iter_mut().filter(|section| section.shown) {
            let own = section.exhibit.config(c);
            for _ in 0..steps as usize {
                (section.exhibit.play)(&mut section.stage, &own, section.clock, section.clock + dt);
                section.stage.update(&own, dt);
                section.clock += dt;
                if section.clock >= c.zoo_loop {
                    section.restart(c);
                }
            }
        }
    }

    /// Follows a drag, and glides on after a flick.
    fn glide(&mut self, dt: f32) {
        if self.press.is_some() {
            let speed = (self.scroll - self.last) / dt.max(1e-3);
            self.glide += (speed - self.glide) * (1.0 - (-25.0 * dt).exp());
        } else {
            self.scroll += self.glide * dt;
            self.glide *= (-3.5 * dt).exp();
        }
        self.scroll = self.scroll.clamp(0.0, self.limit);
        self.last = self.scroll;
    }

    pub fn frame(&mut self, f: &Frame, tuner: &mut Tuner<Config>, s: &mut Shapes) {
        self.glide(f.dt);
        let screen = f.screen();
        let em = screen.em;
        let (margin, gap) = (MARGIN * em, GAP * em);
        let wide = screen.size.x - 2.0 * margin;
        let columns = ((wide + gap) / (tuner.current.zoo_card * em + gap)).floor().max(1.0);
        let width = (wide + gap) / columns - gap;

        s.view = View::PIXELS;
        self.hits.clear();
        let top = HEADER * em - self.scroll;
        let mut y = 0.0;
        for (row, sections) in self.sections.chunks_mut(columns as usize).enumerate() {
            let tall = sections.iter().map(|section| section.height(width, em)).fold(0.0, f32::max);
            for (column, section) in sections.iter_mut().enumerate() {
                let min = Vec2::new(margin + column as f32 * (width + gap), top + y);
                section.shown = min.y + tall > HEADER * em && min.y < screen.size.y;
                if section.shown {
                    let index = row * columns as usize + column;
                    section.draw(s, tuner, min, width, em, f.alpha, index, &mut self.hits);
                }
            }
            y += tall + gap;
        }
        // Room at the end for the last toggles to clear the panel's button.
        self.limit = (y + (HEADER + 3.0) * em - screen.size.y).max(0.0);

        // The page slides under the header, where the menu's button is.
        s.rect(
            Vec2::new(screen.size.x * 0.5, HEADER * em * 0.5),
            Vec2::new(screen.size.x, HEADER * em),
            rgba(BG, 0.94),
        );
    }
}

/// How many toggles fit side by side in `width`.
fn abreast(width: f32, em: f32) -> usize {
    ((width / (TOGGLE.x * em)) as usize).clamp(1, 2)
}

/// Text starting at `min.x`, shrunk if it's wider than `room`.
fn left(s: &mut Shapes, min: Vec2, size: f32, room: f32, text: &str, color: [f32; 4]) {
    let size = size.min(size * room / s.text_width(size, text));
    let half = s.text_width(size, text) * 0.5;
    s.text(min + Vec2::new(half, 0.0), size, text, color);
}

impl Section {
    fn restart(&mut self, c: &Config) {
        self.stage = self.exhibit.stage(c);
        self.clock = 0.0;
    }

    fn height(&self, width: f32, em: f32) -> f32 {
        let rows = self.exhibit.toggles.len().div_ceil(abreast(width, em));
        width + (HEADING + 0.5 + rows as f32 * TOGGLE.y) * em
    }

    /// The section with its top left at `min`: its name, the field, `width`
    /// square, and its toggles. What can be tapped goes into `hits`.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        s: &mut Shapes,
        tuner: &mut Tuner<Config>,
        min: Vec2,
        width: f32,
        em: f32,
        alpha: f32,
        section: usize,
        hits: &mut Vec<Hit>,
    ) {
        let ids = self.exhibit.toggles;
        // One toggle doesn't need a pair of buttons to do the same.
        let buttons = if ids.len() > 1 { &[("Enable all", true), ("Disable all", false)][..] } else { &[] };
        let room = width - buttons.len() as f32 * (BUTTON.x + 0.4) * em;
        left(s, min + Vec2::new(0.0, 0.85 * em), 1.15 * em, room, self.exhibit.name, rgb(TEXT));
        left(s, min + Vec2::new(0.0, 2.05 * em), 0.7 * em, room, self.exhibit.note, rgb(DIM));
        for (i, &(text, on)) in buttons.iter().enumerate() {
            let size = BUTTON * em;
            let right = min.x + width - (1 - i) as f32 * (size.x + 0.4 * em);
            let mid = Vec2::new(right - size.x * 0.5, min.y + 1.3 * em);
            let does = ids.iter().any(|id| tuner.is_on(id) != on);
            s.rounded_rect(mid, size, 0.5 * em, rgba(BG, 0.0)).outline(0.06 * em, rgb(LINE));
            s.text(mid, 0.75 * em, text, if does { rgb(TEXT) } else { rgb(DIM) });
            hits.push(Hit { section, ids, to: Some(on), min: mid - size * 0.5, max: mid + size * 0.5 });
        }

        let field = min + Vec2::new(0.0, HEADING * em);
        self.draw_field(s, &tuner.current, field, width, em, alpha);

        let across = abreast(width, em);
        let size = Vec2::new(width / across as f32, TOGGLE.y * em);
        let top = field + Vec2::new(0.0, width + 0.5 * em);
        for (i, id) in ids.iter().enumerate() {
            let at = top + size * Vec2::new((i % across) as f32, (i / across) as f32);
            let on = tuner.is_on(id);
            // A switch as in the menu, then the panel's name for it.
            let track = Vec2::new(1.9, 1.05) * em;
            let mid = at + Vec2::new(track.x * 0.5 + 0.1 * em, size.y * 0.5);
            s.rounded_rect(mid, track, track.y * 0.5, rgba(TEXT, if on { 0.6 } else { 0.15 }));
            let knob = Vec2::new((track.x - track.y) * if on { 0.5 } else { -0.5 }, 0.0);
            s.circle(mid + knob, track.y * 0.36, if on { rgb(BG) } else { rgb(TEXT) });
            let from = Vec2::new(at.x + track.x + 0.6 * em, mid.y);
            let room = at.x + size.x - from.x - 0.3 * em;
            left(s, from, 0.8 * em, room, tuner.label(id), if on { rgb(TEXT) } else { rgb(DIM) });
            hits.push(Hit { section, ids: std::slice::from_ref(id), to: None, min: at, max: at + size });
        }
    }

    fn draw_field(&self, s: &mut Shapes, c: &Config, min: Vec2, width: f32, em: f32, alpha: f32) {
        let own = self.exhibit.config(c);
        let area = Screen { size: Vec2::splat(width), em: width / PHONE };
        let pixels = View { scale: 1.0, offset: min };
        let scale = width * 0.5 / self.exhibit.reach(&own);
        let view = View { scale, offset: min + area.size * 0.5 - self.stage.centre(alpha) * scale };

        s.clip = Some((min, min + area.size));
        self.stage.draw(s, &own, view, area, pixels, 0.0, alpha);
        self.stage.draw_ended(s, area, pixels, &self.stage.game.score);
        s.view = pixels;
        // It fades as it starts over, so the jump back reads as one.
        let left = (c.zoo_loop - self.clock) / c.zoo_speed;
        let fade = 1.0 - (left.min(self.clock / c.zoo_speed) / FADE).clamp(0.0, 1.0);
        s.rect(area.size * 0.5, area.size, rgba(BG, fade));
        s.clip = None;

        s.rect(area.size * 0.5, area.size, rgba(BG, 0.0)).corner(0.6 * em).outline(0.06 * em, rgb(LINE));
        // How far through the loop it is, along the field's foot.
        let done = (width - 1.2 * em) * (self.clock / c.zoo_loop).min(1.0);
        s.rect(Vec2::new(0.6 * em + done * 0.5, width - 0.35 * em), Vec2::new(done, 0.1 * em), rgba(TEXT, 0.35));
        s.view = View::PIXELS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::stage::Flash;
    use engine::Pointer;

    const DT: f32 = 1.0 / 120.0;

    fn exhibit(name: &str) -> &'static Exhibit {
        SECTIONS.iter().find(|e| e.name == name).expect("exhibit")
    }

    /// Plays an exhibit through one loop, `seen` looking at every step.
    fn play(e: &Exhibit, c: &Config, mut seen: impl FnMut(&Stage)) {
        let (own, mut stage) = (e.config(c), e.stage(c));
        for k in 0..(c.zoo_loop / DT) as usize {
            let t = k as f32 * DT;
            (e.play)(&mut stage, &own, t, t + DT);
            stage.update(&own, DT);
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

    #[test]
    fn sections_restart_on_the_set_loop() {
        let c = Config { zoo_loop: 2.0, ..Config::default() };
        let mut zoo = Zoo::new(&c);
        for _ in 0..180 {
            zoo.update(&c, DT);
        }
        assert!(zoo.sections.iter().all(|s| (s.clock - 1.5).abs() < 0.01));
        for _ in 0..180 {
            zoo.update(&c, DT);
        }
        assert!(zoo.sections.iter().all(|s| (s.clock - 1.0).abs() < 0.02 && s.stage.time < 1.1));
    }

    fn page() -> (Zoo, Tuner<Config>, Frame) {
        let mut t = Tuner::<Config>::unsaved();
        let mut zoo = Zoo::new(&t.current);
        let f = Frame { time: 0.0, dt: 1.0 / 60.0, size: Vec2::new(390.0, 800.0), scale: 1.0, alpha: 0.0 };
        zoo.frame(&f, &mut t, &mut Shapes::default());
        (zoo, t, f)
    }

    fn drag(zoo: &mut Zoo, t: &mut Tuner<Config>, from: Vec2, to: Vec2) {
        for (phase, pos) in [(Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
            zoo.input(Input::Pointer(Pointer { id: 1, phase, pos }), 16.0, t);
        }
    }

    /// The middle of what switches exactly `ids`, one way or as a toggle.
    fn spot(zoo: &Zoo, ids: &[&str], to: Option<bool>) -> Vec2 {
        let hit = zoo.hits.iter().find(|h| h.ids == ids && h.to == to).expect("on screen");
        (hit.min + hit.max) * 0.5
    }

    #[test]
    fn only_sections_on_screen_play_and_drags_scroll() {
        let (mut zoo, mut t, f) = page();
        assert!(zoo.sections[0].shown && !zoo.sections.last().unwrap().shown);
        zoo.update(&t.current, DT);
        assert!(zoo.sections[0].clock > 0.0 && zoo.sections.last().unwrap().clock == 0.0);
        let toggle = spot(&zoo, &["nova_wave"], None);
        drag(&mut zoo, &mut t, toggle, toggle - Vec2::new(0.0, 300.0));
        assert_eq!(zoo.scroll, 300.0);
        assert!(t.is_on("nova_wave"), "a drag that starts on a toggle leaves it");
        zoo.input(Input::Scroll(Vec2::new(0.0, -1e9)), 16.0, &mut t);
        zoo.frame(&f, &mut t, &mut Shapes::default());
        assert!(zoo.scroll == zoo.limit && zoo.sections.last().unwrap().shown, "it stops at the last section");
    }

    #[test]
    fn taps_isolate_one_effect_and_combine_more() {
        let (mut zoo, mut t, _) = page();
        let nova = exhibit("Nova").toggles;
        let on = |t: &mut Tuner<Config>| nova.iter().copied().filter(|id| t.is_on(id)).collect::<Vec<_>>();
        let mut tap = |t: &mut Tuner<Config>, ids: &[&str], to| {
            let at = spot(&zoo, ids, to);
            zoo.sections[0].clock = 3.0;
            drag(&mut zoo, t, at, at);
            assert_eq!(zoo.sections[0].clock, 0.0, "it plays again from the top");
        };
        tap(&mut t, nova, Some(false));
        assert_eq!(on(&mut t), [""; 0]);
        tap(&mut t, &["nova_rays"], None);
        assert_eq!(on(&mut t), ["nova_rays"]);
        assert_eq!(t.current.nova_rays, Config::in_dev().nova_rays);
        tap(&mut t, &["nova_freeze"], None);
        assert_eq!(on(&mut t), ["nova_freeze", "nova_rays"]);
        assert_eq!(exhibit("Nova").config(&t.current).nova_freeze, t.current.nova_freeze);
        tap(&mut t, nova, Some(true));
        assert_eq!(on(&mut t), nova);
        assert_eq!(t.current.nova_wave, Config::default().nova_wave, "back to what it was");
    }
}
