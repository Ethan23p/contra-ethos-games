//! One playfield and everything that plays out on it: the game, its effects
//! and how they're drawn. The app runs one to play on; the zoo runs one per
//! card, so what a card shows is the game itself.

use std::collections::{HashMap, VecDeque};

use blob::{BigUint, Event, Game, Rng, Value};
use engine::glam::Vec2;
use engine::number::{abbreviate, abbreviate_past};
use engine::{Screen, Shapes, View};

use crate::config::Config;
use crate::look::{self, BG, Birth, Drawn, Drops, GOLD, LINE, RED, TEXT, rgb, rgba};

/// The score is written out in full up to this many digits.
pub const SCORE_DIGITS: usize = 9;

pub struct Stage {
    pub game: Game,
    /// Launcher angle, radians from +x.
    pub aim: f32,
    /// Positions before the last step, for drawing between steps.
    prev: HashMap<u32, Vec2>,
    prev_centre: Vec2,
    /// Effects in play, with when they started.
    pub flashes: Vec<(Flash, f32)>,
    /// The stage's own clock, which stands still in a freeze.
    pub time: f32,
    /// When the game ended, so a tap can't restart it by accident.
    pub ended: Option<f32>,
    /// Blobs still making their entrance, with when they were born.
    pub born: HashMap<u32, (Birth, f32)>,
    drops: Drops,
    /// The last freeze frame, over or not.
    pub freeze: Freeze,
    /// Angles launched at during a freeze, and when the next may leave.
    pub held: VecDeque<f32>,
    next_held: f32,
    /// When the launcher last let go, for the next blob to roll in.
    launched: f32,
    /// Randomness for effects only, apart from the game's.
    fx: Rng,
}

pub enum Flash {
    /// A merge finished: a splash, and the points it scored.
    Pop {
        at: Vec2,
        /// Which way is out, from the field's centre.
        out: Vec2,
        points: BigUint,
        combo: u32,
    },
    /// A blob below the pool shrinks away.
    Exclude {
        at: Vec2,
        group: u8,
        value: Value,
    },
    Nova {
        at: Vec2,
        group: u8,
        value: Value,
        bonus: u64,
    },
    /// A value left the pool: named above the field.
    Left {
        value: Value,
    },
    /// A merge's splash ring, apart from the points so it can be brief.
    Ring {
        at: Vec2,
        color: [f32; 4],
        size: f32,
    },
}

impl Flash {
    fn life(&self) -> f32 {
        match self {
            Flash::Pop { .. } => 0.8,
            Flash::Exclude { .. } => 0.5,
            Flash::Nova { .. } | Flash::Left { .. } => 1.6,
            Flash::Ring { .. } => 0.45,
        }
    }
}

/// A freeze frame: the game and its clock stand still while this runs down.
/// The clock stops the moment the freeze's events happened, so their effects
/// wait at their first instant and play out when the game moves again.
#[derive(Clone, Copy)]
pub struct Freeze {
    /// The stage's clock when it froze.
    pub at: f32,
    pub length: f32,
    pub elapsed: f32,
}

impl Freeze {
    pub fn on(&self) -> bool {
        self.elapsed < self.length
    }
}

/// Which way points go from a merge `from` the field's centre: away from it,
/// and up from a merge right on it.
fn outward(from: Vec2, radius: f32) -> Vec2 {
    (from - Vec2::new(0.0, 0.25 * radius)).normalize_or(Vec2::NEG_Y)
}

/// How far a text's middle is from its edge in the direction `dir`, about:
/// added to a distance, the text clears it whichever way it lies.
fn reach(half: Vec2, dir: Vec2) -> f32 {
    (half * dir.abs()).element_sum()
}

/// Launches made during a freeze leave this far apart once it ends, s.
const HELD_APART: f32 = 0.06;

impl Stage {
    /// A fresh game, its opening blobs growing in outward from the centre.
    pub fn new(c: &Config, seed: u64) -> Self {
        Self::with(Game::new(&c.physics(), c.rules(), seed), seed)
    }

    /// A game already set up; what's on its field grows in.
    pub fn with(game: Game, seed: u64) -> Self {
        let centre = game.field.centre;
        let spawn = |b: &blob::Blob| (b.id, (Birth::Spawn { delay: b.pos.distance(centre) / 700.0 }, 0.0));
        Self {
            aim: std::f32::consts::FRAC_PI_2,
            prev: HashMap::new(),
            prev_centre: centre,
            flashes: Vec::new(),
            time: 0.0,
            ended: None,
            born: game.field.blobs.iter().map(spawn).collect(),
            drops: Drops(Vec::new()),
            freeze: Freeze { at: 0.0, length: 0.0, elapsed: 0.0 },
            held: VecDeque::new(),
            next_held: 0.0,
            launched: f32::NEG_INFINITY,
            fx: Rng::new(seed ^ 0x5eed),
            game,
        }
    }

    /// Nothing moved since the last step, so there's nothing to draw between.
    pub fn still(&mut self) {
        self.prev.clear();
        self.prev_centre = self.game.field.centre;
    }

    /// The field's centre, `alpha` of the way through the last step.
    pub fn centre(&self, alpha: f32) -> Vec2 {
        self.prev_centre.lerp(self.game.field.centre, alpha)
    }

    /// The peak, once it glimmers: when it's out of the launcher's reach, so it
    /// means something. At the start the peak is still in the pool.
    pub fn shown_peak(&self) -> Option<Value> {
        let peak = self.game.peak();
        self.game.pool().last().is_some_and(|&top| peak > top).then_some(peak)
    }

    /// Launches where the launcher points. During a freeze the launch is held,
    /// so tapping through one loses nothing.
    pub fn launch(&mut self, c: &Config) {
        if self.freeze.on() || !self.held.is_empty() {
            self.held.push_back(self.aim);
        } else {
            self.game.launch(&c.physics(), self.aim);
            self.launched = self.time;
        }
    }

    /// Time since `t`, counting the freeze that began then.
    fn since(&self, t: f32) -> f32 {
        self.time - t + if t == self.freeze.at { self.freeze.elapsed } else { 0.0 }
    }

    pub fn update(&mut self, c: &Config, dt: f32) {
        if self.freeze.on() {
            self.freeze.elapsed += dt;
            self.still();
            return;
        }
        self.time += dt;
        let physics = c.physics();
        if self.time >= self.next_held
            && let Some(aim) = self.held.pop_front()
        {
            self.game.launch(&physics, aim);
            self.launched = self.time;
            self.next_held = self.time + HELD_APART;
        }
        self.game.rules = c.rules();
        self.prev = self.game.field.blobs.iter().map(|b| (b.id, b.pos)).collect();
        self.prev_centre = self.game.field.centre;
        self.game.step(&physics, dt);
        let r = c.radius * c.drawn;
        let mut freeze = 0.0f32;
        for e in self.game.take_events() {
            let flash = match e {
                Event::Merged { blob, count, at, .. } => {
                    self.born.insert(blob, (Birth::Pop, self.time));
                    let Some(b) = self.game.field.blob(blob) else { continue };
                    let color = look::blob_color(b.group, b.value);
                    Flash::Ring { at, color, size: r * (1.0 + 0.25 * count as f32) }
                }
                Event::Scored { points, combo, at, .. } => {
                    Flash::Pop { at, out: outward(at - self.game.field.centre, c.radius), points, combo }
                }
                Event::Excluded { group, value, at, .. } => {
                    let drops = c.exclude_drops.max(0) as usize;
                    let color = look::grey(look::blob_color(group, value), 0.6);
                    self.drops.burst(
                        &mut self.fx,
                        at,
                        r * 0.7,
                        drops,
                        (25.0, 70.0),
                        (0.12, 0.2),
                        color,
                        self.time,
                        0.6,
                    );
                    let (shards, color) = (c.exclude_shards.max(0) as usize, look::blob_color(group, value));
                    let speed = (120.0, 380.0);
                    self.drops.burst(&mut self.fx, at, r * 0.9, shards, speed, (0.1, 0.24), color, self.time, 0.7);
                    freeze = freeze.max(c.exclude_freeze);
                    let named = |f: &(Flash, f32)| matches!(f.0, Flash::Left { value: v } if v == value);
                    if c.exclude_label && !self.flashes.iter().any(named) {
                        self.flashes.push((Flash::Left { value }, self.time));
                    }
                    Flash::Exclude { at, group, value }
                }
                Event::Nova { group, value, at, bonus } => {
                    self.drops.burst(
                        &mut self.fx,
                        at,
                        r,
                        c.nova_drops.max(0) as usize,
                        (260.0, 560.0),
                        (0.12, 0.26),
                        look::blob_color(group, value),
                        self.time,
                        0.8,
                    );
                    self.drops.glints(&mut self.fx, at, r, c.nova_sparks.max(0) as usize, self.time);
                    freeze = freeze.max(c.nova_freeze);
                    // The new seed grows in, outward from the last blob.
                    for b in self.game.field.blobs.iter().filter(|b| !self.prev.contains_key(&b.id)) {
                        let delay = 0.15 + b.pos.distance(at) / 900.0;
                        self.born.insert(b.id, (Birth::Spawn { delay }, self.time));
                    }
                    Flash::Nova { at, group, value, bonus }
                }
                Event::Ended { .. } => {
                    self.ended = Some(self.time);
                    continue;
                }
                _ => continue,
            };
            self.flashes.push((flash, self.time));
        }
        if freeze > 0.0 && self.ended.is_none() {
            self.freeze = Freeze { at: self.time, length: freeze, elapsed: 0.0 };
        }
        let now = self.time;
        self.flashes.retain(|(f, t)| now - t < f.life());
        self.drops.step(dt, now);
        self.born.retain(|_, (b, t)| !b.done(now - *t));
    }

    /// What a nova or an exclusion puts over the field: everything else dims,
    /// and the blobs it's about stand out. Draws nothing with the flair off.
    fn flair(&self, s: &mut Shapes, c: &Config, screen: Screen, pixels: View, drawn: f32) {
        let frozen = self.freeze.on();
        // The dim comes in fast, and lifts as the game moves again.
        let dim = self.flashes.iter().map(|(f, t)| {
            let most = match f {
                Flash::Nova { .. } => c.nova_dim,
                Flash::Exclude { .. } => c.exclude_dim,
                _ => 0.0,
            };
            most * (self.since(*t) / 0.06).min(1.0) * (1.0 - (self.time - t) / 0.4).max(0.0)
        });
        let dim = dim.fold(0.0, f32::max);
        if dim > 0.0 {
            let view = std::mem::replace(&mut s.view, pixels);
            s.rect(screen.size * 0.5, screen.size, rgba(BG, dim));
            s.view = view;
        }
        for (flash, t) in &self.flashes {
            let (since, gone) = (self.since(*t), self.time - t);
            let held = frozen && *t == self.freeze.at;
            // How far through its own freeze it is; 1 once the game moves.
            let k = if held { self.freeze.elapsed / self.freeze.length } else { 1.0 };
            match *flash {
                Flash::Nova { at, group, value, .. } => {
                    let fade = (1.0 - gone / 0.5).max(0.0);
                    let reach = drawn * (1.5 + 4.5 * k * k + 9.0 * gone);
                    look::rays(s, at, reach, 0.9 * since, c.nova_rays * fade * k);
                    if held {
                        // The last blob gathers light until it bursts.
                        look::charging(s, c, at, drawn, group, value, k);
                    }
                }
                Flash::Exclude { at, group, value } => {
                    if held || (dim > 0.0 && gone < flash.life()) {
                        look::leaving(s, c, at, drawn, group, value, gone / flash.life());
                    }
                    if held {
                        look::number(s, c, at, drawn, look::blob_color(group, value), value, false, 1.0);
                    }
                    let fade = (1.0 - gone / 0.25).max(0.0);
                    let blink = c.exclude_flash * (1.0 - since / 0.18).max(0.0);
                    if blink > 0.0 {
                        s.circle(at, drawn, rgba(TEXT, blink)).soft(drawn * 0.1);
                    }
                    look::strike(s, at, drawn, (since - 0.05) / 0.1, c.exclude_strike * fade);
                }
                _ => {}
            }
        }
    }

    /// The field, its effects and its warnings. `view` places the field;
    /// `pixels` and `screen` are the area it's the whole screen of, and `top`
    /// how much of that a readout takes, px: texts stay below it.
    #[allow(clippy::too_many_arguments)]
    pub fn draw(&self, s: &mut Shapes, c: &Config, view: View, screen: Screen, pixels: View, top: f32, a: f32) {
        s.view = view;
        let frozen = self.freeze.on();
        // Only what's drawn shakes; aiming still reads the steady view.
        for (flash, t) in &self.flashes {
            let amount = match flash {
                Flash::Nova { .. } => c.nova_shake,
                // One shake, however many blobs leave.
                Flash::Exclude { .. } => c.exclude_shake,
                _ => 0.0,
            };
            let by = look::shake(screen.em(amount), self.time - t);
            if by.length() > (s.view.offset - view.offset).length() {
                s.view.offset = view.offset + by;
            }
        }
        let r = c.radius;
        let centre = self.centre(a);

        // Ring, rim and the aim line.
        s.circle(centre, c.ring, rgba(BG, 0.0)).outline(1.5, rgb(LINE));
        // The rim warms and thickens as a blob outside it runs down the grace.
        let danger = self.game.danger();
        let pulse = 0.5 + 0.5 * (self.time * (4.0 + 8.0 * danger)).sin();
        let warn = if danger > 0.0 { 0.35 + 0.65 * danger * (0.6 + 0.4 * pulse) } else { 0.25 };
        s.circle(centre, c.rim, rgba(BG, 0.0)).outline(1.0 + 3.0 * danger, rgba(RED, warn));
        let dir = Vec2::from_angle(self.aim);
        let launcher = centre + dir * c.ring;
        for i in 1..9 {
            let k = i as f32 / 9.0;
            s.circle(launcher - dir * (c.ring - c.rim * 0.2) * k, 2.0, rgba(TEXT, 0.18 * (1.0 - k)));
        }

        let at = |id: u32, pos: Vec2| self.prev.get(&id).map_or(pos, |p| p.lerp(pos, a));
        let now = self.time;
        let drawn = r * c.drawn;
        let peak = self.shown_peak();

        // Under the blobs: splash rings and the nova's shockwave.
        for (flash, t) in &self.flashes {
            let k = (now - t) / flash.life();
            let ease = 1.0 - (1.0 - k).powi(3);
            if frozen && *t == self.freeze.at {
                continue;
            }
            match *flash {
                Flash::Ring { at, color, size } => {
                    let fade = 1.0 - k;
                    let mut glow = color;
                    glow[3] = c.merge_ring * fade * fade;
                    s.circle(at, size * (1.0 + 0.9 * ease), rgba(BG, 0.0))
                        .outline(drawn * 0.22 * fade + 0.5, glow)
                        .soft(drawn * 0.18);
                }
                Flash::Nova { at, .. } => {
                    let fade = 1.0 - k;
                    let gold = look::gold();
                    s.circle(at, drawn * (1.0 + 11.0 * ease), rgba(BG, 0.0))
                        .outline(drawn * 0.3 * fade + 0.5, [gold[0], gold[1], gold[2], c.nova_wave * fade])
                        .soft(drawn * 0.25);
                    let k2 = ((now - t - 0.12) / 1.2).clamp(0.0, 1.0);
                    let ease2 = 1.0 - (1.0 - k2).powi(3);
                    s.circle(at, drawn * (1.0 + 7.0 * ease2), rgba(BG, 0.0))
                        .outline(1.5, rgba(TEXT, c.nova_wave * 0.7 * (1.0 - k2)));
                    // A flash where the last blob was.
                    let f = ((now - t) / 0.3).min(1.0);
                    let shine = look::shine();
                    s.circle(at, drawn * (1.0 + 1.6 * f), [shine[0], shine[1], shine[2], c.nova_flash * (1.0 - f)])
                        .soft(drawn);
                }
                Flash::Exclude { at, group, value } => look::leaving(s, c, at, drawn, group, value, k),
                Flash::Pop { .. } | Flash::Left { .. } => {}
            }
        }

        let field = &self.game.field;
        let blobs: Vec<Drawn> = field
            .blobs
            .iter()
            .filter_map(|b| {
                let scale = self.born.get(&b.id).map_or(1.0, |&(birth, t)| birth.scale(now - t, c.wobble));
                (scale > 0.01).then(|| Drawn {
                    id: b.id,
                    group: b.group,
                    value: b.value,
                    pos: at(b.id, b.pos),
                    r: drawn * scale,
                    merging: b.merging,
                })
            })
            .collect();
        let bonds: &[(u32, u32)] = if c.show_bonds { &field.bonds } else { &[] };
        look::draw_field(s, c, &blobs, bonds, peak, now);
        self.drops.draw(s, now, frozen);
        self.flair(s, c, screen, pixels, drawn);

        // The overflow warning: which blobs, how long, and how close overall.
        let mut urgent = None::<(f32, f32)>;
        if self.ended.is_none() {
            for &(id, t) in &self.game.outside {
                let Some(k) = look::warning(c, t) else { continue };
                if let Some(b) = blobs.iter().find(|b| b.id == id) {
                    look::warning_ring(s, c, b.pos, b.r, t);
                }
                if urgent.is_none_or(|(most, _)| k > most) {
                    urgent = Some((k, c.grace - t));
                }
            }
        }
        if let Some((_, left)) = urgent {
            look::countdown(s, c, centre, left);
        }

        if self.ended.is_none() {
            // The next blob waits beside the launcher on the ring, and rolls into
            // it, growing, once the one before has left; another grows in behind.
            let rolled = ((now - self.launched) / c.next_roll.max(1e-3)).clamp(0.0, 1.0);
            let ease = 1.0 - (1.0 - rolled).powi(3);
            let spot = |along: f32| centre + Vec2::from_angle(self.aim - along * c.next_along * r / c.ring) * c.ring;
            if let Some(&(g, v)) = self.game.queue.get(1).filter(|_| c.next_size * ease > 0.01) {
                look::draw_one(s, c, spot(1.0), drawn * c.next_size * ease, g, v, Some(v) == peak, now);
            }
            let (g, v) = self.game.queue[0];
            let size = c.next_size + (1.0 - c.next_size) * ease;
            look::draw_one(s, c, spot(1.0 - ease), drawn * size, g, v, Some(v) == peak, now);
        }

        // Texts stay whole on the screen, wherever they're sent.
        let (min, max) = (pixels.offset + Vec2::new(0.0, top), pixels.offset + screen.size);
        let (min, max) = (view.to_world(min), view.to_world(max));
        let keep_in = |at: Vec2, half: Vec2| at.min(max - half).max(min + half);
        let up = |share: f32| Vec2::new(0.0, screen.size.y * share / view.scale);

        // Points drift out from where they were scored, clear of the blobs.
        for (flash, t) in &self.flashes {
            let k = (now - t) / flash.life();
            // A nova names itself where its merge would; frozen, they'd sit on
            // top of each other.
            let nova = |f: &(Flash, f32)| matches!(f.0, Flash::Nova { .. }) && f.1 == *t;
            if frozen && matches!(flash, Flash::Pop { .. }) && self.flashes.iter().any(nova) {
                continue;
            }
            let ease = 1.0 - (1.0 - k).powi(3);
            let half = |s: &Shapes, size: f32, text: &str| Vec2::new(s.text_width(size, text), size) * 0.5;
            let (at, text, size, most) = match *flash {
                Flash::Pop { at, out, ref points, combo } => {
                    let times = if combo > 1 { format!(" ×{combo}") } else { String::new() };
                    let (text, size) = (format!("+{}{times}", abbreviate(points)), r * 0.8);
                    let far = r * (c.points_out + c.points_drift * ease) + reach(half(s, size, &text), out);
                    (at + out * far, text, size, c.merge_points)
                }
                Flash::Nova { at, bonus, .. } => {
                    let over = up(c.nova_name_up) + Vec2::new(0.0, r * (1.2 + 1.5 * ease));
                    (at - over, format!("NOVA +{}", abbreviate(bonus)), r * 1.3, c.nova_name)
                }
                _ => continue,
            };
            let at = keep_in(at, half(s, size, &text));
            s.text(at, size, &text, rgba(TEXT, most * (1.0 - k * k)));
        }

        // Which values left the pool, along the top of the rim.
        let left_now = self.flashes.iter().filter_map(|(f, t)| match f {
            Flash::Left { value } => Some((*value, self.since(*t), (now - t) / f.life())),
            _ => None,
        });
        for (row, (value, t, k)) in left_now.enumerate() {
            let size = r * 1.1;
            let over = Vec2::new(0.0, c.rim + r * 0.6 * (1.0 - (-14.0 * t).exp()));
            let text = format!("{} OUT", abbreviate(value));
            let alpha = 1.0 - k * k;
            let half = Vec2::new(s.text_width(size, &text), size) * 0.5;
            // Several leaving at once sit in rows.
            let down = Vec2::new(0.0, size * 1.4 * row as f32);
            let at = keep_in(centre - over - up(c.exclude_label_up), half) + down;
            s.text(at, size, &text, rgba(TEXT, alpha)).outline(size * 0.08, rgba(BG, alpha));
        }

        s.view = pixels;
        if let Some((k, _)) = urgent.filter(|_| c.warn_edge > 0.0) {
            let alpha = c.warn_edge * (0.3 + 0.7 * k) * (0.7 + 0.3 * pulse);
            look::edge_glow(s, screen.size, screen.em(c.warn_edge_width), alpha);
        }
    }

    /// Over everything once the game has ended: the score, and the best one.
    pub fn draw_ended(&self, s: &mut Shapes, screen: Screen, pixels: View, best: &BigUint) {
        s.view = pixels;
        if let Some(t) = self.ended {
            let k = ((self.time - t) / 0.4).min(1.0);
            s.rounded_rect(screen.size * 0.5, screen.size, 0.0, rgba(BG, 0.7 * k));
            let mid = screen.size * 0.5;
            s.text(mid - Vec2::new(0.0, screen.em(2.2)), screen.em(1.0), "OVERFLOW", rgba(RED, k));
            s.text(mid, screen.em(2.6), &abbreviate_past(&self.game.score, SCORE_DIGITS), rgba(TEXT, k));
            let line = if self.game.score > BigUint::ZERO && self.game.score == *best {
                "NEW BEST".to_string()
            } else {
                format!("BEST {}", abbreviate_past(best, SCORE_DIGITS))
            };
            s.text(mid + Vec2::new(0.0, screen.em(2.1)), screen.em(1.0), &line, rgba(GOLD, k));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn points_go_away_from_the_centre_and_up_from_the_middle() {
        assert!(outward(Vec2::new(0.0, 80.0), 24.0).y > 0.99, "south goes further south");
        assert!(outward(Vec2::new(0.0, -80.0), 24.0).y < -0.99);
        assert!(outward(Vec2::new(-80.0, 6.0), 24.0).x < -0.99);
        assert_eq!(outward(Vec2::ZERO, 24.0), Vec2::NEG_Y);
    }

    #[test]
    fn points_beside_a_blob_clear_it_by_their_own_width() {
        let half = Vec2::new(40.0, 10.0);
        assert_eq!((reach(half, Vec2::NEG_X), reach(half, Vec2::Y)), (40.0, 10.0));
    }
}
