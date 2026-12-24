//! A greedy bot playing whole games, for tuning the spawn rules:
//! `cargo run --release -p dice --example bot -- value_ratio=0.9 headroom=1`. Each turn it takes
//! the placement that scores most, then the one that leaves the fewest dice.

use dice::{Game, Pos, Rules, Step};

const GAMES: u64 = 60;
const LIMIT: usize = 3000;

/// The best placement's slot, turns and cell, if there's one.
fn best(g: &Game) -> Option<(usize, usize, Pos)> {
    let mut top: Option<(f64, usize, (usize, usize, Pos))> = None;
    for slot in 0..g.slots().len() {
        let mut turned = g.clone();
        for turns in 0..4 {
            for at in g.board().positions() {
                let mut trial = turned.clone();
                let Ok(turn) = trial.place(slot, 0, at) else { continue };
                let dice = trial.board().dice().count();
                if top.is_none_or(|(s, d, _)| turn.score > s || (turn.score == s && dice < d)) {
                    top = Some((turn.score, dice, (slot, turns, at)));
                }
            }
            turned.rotate(slot);
        }
    }
    top.map(|t| t.2)
}

fn main() {
    let mut r = Rules::default();
    for arg in std::env::args().skip(1) {
        let Some((k, v)) = arg.split_once('=') else { continue };
        let v: f64 = v.parse().expect("number");
        match k {
            "value_ratio" => r.value_ratio = v,
            "board_match" => r.board_match = v,
            "uniformity" => r.uniformity = v,
            "cluster_size" => r.cluster_size = v,
            "size_variety" => r.size_variety = v,
            "slots" => r.slots = v as usize,
            "distinct_slots" => r.distinct_slots = v != 0.0,
            "headroom" => r.headroom = v as u32,
            _ => panic!("unknown rule {k}"),
        }
    }
    let mut rows = Vec::new();
    // Spawned dice by how far they sit from the board's top die: below, at, above.
    let (mut below, mut at_top, mut above) = (0usize, 0usize, 0usize);
    for seed in 0..GAMES {
        let mut g = Game::new(r.clone(), seed);
        let mut turns = 0;
        while !g.is_over() && turns < LIMIT {
            let Some((slot, rotate, at)) = best(&g) else { break };
            for _ in 0..rotate {
                g.rotate(slot);
            }
            let turn = g.place(slot, 0, at).unwrap();
            let top = g.board().dice().map(|(_, d)| d.value).max().unwrap_or(1);
            for step in &turn.steps {
                let Step::Spawn { cluster, .. } = step else { continue };
                for &(_, v) in &cluster.cells {
                    match v.cmp(&top) {
                        std::cmp::Ordering::Less => below += 1,
                        std::cmp::Ordering::Equal => at_top += 1,
                        std::cmp::Ordering::Greater => above += 1,
                    }
                }
            }
            turns += 1;
        }
        let top = g.board().dice().map(|(_, d)| d.value).max().unwrap_or(0);
        rows.push((turns as f64, g.score(), top as f64));
    }
    let mid = |f: fn(&(f64, f64, f64)) -> f64| {
        let mut v: Vec<f64> = rows.iter().map(f).collect();
        v.sort_by(f64::total_cmp);
        v[v.len() / 2]
    };
    println!("median of {GAMES}: {} turns, score {}, top die {}", mid(|r| r.0), mid(|r| r.1), mid(|r| r.2));
    let all = (below + at_top + above).max(1) as f64;
    println!(
        "spawned dice vs the board's top die: {:.1}% below, {:.1}% equal, {:.1}% above",
        100.0 * below as f64 / all,
        100.0 * at_top as f64 / all,
        100.0 * above as f64 / all
    );
}
