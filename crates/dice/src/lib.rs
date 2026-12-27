//! Dice Merge rules, as defined by the Dice Merge abstract specification.
//! Pure Rust: no rendering or platform dependencies (see CLAUDE.md).
//!
//! The entities are [`Die`], [`Board`], [`Cluster`], the slots and the score,
//! all held by [`Game`]. The player's capabilities are [`Game::rotate`] and
//! [`Game::place`]; the system's, Merge and Spawn, run inside `place`, which
//! returns the turn as a timeline of [`Step`]s for presentation to animate.
//! Every policy constant lives in [`Rules`].

mod board;
mod cluster;
mod game;
mod rng;

pub use board::{Board, Die, Dir, Move, Pos};
pub use cluster::{Cluster, base_odds, ceiling, size_weights, value_odds};
pub use game::{Game, Merge, PlaceError, Step, Turn};

/// A way to play: a preset of the board's shape, gravity and the largest
/// cluster Spawn draws. Every other rule is shared.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Mode {
    /// The standard game: 5 × 5, no gravity, clusters of 1 to 3.
    Packed,
    /// 4 × 4, gravity up, clusters of 1 or 2.
    Stacked,
    /// Board width and height, gravity and the largest cluster, each set on its own.
    Custom,
}

impl Mode {
    pub const ALL: [Mode; 3] = [Mode::Packed, Mode::Stacked, Mode::Custom];

    /// A short lowercase name, for saves and keys.
    pub fn name(self) -> &'static str {
        match self {
            Mode::Packed => "packed",
            Mode::Stacked => "stacked",
            Mode::Custom => "custom",
        }
    }

    pub fn from_name(name: &str) -> Option<Mode> {
        Mode::ALL.into_iter().find(|m| m.name() == name.trim())
    }
}

/// Which die of a neighborhood the merged die lands on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Survivor {
    /// The spec's rule.
    Youngest,
    /// The spec's open experiment.
    Oldest,
}

/// Every policy constant. `Default` is the shipped set.
#[derive(Clone, Debug, PartialEq)]
pub struct Rules {
    /// Board: W, the number of columns.
    pub width: usize,
    /// Board: H, the number of rows.
    pub height: usize,
    /// Mass law: b in mass(v) = b^(v−1).
    pub base: f64,
    /// Threshold: m, the fewest dice a neighborhood merges with.
    pub threshold: usize,
    /// Yield: score gained per unit of released mass.
    pub score_per_mass: f64,
    /// Gravity: off, or the direction dice fall.
    pub gravity: Option<Dir>,
    /// Spawn distribution: the average number of dice in a cluster, 1 to 3.
    pub cluster_size: f64,
    /// Spawn distribution: how much sizes vary around that average. 0 deals
    /// only the sizes next to it; 1 spreads over every size as evenly as the
    /// average allows.
    pub size_variety: f64,
    /// Spawn distribution: the largest cluster drawn (1 to 3). Larger sizes
    /// are dropped, which lowers the average.
    pub largest: usize,
    /// Spawn distribution: how likely each value is next to the one below it,
    /// r in P(v) ∝ r^(v−1). At 1 every value is equally likely; past 1, higher
    /// values come more often than lower ones.
    pub value_ratio: f64,
    /// Spawn distribution: how far the odds follow the board instead. 0 is the
    /// ratio alone; at 1 a value that's half the board's dice is half the
    /// spawns.
    pub board_match: f64,
    /// Spawn distribution: how far below the board's largest value spawns stop.
    /// 0 lets a spawn match the largest die but never pass it; the limit is
    /// never below 2.
    pub headroom: u32,
    /// Spawn distribution: the share of clusters that are all one value. The
    /// variety rules shape the rest.
    pub uniformity: f64,
    /// Spawn distribution, variety: no value repeats within a cluster.
    pub no_repeat: bool,
    /// Spawn distribution, variety: a 3-cell cluster holds exactly one pair.
    /// Overrides `no_repeat`.
    pub one_pair: bool,
    /// Supply: how many clusters are on offer at once. Any may be placed, and
    /// a placed one's slot is restocked with a fresh spawn.
    pub slots: usize,
    /// Supply: each cluster on offer leads with a different value, as far as
    /// there are values to go round.
    pub distinct_slots: bool,
    /// Survivor: youngest (the rule) or oldest (the open experiment).
    pub survivor: Survivor,
}

impl Default for Rules {
    fn default() -> Self {
        Self {
            width: 5,
            height: 5,
            base: 2.0,
            threshold: 3,
            score_per_mass: 8.0,
            gravity: None,
            cluster_size: 1.7,
            size_variety: 0.74,
            largest: 3,
            value_ratio: 0.5,
            board_match: 0.35,
            headroom: 1,
            uniformity: 0.0,
            no_repeat: true,
            one_pair: true,
            slots: 2,
            distinct_slots: false,
            survivor: Survivor::Youngest,
        }
    }
}

impl Rules {
    /// Packed, the standard game: the shipped rules.
    pub fn packed() -> Self {
        Self::default()
    }

    /// Stacked: a smaller board, gravity up, and no 3-dice clusters.
    pub fn stacked() -> Self {
        Self { width: 4, height: 4, gravity: Some(Dir::Up), largest: 2, ..Self::default() }
    }

    /// Whether `other` needs a new game to take effect: the board's shape
    /// differs.
    pub fn restarts(&self, other: &Rules) -> bool {
        (self.width, self.height) != (other.width, other.height)
    }

    /// Mass law: mass(v) = b^(v−1). Scoring and animation weight both read
    /// from this one function.
    pub fn mass(&self, value: u32) -> f64 {
        self.base.powi(value as i32 - 1)
    }

    /// Yield: the mass a neighborhood of `n` dice of value `v` releases when
    /// it merges. Never negative.
    pub fn released(&self, n: usize, value: u32) -> f64 {
        (n as f64 * self.mass(value) - self.mass(value + 1)).max(0.0)
    }
}

#[cfg(test)]
mod tests;
