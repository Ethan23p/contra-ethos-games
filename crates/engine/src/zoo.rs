//! The implementation zoo's page, shared by the games: a section per animation,
//! each a small playfield set up so its moment happens and started over every
//! few seconds, with the config panel's own card for each effect it's made of,
//! and a switch on the card. A game says what its sections are ([`Exhibit`]) and
//! draws their fields with the code it plays with. A field stays on screen while
//! its cards scroll by under it, so what they change can be seen. The cards are
//! drawn by the overlay (`page.rs`), so they show only while it does.

use glam::Vec2;

use crate::input::{Input, Phase};
use crate::page::Slot;
use crate::palette::{color as rgb, rgba, role};
use crate::runner::Frame;
use crate::screen::{EM, Screen};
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
/// Between a field and its cards, in ems, and the least room under a field for
/// it to stay on screen while they scroll.
const UNDER: f32 = 0.5;
const ROOM: f32 = 10.0;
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
/// way, and where it is, px.
struct Hit {
    section: usize,
    ids: &'static [&'static str],
    to: bool,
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
    /// The section across the middle of the screen and how far down the page it
    /// starts, so it stays put when one above it changes height.
    middle: Option<(usize, f32)>,
    /// Behind a menu, where no cards show.
    behind: bool,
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
            middle: None,
            behind: false,
        }
    }

    /// Drags and the wheel scroll the page. The cards see to their own taps.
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
                    self.glide = 0.0;
                    let at = p.pos / em * EM;
                    if !tuner.on_slider(at.x, at.y) {
                        self.press = Some(Press { id: p.id, y: p.pos.y, from: p.pos, tap });
                    }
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
        tuner.switch(hit.ids, hit.to, &E::spare());
        // From the top, so the change shows as soon as it can.
        self.sections[hit.section].restart(&tuner.current);
    }

    /// Paused behind a menu: nothing left to draw between, and the press that
    /// opened it isn't the page's.
    pub fn still(&mut self) {
        self.press = None;
        self.behind = true;
        for section in &mut self.sections {
            E::still(&mut section.stage);
        }
    }

    pub fn update(&mut self, c: &E::Config, dt: f32) {
        self.behind = false;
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
        let (shift, changed) = tuner.cards_moved();
        (self.scroll, self.last) = (self.scroll - shift, self.last - shift);
        if let Some(section) = changed.and_then(|i| self.sections.get_mut(i)) {
            // From the top, so the change shows as soon as it can.
            section.restart(&tuner.current);
        }

        let screen = f.screen();
        let em = screen.em;
        let (margin, gap) = (MARGIN * em, GAP * em);
        let wide = screen.size.x - 2.0 * margin;
        let columns = ((wide + gap) / (E::pace(&tuner.current).width * em + gap)).floor().max(1.0);
        let width = (wide + gap) / columns - gap;
        let columns = columns as usize;

        // How tall each section is, and how far down the page its row starts.
        let points = EM / em;
        let cards =
            |i: usize, section: &Section<E>| tuner.cards_height(i, section.exhibit.toggles().len(), width * points);
        let cards: Vec<(f32, bool)> = self.sections.iter().enumerate().map(|(i, s)| cards(i, s)).collect();
        let head = |section: &Section<E>| (HEADING + UNDER) * em + width * section.exhibit.height();
        let tall = |i: usize, section: &Section<E>| head(section) + cards[i].0 / points;
        let mut rows = Vec::new();
        let mut y = 0.0;
        for (row, sections) in self.sections.chunks(columns).enumerate() {
            let tall = sections.iter().enumerate().map(|(i, s)| tall(row * columns + i, s)).fold(0.0, f32::max);
            rows.push((y, tall));
            y += tall + gap;
        }
        if let Some((section, was)) = self.middle.filter(|_| self.scroll > 0.0) {
            let by = rows.get(section / columns).map_or(0.0, |row| row.0 - was);
            (self.scroll, self.last) = (self.scroll + by, self.last + by);
        }
        // Room at the end for the last cards to clear the panel's button.
        self.limit = (y + (HEADER + 3.0) * em - screen.size.y).max(0.0);
        self.glide(f.dt);
        let middle = self.scroll + screen.size.y * 0.5 - HEADER * em;
        self.middle = rows.iter().rposition(|row| row.0 <= middle).map(|row| (row * columns, rows[row].0));

        s.view = View::PIXELS;
        self.hits.clear();
        let top = HEADER * em - self.scroll;
        let mut slots = Vec::new();
        for (i, section) in self.sections.iter_mut().enumerate() {
            let (y, row) = rows[i / columns];
            let min = Vec2::new(margin + (i % columns) as f32 * (width + gap), top + y);
            section.shown = min.y + row > HEADER * em && min.y < screen.size.y;
            // The field stays under the header until its last card is through.
            let head = head(section);
            let sticks = screen.size.y - HEADER * em - head > ROOM * em;
            let down = if sticks { (HEADER * em - min.y).clamp(0.0, cards[i].0 / points) } else { 0.0 };
            if section.shown {
                section.draw(s, tuner, min + Vec2::new(0.0, down), width, em, f.alpha, i, &mut self.hits);
            }
            // Off screen, only to learn how tall they are.
            if section.shown || !cards[i].1 {
                slots.push(Slot {
                    section: i,
                    ids: section.exhibit.toggles(),
                    left: min.x * points,
                    top: (min.y + head) * points,
                    width: width * points,
                    clip: (min.y + down + head - UNDER * em).max(HEADER * em) * points,
                });
            }
        }
        if !self.behind {
            tuner.place_cards(slots, E::spare(), self.glide.abs() >= 4.0 * em);
        }

        // The page slides under the header, where the menu's button is.
        s.rect(
            Vec2::new(screen.size.x * 0.5, HEADER * em * 0.5),
            Vec2::new(screen.size.x, HEADER * em),
            rgba(BG, 0.94),
        );
    }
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

    /// The section with its top left at `min`: its name and the field, `width`
    /// wide. What can be tapped goes into `hits`.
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
        // One switch doesn't need a pair of buttons to do the same.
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
            hits.push(Hit { section, ids, to: on, min: mid - size * 0.5, max: mid + size * 0.5 });
        }

        let field = min + Vec2::new(0.0, HEADING * em);
        self.draw_field(s, &tuner.current, field, width, em, alpha);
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
    use egui::{Context, Event};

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

    /// A frame: the page, then its cards over it, given egui's `events`.
    fn show(zoo: &mut Zoo<Clock>, t: &mut Tuner<Config>, f: &Frame, ctx: &Context, events: Vec<Event>) -> Vec<Text> {
        fn read(shape: &egui::Shape, clip: egui::Rect, out: &mut Vec<Text>) {
            match shape {
                egui::Shape::Text(t) if t.visual_bounding_rect().intersects(clip) => {
                    out.push((t.galley.text().into(), t.visual_bounding_rect()));
                }
                egui::Shape::Vec(v) => v.iter().for_each(|s| read(s, clip, out)),
                _ => {}
            }
        }
        zoo.frame(f, t, &mut Shapes::default());
        let screen = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(f.size.x, f.size.y));
        let raw = egui::RawInput { screen_rect: Some(screen), events, ..Default::default() };
        let mut out = ctx.run_ui(raw, |ui| t.page_cards(ui.ctx()));
        out.textures_delta.clear();
        let mut texts = Vec::new();
        out.shapes.iter().for_each(|s| read(&s.shape, s.clip_rect, &mut texts));
        texts
    }

    /// Something written on a card, and where.
    type Text = (String, egui::Rect);

    /// The first card on screen with this label.
    fn label(texts: &[Text], label: &str) -> Vec2 {
        let (_, at) = texts.iter().find(|(text, _)| text == label).expect("a card on screen");
        Vec2::new(at.left(), at.center().y)
    }

    /// A finger on the page as both see it: down at `from`, over to `to`, up.
    fn touch(page: &mut (Zoo<Clock>, Tuner<Config>, Frame, Context), from: Vec2, to: Vec2) {
        let (zoo, t, f, ctx) = page;
        let pos = |p: Vec2| egui::pos2(p.x, p.y);
        let button = |p, pressed| Event::PointerButton {
            pos: pos(p),
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        let steps = [
            (Phase::Down, from, vec![Event::PointerMoved(pos(from)), button(from, true)]),
            (Phase::Move, to, vec![Event::PointerMoved(pos(to))]),
            (Phase::Up, to, vec![button(to, false), Event::PointerGone]),
        ];
        for (phase, pos, events) in steps {
            zoo.input(Input::Pointer(Pointer { id: 1, phase, pos }), 16.0, t);
            show(zoo, t, f, ctx, events);
        }
        zoo.glide = 0.0;
        show(zoo, t, f, ctx, vec![]);
    }

    fn page() -> (Zoo<Clock>, Tuner<Config>, Frame, Context) {
        let ctx = Context::default();
        crate::panel::Panel::style(&ctx);
        let mut t = Tuner::<Config>::unsaved();
        let mut zoo = Zoo::new(&CLOCKS, &t.current);
        let f = Frame { time: 0.0, dt: 1.0 / 60.0, size: Vec2::new(390.0, 800.0), scale: 1.0, alpha: 0.0 };
        for _ in 0..3 {
            show(&mut zoo, &mut t, &f, &ctx, vec![]);
        }
        (zoo, t, f, ctx)
    }

    #[test]
    fn only_sections_on_screen_play_and_drags_scroll() {
        let mut page = page();
        assert!(page.0.sections[0].shown && !page.0.sections.last().unwrap().shown);
        page.0.update(&page.1.current, DT);
        assert!(page.0.sections[0].clock > 0.0 && page.0.sections.last().unwrap().clock == 0.0);
        let texts = show(&mut page.0, &mut page.1, &page.2, &page.3, vec![]);
        let card = label(&texts, "Glow");
        touch(&mut page, card, card - Vec2::new(0.0, 300.0));
        // It glides on for a frame after the flick.
        assert!(page.0.scroll >= 300.0, "{}", page.0.scroll);
        assert!(page.1.current == Config::default(), "a drag that starts on a card leaves it");
        let (mut zoo, mut t, f, ctx) = page;
        zoo.input(Input::Scroll(Vec2::new(0.0, -1e9)), 16.0, &mut t);
        show(&mut zoo, &mut t, &f, &ctx, vec![]);
        assert!(zoo.scroll == zoo.limit && zoo.sections.last().unwrap().shown, "it stops at the last section");
    }

    #[test]
    fn a_field_stays_while_its_cards_scroll_under_it() {
        let (mut zoo, mut t, f, ctx) = page();
        let first = |zoo: &Zoo<Clock>| zoo.hits.iter().find(|h| h.section == 0).map(|h| h.min.y);
        let start = first(&zoo).unwrap();
        let before = label(&show(&mut zoo, &mut t, &f, &ctx, vec![]), "Rays");
        zoo.input(Input::Scroll(Vec2::new(0.0, -60.0)), 16.0, &mut t);
        let after = label(&show(&mut zoo, &mut t, &f, &ctx, vec![]), "Rays");
        assert_eq!(first(&zoo), Some(start));
        assert!((before.y - after.y - 60.0).abs() < 1.0, "{before} to {after}");
        zoo.input(Input::Scroll(Vec2::new(0.0, -600.0)), 16.0, &mut t);
        show(&mut zoo, &mut t, &f, &ctx, vec![]);
        assert!(first(&zoo).is_none_or(|y| y < start), "it goes with its last card");
    }

    #[test]
    fn cards_switch_and_set_effects_and_play_them_from_the_top() {
        let mut page = page();
        let on = |t: &mut Tuner<Config>| FLAIR.iter().copied().filter(|id| t.is_on(id)).collect::<Vec<_>>();
        let find = |page: &mut (Zoo<Clock>, Tuner<Config>, Frame, Context), text| {
            label(&show(&mut page.0, &mut page.1, &page.2, &page.3, vec![]), text)
        };
        // Disable all, then one effect by its card's switch, left of its label.
        page.0.sections[0].clock = 3.0;
        let hit = page.0.hits.iter().find(|h| !h.to).unwrap();
        let all_off = (hit.min + hit.max) * 0.5;
        touch(&mut page, all_off, all_off);
        assert_eq!(on(&mut page.1), [""; 0]);
        assert_eq!(page.0.sections[0].clock, 0.0);
        page.0.sections[0].clock = 3.0;
        let switch = find(&mut page, "Rays") - Vec2::new(20.0, 0.0);
        touch(&mut page, switch, switch);
        assert_eq!(on(&mut page.1), ["rays"]);
        assert_eq!(page.1.current.rays, Clock::spare().rays);
        assert_eq!(page.0.sections[0].clock, 0.0, "it plays again from the top");

        // A slider answers once its card is selected, and then the page stays.
        let at = find(&mut page, "Rays");
        let knob = Vec2::new(195.0, at.y + 36.0);
        touch(&mut page, knob, knob + Vec2::new(60.0, 0.0));
        assert_eq!(page.1.current.rays, Clock::spare().rays, "not selected yet");
        touch(&mut page, at, at);
        let scroll = page.0.scroll;
        page.0.sections[0].clock = 3.0;
        touch(&mut page, knob, knob + Vec2::new(-60.0, 40.0));
        assert!(page.1.current.rays < 0.5 && page.1.current.rays > 0.0, "{}", page.1.current.rays);
        assert_eq!((page.0.scroll, page.0.sections[0].clock), (scroll, 0.0));
    }
}
