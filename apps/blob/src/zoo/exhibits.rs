//! What each card shows: its starting conditions, and the effects it's about.

use blob::{Field, Game, Value};
use engine::glam::Vec2;

use crate::config::Config;
use crate::look::Birth;
use crate::stage::Stage;

pub struct Exhibit {
    pub name: &'static str,
    /// One short line under the name.
    pub note: &'static str,
    /// How far from the centre the card shows.
    reach: Reach,
    shows: Shows,
    /// What else about the config the card needs.
    tweak: fn(&mut Config),
    /// The field it starts from.
    start: fn(&Config) -> Stage,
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

/// Which of the [`DIALS`] a card is about.
enum Shows {
    /// The first is what the card is about; the rest are what it needs to show.
    /// If the first is off in the current config, any of them that's off runs as
    /// in the In-dev profile.
    One(&'static [&'static str]),
    /// Everything together, as the current config has it, or the In-dev
    /// profile if all of it is off.
    All(&'static [&'static str]),
}

/// A setting that turns an effect on. With "Each effect alone" switched on, a
/// card runs with every one off except the ones it shows.
struct Dial {
    id: &'static str,
    off: fn(&Config) -> bool,
    turn_off: fn(&mut Config),
    copy: fn(&Config, &mut Config),
}

macro_rules! dials {
    ($($id:ident)*) => {
        &[$(Dial {
            id: stringify!($id),
            off: |c| c.$id == Default::default(),
            turn_off: |c| c.$id = Default::default(),
            copy: |from, to| to.$id = from.$id,
        }),*]
    };
}

/// Effects that are on as shipped, and part of what they belong to: a card runs
/// with these as they're set, even with each effect alone.
const BASE: &[Dial] = dials! { show_bonds nova_flash nova_wave };

const DIALS: &[Dial] = dials! {
    glimmer warn_ring warn_edge warn_count
    nova_freeze nova_dim nova_rays nova_glow nova_sparks nova_shake
    exclude_freeze exclude_dim exclude_flash exclude_strike exclude_shards exclude_shake exclude_label
};

const NOVA: Shows = Shows::All(&["nova_freeze", "nova_dim", "nova_rays", "nova_glow", "nova_sparks", "nova_shake"]);
const EXCLUSION: Shows = Shows::All(&[
    "exclude_freeze",
    "exclude_dim",
    "exclude_flash",
    "exclude_strike",
    "exclude_shards",
    "exclude_shake",
    "exclude_label",
]);
const WARNING: Shows = Shows::All(&["warn_ring", "warn_edge", "warn_count"]);
const PLAIN: Shows = Shows::One(&[]);

impl Exhibit {
    /// The card's config: exactly the current one, every other effect included,
    /// except that what the card is about is borrowed from the In-dev profile
    /// while it's off.
    pub fn config(&self, current: &Config) -> Config {
        let mut c = current.clone();
        let spare = Config::in_dev();
        // Alone, an effect also gets the freeze it needs to show at all.
        let borrow = self.off_in_play(current) || (c.zoo_alone && matches!(self.shows, Shows::One(_)));
        for d in BASE.iter().chain(DIALS).filter(|d| self.shows(d.id)) {
            if borrow && (d.off)(current) {
                (d.copy)(&spare, &mut c);
            }
        }
        if c.zoo_alone {
            for d in DIALS.iter().filter(|d| !self.shows(d.id)) {
                (d.turn_off)(&mut c);
            }
        }
        (self.tweak)(&mut c);
        c
    }

    pub fn stage(&self, current: &Config) -> Stage {
        (self.start)(&self.config(current))
    }

    pub fn shows(&self, id: &str) -> bool {
        let (Shows::One(ids) | Shows::All(ids)) = &self.shows;
        ids.contains(&id)
    }

    /// Whether the current config leaves out what the card is about.
    pub fn off_in_play(&self, current: &Config) -> bool {
        let off = |id: &&str| BASE.iter().chain(DIALS).any(|d| d.id == *id && (d.off)(current));
        match &self.shows {
            Shows::One(ids) => ids.first().is_some_and(off),
            Shows::All(ids) => ids.iter().all(off),
        }
    }

    /// How far from the centre the card shows, in the field's units.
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

fn merges(c: &Config) -> Stage {
    field(
        c,
        4,
        &[
            (0, 3, -0.5, -0.87, 0.9),
            (0, 3, 0.5, -0.87, 0.9),
            (1, 2, -1.0, 0.0, 2.7),
            (1, 2, 0.0, 0.0, 2.7),
            (2, 4, 1.0, 0.0, 4.5),
            (2, 4, 0.5, 0.87, 4.5),
            (3, 1, -0.5, 0.87, 6.3),
            (3, 1, 0.0, 1.73, 6.3),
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
    if beat(from, to, 0.8, 2.4) {
        let centre = s.game.field.centre;
        for (k, b) in s.game.field.blobs.iter_mut().enumerate() {
            let out = (b.pos - centre).normalize_or_zero();
            b.vel += (out + 0.4 * out.perp()) * (170.0 + 25.0 * k as f32);
        }
    }
}

fn big_merge(c: &Config) -> Stage {
    field(
        c,
        3,
        &[
            (0, 1, 0.0, 0.0, 1.0),
            (0, 1, 1.0, 0.0, 1.0),
            (0, 1, -1.0, 0.0, 1.0),
            (0, 1, 0.5, 0.87, 1.0),
            (0, 1, -0.5, -0.87, 1.0),
            (1, 2, 0.5, -0.87, 4.5),
            (1, 2, 1.5, -0.87, 4.5),
            (1, 2, 1.0, -1.73, 4.5),
            (2, 3, -0.5, 0.87, 0.0),
        ],
    )
}

fn chain(c: &Config) -> Stage {
    field(
        c,
        1,
        &[
            (0, 1, 0.0, 0.0, 1.0),
            (0, 1, 1.0, 0.0, 1.0),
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
    if beat(from, to, 0.6, 1.3) && to < 4.0 {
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
    launches(s, c, from, to, &[(3.8, -0.49), (5.6, 2.54)]);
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
    launches(s, c, from, to, &[(0.8, 0.0), (2.4, 4.2), (4.0, 2.1), (5.6, 5.24)]);
}

fn seeds(c: &Config) -> Stage {
    let mut s = field(c, 3, &[]);
    let mut rng = blob::Rng::new(11);
    s.game.field.scatter(&c.physics(), &mut rng, Vec2::ZERO, 24, 3, |rng| Value::pow2(1 + rng.below(3) as u32));
    for b in &mut s.game.field.blobs {
        b.cooldown = 1.0 + c.nova_cooldown * rng.unit() as f32;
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
    if beat(from, to, 0.8, 0.35) {
        for b in &mut s.game.field.blobs {
            b.value = b.value.doubled(1);
            s.born.insert(b.id, (Birth::Pop, s.time));
        }
    }
}

fn lone_group(c: &mut Config) {
    c.group_nova = true;
}

/// The burst is part of every nova, so alone, these leave out its other half.
fn only_wave(c: &mut Config) {
    lone_group(c);
    if c.zoo_alone {
        c.nova_flash = 0.0;
    }
}

fn only_flash(c: &mut Config) {
    lone_group(c);
    if c.zoo_alone {
        c.nova_wave = 0.0;
    }
}

/// Two of a group about to become its last blob, among a few of another.
fn nova(c: &Config) -> Stage {
    let mut s = field(
        c,
        2,
        &[
            (0, 3, -0.5, 0.0, 1.0),
            (0, 3, 0.5, 0.0, 1.0),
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
            (0, 12, -0.5, 0.0, 1.0),
            (0, 12, 0.5, 0.0, 1.0),
            (1, 12, 0.0, 0.87, 4.4),
            (1, 12, 1.0, 0.87, 4.4),
            (1, 12, 0.5, 1.73, 4.4),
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
    shows: Shows,
    tweak: fn(&mut Config),
    start: fn(&Config) -> Stage,
    play: fn(&mut Stage, &Config, f32, f32),
) -> Exhibit {
    Exhibit { name, note, reach, shows, tweak, start, play }
}

const fn a_nova(name: &'static str, note: &'static str, shows: Shows) -> Exhibit {
    exhibit(name, note, Reach::Rim(1.3), shows, lone_group, nova, watch)
}

const fn an_exclusion(name: &'static str, note: &'static str, shows: Shows) -> Exhibit {
    exhibit(name, note, Reach::Rim(1.35), shows, floor_rises, exclusion, watch)
}

const fn an_overflow(name: &'static str, note: &'static str, shows: Shows) -> Exhibit {
    exhibit(name, note, Reach::Rim(1.7), shows, adrift, strays, watch)
}

/// Every card, by section, in the order the page shows them.
pub const SECTIONS: &[(&str, &[Exhibit])] = &[
    (
        "Merging",
        &[
            exhibit("Merge", "Fuse, pop, splash, points", Reach::Pairs(2.6), PLAIN, as_is, merges, watch),
            exhibit("Goo", "Identical blobs flow together", Reach::Pairs(3.0), PLAIN, as_is, goo, stir),
            exhibit("Big merge", "Five at once, then three", Reach::Pairs(2.6), PLAIN, as_is, big_merge, watch),
            exhibit("Chain", "The combo climbs", Reach::Pairs(2.4), PLAIN, as_is, chain, watch),
            exhibit(
                "Bonds",
                "Tethers, when m is 3",
                Reach::Rim(1.3),
                Shows::One(&["show_bonds"]),
                bonded,
                bonds,
                third_ones,
            ),
        ],
    ),
    (
        "Blobs",
        &[
            exhibit("Launch", "The jolt lands before the merge", Reach::Ring, PLAIN, as_is, clump, volley),
            exhibit("Seeds", "They grow in from the centre", Reach::Rim(1.3), PLAIN, as_is, seeds, watch),
            exhibit("Glimmer", "On the peak", Reach::Pairs(1.5), Shows::One(&["glimmer"]), as_is, peak, watch),
            exhibit("Values", "Each group's colours, doubling", Reach::Pairs(1.9), PLAIN, on_show, values, double),
        ],
    ),
    (
        "Nova",
        &[
            a_nova("Everything together", "All of the nova flair", NOVA),
            a_nova("Burst", "Shockwave, droplets, new seeds", PLAIN),
            a_nova("Freeze frame", "The moment before the burst", Shows::One(&["nova_freeze"])),
            a_nova("Glow", "The last blob gathers light", Shows::One(&["nova_glow", "nova_freeze"])),
            a_nova("Dim", "The rest of the field steps back", Shows::One(&["nova_dim", "nova_freeze"])),
            a_nova("Rays", "They grow through the freeze", Shows::One(&["nova_rays", "nova_freeze"])),
            exhibit(
                "Shockwave",
                "Out from the last blob",
                Reach::Rim(1.3),
                Shows::One(&["nova_wave"]),
                only_wave,
                nova,
                watch,
            ),
            exhibit(
                "Flash",
                "Where the last blob was",
                Reach::Rim(1.3),
                Shows::One(&["nova_flash"]),
                only_flash,
                nova,
                watch,
            ),
            a_nova("Glints", "Thrown by the burst", Shows::One(&["nova_sparks"])),
            a_nova("Shake", "With the burst", Shows::One(&["nova_shake"])),
        ],
    ),
    (
        "Exclusion",
        &[
            an_exclusion("Everything together", "All of the exclusion flair", EXCLUSION),
            an_exclusion("Leaving", "They grey out and deflate", PLAIN),
            an_exclusion("Freeze frame", "On the blobs about to leave", Shows::One(&["exclude_freeze"])),
            an_exclusion("Dim", "All but the ones leaving", Shows::One(&["exclude_dim", "exclude_freeze"])),
            an_exclusion("Flash", "On each blob leaving", Shows::One(&["exclude_flash", "exclude_freeze"])),
            an_exclusion("Cross-out", "A stroke through each", Shows::One(&["exclude_strike", "exclude_freeze"])),
            an_exclusion("Shards", "In the blob's own colour", Shows::One(&["exclude_shards"])),
            an_exclusion("Shake", "Once, however many leave", Shows::One(&["exclude_shake"])),
            an_exclusion("Name", "The value that left the pool", Shows::One(&["exclude_label"])),
        ],
    ),
    (
        "Overflow",
        &[
            an_overflow("Everything together", "All of the warning, to the end", WARNING),
            an_overflow("Closing ring", "It lands as the grace runs out", Shows::One(&["warn_ring"])),
            an_overflow("Edge glow", "Around the whole screen", Shows::One(&["warn_edge"])),
            an_overflow("Countdown", "The last seconds", Shows::One(&["warn_count"])),
        ],
    ),
];
