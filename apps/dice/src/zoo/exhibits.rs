//! What each section shows: the position it starts from, the moves made on it,
//! and the effects it's made of.

use std::collections::HashMap;

use dice::{Board, Cluster, Die, Game, Mode, Pos, Rules};
use engine::glam::Vec2;

use super::Scene;
use crate::config::{Config, Custom};
use crate::look::{cell, smooth};
use crate::table::{Hand, Table, mid};

/// One section of the page: an animation, and the effects it's made of.
pub struct Exhibit {
    pub name: &'static str,
    /// One short line under the name.
    pub note: &'static str,
    /// The field's height, × its width.
    pub height: f32,
    pub show: Show,
    /// The config's own fields that turn its effects on, by id.
    pub toggles: &'static [&'static str],
    /// The table it starts from.
    pub start: fn(&Config) -> Table,
    /// What's done to it on the way, from one time to another, s.
    pub play: fn(&mut Scene, &Config, f32, f32),
}

/// Which parts of the table a section shows.
#[derive(Clone, Copy)]
pub enum Show {
    /// The board, this many ems from the top.
    Board {
        top: f32,
    },
    Staging,
    Both,
}

/// A table with this position, these clusters staged, and a new game's rules
/// but for the few that make the section's moment happen.
fn table(c: &Config, mode: Mode, rows: &[&str], staged: &[&[(i32, i32, u32)]]) -> Table {
    let board = Board::parse(rows);
    let rules = Rules {
        width: board.width(),
        height: board.height(),
        threshold: 3,
        slots: staged.len().max(1),
        ..c.rules(mode, &Custom::default())
    };
    let mut game = Game::with_board(rules, 7, board);
    game.set_slots(staged.iter().map(|cells| cluster(cells)).collect());
    Table::new(game)
}

fn cluster(cells: &[(i32, i32, u32)]) -> Cluster {
    Cluster { cells: cells.iter().map(|&(x, y, v)| (Pos::new(x, y), v)).collect() }
}

/// Whether the moment `t` falls between two times.
fn at(from: f32, to: f32, t: f32) -> bool {
    from <= t && t < to
}

/// Puts `cells` down with their first die at `(x, y)`, no hand involved.
fn put(s: &mut Scene, c: &Config, cells: &[(i32, i32, u32)], (x, y): (i32, i32)) {
    s.table.game.set_slots(vec![cluster(cells)]);
    s.table.place(0, 0, Pos::new(x, y), HashMap::new(), c);
}

fn merges(c: &Config) -> Table {
    let rows = ["6 . . 5 1", ". 3 . . 1", "3 . 1 1 .", ". . . 5 1", ". 2 . . 1"];
    table(c, Mode::Packed, &rows, &[&[(0, 0, 3)]])
}

/// Three dice, then seven at once.
fn three_then_seven(s: &mut Scene, c: &Config, from: f32, to: f32) {
    if at(from, to, 0.4) {
        put(s, c, &[(0, 0, 3)], (1, 2));
    }
    if at(from, to, 1.8) {
        put(s, c, &[(0, 0, 1)], (4, 2));
    }
}

/// Pairs of 1s, 2s, 3s and 4s, all touching the one empty cell in the middle.
/// Merges stay there because the die placed is the youngest.
fn cross(c: &Config) -> Table {
    let rows = ["6 . 1 . 7", ". . 1 . .", "4 4 . 2 2", ". . 3 . .", "7 . 3 . 6"];
    table(&Config { oldest: false, ..c.clone() }, Mode::Packed, &rows, &[&[(0, 0, 1)]])
}

fn into_the_middle(s: &mut Scene, c: &Config, from: f32, to: f32) {
    if at(from, to, 0.4) {
        put(s, c, &[(0, 0, 1)], (2, 2));
    }
}

fn light_and_heavy(c: &Config) -> Table {
    table(c, Mode::Packed, &["1 1 8 8", "1 . . 8"], &[&[(0, 0, 1)]])
}

/// The same merge twice, side by side, set off by one pair.
fn both_at_once(s: &mut Scene, c: &Config, from: f32, to: f32) {
    if at(from, to, 0.8) {
        put(s, c, &[(0, 0, 1), (1, 0, 8)], (1, 1));
    }
}

fn stack(c: &Config) -> Table {
    table(c, Mode::Stacked, &["6 1 1 .", "5 2 2 .", ". 3 3 .", ". 5 . ."], &[&[(0, 0, 1)]])
}

/// Each merge up top lets the dice under it rise into the next.
fn rise(s: &mut Scene, c: &Config, from: f32, to: f32) {
    if at(from, to, 0.3) {
        put(s, c, &[(0, 0, 1)], (3, 3));
    }
}

/// A finger's trip with the cluster in `slot`: held by its first die from one
/// time, over these cells, and let go at another.
fn carry(s: &mut Scene, c: &Config, from: f32, to: f32, slot: usize, (start, end): (f32, f32), cells: &[Vec2]) {
    let staging = &s.table.staging;
    let held = s.table.game.slot(slot);
    let home = staging.centers[slot] + (cell(held.cells[0].0) - mid(held)) * staging.pitch;
    if at(from, to, start) {
        s.table.grab(home);
    }
    if to <= start || from > end || !matches!(s.table.hand, Hand::Dragging { .. }) {
        return;
    }
    // The held die hangs above the finger, so the finger goes that far below.
    let layout = s.table.layout();
    let below = Vec2::new(0.0, c.lift * layout.pitch);
    let stops: Vec<Vec2> = std::iter::once(home).chain(cells.iter().map(|&p| layout.at(p) + below)).collect();
    let legs = cells.len() as f32;
    let k = ((to - start) / (end - start)).clamp(0.0, 1.0) * legs;
    let leg = (k as usize).min(cells.len() - 1);
    // It comes to rest at every stop, for a moment.
    let finger = stops[leg].lerp(stops[leg + 1], smooth((k - leg as f32) * 1.25));
    s.touch(finger);
    if at(from, to, end) {
        s.table.drop_held(finger, c);
    } else {
        s.table.drag(finger);
    }
}

fn packed(c: &Config) -> Table {
    let rows = ["2 . 4 . 1", ". 3 . . .", "5 . . 6 .", ". 1 . . 3", ". . 2 . ."];
    table(c, Mode::Packed, &rows, &[&[(0, 0, 4), (1, 0, 2)], &[(0, 0, 5), (0, 1, 1), (1, 1, 5)]])
}

/// Over a taken cell first, then down where it fits, a little off its cells.
fn two_drops(s: &mut Scene, c: &Config, from: f32, to: f32) {
    carry(s, c, from, to, 0, (0.3, 1.7), &[Vec2::new(0.9, 3.1), Vec2::new(1.25, 1.8)]);
    carry(s, c, from, to, 1, (2.4, 3.6), &[Vec2::new(2.8, 2.8), Vec2::new(3.2, 0.25)]);
}

/// Onto dice, then half over the edge.
fn two_misses(s: &mut Scene, c: &Config, from: f32, to: f32) {
    carry(s, c, from, to, 0, (0.3, 1.1), &[Vec2::new(0.1, 1.9)]);
    carry(s, c, from, to, 1, (2.3, 3.1), &[Vec2::new(4.1, 1.2)]);
}

const PIECES: [&[(i32, i32, u32)]; 7] = [
    &[(0, 0, 1), (0, 1, 2), (1, 1, 2)],
    &[(0, 0, 8), (1, 0, 9)],
    &[(0, 0, 5)],
    &[(0, 0, 3), (1, 0, 1), (2, 0, 3)],
    &[(0, 0, 4)],
    &[(0, 0, 2), (0, 1, 6)],
    &[(0, 0, 1), (1, 0, 1), (1, 1, 4)],
];

fn pieces(c: &Config) -> Table {
    table(c, Mode::Packed, &[". . . . ."; 5], &PIECES[..3])
}

/// Each piece in turn: a light one, a heavy one and a single die.
fn taps(s: &mut Scene, c: &Config, from: f32, to: f32) {
    for k in 0..6 {
        if at(from, to, 0.4 + 0.6 * k as f32) {
            let slot = k % 3;
            s.table.rotate(slot, c);
            s.touch(s.table.staging.centers[slot]);
        }
    }
}

/// A slot restocks, as if its piece had just been placed.
fn restocks(s: &mut Scene, _: &Config, from: f32, to: f32) {
    for k in 0..7 {
        if at(from, to, 0.5 + 0.5 * k as f32) {
            let mut slots = s.table.game.slots().to_vec();
            slots[k % 3] = cluster(PIECES[(k + 3) % PIECES.len()]);
            s.table.game.set_slots(slots);
            s.table.entered[k % 3] = s.table.time;
        }
    }
}

fn nine(c: &Config) -> Table {
    table(c, Mode::Packed, &["1 2 3", "4 5 6", "7 8 9"], &[&[(0, 0, 1)]])
}

/// Every die goes up by one, as if it had merged.
fn count_up(s: &mut Scene, _: &Config, from: f32, to: f32) {
    if (0..8).any(|k| at(from, to, 0.6 + 0.45 * k as f32)) {
        let board = &mut s.table.player.base;
        let dice: Vec<(Pos, Die)> = board.dice().collect();
        for (p, d) in dice {
            board.set(p, Some(Die { value: d.value + 1, ..d }));
        }
    }
}

const MERGE: &[&str] = &[
    "ring_strength",
    "beat_scale",
    "pop",
    "pop_per_impact",
    "glow",
    "merge_points",
    "beat_ms",
    "speed_up",
    "hop_ms",
    "hop_start",
    "hop_end",
];
const CASCADE: &[&str] = &[
    "settle_beat_ms",
    "ring_strength",
    "beat_scale",
    "pop",
    "pop_per_impact",
    "glow",
    "merge_points",
    "beat_ms",
    "hop_ms",
];

/// Every section, one per animation, in the order the page shows them.
pub const SECTIONS: &[Exhibit] = &[
    Exhibit {
        name: "Merge",
        note: "Three dice, then seven",
        height: 1.0,
        show: Show::Board { top: 0.5 },
        toggles: MERGE,
        start: merges,
        play: three_then_seven,
    },
    Exhibit {
        name: "Cascade",
        note: "Each merge sets off the next",
        height: 1.0,
        show: Show::Board { top: 0.5 },
        toggles: CASCADE,
        start: cross,
        play: into_the_middle,
    },
    Exhibit {
        name: "Weight",
        note: "The same merge with 1s and with 8s",
        height: 0.6,
        show: Show::Board { top: 1.0 },
        toggles: &["mass_exponent", "pop_per_impact", "hop_ms", "glow"],
        start: light_and_heavy,
        play: both_at_once,
    },
    Exhibit {
        name: "Fall",
        note: "Stacked: dice rise into every gap",
        height: 1.1,
        show: Show::Board { top: 3.0 },
        toggles: &[
            "fall_ms",
            "fall_gravity",
            "fall_curve",
            "fall_top",
            "landing_start",
            "landing_end",
            "mass_exponent",
            "settle_beat_ms",
        ],
        start: stack,
        play: rise,
    },
    Exhibit {
        name: "Drag and drop",
        note: "Over a taken cell, then down",
        height: 1.4,
        show: Show::Both,
        toggles: &["lift", "lift_ms", "preview", "place_ms", "place_start", "place_end", "entrance_scale"],
        start: packed,
        play: two_drops,
    },
    Exhibit {
        name: "Rejected drop",
        note: "Onto dice, then over the edge",
        height: 1.4,
        show: Show::Both,
        toggles: &["shake_ms", "shake", "snap_ms", "snap_bounce", "preview"],
        start: packed,
        play: two_misses,
    },
    Exhibit {
        name: "Rotate",
        note: "A tap turns a piece; one die spins",
        height: 0.5,
        show: Show::Staging,
        toggles: &["rotate_ms", "spin_ms", "turn_start", "turn_end", "mass_exponent"],
        start: pieces,
        play: taps,
    },
    Exhibit {
        name: "New pieces",
        note: "A slot restocks",
        height: 0.5,
        show: Show::Staging,
        toggles: &["entrance_scale", "entrance_start", "entrance_end"],
        start: pieces,
        play: restocks,
    },
    Exhibit {
        name: "Values",
        note: "Pips to 6, then digits, counting up",
        height: 1.0,
        show: Show::Board { top: 0.5 },
        toggles: &["die_shadow", "die_outline", "die_corner"],
        start: nine,
        play: count_up,
    },
];
