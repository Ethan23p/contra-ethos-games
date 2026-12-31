//! Every tunable: the rules (one field per spec constant) and the feel.
//! `Default` holds the shipped values; to ship Ethan's "Copy values",
//! run `cargo run -q -p dice-app -- --diff <file>` to see what differs.

use dice::{Dir, Mode, Rules, Survivor};
use engine::{Curve, Schema, Tunable};

/// The panel's views (`Schema::views`), and where each is in the list.
const VIEWS: &[&str] = &["Play", "Implementation zoo"];
pub const PLAY: usize = 0;
pub const ZOO: usize = 1;

#[derive(Clone, PartialEq)]
pub struct Config {
    // Modes: each preset's board. Custom's rules are the player's, set in the menu.
    pub packed_size: i32,
    pub stacked_size: i32,
    // Rules, mirroring `dice::Rules`.
    pub base: f32,
    pub threshold: i32,
    pub score_per_mass: f32,
    pub cluster_size: f32,
    // These are percentages.
    pub size_variety: f32,
    pub uniformity: f32,
    /// How likely each value is next to the one below it.
    pub value_ratio: f32,
    pub board_match: f32,
    pub headroom: i32,
    pub no_repeat: bool,
    pub one_pair: bool,
    pub slots: i32,
    pub distinct_slots: bool,
    pub oldest: bool,

    // Weight: durations and intensities scale with mass^this.
    pub mass_exponent: f32,
    /// Heavy dice are never more than this many times slower than a value-1 die.
    pub heavy_ratio: f32,
    // Rotation.
    pub rotate_ms: f32,
    pub spin_ms: f32,
    pub turn_curve: Curve,
    // Placing.
    pub place_ms: f32,
    pub place_curve: Curve,
    // Gravity: falling dice start at `fall_start` × the speed of one cell per
    // `fall_ms` (scaled by weight) and gain speed at `fall_gravity` cells/s²,
    // up to `fall_top` cells/s. See `fallen`.
    pub fall_ms: f32,
    pub fall_gravity: f32,
    pub fall_start: f32,
    /// How the acceleration comes on: the distance it adds goes by time to this.
    pub fall_curve: f32,
    pub fall_top: f32,
    /// The last cell of a fall.
    pub landing_curve: Curve,
    // Merge flights: dice hop cell by cell to the survivor.
    pub hop_ms: f32,
    pub hop_curve: Curve,
    pub settle_beat_ms: f32,
    // The merge's pulse train: dice leave for the survivor one at a time and
    // each landing sends out a ring.
    pub beat_ms: f32,
    pub speed_up: f32,
    pub build: f32,
    pub ring_ms: f32,
    pub ring_strength: f32,
    pub ring_travel: f32,
    pub ring_curve: Curve,
    pub ring_width: f32,
    pub beat_scale: f32,
    // The merged die's pop.
    pub pop_ms: f32,
    /// How much of the pop's change in size shows.
    pub pop: f32,
    pub pop_base: f32,
    pub pop_per_impact: f32,
    pub pop_cap: f32,
    /// When the pop is largest, as a share of its time, and how it settles after.
    pub pop_peak: f32,
    pub pop_curve: Curve,
    pub glow: f32,
    /// Whether the score a merge gains rises off it.
    pub merge_points: bool,
    // Dragging.
    /// The cells a held cluster would land on, lit up: × the usual opacity.
    pub preview: f32,
    pub lift: f32,
    pub lift_ms: f32,
    pub lift_curve: Curve,
    pub snap_ms: f32,
    pub snap_bounce: f32,
    pub shake: f32,
    pub shake_ms: f32,
    pub entrance_scale: f32,
    pub entrance_ms: f32,
    pub entrance_curve: Curve,
    // Look.
    pub die_size: f32,
    pub die_corner: f32,
    pub pip_size: f32,
    /// Opacities of the shadow under a die and the line around it.
    pub die_shadow: f32,
    pub die_outline: f32,
    // Layout, in ems.
    pub board_pad: f32,
    pub staging_min: f32,
    pub slot_pad: f32,
    // The implementation zoo (`zoo`).
    pub zoo_loop: f32,
    pub zoo_speed: f32,
    pub zoo_card: f32,
}

impl Default for Config {
    fn default() -> Self {
        let rules = Rules::packed();
        let stacked = Rules::stacked();
        Self {
            packed_size: rules.width as i32,
            stacked_size: stacked.width as i32,
            base: rules.base as f32,
            threshold: rules.threshold as i32,
            score_per_mass: rules.score_per_mass as f32,
            cluster_size: rules.cluster_size as f32,
            size_variety: (rules.size_variety * 100.0) as f32,
            uniformity: (rules.uniformity * 100.0) as f32,
            value_ratio: (rules.value_ratio * 100.0) as f32,
            board_match: (rules.board_match * 100.0) as f32,
            headroom: rules.headroom as i32,
            no_repeat: rules.no_repeat,
            one_pair: rules.one_pair,
            slots: rules.slots as i32,
            distinct_slots: rules.distinct_slots,
            oldest: false,

            mass_exponent: 0.5,
            heavy_ratio: 1.5,
            rotate_ms: 60.0,
            spin_ms: 420.0,
            turn_curve: Curve::SETTLE,
            place_ms: 0.0,
            place_curve: Curve::SETTLE,
            fall_ms: 170.0,
            fall_gravity: 0.0,
            fall_start: 1.0,
            fall_curve: 2.0,
            fall_top: 0.0,
            landing_curve: Curve::SETTLE,
            hop_ms: 170.0,
            hop_curve: Curve::EASE,
            settle_beat_ms: 70.0,
            beat_ms: 110.0,
            speed_up: 10.0,
            build: 60.0,
            ring_ms: 380.0,
            ring_strength: 1.0,
            ring_travel: 5.5,
            ring_curve: Curve::SETTLE,
            ring_width: 0.75,
            beat_scale: 1.1,
            pop_ms: 360.0,
            pop: 1.0,
            pop_base: 1.15,
            pop_per_impact: 0.09,
            pop_cap: 1.6,
            pop_peak: 0.45,
            pop_curve: Curve::EASE,
            glow: 2.0,
            merge_points: true,
            preview: 1.0,
            lift: 2.0,
            lift_ms: 100.0,
            lift_curve: Curve::SETTLE,
            snap_ms: 440.0,
            snap_bounce: 0.4,
            shake: 1.0,
            shake_ms: 220.0,
            entrance_scale: 0.85,
            entrance_ms: 160.0,
            entrance_curve: Curve::SETTLE,
            die_size: 0.92,
            die_corner: 0.16,
            pip_size: 0.125,
            die_shadow: 0.35,
            die_outline: 0.18,
            board_pad: 0.5,
            staging_min: 10.0,
            slot_pad: 0.25,
            zoo_loop: 4.5,
            zoo_speed: 1.0,
            zoo_card: 19.0,
        }
    }
}

/// The chart of what's likely to be pulled next.
pub const PULL_ODDS: &str = "pull_odds";

impl Tunable for Config {
    const KEY: &'static str = "dice";

    fn schema(s: &mut Schema<Self>) {
        s.views(VIEWS);
        s.group("Modes").int("packed_size", "Packed board (restarts)", "N", 2..=12, |c| &mut c.packed_size).int(
            "stacked_size",
            "Stacked board (restarts)",
            "N",
            2..=12,
            |c| &mut c.stacked_size,
        );
        s.group("Rules")
            .float("base", "Mass base b", "×", 1.1..=6.0, 0.1, |c| &mut c.base)
            .int("threshold", "Merge threshold m", "dice", 2..=8, |c| &mut c.threshold)
            .float("score_per_mass", "Score per mass", "", 0.0..=100.0, 1.0, |c| &mut c.score_per_mass)
            .toggle("oldest", "Merge into the oldest die (experiment)", |c| &mut c.oldest);
        s.group("Staging").int("slots", "Pieces staged", "", 1..=12, |c| &mut c.slots).toggle(
            "distinct_slots",
            "Each staged piece leads with a different value",
            |c| &mut c.distinct_slots,
        );
        s.group("Spawn")
            .chart(PULL_ODDS, "Pull odds")
            .float("cluster_size", "Average cluster size", "dice", 1.0..=3.0, 0.05, |c| &mut c.cluster_size)
            .float("size_variety", "Cluster size variety", "%", 0.0..=100.0, 1.0, |c| &mut c.size_variety)
            .float("uniformity", "Clusters that are all one value", "%", 0.0..=100.0, 1.0, |c| &mut c.uniformity)
            .float("value_ratio", "Each value is this likely next to the one below", "%", 10.0..=150.0, 1.0, |c| {
                &mut c.value_ratio
            })
            .float("board_match", "Pulls match the board's mix", "%", 0.0..=100.0, 1.0, |c| &mut c.board_match)
            .int("headroom", "Values below the board's top", "", 0..=10, |c| &mut c.headroom)
            .toggle("no_repeat", "No repeated value (unless all one value)", |c| &mut c.no_repeat)
            .toggle("one_pair", "3 dice: exactly one pair (unless all one value)", |c| &mut c.one_pair);
        // Durations scale with the dice's mass, which grows exponentially with
        // value, so one ratio caps them all: without it a value-12 piece would
        // take over a second to turn.
        s.group("Weight")
            .float("mass_exponent", "Heavier dice move slower", "", -1.0..=2.0, 0.05, |c| &mut c.mass_exponent)
            .about("A die's times are multiplied by its mass to this power. At 0 every die moves alike.")
            .float("heavy_ratio", "Heaviest dice: at most this much slower", "×", 1.0..=20.0, 0.05, |c| {
                &mut c.heavy_ratio
            });
        s.group("Gravity (falling dice)")
            .float("fall_ms", "Fall per cell, value-1 die", "ms", 0.0..=1000.0, 10.0, |c| &mut c.fall_ms)
            .float("fall_gravity", "Acceleration", "cells/s²", 0.0..=400.0, 1.0, |c| &mut c.fall_gravity)
            .about("How much a falling die speeds up as it goes. At 0 it keeps the speed of its first cell.")
            .float("fall_curve", "Acceleration curve", "", 1.0..=6.0, 0.1, |c| &mut c.fall_curve)
            .off(2.0)
            .about(
                "At 2 the acceleration is constant, as in real gravity. Higher holds it back and then builds, lower \
                 gives it early. Needs some acceleration.",
            )
            .float("fall_start", "Fall start speed", "× first cell", 0.0..=5.0, 0.05, |c| &mut c.fall_start)
            .off(1.0)
            .about("Near 0 dice fall from rest, as when really dropped. Without acceleration they then only creep.")
            .float("fall_top", "Top speed (0: none)", "cells/s", 0.0..=100.0, 0.5, |c| &mut c.fall_top)
            .about("Falling dice stop speeding up here, as if by air resistance.")
            .curve(
                ["landing_start", "landing_end"],
                ["Landing start speed", "Landing end speed"],
                |c| &mut c.landing_curve.start,
                |c| &mut c.landing_curve.end,
            )
            .about("The last cell of a fall, × the speed the die arrives with. Start 1 with end 0 brakes smoothly.");
        s.group("Rotation")
            .float("rotate_ms", "Quarter turn, value-1 piece", "ms", 0.0..=1000.0, 10.0, |c| &mut c.rotate_ms)
            .float("spin_ms", "Single-die spin", "ms", 0.0..=2000.0, 10.0, |c| &mut c.spin_ms)
            .curve(
                ["turn_start", "turn_end"],
                ["Turn start speed", "Turn end speed"],
                |c| &mut c.turn_curve.start,
                |c| &mut c.turn_curve.end,
            );
        s.group("Place").float("place_ms", "Drop settle", "ms", 0.0..=1000.0, 10.0, |c| &mut c.place_ms).curve(
            ["place_start", "place_end"],
            ["Drop start speed", "Drop end speed"],
            |c| &mut c.place_curve.start,
            |c| &mut c.place_curve.end,
        );
        s.group("Merge flight")
            .float("hop_ms", "Hop per cell, value-1 die", "ms", 0.0..=1000.0, 10.0, |c| &mut c.hop_ms)
            .curve(
                ["hop_start", "hop_end"],
                ["Hop start speed", "Hop end speed"],
                |c| &mut c.hop_curve.start,
                |c| &mut c.hop_curve.end,
            )
            .float("settle_beat_ms", "Pause after each merge wave", "ms", 0.0..=1000.0, 10.0, |c| {
                &mut c.settle_beat_ms
            });
        s.group("Merge pulse")
            .float("beat_ms", "Time between departures", "ms", 0.0..=600.0, 5.0, |c| &mut c.beat_ms)
            .float("speed_up", "Speed-up per beat", "%", 0.0..=60.0, 1.0, |c| &mut c.speed_up)
            .float("build", "First ring strength", "%", 0.0..=100.0, 5.0, |c| &mut c.build)
            .float("ring_ms", "Ring lifetime", "ms", 40.0..=2000.0, 10.0, |c| &mut c.ring_ms)
            .float("ring_strength", "Rings", "opacity", 0.0..=2.0, 0.05, |c| &mut c.ring_strength)
            .float("ring_travel", "Ring travel", "u", 0.0..=30.0, 0.25, |c| &mut c.ring_travel)
            .curve(
                ["ring_start", "ring_end"],
                ["Ring start speed", "Ring end speed"],
                |c| &mut c.ring_curve.start,
                |c| &mut c.ring_curve.end,
            )
            .float("ring_width", "Ring width", "u", 0.1..=4.0, 0.05, |c| &mut c.ring_width)
            .float("beat_scale", "Survivor beat scale", "×", 1.0..=2.0, 0.01, |c| &mut c.beat_scale)
            .off(1.0);
        s.group("Merge pop")
            .float("pop", "Pop", "×", 0.0..=3.0, 0.05, |c| &mut c.pop)
            .float("pop_ms", "Pop duration", "ms", 0.0..=2000.0, 10.0, |c| &mut c.pop_ms)
            .float("pop_base", "Pop scale", "×", 0.5..=3.0, 0.05, |c| &mut c.pop_base)
            .float("pop_per_impact", "Pop scale per impact", "×", 0.0..=1.0, 0.01, |c| &mut c.pop_per_impact)
            .float("pop_cap", "Pop scale cap", "×", 1.0..=4.0, 0.05, |c| &mut c.pop_cap)
            .float("pop_peak", "Pop is largest at", "of its time", 0.02..=0.98, 0.01, |c| &mut c.pop_peak)
            .curve(
                ["pop_start", "pop_end"],
                ["Pop settle start speed", "Pop settle end speed"],
                |c| &mut c.pop_curve.start,
                |c| &mut c.pop_curve.end,
            )
            .float("glow", "Pop glow", "u", 0.0..=12.0, 0.25, |c| &mut c.glow)
            .toggle("merge_points", "Points", |c| &mut c.merge_points);
        s.group("Drag")
            .float("preview", "Drop preview", "×", 0.0..=3.0, 0.05, |c| &mut c.preview)
            .float("lift", "Lift above finger", "cells", 0.0..=4.0, 0.1, |c| &mut c.lift)
            .float("lift_ms", "Lift duration", "ms", 0.0..=1000.0, 10.0, |c| &mut c.lift_ms)
            .curve(
                ["lift_start", "lift_end"],
                ["Lift start speed", "Lift end speed"],
                |c| &mut c.lift_curve.start,
                |c| &mut c.lift_curve.end,
            )
            .float("snap_ms", "Snapback time", "ms", 0.0..=2000.0, 10.0, |c| &mut c.snap_ms)
            .float("snap_bounce", "Snapback bounce", "", 0.0..=1.0, 0.05, |c| &mut c.snap_bounce)
            .float("shake", "Rejected shake", "u", 0.0..=6.0, 0.1, |c| &mut c.shake)
            .float("shake_ms", "Rejected cells light up for", "ms", 0.0..=1000.0, 10.0, |c| &mut c.shake_ms)
            .float("entrance_scale", "New piece start scale", "×", 0.0..=2.0, 0.01, |c| &mut c.entrance_scale)
            .off(1.0)
            .float("entrance_ms", "New piece entrance", "ms", 0.0..=1000.0, 10.0, |c| &mut c.entrance_ms)
            .curve(
                ["entrance_start", "entrance_end"],
                ["New piece start speed", "New piece end speed"],
                |c| &mut c.entrance_curve.start,
                |c| &mut c.entrance_curve.end,
            );
        s.group("Look")
            .float("die_size", "Die size", "× cell", 0.5..=1.0, 0.01, |c| &mut c.die_size)
            .float("die_corner", "Die corner", "× die", 0.0..=0.5, 0.01, |c| &mut c.die_corner)
            .float("pip_size", "Pip size", "× die", 0.05..=0.3, 0.005, |c| &mut c.pip_size)
            .float("die_shadow", "Die shadow", "opacity", 0.0..=1.0, 0.01, |c| &mut c.die_shadow)
            .float("die_outline", "Die outline", "opacity", 0.0..=1.0, 0.01, |c| &mut c.die_outline);
        s.group("Layout")
            .float("board_pad", "Board side padding", "em", 0.0..=6.0, 0.25, |c| &mut c.board_pad)
            .float("staging_min", "Staging height, at least", "em", 0.0..=30.0, 0.5, |c| &mut c.staging_min)
            .float("slot_pad", "Padding around a staged cluster", "em", 0.0..=6.0, 0.25, |c| &mut c.slot_pad);
        s.group("Implementation zoo")
            .float("zoo_loop", "Restart every", "s", 0.5..=60.0, 0.5, |c| &mut c.zoo_loop)
            .float("zoo_speed", "Speed", "×", 0.02..=8.0, 0.01, |c| &mut c.zoo_speed)
            .float("zoo_card", "Section width at least", "em", 5.0..=60.0, 0.5, |c| &mut c.zoo_card);
    }
}

impl Config {
    /// What the zoo's toggles switch on for effects that ship off.
    pub fn spare() -> Self {
        Self { fall_gravity: 60.0, fall_curve: 3.5, fall_top: 14.0, place_ms: 140.0, ..Self::default() }
    }

    /// The rules for a game in `mode`: the mode's board, gravity, largest
    /// cluster and (for Custom) merge threshold, and everything else shared.
    pub fn rules(&self, mode: Mode, custom: &Custom) -> Rules {
        let (preset, width, height, threshold) = match mode {
            Mode::Packed => (Rules::packed(), self.packed_size as usize, self.packed_size as usize, self.threshold),
            Mode::Stacked => (Rules::stacked(), self.stacked_size as usize, self.stacked_size as usize, self.threshold),
            Mode::Custom => {
                let rules = Rules { gravity: custom.gravity, largest: custom.largest.clamp(1, 3), ..Rules::default() };
                (rules, custom.width, custom.height, custom.threshold as i32)
            }
        };
        Rules {
            width: width.max(1),
            height: height.max(1),
            gravity: preset.gravity,
            largest: preset.largest,
            base: self.base as f64,
            threshold: threshold.max(1) as usize,
            score_per_mass: self.score_per_mass as f64,
            cluster_size: self.cluster_size as f64,
            size_variety: self.size_variety as f64 / 100.0,
            uniformity: self.uniformity as f64 / 100.0,
            value_ratio: self.value_ratio as f64 / 100.0,
            board_match: self.board_match as f64 / 100.0,
            headroom: self.headroom.max(0) as u32,
            no_repeat: self.no_repeat,
            one_pair: self.one_pair,
            slots: self.slots.max(1) as usize,
            distinct_slots: self.distinct_slots,
            survivor: if self.oldest { Survivor::Oldest } else { Survivor::Youngest },
        }
    }

    /// The one place mass turns into duration or intensity: 1 for a value-1 die.
    pub fn weight(&self, value: u32) -> f32 {
        (self.base.powi(value as i32 - 1)).powf(self.mass_exponent)
    }

    /// The snapback spring's stiffness and damping, from its settle time and
    /// bounce: critically damped at bounce 0, wobbling for a while at 1. Never
    /// stuck oscillating, whatever the sliders say.
    pub fn snap_spring(&self) -> (f32, f32) {
        let omega = 5.8 / (self.snap_ms / 1000.0).max(0.05);
        let zeta = 1.0 - 0.95 * self.snap_bounce.clamp(0.0, 1.0);
        (omega * omega, 2.0 * zeta * omega)
    }

    /// How many times slower than a value-1 die a die of `value` moves:
    /// mass^exponent, capped at the heavy ratio.
    pub fn slow(&self, value: u32) -> f32 {
        self.weight(value).min(self.heavy_ratio.max(1.0))
    }

    /// Seconds per cell of a merge flight for a die of `value`.
    pub fn hop(&self, value: u32) -> f32 {
        self.hop_ms * self.slow(value) / 1000.0
    }

    /// Gravity: how many cells a die of `value` has fallen `t` seconds after
    /// it starts. Every falling die follows this one curve until its last cell
    /// (`landing_curve`), so dice sharing a line keep their distance.
    pub fn fallen(&self, value: u32, t: f32) -> f32 {
        let first = self.fall_ms * self.slow(value) / 1000.0;
        if first <= 0.0 {
            return if t > 0.0 { f32::INFINITY } else { 0.0 };
        }
        // Time counted in first cells; at a curve of 2 this is v₀t + ½gt². Never
        // quite from rest, or a die without acceleration would hang there.
        let (x, start, p) = (t.max(0.0) / first, self.fall_start.max(0.1), self.fall_curve.max(1.0));
        let gain = 0.5 * self.fall_gravity.max(0.0) * first * first;
        let at = |x: f32| start * x + gain * x.powf(p);
        if self.fall_top <= 0.0 {
            return at(x);
        }
        // Once the speed reaches the top, it stays there.
        let top = self.fall_top * first;
        let from = if start + if p > 1.0 { 0.0 } else { gain } >= top {
            0.0
        } else if gain > 0.0 && p > 1.0 {
            ((top - start) / (gain * p)).powf(1.0 / (p - 1.0))
        } else {
            f32::INFINITY
        };
        if x <= from { at(x) } else { at(from) + top * (x - from) }
    }

    /// Gravity: seconds for a die of `value` to fall `cells` cells.
    pub fn fall_time(&self, value: u32, cells: f32) -> f32 {
        if self.fall_ms <= 0.0 || cells <= 0.0 {
            return 0.0;
        }
        // `fallen` only ever grows, so close in on it from both sides.
        let (mut short, mut long) = (0.0, 0.01);
        while self.fallen(value, long) < cells {
            long *= 2.0;
        }
        for _ in 0..24 {
            let mid = 0.5 * (short + long);
            if self.fallen(value, mid) < cells { short = mid } else { long = mid }
        }
        long
    }
}

/// Custom mode's own rules, which the player sets in the menu.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Custom {
    pub width: usize,
    pub height: usize,
    pub gravity: Option<Dir>,
    pub largest: usize,
    pub threshold: usize,
}

impl Default for Custom {
    /// Packed's rules, as a place to start from.
    fn default() -> Self {
        let r = Rules::packed();
        Self { width: r.width, height: r.height, gravity: r.gravity, largest: r.largest, threshold: r.threshold }
    }
}

impl std::fmt::Display for Custom {
    /// "W H G L M", G being 0 for off or 1 + the index in `Dir::ALL`.
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let g = self.gravity.map_or(0, |d| Dir::ALL.iter().position(|&a| a == d).unwrap() + 1);
        write!(f, "{} {} {g} {} {}", self.width, self.height, self.largest, self.threshold)
    }
}

impl Custom {
    pub fn parse(text: &str) -> Option<Self> {
        let n: Vec<usize> = text.split_whitespace().map(|t| t.parse().ok()).collect::<Option<_>>()?;
        let &[width, height, g, largest, threshold] = n.as_slice() else { return None };
        let gravity = match g {
            0 => None,
            g => Some(*Dir::ALL.get(g - 1)?),
        };
        (width > 0 && height > 0).then_some(Self { width, height, gravity, largest, threshold })
    }

    /// The rules in a line, for its card.
    pub fn describe(rules: &Rules) -> String {
        let gravity = match rules.gravity {
            None => "no gravity".to_string(),
            Some(d) => format!("gravity {}", format!("{d:?}").to_lowercase()),
        };
        let clusters =
            if rules.largest <= 1 { "single dice".to_string() } else { format!("clusters up to {}", rules.largest) };
        format!("{}×{} · {gravity} · {clusters} · merge {}", rules.width, rules.height, rules.threshold)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gravity_curves_all_land_and_keep_to_the_top_speed() {
        for start in [0.0, 1.0, 5.0] {
            for g in [0.0, 60.0, 400.0] {
                for curve in [1.0, 1.5, 2.0, 6.0] {
                    for top in [0.0, 0.5, 14.0, 100.0] {
                        let c = Config {
                            fall_start: start,
                            fall_gravity: g,
                            fall_curve: curve,
                            fall_top: top,
                            ..Config::default()
                        };
                        let at = format!("start {start}, acceleration {g}, curve {curve}, top {top}");
                        let t = c.fall_time(1, 4.0);
                        assert!(t.is_finite() && (c.fallen(1, t) - 4.0).abs() < 0.01, "{at}: {t} s");
                        let went: Vec<f32> = (0..=100).map(|k| c.fallen(1, k as f32 * t / 100.0)).collect();
                        for w in went.windows(2) {
                            let speed = (w[1] - w[0]) / (t / 100.0);
                            assert!(speed >= 0.0 && (top <= 0.0 || speed <= top * 1.02), "{at}: {speed} cells/s");
                        }
                    }
                }
            }
        }
        // At a curve of 2, plain gravity: v₀t + ½gt².
        let c = Config { fall_gravity: 60.0, ..Config::default() };
        assert!((c.fallen(1, 0.3) - (0.3 / (c.fall_ms / 1000.0) + 30.0 * 0.09)).abs() < 1e-4);
    }

    #[test]
    fn mode_presets_come_through_the_config() {
        let (c, custom) = (Config::default(), Custom::default());
        // The panel's floats round some shared rules, so compare what the modes set.
        let shape = |r: Rules| (r.width, r.height, r.gravity, r.largest, r.threshold);
        assert_eq!(shape(c.rules(Mode::Packed, &custom)), shape(Rules::packed()));
        assert_eq!(shape(c.rules(Mode::Stacked, &custom)), shape(Rules::stacked()));
        assert_eq!(shape(c.rules(Mode::Custom, &custom)), shape(Rules::packed()), "Custom starts as Packed");
        let tall = Custom { width: 4, height: 7, gravity: Some(Dir::Left), largest: 1, threshold: 4 };
        let r = c.rules(Mode::Custom, &tall);
        assert_eq!((r.width, r.height, r.gravity, r.largest, r.threshold), (4, 7, Some(Dir::Left), 1, 4));
        assert_eq!(Custom::parse(&tall.to_string()), Some(tall));
        // Gravity: the curve and its timing agree, and acceleration shortens a long fall.
        let mut g = Config { fall_gravity: 60.0, ..Config::default() };
        let t = g.fall_time(1, 4.0);
        assert!((g.fallen(1, t) - 4.0).abs() < 1e-3);
        g.fall_gravity = 0.0;
        assert!(g.fall_time(1, 4.0) > t);
        assert_eq!(Custom::describe(&Rules::stacked()), "4×4 · gravity up · clusters up to 2 · merge 3");
    }
}
