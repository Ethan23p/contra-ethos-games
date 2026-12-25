//! The game state and a turn: Rotate* → Place → Merge* → Spawn.

use std::fmt::Write;
use std::str::SplitAsciiWhitespace;

use crate::board::{Board, Die, Dir, Move, Pos};
use crate::cluster::{self, Cluster};
use crate::rng::Rng;
use crate::{Rules, Survivor};

/// One neighborhood merging.
#[derive(Clone, Debug, PartialEq)]
pub struct Merge {
    /// Every cell the neighborhood covered, the survivor's included.
    pub cells: Vec<Pos>,
    /// Where the merged die lands.
    pub survivor: Pos,
    /// The merged die, of value v + 1.
    pub die: Die,
    pub released: f64,
    pub score: f64,
}

/// One beat of a turn, in order, for presentation to animate.
#[derive(Clone, Debug, PartialEq)]
pub enum Step {
    /// The placed cluster's dice written into the board.
    Place(Vec<(Pos, Die)>),
    /// Dice sliding under gravity.
    Fall(Vec<Move>),
    /// One settling generation: every qualifying neighborhood, merging at once.
    Merge(Vec<Merge>),
    /// A newly spawned cluster restocking the slot the placed one left.
    Spawn { index: usize, cluster: Cluster },
    /// A slot's cluster that no longer fit anywhere, replaced by one that does.
    Replace { index: usize, cluster: Cluster },
    /// The board is full after settling: the game is over.
    End,
}

/// What a Place did.
#[derive(Clone, Debug, PartialEq)]
pub struct Turn {
    pub steps: Vec<Step>,
    pub score: f64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PlaceError {
    /// The game is over.
    Over,
    /// A target cell is off the board or occupied.
    Illegal,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub rules: Rules,
    board: Board,
    slots: Vec<Cluster>,
    score: f64,
    over: bool,
    rng: Rng,
    /// Ages: each distance ring of each Place takes the next tick.
    tick: u64,
}

/// How many fresh spawns to try before replacing a dead cluster with a single die.
const RESPAWN_TRIES: usize = 64;

impl Game {
    /// A fresh game, opening on a lesson: m − 1 connected 1s at random, and a
    /// single 1 on offer, so the first move is a merge. Placing it stocks
    /// every slot.
    pub fn new(rules: Rules, seed: u64) -> Self {
        let mut rng = Rng::new(seed);
        let mut board = Board::new(rules.width, rules.height);
        let mut cells: Vec<Pos> = Vec::new();
        while cells.len() + 1 < rules.threshold.max(2) {
            let joins = |p: &Pos| cells.is_empty() || cells.iter().any(|c| c.manhattan(*p) == 1);
            let open: Vec<Pos> = board.positions().filter(|&p| board.is_empty_at(p) && joins(&p)).collect();
            let p = open[rng.below(open.len())];
            board.set(p, Some(Die { value: 1, born: 1 }));
            cells.push(p);
        }
        if let Some(dir) = rules.gravity {
            board.fall(dir);
        }
        let slots = vec![Cluster { cells: vec![(Pos::new(0, 0), 1)] }];
        Self { rules, board, slots, score: 0.0, over: false, rng, tick: 1 }
    }

    /// A game starting from `board`, for tests and set-up positions. Its dice
    /// are all older than anything placed from here on.
    pub fn with_board(rules: Rules, seed: u64, board: Board) -> Self {
        let tick = board.dice().map(|(_, d)| d.born).max().unwrap_or(0);
        let mut game = Self { rules, board, slots: Vec::new(), score: 0.0, over: false, rng: Rng::new(seed), tick };
        game.fill_slots();
        game.replace_dead();
        game
    }

    pub fn board(&self) -> &Board {
        &self.board
    }

    /// The clusters on offer, any of which may be placed.
    pub fn slots(&self) -> &[Cluster] {
        &self.slots
    }

    pub fn slot(&self, index: usize) -> &Cluster {
        &self.slots[index]
    }

    pub fn score(&self) -> f64 {
        self.score
    }

    pub fn is_over(&self) -> bool {
        self.over
    }

    /// Replaces the slots, for tests and set-up positions.
    pub fn set_slots(&mut self, slots: Vec<Cluster>) {
        self.slots = slots;
    }

    /// Rotate: a clockwise quarter-turn of a slot's cluster. Always free.
    pub fn rotate(&mut self, slot: usize) {
        self.slots[slot] = self.slots[slot].rotated();
    }

    /// Legality: whether a slot's cluster may go with its cell `anchor` at `at`.
    pub fn can_place(&self, slot: usize, anchor: usize, at: Pos) -> bool {
        self.slots.get(slot).is_some_and(|c| fits_at(&self.board, c, anchor, at))
    }

    /// Place, then Merge to a fixed point, then Spawn into the emptied slot:
    /// the rest of a turn.
    pub fn place(&mut self, slot: usize, anchor: usize, at: Pos) -> Result<Turn, PlaceError> {
        if self.over {
            return Err(PlaceError::Over);
        }
        if !self.can_place(slot, anchor, at) {
            return Err(PlaceError::Illegal);
        }
        let start_score = self.score;
        let placed = self.slots[slot].clone();
        let mut steps = vec![Step::Place(self.write(&placed, anchor, at))];
        self.settle(&mut steps);

        let c = self.spawn(slot);
        self.slots[slot] = c.clone();
        steps.push(Step::Spawn { index: slot, cluster: c });
        // The opening offers one; the rest of the slots stock after it.
        let stocked = self.slots.len();
        self.fill_slots();
        steps.extend((stocked..self.slots.len()).map(|i| Step::Spawn { index: i, cluster: self.slots[i].clone() }));
        if self.board.is_full() {
            self.over = true;
            steps.push(Step::End);
        } else {
            for (index, cluster) in self.replace_dead() {
                steps.push(Step::Replace { index, cluster });
            }
        }
        Ok(Turn { steps, score: self.score - start_score })
    }

    /// Spawn for slot `index`, given the board and the other slots.
    fn spawn(&mut self, index: usize) -> Cluster {
        self.spawn_by(&self.rules.clone(), index)
    }

    fn spawn_by(&mut self, rules: &Rules, index: usize) -> Cluster {
        let taken = self.taken(rules, index);
        cluster::spawn(rules, &mut self.rng, &self.board, &taken)
    }

    /// Each value's share of the dice in the next cluster, indexed by v − 1, if
    /// it were dealt on the board as it is and any slot is as likely to be the
    /// one it restocks.
    pub fn pull_odds(&self) -> Vec<f64> {
        self.pull_odds_by(&self.rules)
    }

    /// [`Game::pull_odds`] under other rules.
    pub fn pull_odds_by(&self, rules: &Rules) -> Vec<f64> {
        let mut odds = vec![0.0; cluster::ceiling(rules, self.board.top()) as usize];
        // Without distinct slots, every slot's odds are the same.
        let slots = if rules.distinct_slots { self.slots.len() } else { 1 };
        for index in 0..slots {
            let dice = cluster::dice_odds(rules, &self.board, &self.taken(rules, index));
            odds.iter_mut().zip(dice).for_each(|(to, share)| *to += share / slots as f64);
        }
        odds
    }

    /// The values slot `index` avoids leading with: the other slots', if the
    /// rules want them distinct.
    fn taken(&self, rules: &Rules, index: usize) -> Vec<u32> {
        let others = self.slots.iter().enumerate().filter(|&(i, _)| i != index && rules.distinct_slots);
        others.map(|(_, c)| c.lead()).collect()
    }

    /// Whether the opening's first move is still to come.
    fn is_opening(&self) -> bool {
        self.tick == 1 && self.slots.len() == 1
    }

    /// Supply: brings the number of slots in step with the rules, mid-game too.
    /// Returns the clusters it added. The opening keeps its one.
    pub fn stock(&mut self) -> Vec<(usize, Cluster)> {
        let n = self.rules.slots.max(1);
        if self.over || self.is_opening() {
            return Vec::new();
        }
        self.slots.truncate(n);
        let old = self.slots.len();
        self.fill_slots();
        self.replace_dead();
        (old..n).map(|i| (i, self.slots[i].clone())).collect()
    }

    /// Spawns into new slots until there are as many as the rules say.
    fn fill_slots(&mut self) {
        while self.slots.len() < self.rules.slots.max(1) {
            let c = self.spawn(self.slots.len());
            self.slots.push(c);
        }
    }

    /// Writes the dice furthest from the anchor first and the anchor last, one
    /// tick per distance, so the anchor is the youngest and dice equally far
    /// from it share an age.
    fn write(&mut self, cluster: &Cluster, anchor: usize, at: Pos) -> Vec<(Pos, Die)> {
        let mut cells: Vec<(Pos, u32)> = cluster.cells_at(anchor, at).collect();
        cells.sort_by_key(|&(p, _)| std::cmp::Reverse(p.manhattan(at)));
        let mut placed = Vec::with_capacity(cells.len());
        let mut last = None;
        for (p, value) in cells {
            if last != Some(p.manhattan(at)) {
                self.tick += 1;
                last = Some(p.manhattan(at));
            }
            let die = Die { value, born: self.tick };
            self.board.set(p, Some(die));
            placed.push((p, die));
        }
        placed
    }

    /// Settling: gravity, then synchronous merge generations, each reading a
    /// frozen board, until nothing qualifies.
    fn settle(&mut self, steps: &mut Vec<Step>) {
        loop {
            if let Some(dir) = self.rules.gravity {
                let moves = self.board.fall(dir);
                if !moves.is_empty() {
                    steps.push(Step::Fall(moves));
                }
            }
            let generation = self.merge_generation();
            if generation.is_empty() {
                break;
            }
            steps.push(Step::Merge(generation));
        }
    }

    fn merge_generation(&mut self) -> Vec<Merge> {
        let threshold = self.rules.threshold.max(1);
        let hoods: Vec<Vec<Pos>> = self.board.neighborhoods().into_iter().filter(|h| h.len() >= threshold).collect();
        // Neighborhoods are disjoint, so choosing survivors one by one and then
        // writing every result still reads the frozen board.
        let mut merges = Vec::with_capacity(hoods.len());
        for cells in hoods {
            let survivor = self.survivor(&cells);
            let old = self.board.get(survivor).unwrap();
            let released = self.rules.released(cells.len(), old.value);
            let score = released * self.rules.score_per_mass;
            merges.push(Merge { cells, survivor, die: Die { value: old.value + 1, ..old }, released, score });
        }
        for m in &merges {
            for &p in &m.cells {
                self.board.set(p, None);
            }
            self.board.set(m.survivor, Some(m.die));
            self.score += m.score;
        }
        merges
    }

    /// Survivor: the youngest die (or the oldest, under the experiment). Equal
    /// ages are a coin flip, never scan order.
    fn survivor(&mut self, cells: &[Pos]) -> Pos {
        let born = |p: &Pos| self.board.get(*p).unwrap().born;
        let best = match self.rules.survivor {
            Survivor::Youngest => cells.iter().map(born).max(),
            Survivor::Oldest => cells.iter().map(born).min(),
        }
        .unwrap();
        let tied: Vec<Pos> = cells.iter().copied().filter(|p| born(p) == best).collect();
        tied[self.rng.below(tied.len())]
    }

    /// No dead clusters: replaces each slot's cluster that fits nowhere in any
    /// rotation with a fresh one that does. Returns what it replaced.
    fn replace_dead(&mut self) -> Vec<(usize, Cluster)> {
        if self.board.is_full() {
            return Vec::new();
        }
        let mut replaced = Vec::new();
        for index in 0..self.slots.len() {
            if fits_anywhere(&self.board, &self.slots[index]) {
                continue;
            }
            let mut fresh = None;
            for _ in 0..RESPAWN_TRIES {
                fresh = Some(self.spawn(index)).filter(|c| fits_anywhere(&self.board, c));
                if fresh.is_some() {
                    break;
                }
            }
            let fresh = fresh.unwrap_or_else(|| {
                // A single die fits any empty cell.
                let rules = Rules { largest: 1, ..self.rules.clone() };
                self.spawn_by(&rules, index)
            });
            self.slots[index] = fresh.clone();
            replaced.push((index, fresh));
        }
        replaced
    }
}

fn fits_at(board: &Board, cluster: &Cluster, anchor: usize, at: Pos) -> bool {
    anchor < cluster.len() && cluster.cells_at(anchor, at).all(|(p, _)| board.is_empty_at(p))
}

/// Whether any rotation of `cluster` has a legal placement.
pub(crate) fn fits_anywhere(board: &Board, cluster: &Cluster) -> bool {
    cluster.rotations().iter().any(|c| board.positions().any(|p| fits_at(board, c, 0, p)))
}

/// The next saved field, parsed.
fn take<T: std::str::FromStr>(t: &mut SplitAsciiWhitespace) -> Option<T> {
    t.next()?.parse().ok()
}

impl Game {
    /// The whole game as text, to resume later. A finished game saves as
    /// nothing, so the next visit starts fresh.
    pub fn to_save(&self) -> String {
        if self.over {
            return String::new();
        }
        let gravity = self.rules.gravity.map_or(0, |d| Dir::ALL.iter().position(|&a| a == d).unwrap() + 1);
        let (w, h) = (self.board.width(), self.board.height());
        let mut s =
            format!("dice2 {w} {h} {gravity} {} {} {} {}", self.rules.largest, self.score, self.tick, self.rng.state());
        let dice: Vec<_> = self.board.dice().collect();
        write!(s, " {}", dice.len()).unwrap();
        for (p, d) in dice {
            write!(s, " {} {} {} {}", p.x, p.y, d.value, d.born).unwrap();
        }
        write!(s, " {}", self.slots.len()).unwrap();
        for c in &self.slots {
            write!(s, " {}", c.len()).unwrap();
            for (p, v) in &c.cells {
                write!(s, " {} {} {v}", p.x, p.y).unwrap();
            }
        }
        s
    }

    /// A game from [`Game::to_save`], or `None` if the text isn't one. The board's shape, gravity and largest cluster
    /// come from the save, so a game resumes in the mode it was started in.
    pub fn from_save(mut rules: Rules, text: &str) -> Option<Self> {
        let t = &mut text.split_ascii_whitespace();
        match t.next()? {
            // Before modes: a square board, under the current gravity.
            "dice1" => {
                let n = take(t)?;
                (rules.width, rules.height) = (n, n);
            }
            "dice2" => {
                (rules.width, rules.height) = (take(t)?, take(t)?);
                rules.gravity = match take::<usize>(t)? {
                    0 => None,
                    g => Some(*Dir::ALL.get(g - 1)?),
                };
                rules.largest = take(t)?;
            }
            _ => return None,
        }
        if rules.width == 0 || rules.height == 0 {
            return None;
        }
        let (score, tick, rng) = (take(t)?, take(t)?, Rng::new(take(t)?));
        let mut board = Board::new(rules.width, rules.height);
        for _ in 0..take::<usize>(t)? {
            let p = Pos::new(take(t)?, take(t)?);
            let die = Die { value: take(t)?, born: take(t)? };
            if !board.contains(p) {
                return None;
            }
            board.set(p, Some(die));
        }
        let count: usize = take(t)?;
        let mut slots = Vec::with_capacity(count);
        for _ in 0..count {
            let mut cells = Vec::new();
            for _ in 0..take::<usize>(t)? {
                cells.push((Pos::new(take(t)?, take(t)?), take(t)?));
            }
            if cells.is_empty() {
                return None;
            }
            slots.push(Cluster { cells });
        }
        if slots.is_empty() {
            return None;
        }
        // The panel may have changed how many slots there are since.
        let mut game = Self { rules, board, slots, score, over: false, rng, tick };
        game.stock();
        Some(game)
    }
}
