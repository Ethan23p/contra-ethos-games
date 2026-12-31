//! What each section shows: its starting conditions, and the effects it's made of.

use blob::{Field, Game, Value};
use engine::glam::Vec2;

use crate::config::Config;
use crate::look::Birth;
use crate::stage::Stage;

/// One section of the page: an animation, and the effects it's made of.
pub struct Exhibit {
    pub name: &'static str,
    /// One short line under the name.
    pub note: &'static str,
    /// How far from the centre the field shows.
    reach: Reach,
    /// The config's own fields that turn its effects on, by id.
    pub toggles: &'static [&'static str],
    /// What else about the config it needs, for its moment to happen.
    tweak: fn(&mut Config),
    /// The field it starts from.
    pub start: fn(&Config) -> Stage,
    /// What happens to it on the way, from one time to another, s.
    pub play: fn(&mut Stage, &Config, f32, f32),
}

enum Reach {
    /// This many blobs' pair spacings: a close-up.
    Pairs(f32),
    /// Up to the rim, × its radius.
    Rim(f32),
    /// The launcher's ring and all, as in the game.
    Ring,
}

impl Exhibit {
    /// The section's config: exactly the current one, but for the few rules
    /// that make its moment happen.
    pub fn config(&self, current: &Config) -> Config {
        let mut c = current.clone();
        (self.tweak)(&mut c);
        c
    }

    /// How far from the centre the field shows, in the field's units.
    pub fn reach(&self, c: &Config) -> f32 {
        match self.reach {
            Reach::Pairs(n) => n * pair(c),
            Reach::Rim(k) => k * c.rim,
            Reach::Ring => c.ring + c.radius * 1.4,
        }
    }
}

/// How far apart a pair of blobs rests.
fn pair(c: &Config) -> f32 {
    c.spacing * 2.0 * c.radius
}

/// A blob to start with: its group, log₂ of its value, where it is in pair
/// spacings, and how long it waits before it may merge, s.
type Start = (u8, u32, f32, f32, f32);

/// A field of just these blobs, with `groups` in play and no nova due.
fn field(c: &Config, groups: u8, blobs: &[Start]) -> Stage {
    let mut game = Game::new(&c.physics(), c.rules(), 7);
    game.field = Field::new();
    for &(group, exp, x, y, wait) in blobs {
        game.field.add(group, Value::pow2(exp), Vec2::new(x, y) * pair(c));
        game.field.blobs.last_mut().unwrap().wait = wait;
    }
    game.record = game.peak().exp();
    game.groups = groups;
    game.script.clear();
    game.charged = false;
    Stage::with(game, 7)
}

fn as_is(_: &mut Config) {}

fn watch(_: &mut Stage, _: &Config, _: f32, _: f32) {}

/// Launches at these times and angles.
fn launches(s: &mut Stage, c: &Config, from: f32, to: f32, at: &[(f32, f32)]) {
    for &(t, aim) in at {
        if from <= t && t < to {
            s.aim = aim;
            s.launch(c);
        }
    }
}

/// Whether a beat, every `every` s from `first`, falls between two times.
fn beat(from: f32, to: f32, first: f32, every: f32) -> bool {
    to > first && ((to - first) / every).ceil() > ((from - first) / every).ceil().max(0.0)
}

/// Two pairs, then five at once.
fn merges(c: &Config) -> Stage {
    field(
        c,
        3,
        &[
            (0, 3, -0.5, -0.87, 0.5),
            (0, 3, 0.5, -0.87, 0.5),
            (1, 2, -1.0, 0.0, 1.5),
            (1, 2, 0.0, 0.0, 1.5),
            (2, 1, 1.0, 0.0, 2.6),
            (2, 1, 0.5, 0.87, 2.6),
            (2, 1, 1.5, 0.87, 2.6),
            (2, 1, 0.0, 1.73, 2.6),
            (2, 1, 1.0, 1.73, 2.6),
        ],
    )
}

fn goo(c: &Config) -> Stage {
    let ring = |k: usize| Vec2::from_angle(std::f32::consts::TAU * k as f32 / 5.0);
    let mut blobs = vec![(0, 3, 0.0, 0.0, 0.0)];
    blobs.extend((0..5).map(|k| (0, 3, ring(k).x * 1.3, ring(k).y * 1.3, 0.0)));
    let mut s = field(c, 1, &blobs);
    // They'd merge; here they only ever flow together and apart.
    for b in &mut s.game.field.blobs {
        b.cooldown = f32::MAX;
    }
    s
}

/// Flings the blobs apart now and then, for the well to bring back.
fn stir(s: &mut Stage, _: &Config, from: f32, to: f32) {
    if beat(from, to, 0.4, 2.0) {
        let centre = s.game.field.centre;
        for (k, b) in s.game.field.blobs.iter_mut().enumerate() {
            let out = (b.pos - centre).normalize_or_zero();
            b.vel += (out + 0.4 * out.perp()) * (170.0 + 25.0 * k as f32);
        }
    }
}

fn chain(c: &Config) -> Stage {
    field(
        c,
        1,
        &[
            (0, 1, 0.0, 0.0, 0.5),
            (0, 1, 1.0, 0.0, 0.5),
            (0, 2, 0.5, 0.87, 0.0),
            (0, 3, -0.5, 0.87, 0.0),
            (0, 4, -1.0, 0.0, 0.0),
            (0, 5, -0.5, -0.87, 0.0),
            (0, 6, 0.5, -0.87, 0.0),
        ],
    )
}

/// Bonds only form when m is 3. The well is weaker, or it would close a
/// stretched pair before the spring shows.
fn bonded(c: &mut Config) {
    c.mode = 0;
    c.well *= 0.15;
}

/// Two bonded pairs, pulled apart, each with a third one on the launcher.
fn bonds(c: &Config) -> Stage {
    let mut s = field(
        c,
        2,
        &[
            (0, 3, -1.3, -0.7, 0.0),
            (0, 3, 1.3, -0.7, 0.0),
            (1, 2, -1.3, 0.9, 0.0),
            (1, 2, 1.3, 0.9, 0.0),
            // One more of each group, so its merge leaves two and doesn't nova.
            (0, 1, 0.0, 0.1, 0.0),
            (1, 4, 0.0, 1.9, 0.0),
        ],
    );
    let ids: Vec<u32> = s.game.field.blobs.iter().map(|b| b.id).collect();
    s.game.field.bonds = vec![(ids[0], ids[1]), (ids[2], ids[3])];
    s.game.queue = vec![(0, Value::pow2(3)), (1, Value::pow2(2))];
    s
}

/// Stretches the pairs, then launches at an end of each.
fn third_ones(s: &mut Stage, c: &Config, from: f32, to: f32) {
    if beat(from, to, 0.4, 1.0) && to < 2.0 {
        for (a, b) in s.game.field.bonds.clone() {
            let at = |id| s.game.field.blob(id).map_or(Vec2::ZERO, |b| b.pos);
            let apart = (at(b) - at(a)).normalize_or_zero() * 220.0;
            for blob in &mut s.game.field.blobs {
                blob.vel += if blob.id == a {
                    -apart
                } else if blob.id == b {
                    apart
                } else {
                    Vec2::ZERO
                };
            }
        }
    }
    launches(s, c, from, to, &[(1.9, -0.49), (2.9, 2.54)]);
}

/// So a launch that merges a group down to one blob stays a launch.
fn no_group_nova(c: &mut Config) {
    c.group_nova = false;
}

fn clump(c: &Config) -> Stage {
    let mut s = field(
        c,
        3,
        &[
            (0, 3, 0.0, 0.0, 0.0),
            (1, 1, 1.0, 0.0, 0.0),
            (2, 2, 0.5, 0.87, 0.0),
            (0, 1, -0.5, 0.87, 0.0),
            (1, 3, -1.0, 0.0, 0.0),
            (2, 1, -0.5, -0.87, 0.0),
            (0, 2, 0.5, -0.87, 0.0),
        ],
    );
    s.game.queue = vec![(1, Value::pow2(1)), (2, Value::pow2(1))];
    s.game.script = vec![(0, 2), (0, 4), (2, 4)];
    s
}

fn volley(s: &mut Stage, c: &Config, from: f32, to: f32) {
    launches(s, c, from, to, &[(0.5, 0.0), (1.4, 4.2), (2.3, 2.1), (3.2, 5.24)]);
}

fn seeds(c: &Config) -> Stage {
    let mut s = field(c, 3, &[]);
    let mut rng = blob::Rng::new(11);
    s.game.field.scatter(&c.physics(), &mut rng, Vec2::ZERO, 24, 3, |rng| Value::pow2(1 + rng.below(3) as u32));
    for b in &mut s.game.field.blobs {
        b.cooldown = 0.6 + c.nova_cooldown * rng.unit() as f32;
    }
    Stage::with(s.game, 7)
}

fn peak(c: &Config) -> Stage {
    field(c, 3, &[(0, 6, 0.0, -0.4, 0.0), (1, 2, -0.6, 0.45, 0.0), (2, 3, 0.45, 0.5, 0.0)])
}

/// Nothing leaves and nothing pairs up, so every value can be on show.
fn on_show(c: &mut Config) {
    c.exclude = false;
}

fn values(c: &Config) -> Stage {
    let at = |k: u8| Vec2::from_angle(std::f32::consts::TAU * k as f32 / blob::GROUPS as f32);
    let blobs: Vec<Start> = (0..blob::GROUPS).map(|k| (k, 1, at(k).x, at(k).y, 0.0)).collect();
    field(c, blob::GROUPS, &blobs)
}

/// Doubles every blob, as a merge would.
fn double(s: &mut Stage, _: &Config, from: f32, to: f32) {
    if beat(from, to, 0.5, 0.35) {
        for b in &mut s.game.field.blobs {
            b.value = b.value.doubled(1);
            s.born.insert(b.id, (Birth::Pop, s.time));
        }
    }
}

fn lone_group(c: &mut Config) {
    c.group_nova = true;
}

/// Two of a group about to become its last blob, among a few of another.
fn nova(c: &Config) -> Stage {
    let mut s = field(
        c,
        2,
        &[
            (0, 3, -0.5, 0.0, 0.5),
            (0, 3, 0.5, 0.0, 0.5),
            (1, 1, 0.0, -0.9, 0.0),
            (1, 2, 0.0, 0.9, 0.0),
            (1, 3, -1.1, 0.8, 0.0),
            (1, 4, 1.1, -0.8, 0.0),
        ],
    );
    s.game.charged = true;
    s
}

/// The peaks where the pool's floor rises, whatever the schedule is tuned to.
fn floor_rises(c: &mut Config) {
    (c.ceiling, c.exclude, c.grace_at, c.slip_at) = (8, true, 12, 19);
}

/// Two merges at the top, each putting the lowest value left out of the pool.
fn exclusion(c: &Config) -> Stage {
    field(
        c,
        3,
        &[
            (0, 12, -0.5, 0.0, 0.4),
            (0, 12, 0.5, 0.0, 0.4),
            (1, 12, 0.0, 0.87, 2.1),
            (1, 12, 1.0, 0.87, 2.1),
            (1, 12, 0.5, 1.73, 2.1),
            (2, 1, -1.5, 0.0, 0.0),
            (1, 1, 1.5, 0.0, 0.0),
            (0, 1, 0.0, -0.87, 0.0),
            (2, 2, -1.0, 0.87, 0.0),
            (0, 2, 1.0, -0.87, 0.0),
            (1, 2, -1.0, -0.87, 0.0),
        ],
    )
}

/// No well, so what's outside the rim stays there.
fn adrift(c: &mut Config) {
    (c.well, c.centre_follow) = (0.0, 0.0);
}

fn strays(c: &Config) -> Stage {
    let far = (c.rim + 1.7 * c.radius) / pair(c);
    let out = |angle: f32| Vec2::from_angle(angle) * far;
    let (a, b) = (out(-0.5), out(2.4));
    let mut s = field(
        c,
        3,
        &[
            (0, 3, -0.5, -0.4, 0.0),
            (1, 2, 0.5, -0.4, 0.0),
            (2, 4, 0.0, 0.47, 0.0),
            (0, 5, a.x, a.y, 0.0),
            (2, 2, b.x, b.y, 0.0),
        ],
    );
    // However the grace and the loop are set, the end comes just before it restarts.
    let before = (c.grace + 1.5 - c.zoo_loop).clamp(0.0, c.grace * 0.9);
    let ids = s.game.field.blobs[3..].iter().map(|b| (b.id, before));
    s.game.outside = ids.collect();
    s
}

const fn exhibit(
    name: &'static str,
    note: &'static str,
    reach: Reach,
    toggles: &'static [&'static str],
    tweak: fn(&mut Config),
    start: fn(&Config) -> Stage,
    play: fn(&mut Stage, &Config, f32, f32),
) -> Exhibit {
    Exhibit { name, note, reach, toggles, tweak, start, play }
}

const MERGE: &[&str] = &[
    "blend",
    "wobble",
    "merge_ring",
    "ring_start",
    "ring_end",
    "merge_points",
    "points_start",
    "points_end",
    "merge_push",
];
const NOVA: &[&str] = &[
    "nova_freeze",
    "nova_dim",
    "nova_glow",
    "nova_rays",
    "nova_flash",
    "nova_wave",
    "wave_start",
    "wave_end",
    "nova_drops",
    "nova_sparks",
    "nova_name",
    "nova_shake",
];
const EXCLUSION: &[&str] = &[
    "exclude_freeze",
    "exclude_dim",
    "exclude_flash",
    "exclude_strike",
    "exclude_drops",
    "exclude_shards",
    "exclude_label",
    "exclude_shake",
];
const DIGITS: &[&str] = &["ramp_overlay", "ramp_smooth", "digit_shadow", "digit_outline"];

/// Every section, one per animation, in the order the page shows them.
pub const SECTIONS: &[Exhibit] = &[
    exhibit("Nova", "The last blob of a group bursts", Reach::Rim(1.3), NOVA, lone_group, nova, watch),
    exhibit("Exclusion", "Blobs leave with their value", Reach::Rim(1.75), EXCLUSION, floor_rises, exclusion, watch),
    exhibit(
        "Overflow",
        "Outside the rim, to the end",
        Reach::Rim(1.7),
        &["warn_ring", "warn_edge", "warn_count"],
        adrift,
        strays,
        watch,
    ),
    exhibit("Merge", "Two pairs, then five at once", Reach::Pairs(2.6), MERGE, as_is, merges, watch),
    exhibit("Chain", "The combo climbs", Reach::Pairs(2.4), MERGE, as_is, chain, watch),
    exhibit("Goo", "Identical blobs flow together", Reach::Pairs(3.0), &["blend"], as_is, goo, stir),
    exhibit("Bonds", "Tethers, when m is 3", Reach::Rim(1.3), &["show_bonds", "blend"], bonded, bonds, third_ones),
    exhibit(
        "Launch",
        "The jolt lands before the merge",
        Reach::Ring,
        &["merge_delay", "delay_clump", "roll_start", "roll_end", "wobble", "merge_ring"],
        no_group_nova,
        clump,
        volley,
    ),
    exhibit(
        "Seeds",
        "They grow in, then merge down",
        Reach::Rim(1.3),
        &["nova_cooldown", "seed_start", "seed_end", "wobble", "merge_ring", "merge_points"],
        as_is,
        seeds,
        watch,
    ),
    exhibit("Glimmer", "On the peak", Reach::Pairs(1.5), &["glimmer", "sparkles"], as_is, peak, watch),
    exhibit("Values", "Each group's colours, doubling", Reach::Pairs(1.9), DIGITS, on_show, values, double),
];
