//! One test group per spec policy, named after it.

use crate::cluster;
use crate::game::fits_anywhere;
use crate::rng::Rng;
use crate::*;

fn cluster(cells: &[(i32, i32, u32)]) -> Cluster {
    Cluster { cells: cells.iter().map(|&(x, y, v)| (Pos::new(x, y), v)).collect() }
}

fn single(v: u32) -> Cluster {
    cluster(&[(0, 0, v)])
}

/// A game on `rows` whose first slot holds `head`.
fn game(rules: Rules, rows: &[&str], head: Cluster) -> Game {
    let mut g = Game::with_board(rules, 7, Board::parse(rows));
    let mut slots = g.slots().to_vec();
    slots[0] = head;
    g.set_slots(slots);
    g
}

fn value_at(g: &Game, x: i32, y: i32) -> Option<u32> {
    g.board().get(Pos::new(x, y)).map(|d| d.value)
}

fn merges(turn: &Turn) -> Vec<&Vec<Merge>> {
    turn.steps.iter().filter_map(|s| if let Step::Merge(m) = s { Some(m) } else { None }).collect()
}

const EMPTY5: [&str; 5] = [". . . . .", ". . . . .", ". . . . .", ". . . . .", ". . . . ."];

// Mass law

#[test]
fn mass_law_is_b_to_the_v_minus_one() {
    let rules = Rules::default();
    assert_eq!([1, 2, 3, 4, 8].map(|v| rules.mass(v)), [1.0, 2.0, 4.0, 8.0, 128.0]);
    let rules = Rules { base: 3.0, ..Rules::default() };
    assert_eq!(rules.mass(3), 9.0);
}

// Legality

#[test]
fn legality_needs_every_cell_in_bounds_and_empty() {
    let g = game(
        Rules::default(),
        &[". . . . .", ". 1 . . .", ". . . . .", ". . . . .", ". . . . ."],
        cluster(&[(0, 0, 1), (1, 0, 2)]),
    );
    assert!(g.can_place(0, 0, Pos::new(2, 1)));
    assert!(!g.can_place(0, 0, Pos::new(0, 1)), "second cell is occupied");
    assert!(!g.can_place(0, 0, Pos::new(4, 0)), "second cell is off the board");
    assert!(g.can_place(0, 1, Pos::new(4, 0)), "anchored on the other cell it fits");
    assert!(!g.can_place(0, 0, Pos::new(-1, 0)));
    assert!(!g.can_place(0, 2, Pos::new(2, 2)), "no such cell");
}

#[test]
fn legality_rejects_an_illegal_place_without_changing_anything() {
    let mut g = game(Rules::default(), &EMPTY5, cluster(&[(0, 0, 1), (1, 0, 2)]));
    let before = (g.board().clone(), g.slots().to_vec());
    assert_eq!(g.place(0, 0, Pos::new(4, 4)), Err(PlaceError::Illegal));
    assert_eq!((g.board().clone(), g.slots().to_vec()), before);
}

#[test]
fn legality_rotation_is_free_and_clockwise() {
    let l = cluster(&[(0, 0, 1), (0, 1, 2), (1, 1, 3)]);
    let mut g = game(Rules::default(), &EMPTY5, l.clone());
    let before = g.board().clone();
    g.rotate(0);
    assert_eq!(g.slot(0), &cluster(&[(1, 0, 1), (0, 0, 2), (0, 1, 3)]));
    for _ in 0..3 {
        g.rotate(0);
    }
    assert_eq!(g.slot(0), &l, "four quarter-turns are the identity");
    assert_eq!(g.board(), &before);

    let domino = cluster(&[(0, 0, 1), (1, 0, 2)]);
    assert_eq!(domino.rotated(), cluster(&[(0, 0, 1), (0, 1, 2)]), "right becomes down");
}

// Threshold

#[test]
fn threshold_merges_at_m_and_not_below() {
    let mut g = game(Rules::default(), &[". . . . .", "1 . . . .", ". . . . .", ". . . . .", ". . . . ."], single(1));
    let turn = g.place(0, 0, Pos::new(1, 1)).unwrap();
    assert!(merges(&turn).is_empty(), "a pair stays");
    let mut slots = g.slots().to_vec();
    slots[0] = single(1);
    g.set_slots(slots);
    let turn = g.place(0, 0, Pos::new(2, 1)).unwrap();
    assert_eq!(merges(&turn).len(), 1, "three merge");
    assert_eq!(g.board().dice().count(), 1);
}

#[test]
fn threshold_consumes_the_whole_neighborhood() {
    let rows = [". . . . .", "2 2 . . .", "2 . . . .", "2 . . . .", ". . . . ."];
    let mut g = game(Rules::default(), &rows, single(2));
    let turn = g.place(0, 0, Pos::new(1, 2)).unwrap();
    let merge = &merges(&turn)[0][0];
    assert_eq!(merge.cells.len(), 5);
    assert_eq!(g.board().dice().count(), 1, "five dice became one");
    assert_eq!(value_at(&g, 1, 2), Some(3));
}

#[test]
fn threshold_m_is_tunable() {
    let rules = Rules { threshold: 4, ..Rules::default() };
    let mut g = game(rules, &[". . . . .", "1 1 . . .", ". . . . .", ". . . . .", ". . . . ."], single(1));
    let turn = g.place(0, 0, Pos::new(2, 1)).unwrap();
    assert!(merges(&turn).is_empty());
}

// Yield

#[test]
fn yield_releases_n_mass_minus_the_merged_mass() {
    let rules = Rules::default();
    assert_eq!(rules.released(3, 1), 1.0);
    assert_eq!(rules.released(5, 2), 6.0);
    assert_eq!(rules.released(3, 4), 8.0);

    let rows = [". . . . .", "2 2 . . .", "2 . . . .", "2 . . . .", ". . . . ."];
    let mut g = game(Rules::default(), &rows, single(2));
    let turn = g.place(0, 0, Pos::new(1, 2)).unwrap();
    assert_eq!(turn.score, 48.0, "released mass × 8");
    assert_eq!(g.score(), 48.0);
}

#[test]
fn yield_never_costs_score() {
    let rules = Rules { threshold: 2, ..Rules::default() };
    assert_eq!(rules.released(2, 3), 0.0, "2 · 4 − 8");
    let rules = Rules { threshold: 2, base: 3.0, ..Rules::default() };
    assert_eq!(rules.released(2, 1), 0.0, "2 · 1 − 3 clamps to 0");
    let mut g = game(rules, &[". . . . .", "1 . . . .", ". . . . .", ". . . . .", ". . . . ."], single(1));
    let turn = g.place(0, 0, Pos::new(1, 1)).unwrap();
    assert_eq!(merges(&turn).len(), 1);
    assert_eq!(g.score(), 0.0);
}

// Survivor

#[test]
fn survivor_place_ages_dice_furthest_first_and_anchor_last() {
    // An I-tromino anchored in the middle: the two ends are equally far, so
    // they share an age, and the anchor is younger than both.
    let mut g = game(Rules::default(), &EMPTY5, cluster(&[(0, 0, 5), (1, 0, 6), (2, 0, 7)]));
    g.place(0, 1, Pos::new(2, 2)).unwrap();
    let born = |x| g.board().get(Pos::new(x, 2)).unwrap().born;
    assert_eq!(born(1), born(3));
    assert!(born(2) > born(1));

    // An L anchored at one end: the far end, then the corner, then the anchor.
    let mut g = game(Rules::default(), &EMPTY5, cluster(&[(0, 0, 5), (0, 1, 6), (1, 1, 7)]));
    g.place(0, 0, Pos::new(1, 1)).unwrap();
    let born = |x, y| g.board().get(Pos::new(x, y)).unwrap().born;
    assert!(born(2, 2) < born(1, 2) && born(1, 2) < born(1, 1));
}

#[test]
fn survivor_is_the_youngest_die_and_keeps_its_age() {
    // A domino of 1s anchored on its right cell, beside an older 1.
    let mut g = game(
        Rules::default(),
        &[". . . . .", "1 . . . .", ". . . . .", ". . . . .", ". . . . ."],
        cluster(&[(0, 0, 1), (1, 0, 1)]),
    );
    let turn = g.place(0, 1, Pos::new(2, 1)).unwrap();
    let m = &merges(&turn)[0][0];
    assert_eq!(m.survivor, Pos::new(2, 1), "the anchor is the youngest");
    let placed_anchor = match &turn.steps[0] {
        Step::Place(dice) => dice.iter().find(|(p, _)| *p == Pos::new(2, 1)).unwrap().1,
        _ => unreachable!(),
    };
    assert_eq!(m.die.born, placed_anchor.born);
    assert_eq!(value_at(&g, 2, 1), Some(2));
}

#[test]
fn survivor_equal_ages_are_a_coin_flip() {
    // Three 1s of equal age merge when an unrelated die lands.
    let rows = ["1 1 1 . .", ". . . . .", ". . . . .", ". . . . .", ". . . . ."];
    let mut landed = [0; 3];
    for seed in 0..300 {
        let mut g = Game::with_board(Rules::default(), seed, Board::parse(&rows));
        let mut slots = g.slots().to_vec();
        slots[0] = single(5);
        g.set_slots(slots);
        let turn = g.place(0, 0, Pos::new(4, 4)).unwrap();
        landed[merges(&turn)[0][0].survivor.x as usize] += 1;
    }
    for (x, &n) in landed.iter().enumerate() {
        assert!(n > 60, "cell {x} won {n} of 300: {landed:?}");
    }
}

#[test]
fn survivor_oldest_experiment() {
    let rules = Rules { survivor: Survivor::Oldest, ..Rules::default() };
    let mut g = game(
        rules,
        &[". . . . .", "1 . . . .", ". . . . .", ". . . . .", ". . . . ."],
        cluster(&[(0, 0, 1), (1, 0, 1)]),
    );
    let turn = g.place(0, 1, Pos::new(2, 1)).unwrap();
    assert_eq!(merges(&turn)[0][0].survivor, Pos::new(0, 1));
}

// Settling

#[test]
fn settling_chains_to_a_fixed_point() {
    // The new 1 completes three 1s; their survivor, now a 2, completes three 2s.
    let rows = ["2 2 . . .", ". 1 1 . .", ". . . . .", ". . . . .", ". . . . ."];
    let mut g = game(Rules::default(), &rows, single(1));
    let turn = g.place(0, 0, Pos::new(2, 0)).unwrap();
    let gens = merges(&turn);
    assert_eq!(gens.len(), 2);
    assert_eq!(gens[0][0].die.value, 2);
    assert_eq!(gens[1][0].die.value, 3);
    assert_eq!(value_at(&g, 2, 0), Some(3));
    assert_eq!(g.board().dice().count(), 1);
    assert_eq!(turn.score, 8.0 + 16.0);
}

#[test]
fn settling_merges_every_qualifying_neighborhood_at_once() {
    let rows = ["1 1 . . .", ". . . . .", "3 3 . . .", ". . . . .", ". . . . ."];
    let mut g = game(Rules::default(), &rows, cluster(&[(0, 0, 1), (0, 1, 5), (0, 2, 3)]));
    let turn = g.place(0, 1, Pos::new(2, 1)).unwrap();
    let gens = merges(&turn);
    assert_eq!(gens.len(), 1, "one generation");
    assert_eq!(gens[0].len(), 2, "both neighborhoods in it");
}

#[test]
fn settling_reads_a_frozen_board() {
    // A vertical domino completes three 1s and three 2s at once. The 1s' new 2
    // lands beside the 2s, but the generation already read their neighborhood,
    // so it doesn't join it.
    let rows = ["1 1 . . .", ". . . 2 2", ". . . . .", ". . . . .", ". . . . ."];
    let mut g = game(Rules::default(), &rows, cluster(&[(0, 0, 1), (0, 1, 2)]));
    let turn = g.place(0, 1, Pos::new(2, 1)).unwrap();
    let gens = merges(&turn);
    assert_eq!(gens.len(), 1);
    assert!(gens[0].iter().all(|m| m.cells.len() == 3));
    assert_eq!((value_at(&g, 2, 0), value_at(&g, 2, 1)), (Some(2), Some(3)));
}

// Gravity

#[test]
fn gravity_is_off_by_default() {
    let mut g = game(Rules::default(), &EMPTY5, single(4));
    g.place(0, 0, Pos::new(2, 0)).unwrap();
    assert_eq!(value_at(&g, 2, 0), Some(4));
}

#[test]
fn gravity_settles_after_place_and_after_merge() {
    for dir in Dir::ALL {
        let rules = Rules { gravity: Some(dir), ..Rules::default() };
        let mut g = game(rules, &EMPTY5, cluster(&[(0, 0, 1), (1, 0, 2)]));
        let turn = g.place(0, 0, Pos::new(2, 2)).unwrap();
        assert!(turn.steps.iter().any(|s| matches!(s, Step::Fall(_))), "{dir:?}");
        assert!(g.board().is_settled(dir), "{dir:?}: {:?}", g.board());
    }
}

#[test]
fn gravity_falls_then_merges_then_falls_again() {
    let rules = Rules { gravity: Some(Dir::Down), ..Rules::default() };
    // Column 0, bottom up: 1, 1, 3. A 1 dropped beside them falls next to the
    // bottom 1, the three 1s merge into a 2, and the 3 falls onto it.
    let rows = [". . . . .", ". . . . .", "3 . . . .", "1 . . . .", "1 . . . ."];
    let mut g = game(rules, &rows, single(1));
    let turn = g.place(0, 0, Pos::new(1, 0)).unwrap();
    let kinds: Vec<&str> = turn
        .steps
        .iter()
        .map(|s| match s {
            Step::Place(_) => "place",
            Step::Fall(_) => "fall",
            Step::Merge(_) => "merge",
            Step::Spawn { .. } => "spawn",
            Step::Replace { .. } => "replace",
            Step::End => "end",
        })
        .collect();
    assert_eq!(&kinds[..4], ["place", "fall", "merge", "fall"]);
    assert!(g.board().is_settled(Dir::Down), "{:?}", g.board());
    assert_eq!(g.board().dice().count(), 2);
}

// Spawn distribution

/// A board of one die.
fn topped(top: u32) -> Board {
    let mut board = Board::new(5, 5);
    board.set(Pos::new(0, 0), Some(Die { value: top, born: 0 }));
    board
}

/// Spawns on `board`, with nothing taken by other slots.
fn spawns_on(rules: &Rules, board: &Board, n: usize) -> Vec<Cluster> {
    let mut rng = Rng::new(42);
    (0..n).map(|_| cluster::spawn(rules, &mut rng, board, &[])).collect()
}

/// Spawns on a board whose largest value is 8.
fn spawns(rules: &Rules, n: usize) -> Vec<Cluster> {
    spawns_on(rules, &topped(8), n)
}

/// Each value's share of all the dice in `clusters`, indexed by v − 1.
fn shares(clusters: &[Cluster]) -> [f64; 12] {
    let mut n = [0.0; 12];
    let dice: Vec<u32> = clusters.iter().flat_map(|c| c.cells.iter().map(|c| c.1)).collect();
    dice.iter().for_each(|&v| n[v as usize - 1] += 1.0 / dice.len() as f64);
    n
}

#[test]
fn spawn_distribution_sizes_average_the_cluster_size() {
    for size_variety in [0.0, 0.5, 1.0] {
        for cluster_size in [1.0, 1.3, 1.85, 2.0, 2.5, 3.0] {
            let rules = Rules { cluster_size, size_variety, ..Rules::default() };
            let w = size_weights(&rules);
            let mean: f64 = (1..).zip(w).map(|(size, w)| size as f64 * w).sum();
            assert!((w.iter().sum::<f64>() - 1.0).abs() < 1e-9 && (mean - cluster_size).abs() < 1e-9, "{w:?}");
            let all = spawns(&rules, 8000);
            let dealt = all.iter().map(Cluster::len).sum::<usize>() as f64 / all.len() as f64;
            assert!((dealt - cluster_size).abs() < 0.04, "{dealt} vs {cluster_size}");
        }
    }
}

#[test]
fn spawn_distribution_size_variety_spreads_the_sizes() {
    let sizes = |size_variety| size_weights(&Rules { cluster_size: 2.0, size_variety, ..Rules::default() });
    assert_eq!(sizes(0.0), [0.0, 1.0, 0.0]);
    assert!(sizes(1.0).iter().all(|w| (w - 1.0 / 3.0).abs() < 1e-9));
}

#[test]
fn spawn_distribution_shapes_are_uniform_up_to_rotation() {
    let all = spawns(&Rules { cluster_size: 3.0, ..Rules::default() }, 12_000);
    let horizontal = all.iter().filter(|c| c.cells.iter().all(|(p, _)| p.y == 0)).count() as f64;
    let vertical = all.iter().filter(|c| c.cells.iter().all(|(p, _)| p.x == 0)).count() as f64;
    let n = all.len() as f64;
    assert!(((horizontal + vertical) / n - 0.5).abs() < 0.02, "I-trominoes: {}", (horizontal + vertical) / n);
    assert!((horizontal / n - 0.25).abs() < 0.02, "both orientations of the I");
    // Each of the L's four orientations, by its missing corner.
    for missing in [(0, 0), (1, 0), (0, 1), (1, 1)] {
        let share = all
            .iter()
            .filter(|c| c.len() == 3 && !c.cells.iter().any(|(p, _)| (p.x, p.y) == missing))
            .filter(|c| c.cells.iter().all(|(p, _)| p.x <= 1 && p.y <= 1))
            .count() as f64
            / n;
        assert!((share - 0.125).abs() < 0.015, "L missing {missing:?}: {share}");
    }
}

#[test]
fn spawn_distribution_each_value_is_ratio_times_the_one_below() {
    // Falling, level and rising; independent rolls, with the variety rules off.
    for value_ratio in [0.5, 0.9, 1.0, 1.2] {
        let rules =
            Rules { value_ratio, board_match: 0.0, headroom: 0, no_repeat: false, one_pair: false, ..Rules::default() };
        let weights = value_odds(&rules, &topped(8));
        assert_eq!(weights.len(), 8);
        assert!(weights.windows(2).all(|w| (w[1] / w[0] - value_ratio).abs() < 1e-12));
        let total: f64 = weights.iter().sum();
        let values: Vec<u32> = spawns(&rules, 20_000).iter().flat_map(|c| c.cells.iter().map(|c| c.1)).collect();
        for (v, weight) in (1..).zip(&weights) {
            let share = values.iter().filter(|&&x| x == v).count() as f64 / values.len() as f64;
            let expect = weight / total;
            assert!((share - expect).abs() < 0.015, "r = {value_ratio}, v = {v}: {share} vs {expect}");
        }
    }
}

#[test]
fn spawn_distribution_variety_is_on_by_default() {
    // One pair in every 3-die cluster; otherwise no value repeats.
    for c in spawns(&Rules::default(), 5_000) {
        let mut v: Vec<u32> = c.cells.iter().map(|c| c.1).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), if c.len() == 3 { 2 } else { c.len() }, "{c:?}");
    }
}

#[test]
fn spawn_distribution_no_repeat() {
    let rules = Rules { no_repeat: true, one_pair: false, ..Rules::default() };
    for c in spawns(&rules, 5_000) {
        let mut v: Vec<u32> = c.cells.iter().map(|c| c.1).collect();
        v.sort();
        v.dedup();
        assert_eq!(v.len(), c.len(), "{c:?}");
    }
}

#[test]
fn spawn_distribution_one_pair_overrides_no_repeat() {
    let rules = Rules { cluster_size: 3.0, no_repeat: true, one_pair: true, ..Rules::default() };
    let mut single_cell = [0; 3];
    for c in spawns(&rules, 6_000).into_iter().filter(|c| c.len() == 3) {
        let v: Vec<u32> = c.cells.iter().map(|c| c.1).collect();
        let pairs = (0..3).filter(|&i| v[i] == v[(i + 1) % 3]).count();
        assert_eq!(pairs, 1, "exactly one pair: {v:?}");
        let odd = (0..3).find(|&i| v[i] != v[(i + 1) % 3] && v[i] != v[(i + 2) % 3]).unwrap();
        single_cell[odd] += 1;
    }
    assert!(single_cell.iter().all(|&n| n > 1_800), "{single_cell:?}");
}

#[test]
fn spawn_distribution_uniformity_is_the_share_of_one_value_clusters() {
    for uniformity in [0.0, 0.4, 1.0] {
        let all = spawns(&Rules { uniformity, ..Rules::default() }, 12_000);
        let bigger: Vec<_> = all.iter().filter(|c| c.len() > 1).collect();
        let one_value = bigger.iter().filter(|c| c.cells.iter().all(|d| d.1 == c.cells[0].1)).count();
        let share = one_value as f64 / bigger.len() as f64;
        assert!((share - uniformity).abs() < 0.02, "{share} vs {uniformity}");
    }
}

#[test]
fn spawn_distribution_board_match_deals_the_boards_mix() {
    // Half 1s, three in ten 2s, a fifth 4s.
    let board = Board::parse(&["1 1 1 . .", "1 1 . . .", ". . 2 2 2", ". . . . .", "4 4 . . ."]);
    let rules = |board_match| Rules { board_match, headroom: 0, uniformity: 1.0, ..Rules::default() };
    let full = shares(&spawns_on(&rules(1.0), &board, 20_000));
    for (v, expect) in [(1, 0.5), (2, 0.3), (3, 0.0), (4, 0.2)] {
        assert!((full[v - 1] - expect).abs() < 0.015, "{v}: {} vs {expect}", full[v - 1]);
    }
    // Halfway is halfway between the base odds and the board's.
    let half = shares(&spawns_on(&rules(0.5), &board, 20_000));
    let base = base_odds(&rules(0.0), &board);
    for v in 0..4 {
        assert!((half[v] - (base[v] + full[v]) / 2.0).abs() < 0.015, "{v}: {}", half[v]);
    }
}

#[test]
fn spawn_distribution_board_match_keeps_the_variety_rules() {
    // Only 1s to match below the top: the second value comes from the base odds.
    let board = Board::parse(&["1 1 . . .", ". . . . .", "5 . . . .", ". . . . .", ". . . . ."]);
    for c in spawns_on(&Rules { board_match: 1.0, ..Rules::default() }, &board, 3000) {
        assert_eq!(c.lead(), 1);
        assert!(c.cells.iter().all(|d| d.1 <= 4));
        assert!(c.len() == 1 || c.cells.iter().any(|d| d.1 != 1), "{c:?}");
    }
}

#[test]
fn spawn_distribution_dice_odds_are_what_gets_dealt() {
    let boards = [
        Board::parse(&["1 1 1 . .", "1 1 . . .", ". . 2 2 2", ". . . . .", "4 4 . . 6"]),
        Board::parse(&["1 1 . . .", ". . . . .", "5 . . . .", ". . . . .", ". . . . ."]),
        topped(1),
    ];
    let default = Rules::default;
    let rules = [
        default(),
        Rules { board_match: 1.0, ..default() },
        Rules { board_match: 0.5, uniformity: 0.3, value_ratio: 0.5, headroom: 0, ..default() },
        Rules { one_pair: false, cluster_size: 2.6, ..default() },
        Rules { one_pair: false, no_repeat: false, cluster_size: 3.0, ..default() },
        Rules { largest: 2, value_ratio: 1.3, ..default() },
    ];
    for (board, rules, taken) in
        boards.iter().flat_map(|b| rules.iter().flat_map(move |r| [(b, r, vec![]), (b, r, vec![1, 3])]))
    {
        let mut rng = Rng::new(7);
        let dealt: Vec<_> = (0..8000).map(|_| cluster::spawn(rules, &mut rng, board, &taken)).collect();
        let odds = cluster::dice_odds(rules, board, &taken);
        assert!((odds.iter().sum::<f64>() - 1.0).abs() < 1e-9);
        for (v, (share, expect)) in (1..).zip(shares(&dealt).iter().zip(odds.iter().chain(&[0.0; 12]))) {
            assert!((share - expect).abs() < 0.02, "{v}: {share} vs {expect}, {rules:?}, taken {taken:?}\n{board:?}");
        }
    }
}

// Supply

#[test]
fn supply_restocks_the_placed_slot_and_keeps_the_others() {
    for len in [1, 3, 5] {
        let rules = Rules { slots: len, ..Rules::default() };
        let mut g = Game::with_board(rules, 3, Board::new(5, 5));
        assert_eq!(g.slots().len(), len);
        let slot = len / 2;
        let mut rotated = 0;
        let p = loop {
            if let Some(p) = g.board().positions().find(|&p| g.can_place(slot, 0, p)) {
                break p;
            }
            g.rotate(slot);
            rotated += 1;
            assert!(rotated < 4);
        };
        let mut others = g.slots().to_vec();
        let turn = g.place(slot, 0, p).unwrap();
        assert_eq!(g.slots().len(), len);
        assert!(turn.steps.iter().any(|s| matches!(s, Step::Spawn { index, .. } if *index == slot)));
        others.remove(slot);
        let mut kept = g.slots().to_vec();
        kept.remove(slot);
        assert_eq!(kept, others, "the other slots are untouched");
    }
}

/// Every legal (anchor, cell) for the first slot as it's turned now.
fn legal(g: &Game) -> Vec<(usize, Pos)> {
    (0..g.slot(0).len())
        .flat_map(|a| g.board().positions().map(move |p| (a, p)))
        .filter(|&(a, p)| g.can_place(0, a, p))
        .collect()
}

/// Turns the first slot until it has a legal placement, and returns the first one.
fn first_fit(g: &mut Game) -> Pos {
    for _ in 0..4 {
        if let Some(p) = g.board().positions().find(|&p| g.can_place(0, 0, p)) {
            return p;
        }
        g.rotate(0);
    }
    panic!("no legal placement in any rotation: {:?} {:?}", g.board(), g.slot(0));
}

#[test]
fn supply_distinct_slots_offers_every_value() {
    // Up to 5 may spawn, so eight slots always hold all of 1 to 5.
    let rules = Rules { slots: 8, distinct_slots: true, ..Rules::default() };
    let mut g = Game::with_board(rules, 3, topped(6));
    for _ in 0..12 {
        let top = g.board().top();
        for v in 1..top {
            assert!(g.slots().iter().any(|c| c.lead() == v), "no {v}: {:?}", g.slots());
        }
        let Some((slot, at)) =
            (0..8).flat_map(|i| g.board().positions().map(move |p| (i, p))).find(|&(i, p)| g.can_place(i, 0, p))
        else {
            break;
        };
        g.place(slot, 0, at).unwrap();
        // A rise in the top brings a value the other slots don't hold yet.
        if g.is_over() || g.board().top() > top {
            break;
        }
    }
}

#[test]
fn supply_slots_change_mid_game() {
    let mut g = Game::with_board(Rules::default(), 3, topped(4));
    let first = g.slots().to_vec();
    g.rules.slots = 8;
    assert_eq!(g.stock().iter().map(|(i, _)| *i).collect::<Vec<_>>(), (2..8).collect::<Vec<_>>());
    assert_eq!((g.slots().len(), &g.slots()[..2]), (8, &first[..]));
    g.rules.slots = 1;
    g.stock();
    assert_eq!(g.slots(), &first[..1]);
    // The opening keeps its single die until it's placed.
    let mut g = Game::new(Rules { slots: 8, ..Rules::default() }, 3);
    assert!(g.stock().is_empty());
    assert_eq!(g.slots().len(), 1);
    // A save made with another number of slots resumes with today's.
    let save = Game::with_board(Rules::default(), 3, topped(4)).to_save();
    assert_eq!(Game::from_save(Rules { slots: 5, ..Rules::default() }, &save).unwrap().slots().len(), 5);
}

// No dead clusters

const HOLES: [&str; 4] = ["1 2 3 4", "5 . 7 .", "2 3 4 5", ". 7 . 1"];

#[test]
fn no_dead_clusters_in_a_new_game() {
    let rules = Rules { width: 4, height: 4, slots: 4, cluster_size: 2.5, size_variety: 0.0, ..Rules::default() };
    let g = Game::with_board(rules, 11, Board::parse(&HOLES));
    for c in g.slots() {
        assert!(fits_anywhere(g.board(), c), "{c:?}");
        assert_eq!(c.len(), 1, "only single dice fit isolated holes");
    }
}

#[test]
fn no_dead_clusters_after_a_turn() {
    let rules = Rules { width: 4, height: 4, ..Rules::default() };
    let mut g = Game::with_board(rules, 11, Board::parse(&HOLES));
    g.set_slots(vec![single(6), cluster(&[(0, 0, 1), (1, 0, 2)])]);
    let turn = g.place(0, 0, Pos::new(1, 1)).unwrap();
    // The domino stays in slot 1 and fits nowhere on this board.
    assert!(turn.steps.iter().any(|s| matches!(s, Step::Replace { index: 1, .. })), "{:?}", turn.steps);
    assert!(g.slots().iter().all(|c| fits_anywhere(g.board(), c)));
}

// Ending

#[test]
fn ending_when_full_after_settling() {
    let rows = ["1 2 3 4", "5 6 7 8", "2 3 4 5", "6 7 8 ."];
    let mut g = Game::with_board(Rules { width: 4, height: 4, ..Rules::default() }, 1, Board::parse(&rows));
    g.set_slots(vec![single(1), single(2)]);
    let turn = g.place(0, 0, Pos::new(3, 3)).unwrap();
    assert_eq!(turn.steps.last(), Some(&Step::End));
    assert!(g.is_over());
    assert_eq!(g.place(0, 0, Pos::new(0, 0)), Err(PlaceError::Over));
}

#[test]
fn ending_not_while_a_merge_frees_cells() {
    let rows = ["1 2 3 4", "5 6 7 8", "2 3 4 5", "6 7 5 ."];
    let mut g = Game::with_board(Rules { width: 4, height: 4, ..Rules::default() }, 1, Board::parse(&rows));
    g.set_slots(vec![single(5), single(2)]);
    let turn = g.place(0, 0, Pos::new(3, 3)).unwrap();
    assert_eq!(merges(&turn).len(), 1);
    assert!(!g.is_over());
}

// Whole games

#[test]
fn same_seed_same_game() {
    let play = |seed| {
        let mut g = Game::new(Rules::default(), seed);
        let mut log = Vec::new();
        while !g.is_over() && log.len() < 200 {
            log.push(
                {
                    let p = first_fit(&mut g);
                    g.place(0, 0, p)
                }
                .unwrap(),
            );
        }
        (log, g.score())
    };
    assert_eq!(play(9), play(9));
    assert_ne!(play(9).1, play(10).1);
}

#[test]
fn invariants_hold_through_random_games() {
    for (seed, gravity) in (0..40).zip([None, Some(Dir::Down), Some(Dir::Left), Some(Dir::Up)].into_iter().cycle()) {
        let (width, height) = (3 + seed as usize % 4, 4 + seed as usize % 3);
        let rules = Rules { gravity, width, height, ..Rules::default() };
        let mut g = Game::new(rules.clone(), seed);
        let mut rng = Rng::new(seed ^ 0xabc);
        for _ in 0..400 {
            if g.is_over() {
                break;
            }
            for _ in 0..rng.below(4) {
                g.rotate(0);
            }
            let mut moves = legal(&g);
            for _ in 0..3 {
                if moves.is_empty() {
                    g.rotate(0);
                    moves = legal(&g);
                }
            }
            assert!(!moves.is_empty(), "no dead clusters");
            let (a, p) = moves[rng.below(moves.len())];
            g.place(0, a, p).unwrap();

            assert_eq!(g.slots().len(), rules.slots);
            assert!(g.board().neighborhoods().iter().all(|h| h.len() < rules.threshold), "settled to a fixed point");
            if let Some(dir) = gravity {
                assert!(g.board().is_settled(dir));
            }
            assert_eq!(g.is_over(), g.board().is_full());
        }
    }
}

#[test]
fn a_saved_game_resumes_exactly() {
    let cells = || (0..5).flat_map(|y| (0..5).map(move |x| Pos::new(x, y)));
    let mut game = Game::new(Rules::default(), 11);
    for _ in 0..8 {
        let at = cells().find(|&p| game.can_place(0, 0, p)).expect("room on the board");
        game.place(0, 0, at).unwrap();
    }
    let mut back = Game::from_save(Rules::default(), &game.to_save()).expect("a save");
    assert_eq!(back.to_save(), game.to_save());
    assert!(back.board() == game.board());
    assert_eq!(back.score(), game.score());
    // The generator carries over, so what comes next is the same.
    let at = cells().find(|&p| game.can_place(1, 0, p)).unwrap();
    assert_eq!(back.place(1, 0, at), game.place(1, 0, at));
}

#[test]
fn a_save_that_does_not_fit_starts_fresh() {
    let save = Game::with_board(Rules::default(), 11, Board::new(5, 5)).to_save();
    assert!(Game::from_save(Rules::default(), "").is_none());
    assert!(Game::from_save(Rules::default(), &save[..save.len() / 2]).is_none());
}

#[test]
fn opening_is_connected_1s_and_a_single_1_on_offer() {
    for (seed, threshold) in (0..60).zip([3, 2, 4, 5].into_iter().cycle()) {
        let rules = Rules { threshold, ..Rules::default() };
        let g = Game::new(rules, seed);
        let dice: Vec<_> = g.board().dice().collect();
        assert_eq!(dice.len(), threshold - 1);
        assert!(dice.iter().all(|(_, d)| d.value == 1));
        assert!(dice.iter().all(|(p, _)| dice.len() == 1 || dice.iter().any(|(q, _)| q.manhattan(*p) == 1)));
        assert_eq!(g.slots().len(), 1);
        assert_eq!(g.slot(0).cells, vec![(Pos::new(0, 0), 1)]);
    }
}

#[test]
fn opening_stays_together_under_gravity() {
    for seed in 0..40 {
        let g = Game::new(Rules { gravity: Some(Dir::Down), ..Rules::default() }, seed);
        let dice: Vec<_> = g.board().dice().collect();
        assert_eq!(dice[0].0.manhattan(dice[1].0), 1);
        assert!(dice.iter().any(|(p, _)| p.y == 4));
    }
}

#[test]
fn opening_the_first_move_can_merge_and_stocks_every_slot() {
    for seed in 0..40 {
        let mut g = Game::new(Rules::default(), seed);
        let at = g
            .board()
            .positions()
            .find(|&p| g.can_place(0, 0, p) && g.board().dice().filter(|(q, _)| q.manhattan(p) == 1).count() > 0);
        let turn = g.place(0, 0, at.unwrap()).unwrap();
        assert!(turn.score > 0.0, "the merge scored");
        assert_eq!(g.slots().len(), 2);
        assert_eq!(turn.steps.iter().filter(|s| matches!(s, Step::Spawn { .. })).count(), 2);
    }
}

#[test]
fn opening_survives_a_save_before_its_first_move() {
    let g = Game::new(Rules::default(), 5);
    let back = Game::from_save(Rules::default(), &g.to_save()).expect("a save");
    assert_eq!(back.slots(), g.slots());
    assert_eq!(back.board(), g.board());
}

#[test]
fn spawn_distribution_never_passes_the_boards_top() {
    let rules = Rules::default();
    let mut rng = Rng::new(9);
    for top in 2..=12u32 {
        for _ in 0..2000 {
            let c = cluster::spawn(&rules, &mut rng, &topped(top), &[]);
            assert!(c.cells.iter().all(|d| (1..=top).contains(&d.1)), "top {top}: {c:?}");
        }
    }
}

#[test]
fn spawn_distribution_climbs_with_the_top() {
    // The share of dice at 4 or more grows as the board's top rises.
    let rules = Rules::default();
    let high = |top: u32| {
        let mut rng = Rng::new(11);
        let values: Vec<u32> =
            (0..6000).flat_map(|_| cluster::spawn(&rules, &mut rng, &topped(top), &[]).cells).map(|d| d.1).collect();
        values.iter().filter(|&&v| v >= 4).count() as f64 / values.len() as f64
    };
    let (at3, at5, at9) = (high(3), high(5), high(9));
    assert_eq!(at3, 0.0);
    assert!(at3 < at5 && at5 < at9, "{at3} {at5} {at9}");
}

#[test]
fn spawn_distribution_headroom_keeps_spawns_below_the_top() {
    let rules = Rules { headroom: 2, ..Rules::default() };
    assert_eq!(cluster::ceiling(&rules, 7), 5);
    // Never below 2, so the variety rules can hold early on.
    assert_eq!(cluster::ceiling(&rules, 3), 2);
    let mut rng = Rng::new(12);
    assert!((0..2000).all(|_| cluster::spawn(&rules, &mut rng, &topped(7), &[]).cells.iter().all(|d| d.1 <= 5)));
}

#[test]
fn spawn_distribution_reads_the_boards_top_in_play() {
    // Starting from a board topped by a 3, no stocked, spawned or replacing
    // cluster ever passes the board's top as it is when the cluster arrives.
    let mut board = Board::new(5, 5);
    board.set(Pos::new(0, 0), Some(Die { value: 3, born: 0 }));
    let mut g = Game::with_board(Rules::default(), 3, board);
    assert!(g.slots().iter().flat_map(|c| &c.cells).all(|d| d.1 <= 3));
    while !g.is_over() {
        let Some(at) = g.board().positions().find(|&p| g.can_place(0, 0, p)) else { break };
        let turn = g.place(0, 0, at).unwrap();
        let top = g.board().dice().map(|(_, d)| d.value).max().unwrap();
        for step in &turn.steps {
            if let Step::Spawn { cluster, .. } | Step::Replace { cluster, .. } = step {
                assert!(cluster.cells.iter().all(|d| d.1 <= top), "top {top}: {cluster:?}");
            }
        }
    }
}

// Modes

#[test]
fn mode_packed_is_the_shipped_game() {
    assert_eq!(Rules::packed(), Rules::default());
    let r = Rules::packed();
    assert_eq!((r.width, r.height, r.gravity, r.largest), (5, 5, None, 3));
}

#[test]
fn mode_stacked_is_smaller_falls_up_and_has_no_3s() {
    let r = Rules::stacked();
    assert!(r.width * r.height < Rules::packed().width * Rules::packed().height);
    assert_eq!(r.gravity, Some(Dir::Up));
    let all = spawns(&r, 4000);
    assert!(all.iter().all(|c| c.len() <= 2));
    assert!(all.iter().any(|c| c.len() == 2) && all.iter().any(|c| c.len() == 1));
}

#[test]
fn mode_names_round_trip() {
    for m in Mode::ALL {
        assert_eq!(Mode::from_name(m.name()), Some(m));
    }
    assert_eq!(Mode::from_name("tall"), None);
}

#[test]
fn spawn_distribution_largest_drops_bigger_sizes() {
    for largest in 1..=3 {
        let all = spawns(&Rules { largest, ..Rules::default() }, 3000);
        assert!(all.iter().all(|c| c.len() <= largest), "largest {largest}");
        assert!(all.iter().any(|c| c.len() == largest));
    }
    // An average that only dropped sizes could give deals the largest left.
    let all = spawns(&Rules { largest: 2, cluster_size: 3.0, ..Rules::default() }, 200);
    assert!(all.iter().all(|c| c.len() == 2));
}

#[test]
fn board_wide_and_tall_shapes() {
    let mut b = Board::parse(&["1 . . . 2", ". 3 . . ."]);
    assert_eq!((b.width(), b.height()), (5, 2));
    assert!(b.contains(Pos::new(4, 1)) && !b.contains(Pos::new(1, 2)) && !b.contains(Pos::new(5, 0)));
    assert_eq!(b.positions().count(), 10);
    b.fall(Dir::Right);
    assert_eq!(b, Board::parse(&[". . . 1 2", ". . . . 3"]));
    b.fall(Dir::Down);
    assert_eq!(b, Board::parse(&[". . . . 2", ". . . 1 3"]));
    let mut tall = Board::parse(&["1", ".", "2"]);
    tall.fall(Dir::Up);
    assert_eq!(tall, Board::parse(&["1", "2", "."]));
}

#[test]
fn legality_respects_both_sides_of_an_uneven_board() {
    let rules = Rules { width: 6, height: 3, ..Rules::default() };
    let mut g = Game::with_board(rules, 1, Board::new(6, 3));
    g.set_slots(vec![cluster(&[(0, 0, 1), (0, 1, 2), (0, 2, 3)]), single(1)]);
    assert!(g.can_place(0, 0, Pos::new(5, 0)));
    assert!(!g.can_place(0, 0, Pos::new(0, 1)), "an upright I is taller than room left");
    // Lying down, the anchor is its right end.
    g.rotate(0);
    assert!(g.can_place(0, 0, Pos::new(5, 2)));
    assert!(!g.can_place(0, 0, Pos::new(1, 2)));
}

#[test]
fn a_saved_game_resumes_in_its_mode() {
    let mut game = Game::new(Rules::stacked(), 4);
    for _ in 0..5 {
        let at = first_fit(&mut game);
        game.place(0, 0, at).unwrap();
    }
    // Whatever the rules now say, the board's shape, gravity and largest come back.
    let back = Game::from_save(Rules::packed(), &game.to_save()).expect("a save");
    assert_eq!(back.rules, game.rules);
    assert_eq!(back.to_save(), game.to_save());
    let custom = Rules { width: 7, height: 3, gravity: Some(Dir::Left), largest: 1, ..Rules::default() };
    let g = Game::new(custom.clone(), 2);
    assert_eq!(Game::from_save(Rules::default(), &g.to_save()).unwrap().rules, custom);
}

#[test]
fn a_save_from_before_modes_still_resumes() {
    let old = "dice1 5 30 4 99 2 1 1 1 2 2 1 2 3 2 1 0 0 2 1 2 0 0 1 1 0 3";
    let g = Game::from_save(Rules::default(), old).expect("an old save");
    assert_eq!((g.rules.width, g.rules.height), (5, 5));
    assert_eq!(g.board().dice().count(), 2);
}
