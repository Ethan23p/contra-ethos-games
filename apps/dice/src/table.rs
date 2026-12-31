//! The table: a game on its board, the staged clusters and the hand that moves
//! them, with everything animated on it. The app plays on one; each section of
//! the implementation zoo runs its own (`zoo`).

use std::collections::HashMap;
use std::f32::consts::{FRAC_PI_2, TAU};

use dice::{Cluster, Game, Pos, Step};
use engine::glam::Vec2;
use engine::{Screen, Shapes, View};

use crate::config::Config;
use crate::look::*;
use crate::player::{Fx, Player};

pub enum Hand {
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
pub struct Turn {
    from: f32,
    start: f32,
    secs: f32,
}

impl Turn {
    fn none() -> Self {
        Self { from: 0.0, start: 0.0, secs: 0.0 }
    }
}

pub struct Table {
    pub game: Game,
    pub player: Player,
    pub view: View,
    pub staging: Staging,
    pub hand: Hand,
    /// Each slot's latest turn.
    turns: Vec<Turn>,
    /// When each slot was last restocked, for the entrance pop.
    pub entered: Vec<f32>,
    /// The table's own clock, s.
    pub time: f32,
}

impl Table {
    pub fn new(game: Game) -> Self {
        let n = game.slots().len();
        Self {
            player: Player::new(game.board().clone()),
            game,
            view: View::PIXELS,
            staging: Staging { centers: Vec::new(), half: Vec2::ZERO, pitch: 0.0 },
            hand: Hand::Idle,
            turns: (0..n).map(|_| Turn::none()).collect(),
            entered: vec![0.0; n],
            time: 0.0,
        }
    }

    /// Puts another game on the table.
    pub fn set_game(&mut self, game: Game) {
        self.game = game;
        self.player = Player::new(self.game.board().clone());
        self.hand = Hand::Idle;
        let n = self.game.slots().len();
        self.turns = (0..n).map(|_| Turn::none()).collect();
        self.entered = vec![self.time; n];
    }

    /// Gives each slot its animation state: the opening has fewer of them.
    pub fn fit_slots(&mut self) {
        let n = self.game.slots().len();
        self.turns.resize_with(n, Turn::none);
        self.entered.resize(n, self.time);
    }

    /// Lays the table out on `screen`, leaving `edges` clear, and keeps the view
    /// and the slots for input.
    pub fn lay_out(&mut self, screen: Screen, edges: Edges, c: &Config) -> Hud {
        let slots = self.game.slots();
        // Sized for the largest cluster that can turn up, so sizes hold still.
        let dealt = dice::size_weights(&self.game.rules).iter().rposition(|&w| w > 0.0).map_or(1, |i| i + 1);
        let span = slots.iter().map(Cluster::len).max().unwrap_or(1).max(dealt);
        let hud = Hud::new(screen, edges, slots.len(), span, &self.layout(), c);
        self.view = hud.view;
        self.staging = hud.staging.clone();
        hud
    }

    pub fn layout(&self) -> Layout {
        Layout::new(self.game.rules.width, self.game.rules.height)
    }

    /// Picks up the cluster staged at `p` (in world units), by its nearest die.
    pub fn grab(&mut self, p: Vec2) {
        // Anywhere in a slot picks up its cluster.
        let Some(slot) = self.staging.slot_at(p) else { return };
        if self.game.is_over() {
            return;
        }
        let (cluster, center) = (self.game.slot(slot), self.staging.centers[slot]);
        let nearest = (0..cluster.len())
            .min_by(|&a, &b| {
                let d =
                    |i: usize| (center + (cell(cluster.cells[i].0) - mid(cluster)) * self.staging.pitch - p).length();
                d(a).total_cmp(&d(b))
            })
            .unwrap();
        self.turns[slot].secs = 0.0;
        self.hand = Hand::Dragging { slot, grab: nearest, finger: p, since: self.time };
    }

    /// Moves the finger that holds a cluster, in world units.
    pub fn drag(&mut self, p: Vec2) {
        if let Hand::Dragging { finger, .. } = &mut self.hand {
            *finger = p;
        }
    }

    pub fn rotate(&mut self, slot: usize, c: &Config) {
        let cluster = self.game.slot(slot);
        let heaviest = cluster.cells.iter().map(|d| d.1).max().unwrap_or(1);
        let (from, ms) =
            if cluster.len() == 1 { (-TAU, c.spin_ms) } else { (-FRAC_PI_2, c.rotate_ms * c.slow(heaviest)) };
        self.game.rotate(slot);
        self.turns[slot] = Turn { from, start: self.time, secs: ms / 1000.0 };
    }

    fn turn_angle(&self, slot: usize, c: &Config) -> f32 {
        let t = &self.turns[slot];
        let k = if t.secs > 0.0 { (self.time - t.start) / t.secs } else { 1.0 };
        t.from * (1.0 - c.turn_curve.at(k))
    }

    /// Where the dragged cluster's grabbed die is drawn: above the finger, lifted in.
    fn grabbed_at(&self, grab_finger: Vec2, since: f32, c: &Config) -> Vec2 {
        let k = c.lift_curve.at((self.time - since) / (c.lift_ms / 1000.0).max(1e-3));
        grab_finger - Vec2::new(0.0, c.lift * self.layout().pitch * k)
    }

    /// Board cell a slot's `grab` cell would land on, and whether it's legal.
    fn target(&self, slot: usize, grab: usize, finger: Vec2, since: f32, c: &Config) -> (Pos, bool) {
        let at = self.layout().cell_at(self.grabbed_at(finger, since, c));
        (at, self.game.can_place(slot, grab, at))
    }

    /// Lets go of a held cluster: onto the board if it fits there, and if not,
    /// back to its slot. Returns whether it was placed.
    pub fn drop_held(&mut self, finger: Vec2, c: &Config) -> bool {
        let Hand::Dragging { slot, grab, since, .. } = self.hand else { return false };
        let layout = self.layout();
        let (at, ok) = self.target(slot, grab, finger, since, c);
        let grabbed = self.grabbed_at(finger, since, c);
        let held = self.game.slot(slot).clone();
        if ok {
            let dropped = held
                .cells_at(grab, at)
                .zip(&held.cells)
                .map(|((p, _), (off, _))| {
                    let rel = cell(*off) - cell(held.cells[grab].0);
                    (p, layout.cell_of(grabbed + rel * layout.pitch))
                })
                .collect();
            self.place(slot, grab, at, dropped, c);
        } else {
            let cells: Vec<Pos> =
                held.cells_at(grab, at).map(|(p, _)| p).filter(|&p| self.game.board().contains(p)).collect();
            if !cells.is_empty() {
                self.player.shake(self.time, cells);
            }
            let pos = self.cluster_center_from_grab(slot, grab, grabbed, layout.pitch);
            let dist = (pos - self.staging.centers[slot]).length().max(1e-3);
            self.hand = if c.snap_ms > 0.0 {
                Hand::Returning { slot, pos, vel: Vec2::ZERO, pitch: layout.pitch, dist }
            } else {
                Hand::Idle
            };
        }
        ok
    }

    /// Places a slot's cluster where it's known to fit, and plays the turn.
    /// `dropped` is where each die was let go, in cell coordinates, if it was
    /// dragged there.
    pub fn place(&mut self, slot: usize, grab: usize, at: Pos, dropped: HashMap<Pos, Vec2>, c: &Config) {
        let turn = self.game.place(slot, grab, at).expect("checked legal");
        self.fit_slots();
        for step in &turn.steps {
            if let Step::Spawn { index, .. } | Step::Replace { index, .. } = step {
                self.entered[*index] = self.time;
                self.turns[*index].secs = 0.0;
            }
        }
        self.player.play(self.time, turn.steps, dropped, c);
        self.hand = Hand::Idle;
    }

    fn cluster_center_from_grab(&self, slot: usize, grab: usize, grabbed: Vec2, pitch: f32) -> Vec2 {
        let cluster = self.game.slot(slot);
        grabbed - (cell(cluster.cells[grab].0) - mid(cluster)) * pitch
    }

    pub fn update(&mut self, c: &Config, dt: f32) {
        self.time += dt;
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

    /// The board and everything that happens on it, in the shapes' view.
    pub fn draw_board(&self, s: &mut Shapes, c: &Config) {
        let now = self.time;
        let layout = self.layout();
        let die = layout.die(c);
        layout.draw(s);

        // Drop preview.
        if let Hand::Dragging { slot, grab, finger, since } = self.hand
            && c.preview > 0.0
        {
            let (at, ok) = self.target(slot, grab, finger, since, c);
            let tint = if ok { ACCENT } else { RED };
            for (p, _) in self.game.slot(slot).cells_at(grab, at) {
                if self.game.board().contains(p) {
                    layout
                        .cell_rect(s, p, Vec2::ZERO, rgba(tint, (if ok { 0.28 } else { 0.22 } * c.preview).min(1.0)))
                        .outline(0.5, rgba(tint, c.preview.min(1.0)));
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
        let merged = self.player.merged(now, c);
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
                            let pop = if k < c.pop_peak {
                                0.6 + (peak - 0.6) * ease_out(k / c.pop_peak)
                            } else {
                                peak + (1.0 - peak) * c.pop_curve.at((k - c.pop_peak) / (1.0 - c.pop_peak))
                            };
                            scale *= (1.0 + (pop - 1.0) * c.pop).max(0.0);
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
            draw_die(s, c, center, die * scale, value, 0.0, 1.0);
        }
        for m in self.player.movers(now, c) {
            draw_die(s, c, layout.at(m.cell), die, m.value, 0.0, 1.0);
        }

        // Rings and score floats ride above the dice.
        for e in self.player.effects.iter().filter(|e| now >= e.start) {
            let t = now - e.start;
            match &e.fx {
                Fx::Ring { at, value, amp } => {
                    let k = t / (c.ring_ms / 1000.0).max(1e-3);
                    if k < 1.0 {
                        let travel = c.ring_travel * (0.6 + 0.4 * amp) * c.ring_curve.at(k);
                        let color =
                            with_alpha(die_color(*value), ((0.55 + 0.45 * amp) * c.ring_strength).min(1.0) * (1.0 - k));
                        let size = (die + 2.0 * travel).max(0.0);
                        s.rounded_rect(
                            layout.center(*at),
                            Vec2::splat(size),
                            (die * c.die_corner + travel).max(0.0),
                            rgba(INK, 0.0),
                        )
                        .outline(c.ring_width, color);
                    }
                }
                Fx::Float { at, text } if c.merge_points => {
                    let k = t / 0.8;
                    if k < 1.0 {
                        let p = layout.center(*at) - Vec2::new(0.0, layout.pitch * 0.6 + 8.0 * ease_out(k));
                        s.text(p, 4.0, text, rgba(TEXT, 1.0 - k * k)).outline(0.4, rgba(INK, 0.5 * (1.0 - k)));
                    }
                }
                _ => {}
            }
        }
    }

    /// The staged clusters, and the one in hand over everything.
    pub fn draw_staging(&self, s: &mut Shapes, c: &Config) {
        let now = self.time;
        let layout = self.layout();
        // The staging. The held cluster is drawn last, above the rest.
        let held = match self.hand {
            Hand::Dragging { slot, .. } | Hand::Returning { slot, .. } => Some(slot),
            Hand::Idle => None,
        };
        let pitch = self.staging.pitch;
        if !self.game.is_over() {
            for (i, cluster) in self.game.slots().iter().enumerate().filter(|&(i, _)| Some(i) != held) {
                let k = c.entrance_curve.at((now - self.entered[i]) / (c.entrance_ms / 1000.0).max(1e-3));
                let scale = (c.entrance_scale + (1.0 - c.entrance_scale) * k).max(0.0);
                self.draw_cluster(s, c, cluster, self.staging.centers[i], pitch * scale, self.turn_angle(i, c), 1.0);
            }
        }
        match self.hand {
            Hand::Returning { slot, pos, pitch: from, dist, .. } => {
                let k = ((pos - self.staging.centers[slot]).length() / dist).min(1.0);
                self.draw_cluster(s, c, self.game.slot(slot), pos, pitch + (from - pitch) * k, 0.0, 1.0);
            }
            Hand::Dragging { slot, grab, finger, since } => {
                let center = self.cluster_center_from_grab(slot, grab, self.grabbed_at(finger, since, c), layout.pitch);
                self.draw_cluster(s, c, self.game.slot(slot), center, layout.pitch, 0.0, 1.0);
            }
            Hand::Idle => {}
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn draw_cluster(
        &self,
        s: &mut Shapes,
        c: &Config,
        cluster: &Cluster,
        center: Vec2,
        pitch: f32,
        angle: f32,
        alpha: f32,
    ) {
        let r = Vec2::from_angle(angle);
        let size = (pitch - GAP) * c.die_size;
        for &(off, value) in &cluster.cells {
            let p = center + r.rotate((cell(off) - mid(cluster)) * pitch);
            draw_die(s, c, p, size, value, angle, alpha);
        }
    }
}

/// The centre of a cluster's bounding box, in its own cell coordinates.
pub fn mid(cluster: &Cluster) -> Vec2 {
    let max = cluster.cells.iter().fold(Vec2::ZERO, |m, (p, _)| m.max(cell(*p)));
    max * 0.5
}
