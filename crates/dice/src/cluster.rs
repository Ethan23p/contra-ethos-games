//! Clusters: the 1–3-die polyominoes on offer, and Spawn, which draws them.

use crate::Rules;
use crate::board::{Board, Pos};
use crate::rng::Rng;

/// A polyomino of dice, as offsets from its top-left corner (the smallest x and
/// the smallest y are both 0), each with a value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Cluster {
    pub cells: Vec<(Pos, u32)>,
}

/// Every free polyomino of sizes 1 to 3, counted up to rotation: Spawn's
/// "uniform among that size's polyominoes" makes the I- and L-tromino equally
/// likely. Each spawn then turns its shape a random number of quarter-turns.
const SHAPES: [&[&[(i32, i32)]]; 3] =
    [&[&[(0, 0)]], &[&[(0, 0), (1, 0)]], &[&[(0, 0), (1, 0), (2, 0)], &[(0, 0), (0, 1), (1, 1)]]];

impl Cluster {
    pub fn len(&self) -> usize {
        self.cells.len()
    }

    pub fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    /// The value the cluster leads with: its pair's, or else its first die's.
    pub fn lead(&self) -> u32 {
        let count = |v: u32| self.cells.iter().filter(|c| c.1 == v).count();
        let mut lead = self.cells[0].1;
        for &(_, v) in &self.cells {
            if count(v) > count(lead) {
                lead = v;
            }
        }
        lead
    }

    /// Rotate: a clockwise quarter-turn on screen (y down).
    pub fn rotated(&self) -> Cluster {
        let mut c = Cluster { cells: self.cells.iter().map(|&(p, v)| (Pos::new(-p.y, p.x), v)).collect() };
        c.normalize();
        c
    }

    /// The cluster in all four rotations, starting with itself.
    pub fn rotations(&self) -> [Cluster; 4] {
        let r1 = self.rotated();
        let r2 = r1.rotated();
        let r3 = r2.rotated();
        [self.clone(), r1, r2, r3]
    }

    /// Board cells the dice would cover with cell `anchor` at `at`.
    pub fn cells_at(&self, anchor: usize, at: Pos) -> impl Iterator<Item = (Pos, u32)> + '_ {
        let origin = at - self.cells[anchor].0;
        self.cells.iter().map(move |&(p, v)| (origin + p, v))
    }

    fn normalize(&mut self) {
        let min_x = self.cells.iter().map(|c| c.0.x).min().unwrap_or(0);
        let min_y = self.cells.iter().map(|c| c.0.y).min().unwrap_or(0);
        for c in &mut self.cells {
            c.0 = c.0 - Pos::new(min_x, min_y);
        }
    }
}

/// Spawn: draw a size, a shape of that size, and a value for each cell, on
/// `board`. The leading value avoids the `taken` ones while others are left.
pub(crate) fn spawn(rules: &Rules, rng: &mut Rng, board: &Board, taken: &[u32]) -> Cluster {
    let size = rng.weighted(&size_weights(rules)) + 1;
    let shapes = SHAPES[size - 1];
    let shape = shapes[rng.below(shapes.len())];
    let values = roll_values(rules, rng, size, board, taken);
    let mut cluster = Cluster { cells: shape.iter().zip(values).map(|(&(x, y), v)| (Pos::new(x, y), v)).collect() };
    for _ in 0..rng.below(4) {
        cluster = cluster.rotated();
    }
    cluster
}

/// The chance of each cluster size, 1 to 3. Both ends of `size_variety` have
/// the average `cluster_size`, so every blend of them does too: at 0 the two
/// sizes either side of it, at 1 the most even spread, whose weights grow or
/// shrink by the same factor from each size to the next. Sizes above `largest`
/// are dropped; if nothing is left, every cluster is the largest.
pub fn size_weights(rules: &Rules) -> [f64; 3] {
    let mean = rules.cluster_size.clamp(1.0, 3.0);
    let near = [1.0, 2.0, 3.0].map(|size: f64| (1.0 - (size - mean).abs()).max(0.0));
    let even = if mean >= 3.0 {
        near
    } else {
        // The factor t that gives the average: (3−m)t² + (2−m)t + (1−m) = 0.
        let (a, b, c) = (3.0 - mean, 2.0 - mean, 1.0 - mean);
        let t = (-b + (b * b - 4.0 * a * c).sqrt()) / (2.0 * a);
        [1.0, t, t * t].map(|w| w / (1.0 + t + t * t))
    };
    let variety = rules.size_variety.clamp(0.0, 1.0);
    let mut w: [f64; 3] = std::array::from_fn(|i| near[i] + (even[i] - near[i]) * variety);
    let largest = rules.largest.clamp(1, 3);
    w[largest..].fill(0.0);
    if w.iter().all(|&w| w <= 1e-9) {
        w[largest - 1] = 1.0;
    }
    w
}

/// The highest value spawned on a board whose largest value is `top`: the top
/// less the headroom, and never below 2, so the variety rules can hold.
pub fn ceiling(rules: &Rules, top: u32) -> u32 {
    top.saturating_sub(rules.headroom).max(2)
}

/// The base odds, P(v) ∝ r^(v−1) for v in 1..=ceiling, indexed by v − 1.
/// (That's a power law in mass, whose exponent is −log_b r.)
pub fn base_odds(rules: &Rules, board: &Board) -> Vec<f64> {
    normalized((0..ceiling(rules, board.top())).map(|step| rules.value_ratio.powi(step as i32)).collect())
}

/// The spawn distribution: the base odds, blended by `board_match` toward each
/// value's share of the board's dice (counting those up to the ceiling).
pub fn value_odds(rules: &Rules, board: &Board) -> Vec<f64> {
    let base = base_odds(rules, board);
    let mut share = vec![0.0; base.len()];
    for (_, die) in board.dice() {
        if let Some(n) = share.get_mut(die.value as usize - 1) {
            *n += 1.0;
        }
    }
    if share.iter().all(|&n| n == 0.0) {
        return base;
    }
    let m = rules.board_match.clamp(0.0, 1.0);
    base.iter().zip(normalized(share)).map(|(b, s)| b + (s - b) * m).collect()
}

fn normalized(mut w: Vec<f64>) -> Vec<f64> {
    let total: f64 = w.iter().sum();
    w.iter_mut().for_each(|w| *w /= total);
    w
}

fn roll_values(rules: &Rules, rng: &mut Rng, size: usize, board: &Board, taken: &[u32]) -> Vec<u32> {
    let (odds, base) = (value_odds(rules, board), base_odds(rules, board));
    // A value outside `except`: by the odds if they allow one (matching the
    // board can leave a single value), else by the base odds, else any.
    let roll_except = |rng: &mut Rng, except: &[u32]| {
        let without = |odds: &[f64]| -> Vec<f64> {
            (1..).zip(odds).map(|(v, &w)| if except.contains(&v) { 0.0 } else { w }).collect()
        };
        let w = [without(&odds), without(&base)].into_iter().find(|w| w.iter().any(|&w| w > 0.0));
        rng.weighted(w.as_ref().unwrap_or(&odds)) as u32 + 1
    };

    let lead = roll_except(rng, taken);
    if size == 1 {
        return vec![lead];
    }
    if rules.uniformity > 0.0 && rng.unit() < rules.uniformity {
        return vec![lead; size];
    }
    if rules.one_pair && size == 3 {
        // Exactly one pair: a paired value, a different single one, and the
        // single in a random cell.
        let single = roll_except(rng, &[lead]);
        let mut values = vec![lead; 3];
        values[rng.below(3)] = single;
        return values;
    }

    let mut values = vec![lead];
    while values.len() < size {
        let v = if rules.no_repeat { roll_except(rng, &values) } else { roll_except(rng, &[]) };
        values.push(v);
    }
    values
}
