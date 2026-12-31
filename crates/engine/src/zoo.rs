//! The implementation zoo's page, shared by the games: a section per animation,
//! each a small playfield set up so its moment happens and started over every
//! few seconds, with a toggle for each effect it's made of. A game says what its
//! sections are ([`Exhibit`]) and draws their fields with the code it plays
//! with. The toggles are the config panel's own values: switching an effect here
//! is an edit to the config, so profiles hold it and the game plays with it.

use glam::Vec2;

use crate::input::{Input, Phase};
use crate::palette::{color as rgb, rgba, role};
use crate::runner::Frame;
use crate::screen::Screen;
use crate::shapes::{Shapes, View};
use crate::tune::{Tunable, Tuner};

const BG: &str = role::BACKGROUND;
const DIM: &str = role::DIM;
const LINE: &str = role::LINE;
const TEXT: &str = role::TEXT;

/// One section of the page: an animation, and the effects it's made of.
pub trait Exhibit: 'static {
    type Config: Tunable;
    /// The playfield it runs, the same one the game does.
    type Stage;

    fn name(&self) -> &'static str;
    /// One short line under the name.
    fn note(&self) -> &'static str;
    /// The config's own fields that turn its effects on, by id.
    fn toggles(&self) -> &'static [&'static str];
    /// The field's height, × its width.
    fn height(&self) -> f32 {
        1.0
    }
    /// The field it starts from.
    fn stage(&self, current: &Self::Config) -> Self::Stage;
    /// Plays the field from one time in its loop to another, s, with whatever
    /// happens to it on the way.
    fn advance(&self, stage: &mut Self::Stage, current: &Self::Config, from: f32, to: f32);
    /// Paused: nothing left to draw between.
    fn still(_stage: &mut Self::Stage) {}
    /// Draws the field, clipped to its box.
    fn draw(&self, stage: &Self::Stage, s: &mut Shapes, current: &Self::Config, field: Field, alpha: f32);
    fn pace(current: &Self::Config) -> Pace;
    /// What a toggle that has never been on switches to.
    fn spare() -> Self::Config;
}

/// Where a section's field is on the page.
#[derive(Clone, Copy)]
pub struct Field {
    /// The field as a screen of its own: a phone's, so what's sized in ems keeps
    /// its proportion to it.
    pub screen: Screen,
    /// Its pixels, from its own top left.
    pub pixels: View,
}

/// The screen a field `width` px wide and `height` × as tall stands in for.
pub fn screen(width: f32, height: f32) -> Screen {
    Screen { size: Vec2::new(width, width * height), em: width / PHONE }
}

/// How the page runs, from the game's config.
#[derive(Clone, Copy)]
pub struct Pace {
    /// How long a section plays before it starts over, s.
    pub secs: f32,
    pub speed: f32,
    /// The narrowest a section may get, in ems.
    pub width: f32,
}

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
pub const PHONE: f32 = 24.0;
/// How long a field takes to fade out before it restarts, and back in, s.
const FADE: f32 = 0.2;

struct Section<E: Exhibit> {
    exhibit: &'static E,
    stage: E::Stage,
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

pub struct Zoo<E: Exhibit> {
    sections: Vec<Section<E>>,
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

impl<E: Exhibit> Zoo<E> {
    pub fn new(exhibits: &'static [E], c: &E::Config) -> Self {
        let section = |exhibit: &'static E| Section { exhibit, stage: exhibit.stage(c), clock: 0.0, shown: true };
        Self {
            sections: exhibits.iter().map(section).collect(),
            scroll: 0.0,
            limit: f32::MAX,
            glide: 0.0,
            last: 0.0,
            press: None,
            hits: Vec::new(),
        }
    }

    /// Drags and the wheel scroll the page, and taps switch effects.
    pub fn input(&mut self, input: Input, em: f32, tuner: &mut Tuner<E::Config>) {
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

    fn tap(&mut self, at: Vec2, tuner: &mut Tuner<E::Config>) {
        let on = |h: &&Hit| at.cmpge(h.min).all() && at.cmplt(h.max).all();
        let Some(hit) = self.hits.iter().find(on) else { return };
        let to = hit.to.unwrap_or_else(|| !tuner.is_on(hit.ids[0]));
        tuner.switch(hit.ids, to, &E::spare());
        // From the top, so the change shows as soon as it can.
        self.sections[hit.section].restart(&tuner.current);
    }

    /// Paused behind a menu: nothing left to draw between, and the press that
    /// opened it isn't the page's.
    pub fn still(&mut self) {
        self.press = None;
        for section in &mut self.sections {
            E::still(&mut section.stage);
        }
    }

    pub fn update(&mut self, c: &E::Config, dt: f32) {
        let pace = E::pace(c);
        // Slower takes shorter steps, so slow motion stays smooth; faster takes more.
        let steps = pace.speed.ceil().max(1.0);
        let dt = dt * pace.speed / steps;
        for section in self.sections.iter_mut().filter(|section| section.shown) {
            for _ in 0..steps as usize {
                section.exhibit.advance(&mut section.stage, c, section.clock, section.clock + dt);
                section.clock += dt;
                if section.clock >= pace.secs {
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

    pub fn frame(&mut self, f: &Frame, tuner: &mut Tuner<E::Config>, s: &mut Shapes) {
        self.glide(f.dt);
        let screen = f.screen();
        let em = screen.em;
        let (margin, gap) = (MARGIN * em, GAP * em);
        let wide = screen.size.x - 2.0 * margin;
        let columns = ((wide + gap) / (E::pace(&tuner.current).width * em + gap)).floor().max(1.0);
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

impl<E: Exhibit> Section<E> {
    fn restart(&mut self, c: &E::Config) {
        self.stage = self.exhibit.stage(c);
        self.clock = 0.0;
    }

    fn height(&self, width: f32, em: f32) -> f32 {
        let rows = self.exhibit.toggles().len().div_ceil(abreast(width, em));
        width * self.exhibit.height() + (HEADING + 0.5 + rows as f32 * TOGGLE.y) * em
    }

    /// The section with its top left at `min`: its name, the field, `width`
    /// wide, and its toggles. What can be tapped goes into `hits`.
    #[allow(clippy::too_many_arguments)]
    fn draw(
        &self,
        s: &mut Shapes,
        tuner: &mut Tuner<E::Config>,
        min: Vec2,
        width: f32,
        em: f32,
        alpha: f32,
        section: usize,
        hits: &mut Vec<Hit>,
    ) {
        let ids = self.exhibit.toggles();
        // One toggle doesn't need a pair of buttons to do the same.
        let buttons = if ids.len() > 1 { &[("Enable all", true), ("Disable all", false)][..] } else { &[] };
        let room = width - buttons.len() as f32 * (BUTTON.x + 0.4) * em;
        left(s, min + Vec2::new(0.0, 0.85 * em), 1.15 * em, room, self.exhibit.name(), rgb(TEXT));
        left(s, min + Vec2::new(0.0, 2.05 * em), 0.7 * em, room, self.exhibit.note(), rgb(DIM));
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
        let top = field + Vec2::new(0.0, width * self.exhibit.height() + 0.5 * em);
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

    fn draw_field(&self, s: &mut Shapes, c: &E::Config, min: Vec2, width: f32, em: f32, alpha: f32) {
        let area = screen(width, self.exhibit.height());
        let pixels = View { scale: 1.0, offset: min };
        s.clip = Some((min, min + area.size));
        self.exhibit.draw(&self.stage, s, c, Field { screen: area, pixels }, alpha);
        s.view = pixels;
        // It fades as it starts over, so the jump back reads as one.
        let pace = E::pace(c);
        let left = (pace.secs - self.clock) / pace.speed;
        let fade = 1.0 - (left.min(self.clock / pace.speed) / FADE).clamp(0.0, 1.0);
        s.rect(area.size * 0.5, area.size, rgba(BG, fade));
        s.clip = None;

        s.rect(area.size * 0.5, area.size, rgba(BG, 0.0)).corner(0.6 * em).outline(0.06 * em, rgb(LINE));
        // How far through the loop it is, along the field's foot.
        let done = (width - 1.2 * em) * (self.clock / pace.secs).min(1.0);
        let mid = Vec2::new(0.6 * em + done * 0.5, area.size.y - 0.35 * em);
        s.rect(mid, Vec2::new(done, 0.1 * em), rgba(TEXT, 0.35));
        s.view = View::PIXELS;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::Pointer;
    use crate::tune::Schema;

    const DT: f32 = 1.0 / 120.0;

    #[derive(Clone, PartialEq)]
    struct Config {
        glow: f32,
        rays: f32,
        shake: bool,
        secs: f32,
    }

    impl Default for Config {
        fn default() -> Self {
            Self { glow: 0.4, rays: 0.0, shake: true, secs: 4.0 }
        }
    }

    impl Tunable for Config {
        const KEY: &'static str = "zoo-test";
        fn schema(s: &mut Schema<Self>) {
            s.group("Flair")
                .float("glow", "Glow", "", 0.0..=1.0, 0.1, |c| &mut c.glow)
                .float("rays", "Rays", "", 0.0..=1.0, 0.1, |c| &mut c.rays)
                .toggle("shake", "Shake", |c| &mut c.shake);
        }
    }

    /// Its stage is how long it has played, s.
    struct Clock(&'static str);

    const FLAIR: &[&str] = &["glow", "rays", "shake"];

    impl Exhibit for Clock {
        type Config = Config;
        type Stage = f32;
        fn name(&self) -> &'static str {
            self.0
        }
        fn note(&self) -> &'static str {
            "It ticks"
        }
        fn toggles(&self) -> &'static [&'static str] {
            FLAIR
        }
        fn stage(&self, _: &Config) -> f32 {
            0.0
        }
        fn advance(&self, stage: &mut f32, _: &Config, from: f32, to: f32) {
            *stage += to - from;
        }
        fn draw(&self, _: &f32, _: &mut Shapes, _: &Config, _: Field, _: f32) {}
        fn pace(c: &Config) -> Pace {
            Pace { secs: c.secs, speed: 1.0, width: 19.0 }
        }
        fn spare() -> Config {
            Config { rays: 0.8, ..Config::default() }
        }
    }

    static CLOCKS: [Clock; 4] = [Clock("A"), Clock("B"), Clock("C"), Clock("D")];

    #[test]
    fn sections_restart_on_the_set_loop() {
        let c = Config { secs: 2.0, ..Config::default() };
        let mut zoo = Zoo::new(&CLOCKS, &c);
        for clock in [1.5, 1.0] {
            for _ in 0..180 {
                zoo.update(&c, DT);
            }
            assert!(zoo.sections.iter().all(|s| (s.clock - clock).abs() < 0.02 && s.stage == s.clock));
        }
    }

    fn page() -> (Zoo<Clock>, Tuner<Config>, Frame) {
        let mut t = Tuner::<Config>::unsaved();
        let mut zoo = Zoo::new(&CLOCKS, &t.current);
        let f = Frame { time: 0.0, dt: 1.0 / 60.0, size: Vec2::new(390.0, 800.0), scale: 1.0, alpha: 0.0 };
        zoo.frame(&f, &mut t, &mut Shapes::default());
        (zoo, t, f)
    }

    fn drag(zoo: &mut Zoo<Clock>, t: &mut Tuner<Config>, from: Vec2, to: Vec2) {
        for (phase, pos) in [(Phase::Down, from), (Phase::Move, to), (Phase::Up, to)] {
            zoo.input(Input::Pointer(Pointer { id: 1, phase, pos }), 16.0, t);
        }
    }

    /// The middle of what switches exactly `ids`, one way or as a toggle.
    fn spot(zoo: &Zoo<Clock>, ids: &[&str], to: Option<bool>) -> Vec2 {
        let hit = zoo.hits.iter().find(|h| h.ids == ids && h.to == to).expect("on screen");
        (hit.min + hit.max) * 0.5
    }

    #[test]
    fn only_sections_on_screen_play_and_drags_scroll() {
        let (mut zoo, mut t, f) = page();
        assert!(zoo.sections[0].shown && !zoo.sections.last().unwrap().shown);
        zoo.update(&t.current, DT);
        assert!(zoo.sections[0].clock > 0.0 && zoo.sections.last().unwrap().clock == 0.0);
        let toggle = spot(&zoo, &["glow"], None);
        drag(&mut zoo, &mut t, toggle, toggle - Vec2::new(0.0, 300.0));
        assert_eq!(zoo.scroll, 300.0);
        assert!(t.is_on("glow"), "a drag that starts on a toggle leaves it");
        zoo.input(Input::Scroll(Vec2::new(0.0, -1e9)), 16.0, &mut t);
        zoo.frame(&f, &mut t, &mut Shapes::default());
        assert!(zoo.scroll == zoo.limit && zoo.sections.last().unwrap().shown, "it stops at the last section");
    }

    #[test]
    fn taps_isolate_one_effect_and_combine_more() {
        let (mut zoo, mut t, _) = page();
        let on = |t: &mut Tuner<Config>| FLAIR.iter().copied().filter(|id| t.is_on(id)).collect::<Vec<_>>();
        let mut tap = |t: &mut Tuner<Config>, ids: &[&str], to| {
            let at = spot(&zoo, ids, to);
            zoo.sections[0].clock = 3.0;
            drag(&mut zoo, t, at, at);
            assert_eq!(zoo.sections[0].clock, 0.0, "it plays again from the top");
        };
        tap(&mut t, FLAIR, Some(false));
        assert_eq!(on(&mut t), [""; 0]);
        tap(&mut t, &["rays"], None);
        assert_eq!(on(&mut t), ["rays"]);
        assert_eq!(t.current.rays, Clock::spare().rays);
        tap(&mut t, &["shake"], None);
        assert_eq!(on(&mut t), ["rays", "shake"]);
        tap(&mut t, FLAIR, Some(true));
        assert_eq!(on(&mut t), FLAIR);
        assert_eq!(t.current.glow, Config::default().glow, "back to what it was");
    }
}
