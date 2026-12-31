//! Every tunable, mirroring `blob::Physics`, except that pair spacing is set
//! relative to the blob, so the radius can change without the blobs
//! overlapping. `Default` holds the shipped values; paste Ethan's "Copy
//! values" here. "Standard" is `Physics::default()`, the old build's fluid;
//! "Spec fluid" is that tuned for the spec's launch; the rest are the old
//! build's other fluids, converted from its per-16 ms units: they set the
//! fluid, not the well or the launch.

use blob::{Physics, Rules};
use engine::{Curve, Schema, Tunable};

/// The panel's views (`Schema::views`), and where each is in the list.
const VIEWS: &[&str] = &["Play", "Implementation zoo"];
pub const PLAY: usize = 0;
pub const ZOO: usize = 1;

#[derive(Clone, PartialEq)]
pub struct Config {
    /// 0: bonded (m = 3), 1: unbonded (m = 2).
    pub mode: usize,
    pub radius: f32,
    /// Where a pair rests, centre to centre, × the diameter; sets σ.
    pub spacing: f32,
    pub epsilon: f32,
    pub cutoff: f32,
    pub max_force: f32,
    pub damping: f32,
    pub rest: f32,
    pub well: f32,
    pub well_radius: f32,
    pub well_curve: f32,
    pub centre_follow: f32,
    pub spring: f32,
    pub bond_rest: f32,
    pub touch: f32,
    pub merge_delay: f32,
    pub delay_clump: bool,
    pub chain_delay: f32,
    pub merge_hold: f32,
    pub merge_secs: f32,
    pub merge_brake: f32,
    pub merge_push: f32,
    pub ring: f32,
    pub rim: f32,
    pub launch_reach: f32,
    pub max_speed: f32,
    pub substeps: i32,
    pub show_bonds: bool,
    pub ceiling: i32,
    pub exclude: bool,
    pub grace_at: i32,
    pub slip_at: i32,
    pub slip_every: i32,
    pub group_at: i32,
    pub max_groups: i32,
    pub group_nova: bool,
    pub nova_cooldown: f32,
    pub falloff: f32,
    pub queue: i32,
    pub combo_launches: i32,
    pub nova_bonus: i32,
    pub nova_blobs: i32,
    pub grace: f32,
    /// Drawn size × the physical radius: touching blobs of different kinds
    /// show a gap.
    pub drawn: f32,
    /// Look: how far apart identical surfaces start to fuse, × radius.
    pub blend: f32,
    pub link_width: f32,
    /// Value colours: each group follows its palette slice (`palettes/<name>.tags`)
    /// dark to light and back as values double. Doublings from dark to light.
    pub ramp_half_period: f32,
    /// Blend smoothly along the slice, or step through palette colours only.
    pub ramp_smooth: bool,
    /// The spec box's saturation the slices are read at, as in the gallery.
    pub ramp_saturation: f32,
    /// How opaque the ramp lies over each group's base colour: 1 is the ramp
    /// alone, 0 the base alone.
    pub ramp_overlay: f32,
    /// Digit size: the number fits the blob's circle shrunk by this × the
    /// radius (0 nearly touches the edge), and never grows past `digit_max`
    /// × the radius, so short numbers don't swamp their blob.
    pub digit_padding: f32,
    pub digit_max: f32,
    /// The digits' outline and hard drop shadow: opacity (0 is off), and
    /// size × the digit height. The shadow shifts on both axes, + is right and
    /// down.
    pub digit_outline: f32,
    pub digit_outline_width: f32,
    pub digit_shadow: f32,
    pub digit_shadow_x: f32,
    pub digit_shadow_y: f32,
    pub glimmer: bool,
    pub glimmer_period: f32,
    pub glimmer_strength: f32,
    pub sparkles: i32,
    pub glint_rate: f32,
    pub wobble: f32,
    /// How fast the wobble swings, rad/s, and dies down, 1/s.
    pub wobble_speed: f32,
    pub wobble_decay: f32,
    /// How a seed grows in.
    pub seed_curve: Curve,
    /// The next blob, waiting beside the launcher on its ring: its size, how far
    /// along the ring it sits, and how long it takes to roll in, s.
    pub next_size: f32,
    pub next_along: f32,
    pub next_roll: f32,
    pub roll_curve: Curve,
    /// Opacity of a merge's splash ring, and of the points rising from it.
    pub merge_ring: f32,
    pub ring_curve: Curve,
    pub merge_points: f32,
    /// How far out from a merge its points start, away from the field's
    /// centre, and how much further they drift.
    pub points_out: f32,
    pub points_drift: f32,
    pub points_curve: Curve,
    /// The pool's blobs under the score: their diameter in ems, and opacity
    /// (0 hides them and gives their room back).
    pub pool_size: f32,
    pub pool_opacity: f32,
    /// The overflow warning waits this long, so a launch crossing in from the
    /// ring doesn't set it off.
    pub warn_after: f32,
    /// The ring closing on a blob outside the rim: opacity (0 is off), where
    /// it starts × the blob, and its width × the blob.
    pub warn_ring: f32,
    pub warn_ring_size: f32,
    pub warn_ring_width: f32,
    /// The screen edges' glow: opacity (0 is off) and reach in ems.
    pub warn_edge: f32,
    pub warn_edge_width: f32,
    /// The seconds left over the field: from when (0 is off), and opacity.
    pub warn_from: i32,
    pub warn_count: f32,
    /// Nova flair: how long the game freezes on one, how
    /// far everything else dims, the rays' opacity, how many glints it throws
    /// and how far the field shakes, in ems.
    pub nova_freeze: f32,
    pub nova_dim: f32,
    pub nova_rays: f32,
    /// The light the last blob gathers while frozen.
    pub nova_glow: f32,
    /// The burst every nova has: the flash where the last blob
    /// was, and the shockwave.
    pub nova_flash: f32,
    pub nova_wave: f32,
    pub wave_curve: Curve,
    pub nova_drops: i32,
    pub nova_name: f32,
    /// How far over the last blob the name is, of the screen's height.
    pub nova_name_up: f32,
    pub nova_sparks: i32,
    pub nova_shake: f32,
    /// Exclusion flair: the freeze, dim and shake as for a
    /// nova, a flash on each blob leaving, a stroke crossing it out, shards of
    /// its own colour, and a line naming the value that left the pool.
    pub exclude_freeze: f32,
    pub exclude_dim: f32,
    pub exclude_flash: f32,
    pub exclude_strike: f32,
    pub exclude_shards: i32,
    pub exclude_shake: f32,
    pub exclude_label: bool,
    /// How far over the top of the rim the value is named, of the screen's height.
    pub exclude_label_up: f32,
    /// The droplets every blob leaving has.
    pub exclude_drops: i32,
    /// The implementation zoo: how long each section plays before it restarts,
    /// how fast, and how narrow one may get before a row holds one fewer.
    pub zoo_loop: f32,
    pub zoo_speed: f32,
    pub zoo_card: f32,
}

/// Pairs rest at 2^(1/6) σ.
const REST: f32 = 1.122_462;

impl Default for Config {
    /// Ethan's first round on Spec fluid (2026-10-24), with the blobs grown to
    /// the old build's size against the ring: σ, ε and the force cap scaled
    /// with them so the fluid feels the same. Retuned 2026-10-26: a stronger,
    /// tighter well against settling jitter, and the minimal look.
    fn default() -> Self {
        Self {
            mode: 1,
            radius: 24.5,
            spacing: 0.94,
            epsilon: 295.0,
            cutoff: 2.5,
            max_force: 24_000.0,
            damping: 2.0,
            rest: 30.0,
            well: 2420.0,
            well_radius: 550.0,
            centre_follow: 0.5,
            spring: 9.5,
            bond_rest: 1.05,
            touch: 1.2,
            merge_delay: 0.42,
            delay_clump: true,
            chain_delay: 0.3,
            merge_hold: 2.4,
            merge_secs: 0.28,
            merge_push: 150.0,
            ring: 195.0,
            rim: 120.0,
            launch_reach: 1.4,
            max_speed: 3000.0,
            substeps: 4,
            show_bonds: true,
            drawn: 0.83,
            blend: 1.5,
            wobble: 0.5,
            glimmer_period: 4.2,
            glimmer_strength: 0.8,
            sparkles: 1,
            // Ethan's look pass, 2026-12-07; ramp over base 0.5 on 2026-12-13.
            ramp_overlay: 0.5,
            digit_outline: 0.8,
            digit_outline_width: 0.045,
            digit_shadow_x: 0.055,
            digit_shadow_y: 0.045,
            // Ethan's pick of the flair in the implementation zoo, 2026-12-28.
            nova_freeze: 0.32,
            nova_flash: 0.0,
            nova_shake: 0.3,
            nova_drops: 40,
            exclude_freeze: 0.2,
            exclude_strike: 0.8,
            exclude_drops: 40,
            exclude_shards: 16,
            exclude_shake: 0.15,
            exclude_label: true,
            ..Self::from_physics(Physics::default())
        }
    }
}

impl Config {
    /// A config from a physics set, with the spec's rules.
    fn from_physics(p: Physics) -> Self {
        let r = Rules::default();
        Self {
            mode: if p.m == 2 { 1 } else { 0 },
            radius: p.radius,
            spacing: p.sigma * REST / (2.0 * p.radius),
            epsilon: p.epsilon,
            cutoff: p.cutoff,
            max_force: p.max_force,
            damping: p.damping,
            rest: p.rest,
            well: p.well,
            well_radius: p.well_radius,
            well_curve: p.well_curve,
            centre_follow: p.centre_follow,
            spring: p.spring,
            bond_rest: p.bond_rest,
            touch: p.touch,
            merge_delay: p.merge_delay,
            delay_clump: p.delay_clump,
            chain_delay: p.chain_delay,
            merge_hold: p.merge_hold,
            merge_secs: p.merge_secs,
            merge_brake: p.merge_brake,
            merge_push: p.merge_push,
            ring: p.ring,
            rim: p.rim,
            launch_reach: p.launch_reach,
            max_speed: p.max_speed,
            substeps: p.substeps as i32,
            show_bonds: true,
            drawn: 0.9,
            blend: 0.5,
            link_width: 0.34,
            ramp_half_period: 20.0,
            ramp_smooth: true,
            ramp_saturation: 0.85,
            ramp_overlay: 1.0,
            digit_padding: 0.08,
            digit_max: 0.97,
            digit_outline: 0.0,
            digit_outline_width: 0.06,
            digit_shadow: 0.8,
            digit_shadow_x: 0.065,
            digit_shadow_y: 0.065,
            glimmer: true,
            glimmer_period: 3.2,
            glimmer_strength: 0.6,
            sparkles: 3,
            glint_rate: 0.6,
            wobble: 0.22,
            wobble_speed: 22.0,
            wobble_decay: 7.0,
            // A little overshoot.
            seed_curve: Curve::new(4.7, 0.0),
            next_size: 0.7,
            next_along: 1.8,
            next_roll: 0.18,
            roll_curve: Curve::SETTLE,
            merge_ring: 0.35,
            ring_curve: Curve::SETTLE,
            merge_points: 1.0,
            points_out: 1.3,
            points_drift: 1.0,
            points_curve: Curve::SETTLE,
            pool_size: 1.75,
            pool_opacity: 1.0,
            warn_after: 1.0,
            warn_ring: 0.9,
            warn_ring_size: 2.6,
            warn_ring_width: 0.1,
            warn_edge: 0.45,
            warn_edge_width: 5.0,
            warn_from: 3,
            warn_count: 0.45,
            nova_freeze: 0.0,
            nova_dim: 0.0,
            nova_rays: 0.0,
            nova_glow: 0.0,
            nova_flash: 0.8,
            nova_wave: 0.7,
            wave_curve: Curve::SETTLE,
            nova_drops: 22,
            nova_name: 1.0,
            nova_name_up: 0.2,
            nova_sparks: 0,
            nova_shake: 0.0,
            exclude_freeze: 0.0,
            exclude_dim: 0.0,
            exclude_flash: 0.0,
            exclude_strike: 0.0,
            exclude_shards: 0,
            exclude_shake: 0.0,
            exclude_label: false,
            exclude_label_up: 0.2,
            exclude_drops: 5,
            zoo_loop: 4.5,
            zoo_speed: 1.0,
            zoo_card: 19.0,
            ceiling: r.ceiling as i32,
            exclude: r.exclude,
            grace_at: r.grace_at as i32,
            slip_at: r.slip_at as i32,
            slip_every: r.slip_every as i32,
            group_at: r.group_at as i32,
            max_groups: r.max_groups as i32,
            group_nova: r.group_nova,
            nova_cooldown: r.nova_cooldown,
            falloff: r.falloff as f32,
            queue: r.queue as i32,
            combo_launches: r.combo_launches as i32,
            nova_bonus: r.nova_bonus as i32,
            nova_blobs: r.nova_blobs as i32,
            grace: r.grace,
        }
    }

    /// The shipped game with every feature still being tried switched on. New
    /// features ship off and are turned on here until Ethan calls them done.
    pub fn in_dev() -> Self {
        Self {
            nova_dim: 0.6,
            nova_rays: 0.55,
            nova_glow: 1.0,
            nova_flash: 0.8,
            nova_sparks: 26,
            exclude_dim: 0.45,
            exclude_flash: 0.8,
            ..Self::default()
        }
    }

    pub fn rules(&self) -> Rules {
        Rules {
            ceiling: self.ceiling.max(1) as u32,
            exclude: self.exclude,
            grace_at: self.grace_at.max(1) as u32,
            slip_at: self.slip_at.max(1) as u32,
            slip_every: self.slip_every.max(1) as u32,
            group_at: self.group_at.max(1) as u32,
            max_groups: self.max_groups.clamp(1, blob::GROUPS as i32) as u8,
            group_nova: self.group_nova,
            nova_cooldown: self.nova_cooldown.max(0.0),
            falloff: self.falloff as f64,
            queue: self.queue.max(1) as usize,
            combo_launches: self.combo_launches.max(1) as usize,
            nova_bonus: self.nova_bonus.max(0) as u64,
            nova_blobs: self.nova_blobs.max(1) as usize,
            grace: self.grace,
        }
    }

    pub fn physics(&self) -> Physics {
        Physics {
            m: if self.mode == 1 { 2 } else { 3 },
            radius: self.radius,
            sigma: self.spacing * 2.0 * self.radius / REST,
            epsilon: self.epsilon,
            cutoff: self.cutoff,
            max_force: self.max_force,
            damping: self.damping,
            rest: self.rest,
            well: self.well,
            well_radius: self.well_radius,
            well_curve: self.well_curve,
            centre_follow: self.centre_follow,
            spring: self.spring,
            bond_rest: self.bond_rest,
            touch: self.touch,
            merge_delay: self.merge_delay,
            delay_clump: self.delay_clump,
            chain_delay: self.chain_delay,
            merge_hold: self.merge_hold,
            merge_secs: self.merge_secs,
            merge_brake: self.merge_brake,
            merge_push: self.merge_push,
            ring: self.ring,
            rim: self.rim,
            launch_reach: self.launch_reach,
            max_speed: self.max_speed,
            substeps: self.substeps.max(1) as u32,
        }
    }

    /// An old-build fluid preset, from its per-16 ms values.
    #[allow(clippy::too_many_arguments)]
    fn fluid(
        epsilon: f32,
        sigma: f32,
        cutoff: f32,
        max_force: f32,
        substeps: i32,
        keep: f32,
        spring: f32,
        merge: f32,
    ) -> Self {
        const FRAME: f32 = 0.016;
        let standard = Physics::default();
        Self {
            epsilon: epsilon / FRAME,
            spacing: sigma * REST / (2.0 * standard.radius),
            cutoff,
            max_force: max_force / FRAME,
            substeps,
            damping: -keep.ln() / FRAME,
            spring: spring / FRAME,
            merge_secs: merge,
            ..Self::from_physics(standard)
        }
    }
}

impl Tunable for Config {
    const KEY: &'static str = "blob";

    fn schema(s: &mut Schema<Self>) {
        s.views(VIEWS);
        s.group("Rules")
            .choice("mode", "Merge size m", &["Bonded (3)", "Unbonded (2)"], |c| &mut c.mode)
            .int("ceiling", "Pool ceiling at least", "", 1..=1024, |c| &mut c.ceiling)
            .toggle("exclude", "Exclude blobs below the pool", |c| &mut c.exclude)
            .float("falloff", "Draw falloff per step up", "×", 0.5..=4.0, 0.01, |c| &mut c.falloff)
            .int("queue", "Queue length", "", 1..=6, |c| &mut c.queue)
            .int("combo_launches", "Combo counts over", "launches", 1..=20, |c| &mut c.combo_launches)
            .int("nova_bonus", "Nova bonus", "points", 0..=100_000, |c| &mut c.nova_bonus)
            .int("nova_per_group", "Nova seeds per group", "blobs", 1..=100, |c| &mut c.nova_blobs)
            .float("nova_cooldown", "Nova seeds wait up to", "s", 0.0..=30.0, 0.1, |c| &mut c.nova_cooldown)
            .toggle("group_nova", "Nova when one of a group is left", |c| &mut c.group_nova)
            .float("grace", "Grace outside the rim", "s", 0.5..=60.0, 0.1, |c| &mut c.grace);
        s.group("Difficulty")
            .int("grace_at", "Pool floor rises from peak", "2^n", 2..=64, |c| &mut c.grace_at)
            .int("slip_at", "Pool grows again from peak", "2^n", 2..=64, |c| &mut c.slip_at)
            .int("slip_every", "Pool grows every", "doublings", 1..=20, |c| &mut c.slip_every)
            .int("group_at", "New group at peak (era end)", "2^n", 3..=64, |c| &mut c.group_at)
            .int("max_groups", "Groups at most", "", 1..=blob::GROUPS as i32, |c| &mut c.max_groups);
        s.group("Cohesion (Lennard-Jones)")
            .float("epsilon", "Cohesion strength ε", "u²/s²", 0.0..=5000.0, 5.0, |c| &mut c.epsilon)
            .float("spacing", "Pair spacing", "× diameter", 0.5..=2.0, 0.01, |c| &mut c.spacing)
            .float("cutoff", "Range", "× σ", 1.0..=10.0, 0.1, |c| &mut c.cutoff)
            .float("max_force", "Force cap per pair", "u/s²", 1000.0..=2_000_000.0, 1000.0, |c| &mut c.max_force);
        s.group("Motion")
            .float("damping", "Damping", "1/s", 0.0..=60.0, 0.1, |c| &mut c.damping)
            .float("rest", "Rest friction", "u/s²", 0.0..=2000.0, 1.0, |c| &mut c.rest)
            .float("max_speed", "Speed cap", "u/s", 100.0..=50_000.0, 100.0, |c| &mut c.max_speed)
            .int("substeps", "Substeps per step", "", 1..=16, |c| &mut c.substeps);
        s.group("Well")
            .float("well", "Pull at full strength", "u/s²", 0.0..=5000.0, 10.0, |c| &mut c.well)
            .float("well_radius", "Distance where the pull saturates", "u", 10.0..=1500.0, 10.0, |c| &mut c.well_radius)
            .float("well_curve", "Pull curve", "", 0.0..=6.0, 0.05, |c| &mut c.well_curve)
            .about(
                "At 1 the pull grows evenly with distance. Higher leaves the middle looser, lower pulls harder there, \
                 and 0 pulls the same everywhere.",
            )
            .float("centre_follow", "Centre follows the blobs", "1/s", 0.0..=30.0, 0.1, |c| &mut c.centre_follow);
        s.group("Bonds")
            .float("spring", "Bond spring", "1/s²", 0.0..=500.0, 0.5, |c| &mut c.spring)
            .float("bond_rest", "Bond rest length", "× diameter", 0.5..=3.0, 0.01, |c| &mut c.bond_rest)
            .float("touch", "Touch distance", "× diameter", 0.8..=2.0, 0.01, |c| &mut c.touch)
            .toggle("show_bonds", "Show bonds", |c| &mut c.show_bonds);
        s.group("Merging")
            .float("merge_delay", "Delay after a launch lands", "s", 0.0..=2.0, 0.01, |c| &mut c.merge_delay)
            .toggle("delay_clump", "Delay holds the whole clump", |c| &mut c.delay_clump)
            .float("chain_delay", "Chain delay after a merge", "s", 0.0..=3.0, 0.01, |c| &mut c.chain_delay)
            .float("merge_hold", "Ricochet hold during a delay", "× touch", 1.0..=6.0, 0.05, |c| &mut c.merge_hold)
            .float("merge_secs", "Convergence time", "s", 0.02..=3.0, 0.01, |c| &mut c.merge_secs)
            .float("merge_brake", "Convergence braking", "×", 0.0..=4.0, 0.05, |c| &mut c.merge_brake)
            .about("At 0 merging blobs only speed up, until they slam together. At 1 they settle into each other.")
            .float("merge_push", "Push on neighbours", "u/s", 0.0..=3000.0, 10.0, |c| &mut c.merge_push);
        s.group("Field")
            .float("radius", "Blob radius", "u", 4.0..=60.0, 0.5, |c| &mut c.radius)
            .float("ring", "Launcher ring radius", "u", 100.0..=600.0, 5.0, |c| &mut c.ring)
            .float("rim", "Rim radius", "u", 50.0..=600.0, 5.0, |c| &mut c.rim)
            .float("launch_reach", "Launch reach", "× ring", 0.0..=3.0, 0.05, |c| &mut c.launch_reach);
        s.group("Look")
            .float("drawn", "Drawn size", "× radius", 0.5..=1.5, 0.01, |c| &mut c.drawn)
            .float("blend", "Goo blend", "× radius", 0.0..=2.0, 0.01, |c| &mut c.blend)
            .float("link_width", "Bond tether width", "× radius", 0.0..=1.0, 0.01, |c| &mut c.link_width)
            .float("wobble", "Merge pop wobble", "× size", 0.0..=1.0, 0.01, |c| &mut c.wobble)
            .float("wobble_speed", "Wobble speed", "rad/s", 0.0..=120.0, 1.0, |c| &mut c.wobble_speed)
            .float("wobble_decay", "Wobble dies down", "1/s", 1.0..=60.0, 0.5, |c| &mut c.wobble_decay)
            .curve(
                ["seed_start", "seed_end"],
                ["Seed start speed", "Seed end speed"],
                |c| &mut c.seed_curve.start,
                |c| &mut c.seed_curve.end,
            )
            .float("merge_ring", "Merge splash ring", "opacity", 0.0..=1.0, 0.01, |c| &mut c.merge_ring)
            .curve(
                ["ring_start", "ring_end"],
                ["Ring start speed", "Ring end speed"],
                |c| &mut c.ring_curve.start,
                |c| &mut c.ring_curve.end,
            )
            .float("merge_points", "Points scored", "opacity", 0.0..=1.0, 0.01, |c| &mut c.merge_points)
            .float("points_out", "Points out from the merge", "× radius", -4.0..=12.0, 0.05, |c| &mut c.points_out)
            .float("points_drift", "Points drift further", "× radius", -4.0..=12.0, 0.05, |c| &mut c.points_drift)
            .curve(
                ["points_start", "points_end"],
                ["Points start speed", "Points end speed"],
                |c| &mut c.points_curve.start,
                |c| &mut c.points_curve.end,
            );
        s.group("Next blob")
            .float("next_size", "Size", "× launcher blob", 0.0..=1.5, 0.01, |c| &mut c.next_size)
            .float("next_along", "Distance along the ring", "× radius", -8.0..=8.0, 0.05, |c| &mut c.next_along)
            .float("next_roll", "Rolls in over", "s", 0.0..=2.0, 0.01, |c| &mut c.next_roll)
            .curve(
                ["roll_start", "roll_end"],
                ["Roll start speed", "Roll end speed"],
                |c| &mut c.roll_curve.start,
                |c| &mut c.roll_curve.end,
            );
        s.group("Pool display").float("pool_size", "Size", "em", 0.5..=6.0, 0.05, |c| &mut c.pool_size).float(
            "pool_opacity",
            "Opacity",
            "",
            0.0..=1.0,
            0.01,
            |c| &mut c.pool_opacity,
        );
        s.group("Value colours")
            .float("ramp_half_period", "Dark to light over", "doublings", 0.5..=64.0, 0.1, |c| &mut c.ramp_half_period)
            .toggle("ramp_smooth", "Blend between palette colours", |c| &mut c.ramp_smooth)
            .float("ramp_saturation", "Slice saturation", "×", 0.05..=1.0, 0.01, |c| &mut c.ramp_saturation)
            .float("ramp_overlay", "Ramp over base colour", "opacity", 0.0..=1.0, 0.01, |c| &mut c.ramp_overlay);
        s.group("Digits")
            .float("digit_padding", "Padding", "× radius", -0.3..=0.9, 0.01, |c| &mut c.digit_padding)
            .float("digit_max", "Largest size", "× radius", 0.1..=3.0, 0.01, |c| &mut c.digit_max)
            .float("digit_outline", "Outline", "opacity", 0.0..=1.0, 0.01, |c| &mut c.digit_outline)
            .float("digit_outline_width", "Outline width", "× digit", 0.0..=0.12, 0.005, |c| {
                &mut c.digit_outline_width
            })
            .float("digit_shadow", "Shadow", "opacity", 0.0..=1.0, 0.01, |c| &mut c.digit_shadow)
            .float("digit_shadow_x", "Shadow shift right", "× digit", -0.4..=0.4, 0.005, |c| &mut c.digit_shadow_x)
            .float("digit_shadow_y", "Shadow shift down", "× digit", -0.4..=0.4, 0.005, |c| &mut c.digit_shadow_y);
        s.group("Glimmer (peak blobs)")
            .toggle("glimmer", "Glimmer", |c| &mut c.glimmer)
            .float("glimmer_period", "Sheen every", "s", 0.3..=20.0, 0.1, |c| &mut c.glimmer_period)
            .float("glimmer_strength", "Sheen and glint strength", "", 0.0..=1.0, 0.01, |c| &mut c.glimmer_strength)
            .int("sparkles", "Glints per blob", "", 0..=12, |c| &mut c.sparkles)
            .float("glint_rate", "Glint frequency", "per s", 0.05..=8.0, 0.05, |c| &mut c.glint_rate);
        s.group("Overflow warning")
            .float("warn_after", "Warning starts after", "s", 0.0..=20.0, 0.05, |c| &mut c.warn_after)
            .float("warn_ring", "Closing ring", "opacity", 0.0..=1.0, 0.01, |c| &mut c.warn_ring)
            .float("warn_ring_size", "Ring starts at", "× blob", 1.0..=8.0, 0.05, |c| &mut c.warn_ring_size)
            .float("warn_ring_width", "Ring width", "× blob", 0.01..=0.6, 0.01, |c| &mut c.warn_ring_width)
            .float("warn_edge", "Screen edge glow", "opacity", 0.0..=1.0, 0.01, |c| &mut c.warn_edge)
            .float("warn_edge_width", "Screen edge reach", "em", 0.5..=30.0, 0.25, |c| &mut c.warn_edge_width)
            .int("warn_from", "Count down from", "s", 0..=20, |c| &mut c.warn_from)
            .float("warn_count", "Countdown", "opacity", 0.0..=1.0, 0.01, |c| &mut c.warn_count);
        s.group("Nova flair")
            .float("nova_freeze", "Freeze frame", "s", 0.0..=3.0, 0.01, |c| &mut c.nova_freeze)
            .float("nova_dim", "Dim everything else", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_dim)
            .float("nova_glow", "Glow while frozen", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_glow)
            .float("nova_flash", "Burst flash", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_flash)
            .float("nova_wave", "Shockwave", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_wave)
            .curve(
                ["wave_start", "wave_end"],
                ["Shockwave start speed", "Shockwave end speed"],
                |c| &mut c.wave_curve.start,
                |c| &mut c.wave_curve.end,
            )
            .int("nova_drops", "Droplets", "", 0..=200, |c| &mut c.nova_drops)
            .float("nova_name", "Name and bonus", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_name)
            .float("nova_name_up", "Name moved up", "of screen", -0.5..=1.0, 0.01, |c| &mut c.nova_name_up)
            .float("nova_rays", "Rays", "opacity", 0.0..=1.0, 0.01, |c| &mut c.nova_rays)
            .int("nova_sparks", "Glints thrown", "", 0..=200, |c| &mut c.nova_sparks)
            .float("nova_shake", "Shake", "em", 0.0..=5.0, 0.05, |c| &mut c.nova_shake);
        s.group("Exclusion flair")
            .float("exclude_freeze", "Freeze frame", "s", 0.0..=3.0, 0.01, |c| &mut c.exclude_freeze)
            .float("exclude_dim", "Dim everything else", "opacity", 0.0..=1.0, 0.01, |c| &mut c.exclude_dim)
            .float("exclude_flash", "Flash", "opacity", 0.0..=1.0, 0.01, |c| &mut c.exclude_flash)
            .float("exclude_strike", "Cross-out stroke", "opacity", 0.0..=1.0, 0.01, |c| &mut c.exclude_strike)
            .int("exclude_drops", "Droplets per blob", "", 0..=60, |c| &mut c.exclude_drops)
            .int("exclude_shards", "Shards per blob", "", 0..=60, |c| &mut c.exclude_shards)
            .float("exclude_shake", "Shake", "em", 0.0..=5.0, 0.05, |c| &mut c.exclude_shake)
            .toggle("exclude_label", "Name the value that left", |c| &mut c.exclude_label)
            .float("exclude_label_up", "Name moved up", "of screen", -0.5..=1.0, 0.01, |c| &mut c.exclude_label_up);
        s.group("Implementation zoo")
            .float("zoo_loop", "Restart every", "s", 0.5..=60.0, 0.5, |c| &mut c.zoo_loop)
            .float("zoo_speed", "Speed", "×", 0.02..=8.0, 0.01, |c| &mut c.zoo_speed)
            .float("zoo_card", "Section width at least", "em", 5.0..=60.0, 0.5, |c| &mut c.zoo_card);
    }

    fn presets() -> Vec<(&'static str, Self)> {
        vec![
            ("In-dev", Self::in_dev()),
            ("Standard", Self::from_physics(Physics::default())),
            // Tuned for the spec's launch, where a launched blob feels the same
            // fluid as the clump: lighter damping so it visibly travels (about
            // 0.4 s to contact), a well that gathers strays in about a second,
            // and gentler caps. Measured with `cargo run -p blob --example feel`.
            (
                "Spec fluid",
                Self {
                    damping: 2.0,
                    well: 1200.0,
                    max_force: 20_000.0,
                    max_speed: 3000.0,
                    touch: 1.2,
                    launch_reach: 0.9,
                    ..Self::from_physics(Physics::default())
                },
            ),
            ("Light / Flowey", Self::fluid(1.2, 38.0, 2.0, 1200.0, 3, 0.94, 0.05, 0.16)),
            ("Thick Liquid", Self::fluid(9.0, 34.0, 3.5, 3000.0, 4, 0.72, 0.22, 0.34)),
            ("Clay Clumps", Self::fluid(18.0, 31.0, 1.8, 6000.0, 6, 0.55, 0.55, 0.5)),
        ]
    }
}
