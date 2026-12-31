//! One test group per spec policy, named after it.

use glam::Vec2;

use num_bigint::BigUint;

use crate::*;

const DT: f32 = 1.0 / 120.0;

/// No well, so tests see only the forces they're about.
fn calm() -> Physics {
    Physics { well: 0.0, ..Physics::default() }
}

fn run(field: &mut Field, p: &Physics, secs: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(secs / DT).round() as usize {
        field.step(p, DT);
        events.extend(field.take_events());
    }
    events
}

/// Blobs placed in a row, `gap` apart centre to centre.
fn row(field: &mut Field, blobs: &[(u8, u32)], gap: f32) -> Vec<u32> {
    let start = -gap * (blobs.len() as f32 - 1.0) / 2.0;
    blobs.iter().enumerate().map(|(i, &(g, v))| field.add(g, v, Vec2::new(start + gap * i as f32, 0.0))).collect()
}

fn values(field: &Field) -> Vec<Value> {
    let mut v: Vec<Value> = field.blobs.iter().map(|b| b.value).collect();
    v.sort();
    v
}

#[test]
fn motion_a_pair_settles_near_the_lennard_jones_rest_distance() {
    let p = calm();
    let mut f = Field::new();
    // The default fluid is viscous: from just outside rest it takes seconds.
    row(&mut f, &[(0, 1), (1, 1)], 45.0);
    run(&mut f, &p, 8.0);
    let d = f.blobs[0].pos.distance(f.blobs[1].pos);
    let rest = p.sigma * 2f32.powf(1.0 / 6.0);
    assert!((d - rest).abs() < 1.0, "rest {rest}, got {d}");
}

#[test]
fn motion_overlapping_blobs_push_apart_without_exploding() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 1), (1, 1)], 2.0);
    run(&mut f, &p, 2.0);
    let d = f.blobs[0].pos.distance(f.blobs[1].pos);
    assert!(d.is_finite() && d > p.sigma && d < 2.0 * p.ring, "{d}");
}

#[test]
fn motion_the_well_pulls_a_lone_blob_toward_the_centre() {
    let p = Physics::default();
    let mut f = Field::new();
    f.add(0, 1, Vec2::new(150.0, 0.0));
    // The centre follows the blobs, so pin it to watch the pull alone.
    let mut x = 150.0;
    for _ in 0..120 {
        f.centre = Vec2::ZERO;
        f.step(&p, DT);
        assert!(f.blobs[0].pos.x < x);
        x = f.blobs[0].pos.x;
    }
}

#[test]
fn motion_rest_friction_brings_a_drifting_blob_fully_to_rest() {
    let p = Physics { rest: 30.0, ..calm() };
    let mut f = Field::new();
    let id = f.add(0, 2, Vec2::ZERO);
    f.blobs[0].vel = Vec2::new(4.0, 0.0);
    run(&mut f, &p, 0.5);
    assert_eq!(f.blob(id).unwrap().vel, Vec2::ZERO);
}

#[test]
fn motion_without_rest_friction_damping_never_quite_stops_a_blob() {
    let mut f = Field::new();
    let id = f.add(0, 2, Vec2::ZERO);
    f.blobs[0].vel = Vec2::new(4.0, 0.0);
    run(&mut f, &calm(), 0.5);
    assert!(f.blob(id).unwrap().vel.x > 0.0);
}

#[test]
fn motion_the_centre_tracks_the_centre_of_mass() {
    let p = calm();
    let mut f = Field::new();
    f.add(0, 1, Vec2::new(100.0, 40.0));
    run(&mut f, &p, 2.0);
    assert!(f.centre.distance(Vec2::new(100.0, 40.0)) < 1.0, "{}", f.centre);
}

#[test]
fn motion_same_seed_same_field() {
    let p = Physics::default();
    let make = || {
        let mut f = Field::new();
        f.seed(&p, &mut Rng::new(42), GROUPS);
        f.launch(&p, 1.0, 0, 2);
        run(&mut f, &p, 2.0);
        f
    };
    let (a, b) = (make(), make());
    assert_eq!(a.blobs, b.blobs);
}

#[test]
fn identity_different_groups_never_bond_or_merge() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 1), (1, 1), (2, 1)], 39.0);
    let events = run(&mut f, &p, 2.0);
    assert!(events.is_empty(), "{events:?}");
    assert!(f.bonds.is_empty());
}

#[test]
fn identity_different_values_never_bond() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 1), (0, 2)], 39.0);
    run(&mut f, &p, 1.0);
    assert!(f.bonds.is_empty());
}

#[test]
fn bonding_a_touching_identical_pair_bonds_below_m() {
    let p = calm();
    let mut f = Field::new();
    let ids = row(&mut f, &[(0, 4), (0, 4)], 39.0);
    let events = run(&mut f, &p, 0.1);
    assert_eq!(f.bonds, vec![(ids[0], ids[1])]);
    assert!(events.contains(&Event::Bonded { a: ids[0], b: ids[1] }));
}

#[test]
fn bonding_a_bond_holds_a_pair_together_past_cohesion_range() {
    let p = calm();
    let mut f = Field::new();
    let ids = row(&mut f, &[(0, 4), (0, 4)], 39.0);
    run(&mut f, &p, 0.1);
    // Fling them apart, beyond where Lennard-Jones would let go.
    f.blobs[0].vel = Vec2::new(-1500.0, 0.0);
    f.blobs[1].vel = Vec2::new(1500.0, 0.0);
    run(&mut f, &p, 4.0);
    assert!(f.bonded(ids[0], ids[1]));
    let d = f.blobs[0].pos.distance(f.blobs[1].pos);
    assert!(d < 2.0 * p.radius * p.touch * 1.5, "spring pulled them back: {d}");
}

#[test]
fn bonding_with_m_2_a_touching_pair_merges_at_once_so_bonds_never_form() {
    let p = Physics { m: 2, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 4), (0, 4)], 39.0);
    let events = run(&mut f, &p, 1.0);
    assert!(!events.iter().any(|e| matches!(e, Event::Bonded { .. })));
    assert_eq!(values(&f), vec![8]);
}

#[test]
fn threshold_a_neighborhood_reaching_m_merges() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    run(&mut f, &p, 1.0);
    assert_eq!(values(&f), vec![4]);
}

#[test]
fn threshold_a_neighborhood_below_m_does_not_merge() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2)], 39.0);
    run(&mut f, &p, 1.0);
    assert_eq!(values(&f), vec![2, 2]);
}

#[test]
fn threshold_the_whole_neighborhood_merges_whatever_its_size() {
    // Four in a chain reach m = 3 together: all four merge, and the one over
    // m doubles once more.
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(1, 1), (1, 1), (1, 1), (1, 1)], 39.0);
    run(&mut f, &p, 1.5);
    assert_eq!(values(&f), vec![4]);
}

#[test]
fn threshold_bonds_connect_a_neighborhood() {
    // Two bonded pairs; one partner of each touches. The bonds carry the
    // neighborhood past m, so all four merge.
    let p = calm();
    let mut f = Field::new();
    let a = f.add(0, 1, Vec2::new(-200.0, 0.0));
    let b = f.add(0, 1, Vec2::new(-161.0, 0.0));
    let c = f.add(0, 1, Vec2::new(200.0, 0.0));
    let d = f.add(0, 1, Vec2::new(239.0, 0.0));
    run(&mut f, &p, 0.05);
    assert_eq!(f.bonds.len(), 2, "{:?}", (a, b, c, d));
    // Bring b and c together.
    let left = f.blobs.iter().position(|x| x.id == b).unwrap();
    let right = f.blobs.iter().position(|x| x.id == c).unwrap();
    f.blobs[left].pos = Vec2::new(0.0, 0.0);
    f.blobs[right].pos = Vec2::new(39.0, 0.0);
    run(&mut f, &p, 2.0);
    assert_eq!(values(&f), vec![4]);
}

#[test]
fn merging_value_doubles_at_m_and_again_per_extra_blob() {
    assert_eq!(merged_value(4, 3, 3), 8);
    assert_eq!(merged_value(4, 4, 3), 16);
    assert_eq!(merged_value(4, 5, 3), 32);
    assert_eq!(merged_value(4, 2, 2), 8);
    assert_eq!(merged_value(4, 3, 2), 16);
}

#[test]
fn merging_converges_on_the_shared_centre() {
    let p = calm();
    let mut f = Field::new();
    // An L: the shared centre isn't any blob's position.
    f.add(2, 8, Vec2::new(0.0, 0.0));
    f.add(2, 8, Vec2::new(39.0, 0.0));
    f.add(2, 8, Vec2::new(0.0, 39.0));
    let events = run(&mut f, &p, 1.0);
    let at = events.iter().find_map(|e| if let Event::Merged { at, .. } = e { Some(*at) } else { None }).unwrap();
    assert!(at.distance(Vec2::new(13.0, 13.0)) < 6.0, "{at}");
}

#[test]
fn merging_takes_about_the_convergence_time() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    let mut t = 0.0;
    while f.blobs.len() > 1 {
        f.step(&p, DT);
        t += DT;
        assert!(t < 1.0, "merge never finished");
    }
    assert!(t > 0.1 && t < 2.0 * p.merge_secs, "{t}");
}

#[test]
fn merging_an_identical_blob_touching_a_converging_blob_joins() {
    let p = calm();
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    f.step(&p, DT);
    assert_eq!(f.merges.len(), 1);
    // A fourth arrives next to the merge as it converges.
    f.add(0, 2, Vec2::new(0.0, 40.0));
    run(&mut f, &p, 1.0);
    assert_eq!(values(&f), vec![8], "four blobs: doubled twice");
}

#[test]
fn merging_the_new_blob_pushes_its_neighbours_away() {
    let p = Physics { epsilon: 0.0, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    let other = f.add(1, 1, Vec2::new(0.0, 45.0));
    let mut pushed = false;
    for _ in 0..240 {
        f.step(&p, DT);
        for e in f.take_events() {
            if matches!(e, Event::Merged { .. }) {
                pushed = f.blob(other).unwrap().vel.y > 0.0;
            }
        }
    }
    assert!(pushed);
}

#[test]
fn launching_moves_toward_the_centre_at_the_fixed_speed() {
    let p = Physics::default();
    let mut f = Field::new();
    let id = f.launch(&p, 0.0, 0, 1);
    let b = f.blob(id).unwrap();
    assert!((b.pos - Vec2::new(p.ring, 0.0)).length() < 1e-3);
    assert!((b.vel - Vec2::new(-p.launch_speed(), 0.0)).length() < 1e-2);
}

#[test]
fn launching_an_unobstructed_blob_coasts_about_its_reach() {
    let p = Physics { well: 0.0, ..Physics::default() };
    let mut f = Field::new();
    f.launch(&p, 0.0, 0, 1);
    // Pin the centre, so the launch alone moves the blob.
    for _ in 0..600 {
        f.centre = Vec2::ZERO;
        f.step(&p, DT);
    }
    let x = f.blobs[0].pos.x;
    let expected = p.ring * (1.0 - p.launch_reach);
    assert!((x - expected).abs() < p.ring * 0.05, "{x} vs {expected}");
}

#[test]
fn seeding_opens_with_10_to_13_blobs_of_values_2_to_8() {
    let p = Physics::default();
    for seed in 0..20 {
        let mut f = Field::new();
        f.seed(&p, &mut Rng::new(seed), GROUPS);
        assert!((10..=13).contains(&f.blobs.len()));
        assert!(f.blobs.iter().all(|b| [2, 4, 8].iter().any(|&v| b.value == v) && b.group < GROUPS));
    }
}

#[test]
fn seeding_no_two_blobs_start_overlapping() {
    let p = Physics::default();
    let mut f = Field::new();
    f.seed(&p, &mut Rng::new(3), GROUPS);
    for a in &f.blobs {
        for b in &f.blobs {
            if a.id != b.id {
                assert!(a.pos.distance(b.pos) > p.sigma, "{} {}", a.pos, b.pos);
            }
        }
    }
}

#[test]
fn merging_a_launched_blob_landing_waits_the_delay_before_converging() {
    let p = Physics { merge_delay: 0.2, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    f.blobs[2].launched = true;
    run(&mut f, &p, 0.15);
    assert!(f.merges.is_empty(), "still under ordinary physics");
    assert_eq!(f.pending.len(), 1);
    run(&mut f, &p, 1.0);
    assert_eq!(values(&f), vec![4]);
}

#[test]
fn merging_without_a_launched_blob_starts_at_once_whatever_the_delay() {
    let p = Physics { merge_delay: 0.2, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    f.step(&p, DT);
    assert_eq!(f.merges.len(), 1);
}

/// A bonded pair, and a launched blob that lands beside it and ricochets.
fn ricochet(hold: f32) -> Field {
    let p = Physics { merge_delay: 0.15, merge_hold: hold, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2)], 39.0);
    run(&mut f, &p, 0.05);
    let id = f.add(0, 2, Vec2::new(19.5 + 39.0, 0.0));
    let k = f.blobs.iter().position(|b| b.id == id).unwrap();
    f.blobs[k].launched = true;
    f.blobs[k].vel = Vec2::new(400.0, 0.0);
    run(&mut f, &p, 0.25);
    f
}

#[test]
fn merging_a_launched_blob_that_ricochets_within_the_hold_distance_still_merges() {
    let f = ricochet(2.5);
    assert!(f.merges.len() == 1 || values(&f) == vec![4], "{:?}", values(&f));
}

#[test]
fn merging_a_launched_blob_that_ricochets_past_the_hold_distance_is_let_go() {
    let f = ricochet(1.0);
    assert!(f.merges.is_empty() && values(&f) == vec![2, 2, 2], "{:?}", values(&f));
}

#[test]
fn merging_a_launched_blob_that_grazes_another_colour_first_still_waits() {
    let p = Physics { merge_delay: 0.3, ..calm() };
    let mut f = Field::new();
    f.add(1, 1, Vec2::new(0.0, 100.0));
    let id = f.add(0, 2, Vec2::new(0.0, 139.0));
    f.blobs[1].launched = true;
    f.step(&p, DT);
    // Then it rolls in beside two of its own.
    row(&mut f, &[(0, 2), (0, 2)], 39.0);
    let k = f.blobs.iter().position(|b| b.id == id).unwrap();
    f.blobs[k].pos = Vec2::new(0.0, 39.0);
    run(&mut f, &p, 0.2);
    assert!(f.merges.is_empty(), "still within the delay");
    run(&mut f, &p, 1.0);
    assert!(values(&f).iter().any(|v| *v == 4), "{:?}", values(&f));
}

#[test]
fn merging_with_the_delay_on_the_whole_clump_the_jolt_triggers_nothing_early() {
    let p = Physics { merge_delay: 0.3, delay_clump: true, ..calm() };
    let mut f = Field::new();
    f.add(1, 1, Vec2::new(0.0, 200.0));
    let id = f.add(0, 64, Vec2::new(0.0, 239.0));
    f.blobs[1].launched = true;
    f.step(&p, DT);
    assert!(!f.blob(id).unwrap().launched);
    // Elsewhere, three come together during the jolt.
    row(&mut f, &[(2, 4), (2, 4), (2, 4)], 39.0);
    run(&mut f, &p, 0.2);
    assert!(f.merges.is_empty());
    run(&mut f, &p, 1.0);
    assert!(values(&f).iter().any(|v| *v == 8), "{:?}", values(&f));
}

#[test]
fn merging_without_the_whole_clump_delay_merges_elsewhere_start_at_once() {
    let p = Physics { merge_delay: 0.3, delay_clump: false, ..calm() };
    let mut f = Field::new();
    f.add(1, 1, Vec2::new(0.0, 200.0));
    f.add(0, 64, Vec2::new(0.0, 239.0));
    f.blobs[1].launched = true;
    f.step(&p, DT);
    row(&mut f, &[(2, 4), (2, 4), (2, 4)], 39.0);
    f.step(&p, DT);
    assert_eq!(f.merges.len(), 1);
}

#[test]
fn merging_a_launched_blob_does_not_join_a_converging_merge_until_its_delay_ends() {
    let p = Physics { merge_delay: 0.3, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    f.step(&p, DT);
    assert_eq!(f.merges.len(), 1);
    let id = f.add(0, 2, Vec2::new(0.0, 40.0));
    let k = f.blobs.iter().position(|b| b.id == id).unwrap();
    f.blobs[k].launched = true;
    f.step(&p, DT);
    assert!(f.blob(id).unwrap().merging.is_none());
}

#[test]
fn merging_a_merged_blob_waits_the_chain_delay_before_merging_again() {
    let p = Physics { chain_delay: 0.4, merge_push: 0.0, ..calm() };
    let mut f = Field::new();
    row(&mut f, &[(0, 2), (0, 2), (0, 2)], 39.0);
    // Two 4s waiting just below and above where the new 4 will appear.
    f.add(0, 4, Vec2::new(0.0, 39.0));
    f.add(0, 4, Vec2::new(0.0, -39.0));
    let mut made = None;
    let mut began_after = None;
    let mut t = 0.0;
    while t < 2.0 {
        f.step(&p, DT);
        t += DT;
        for e in f.take_events() {
            match e {
                Event::Merged { value, .. } if value == 4 => made = Some(t),
                Event::MergeBegan { .. } if made.is_some() => began_after = Some(t),
                _ => {}
            }
        }
    }
    let (made, began) = (made.unwrap(), began_after.expect("the 4s merged in the end"));
    assert!(began - made >= 0.4 - DT, "{made} → {began}");
}

// The game: pool window, draw, scoring, exclude, nova, ending.

/// Rules whose pool holds 3 values at any peak, so exclusion is easy to see.
fn narrow() -> Rules {
    Rules { grace_at: 4, slip_at: 1000, group_at: 1000, ..Rules::default() }
}

/// A game on a hand-built field, with the queue filled for its peak, on
/// [`narrow`] rules.
fn game(p: &Physics, blobs: &[(u8, u32, Vec2)]) -> Game {
    let mut g = past_opening(p, narrow(), 1);
    for &(group, value, pos) in blobs {
        g.field.add(group, value, pos);
    }
    g.step(p, DT);
    g
}

/// A game with an empty field, its opening over, three groups in play and
/// difficulty held still.
fn past_opening(p: &Physics, rules: Rules, seed: u64) -> Game {
    let mut g = Game::new(p, rules, seed);
    g.field = Field::new();
    g.script.clear();
    g.queue.clear();
    (g.groups, g.record) = (3, 31);
    g
}

fn play(g: &mut Game, p: &Physics, secs: f32) -> Vec<Event> {
    let mut events = Vec::new();
    for _ in 0..(secs / DT).round() as usize {
        g.step(p, DT);
        events.extend(g.take_events());
    }
    events
}

/// Out of the way: blobs that keep a field from emptying, none identical.
fn bystanders() -> Vec<(u8, u32, Vec2)> {
    vec![(0, 2, Vec2::new(-150.0, 0.0)), (1, 4, Vec2::new(150.0, 0.0)), (2, 8, Vec2::new(0.0, -150.0))]
}

#[test]
fn pool_window_opens_at_8_4_2() {
    let r = Rules::default();
    assert_eq!(r.pool(8, 0), vec![2, 4, 8]);
    // Below a peak of 8 the ceiling holds at 8 and the window at 3.
    assert_eq!(r.pool(1, 0), vec![2, 4, 8]);
    assert_eq!(r.pool(16, 0), vec![2, 4, 8]);
}

#[test]
fn pool_window_slides_up_with_the_ceiling_at_half_the_peak() {
    let r = Rules::default();
    assert_eq!(r.pool(32, 0), vec![4, 8, 16]);
    assert_eq!(r.pool(256, 0), vec![32, 64, 128]);
}

/// Values 2^lo to 2^hi.
fn span(lo: u32, hi: u32) -> Vec<Value> {
    (lo..=hi).map(Value::pow2).collect()
}

#[test]
fn pool_growth_holds_every_value_from_2_until_the_grace() {
    let r = Rules::default();
    assert_eq!(r.pool(64, 6), span(1, 5));
    assert_eq!(r.pool(2048, 11), span(1, 10));
    assert_eq!(r.pool(4096, 12), span(1, 11), "2 to 2048, 11 values");
}

#[test]
fn pool_grace_raises_the_floor_with_the_ceiling() {
    let r = Rules::default();
    assert_eq!(r.pool(8192, 13), span(2, 12), "2 goes from 4k to 8k");
    assert_eq!(r.pool(16384, 14), span(3, 13), "and 4 from 8k to 16k");
    assert!((12..19).all(|level| r.width(level) == 11));
}

#[test]
fn pool_slip_grows_by_the_new_value_every_4th_doubling_from_512k() {
    let r = Rules::default();
    let widths: Vec<u32> = (18..=24).map(|level| r.width(level)).collect();
    assert_eq!(widths, vec![11, 12, 12, 12, 12, 13, 13]);
    assert_eq!(r.pool(Value::pow2(19), 19), span(7, 18), "the floor holds as the pool grows");
}

#[test]
fn pool_eras_repeat_grace_then_slip_after_each_new_group() {
    let r = Rules::default();
    assert_eq!((r.groups(23), r.groups(24)), (2, 3), "a new group at 16M");
    assert!((24..31).all(|level| r.width(level) == 13), "grace again");
    assert_eq!((r.width(31), r.width(35)), (14, 15));
    assert_eq!((r.groups(36), r.groups(48), r.groups(60)), (4, 5, 6));
    assert_eq!(r.groups(200), GROUPS, "groups stop at their cap");
    assert_eq!(r.width(60 + 12), r.width(60) + 2, "and the pool keeps slipping");
    assert_eq!(Rules { max_groups: 4, ..r }.groups(200), 4);
}

#[test]
fn pool_window_never_goes_below_2() {
    let r = Rules { ceiling: 4, ..Rules::default() };
    assert_eq!(r.pool(4, 6), vec![2, 4]);
    assert_eq!(Rules { ceiling: 1, ..r }.pool(1, 0), vec![2]);
}

#[test]
fn draw_values_come_from_the_pool_favouring_low_values() {
    let p = Physics::default();
    let mut g = past_opening(&p, Rules { queue: 30_000, ..Rules::default() }, 3);
    g.field.add(0, 8, Vec2::ZERO);
    g.field.add(1, 8, Vec2::new(0.0, 100.0));
    g.step(&p, DT);
    let pool = g.pool();
    let counts: Vec<usize> = pool.iter().map(|&v| g.queue.iter().filter(|e| e.1 == v).count()).collect();
    assert_eq!(counts.iter().sum::<usize>(), g.queue.len(), "every value from {pool:?}");
    for i in 1..counts.len() {
        let ratio = counts[i] as f64 / counts[i - 1] as f64;
        assert!((ratio - 0.8).abs() < 0.05, "weight 1 / 1.25^i: {counts:?}");
    }
}

#[test]
fn draw_groups_are_uniform() {
    let p = Physics::default();
    let mut g = past_opening(&p, Rules { queue: 30_000, ..Rules::default() }, 4);
    g.field.add(0, 8, Vec2::ZERO);
    g.field.add(1, 8, Vec2::new(0.0, 100.0));
    g.step(&p, DT);
    for group in 0..3 {
        let share = g.queue.iter().filter(|e| e.0 == group).count() as f64 / g.queue.len() as f64;
        assert!((share - 1.0 / 3.0).abs() < 0.02, "group {group}: {share}");
    }
    assert!(g.queue.iter().all(|e| e.0 < 3), "only groups in play");
}

#[test]
fn draw_the_queue_holds_2_and_launching_moves_it_up() {
    let p = Physics::default();
    let mut g = game(&p, &bystanders());
    assert_eq!(g.queue.len(), 2);
    let (head, next) = (g.queue[0], g.queue[1]);
    let id = g.launch(&p, 0.0).unwrap();
    let b = g.field.blob(id).unwrap();
    assert_eq!((b.group, b.value), head);
    assert_eq!(g.queue.len(), 2);
    assert_eq!(g.queue[0], next);
}

#[test]
fn draw_queued_values_the_pool_no_longer_allows_are_rerolled() {
    let p = calm();
    let mut blobs = bystanders();
    blobs.push((0, 128, Vec2::new(0.0, 150.0)));
    let mut g = game(&p, &blobs);
    g.queue = vec![(1, Value::from(2)), (2, Value::from(16))];
    g.step(&p, DT);
    let pool = g.pool();
    assert_eq!(pool, vec![16, 32, 64]);
    assert_eq!(g.queue[1], (2, Value::from(16)), "allowed entries stay");
    assert_eq!(g.queue[0].0, 1, "a re-roll keeps the group");
    assert!(pool.contains(&g.queue[0].1));
}

#[test]
fn scoring_a_merge_of_n_raises_the_combo_by_n_minus_1_and_scores_value_times_combo() {
    let p = calm();
    let mut blobs = bystanders();
    blobs.extend([(0, 8, Vec2::new(-40.0, 0.0)), (0, 8, Vec2::ZERO), (0, 8, Vec2::new(40.0, 0.0))]);
    let mut g = game(&p, &blobs);
    let events = play(&mut g, &p, 1.0);
    // Three 8s make a 16 and lift the combo from 1 to 3.
    assert!(events.iter().any(|e| matches!(e, Event::Scored { points, combo: 3, .. } if *points == 48u32.into())));
    assert_eq!(g.score, BigUint::from(48u32));
    assert_eq!(g.combo, 3);
}

fn trio(g: &mut Game, value: u32, x: f32) {
    for dx in [-40.0, 0.0, 40.0] {
        g.field.add(1, value, Vec2::new(x + dx, 300.0));
    }
}

#[test]
fn scoring_merges_in_quick_succession_build_the_combo() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    trio(&mut g, 8, -150.0);
    play(&mut g, &p, 0.7);
    trio(&mut g, 16, 150.0);
    play(&mut g, &p, 0.7);
    // 16 × 3, then 32 × 5.
    assert_eq!(g.score, BigUint::from(48 + 160u32));
}

/// Launches a blob and takes it straight back off, so only the launch
/// window moves on.
fn launch_blank(g: &mut Game, p: &Physics) {
    let id = g.launch(p, 0.0).unwrap();
    g.field.remove(id);
}

#[test]
fn scoring_waiting_never_resets_the_combo() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    trio(&mut g, 8, -150.0);
    play(&mut g, &p, 10.0);
    assert_eq!(g.combo, 3);
}

#[test]
fn scoring_the_combo_counts_merges_over_the_last_3_launches() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    trio(&mut g, 8, -150.0);
    play(&mut g, &p, 0.7);
    launch_blank(&mut g, &p);
    launch_blank(&mut g, &p);
    // The merge's window is the oldest of the last 3: it still counts.
    assert_eq!(g.combo, 3);
    launch_blank(&mut g, &p);
    assert_eq!(g.combo, 1);
    trio(&mut g, 16, 150.0);
    play(&mut g, &p, 0.7);
    assert_eq!(g.score, BigUint::from(48 + 32 * 3u32));
}

#[test]
fn exclude_blobs_below_the_pool_leave_the_field() {
    let p = calm();
    let mut blobs = bystanders();
    blobs.push((0, 128, Vec2::new(0.0, 150.0)));
    let g = game(&p, &blobs);
    // The pool is 16–64: the 2, the 4 and the 8 go.
    assert_eq!(values(&g.field), vec![128]);
}

#[test]
fn exclude_a_merging_blob_finishes_its_merge_first() {
    let p = calm();
    let mut blobs = bystanders();
    blobs.push((0, 128, Vec2::new(0.0, 150.0)));
    let mut g = game(&p, &blobs);
    g.field.add(1, 64, Vec2::new(0.0, -300.0));
    trio(&mut g, 8, 0.0);
    // Below the floor, but they touch at once: the merge makes a 16, which stays.
    play(&mut g, &p, 1.0);
    assert_eq!(values(&g.field), vec![16, 64, 128]);
}

#[test]
fn nova_a_merge_leaving_one_blob_scores_2000_and_seeds_12_per_group_of_its_value_or_half() {
    let p = calm();
    let mut g = game(&p, &[(0, 8, Vec2::new(-40.0, 0.0)), (0, 8, Vec2::ZERO), (0, 8, Vec2::new(40.0, 0.0))]);
    let mut events = Vec::new();
    while !events.iter().any(|e| matches!(e, Event::Nova { .. })) {
        g.step(&p, DT);
        events.extend(g.take_events());
    }
    assert!(events.iter().any(|e| matches!(e, Event::Nova { value, bonus: 2000, .. } if *value == 16)));
    assert_eq!(g.score, BigUint::from(48 + 2000u32));
    assert_eq!(g.field.blobs.len(), 12 * 3, "12 per group in play");
    assert!(g.field.blobs.iter().all(|b| b.value == 16 || b.value == 8));
}

/// Three of group 0 about to merge, and blobs of other groups far off.
fn trio_among_others(p: &Physics) -> Game {
    let mut blobs = bystanders();
    blobs.retain(|b| b.0 != 0);
    blobs.extend([(0, 8, Vec2::new(-40.0, 0.0)), (0, 8, Vec2::ZERO), (0, 8, Vec2::new(40.0, 0.0))]);
    game(p, &blobs)
}

#[test]
fn nova_takes_the_last_blob_of_a_group_whatever_else_is_on_the_field() {
    let p = calm();
    let mut g = trio_among_others(&p);
    let events = play(&mut g, &p, 1.0);
    assert!(events.iter().any(|e| matches!(e, Event::Nova { value, .. } if *value == 16)));
}

#[test]
fn nova_can_wait_for_the_whole_field_instead() {
    let p = calm();
    let mut g = trio_among_others(&p);
    g.rules.group_nova = false;
    let events = play(&mut g, &p, 1.0);
    assert!(!events.iter().any(|e| matches!(e, Event::Nova { .. })));
}

#[test]
fn nova_a_groups_first_blob_is_safe_until_it_merges() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    g.script = vec![(3, 2)];
    g.queue.clear();
    g.step(&p, DT);
    let id = g.launch(&p, 0.0).unwrap();
    assert_eq!(g.groups, 4);
    let events = play(&mut g, &p, 2.0);
    assert!(g.field.blob(id).is_some(), "alone of its group, and still here");
    assert!(!events.iter().any(|e| matches!(e, Event::Nova { .. })));
}

#[test]
fn nova_seeds_only_groups_in_play_around_the_blobs_already_there() {
    let p = calm();
    let mut g = trio_among_others(&p);
    g.groups = 2;
    play(&mut g, &p, 1.0);
    assert!(g.field.blobs.iter().all(|b| b.group < 3));
    assert_eq!(g.field.blobs.iter().filter(|b| b.group == 2).count(), 1, "only the blob already there");
}

#[test]
fn nova_one_per_launch() {
    let p = calm();
    let mut g = trio_among_others(&p);
    g.charged = false;
    let events = play(&mut g, &p, 1.0);
    assert!(!events.iter().any(|e| matches!(e, Event::Nova { .. })));
    g.launch(&p, 0.0);
    assert!(g.charged);
}

#[test]
fn opening_two_launches_teach_a_merge_and_a_nova() {
    for m in [2, 3] {
        for seed in 0..6 {
            let (ring, rim, radius) = (195.0, 120.0, 24.5);
            let p = Physics { m, ring, rim, radius, sigma: 41.0, well: 2420.0, ..Physics::default() };
            let mut g = Game::new(&p, Rules::default(), seed);
            assert_eq!(g.groups, 1);
            assert!(g.field.blobs.iter().all(|b| b.group == 0));
            assert_eq!(g.queue, vec![(0, Value::from(2)), (0, Value::from(4))]);
            let mut events = Vec::new();
            for at in [0.3, 2.1] {
                g.launch(&p, at);
                events.extend(play(&mut g, &p, 6.0));
            }
            let novas = events.iter().filter(|e| matches!(e, Event::Nova { value, .. } if *value == 16)).count();
            assert_eq!(novas, 1, "m = {m}, seed {seed}");
            assert_eq!(g.queue[0].0, 1, "the next launch brings the second group");
            assert_eq!(g.groups, 1, "which isn't in play until it's launched");
        }
    }
}

#[test]
fn opening_stays_with_one_group_when_that_is_the_cap() {
    let p = Physics { m: 2, ..calm() };
    let mut g = Game::new(&p, Rules { max_groups: 1, ..Rules::default() }, 1);
    for _ in 0..3 {
        g.launch(&p, 0.3);
    }
    assert!(g.queue.iter().all(|e| e.0 == 0));
}

#[test]
fn difficulty_each_doubling_of_the_record_counts() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    g.record = 3;
    g.field.add(0, 16, Vec2::new(0.0, 200.0));
    g.step(&p, DT);
    assert_eq!(g.record, 4);
    g.field.add(0, 128, Vec2::new(0.0, 300.0));
    g.step(&p, DT);
    assert_eq!(g.record, 7, "a big jump counts every doubling");
}

/// Novas used to leave the schedule behind the peak, so blobs of 64 and
/// below were excluded long before 4096.
#[test]
fn difficulty_a_nova_seed_merging_down_keeps_every_value_from_2_in_the_pool() {
    let p = calm();
    let mut g = past_opening(&p, Rules::default(), 1);
    for (group, value, pos) in bystanders() {
        g.field.add(group, value, pos);
    }
    (g.record, g.charged) = (3, false);
    g.field.add(0, 1024, Vec2::new(0.0, 200.0));
    g.step(&p, DT);
    assert_eq!(g.record, 10);
    assert_eq!(g.pool(), span(1, 9));
    assert_eq!(values(&g.field), vec![2, 4, 8, 1024], "nothing excluded");
}

#[test]
fn difficulty_a_new_group_arrives_by_the_launcher() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    (g.groups, g.record) = (2, 23);
    g.field.add(0, 1 << 24, Vec2::new(0.0, 200.0));
    g.step(&p, DT);
    assert_eq!(g.groups, 2, "not yet");
    assert_eq!(g.script.len() + g.queue.iter().filter(|e| e.0 == 2).count(), 1);
    while g.groups == 2 {
        g.launch(&p, 0.0);
    }
    assert_eq!(g.groups, 3);
}

#[test]
fn difficulty_reaches_the_pool_as_the_record_rises() {
    let p = calm();
    let mut g = past_opening(&p, Rules::default(), 1);
    g.record = 11;
    g.field.add(0, 8192, Vec2::new(0.0, 200.0));
    g.step(&p, DT);
    assert_eq!(g.pool(), span(2, 12));
}

#[test]
fn exclude_off_low_values_stay_in_the_pool_until_their_last_blob_leaves() {
    let p = calm();
    let mut blobs = bystanders();
    blobs.push((0, 128, Vec2::new(0.0, 150.0)));
    let mut g = past_opening(&p, Rules { exclude: false, ..narrow() }, 1);
    for (group, value, pos) in blobs {
        g.field.add(group, value, pos);
    }
    g.step(&p, DT);
    assert_eq!(values(&g.field), vec![2, 4, 8, 128]);
    assert_eq!(g.pool(), vec![2, 4, 8, 16, 32, 64]);
    let low = g.field.blobs.iter().find(|b| b.value == 2).unwrap().id;
    g.field.remove(low);
    assert_eq!(g.pool(), vec![4, 8, 16, 32, 64]);
}

/// A settled field at the centre and one blob well past the rim, which
/// nothing pulls back.
fn straggler(p: &Physics) -> Game {
    let mut blobs = bystanders();
    blobs.push((1, 2, Vec2::ZERO));
    blobs.push((2, 4, Vec2::new(p.rim * 2.5, 0.0)));
    game(p, &blobs)
}

#[test]
fn ending_a_blob_outside_the_rim_for_the_grace_period_ends_the_game() {
    let p = Physics { centre_follow: 0.0, ..calm() };
    let mut g = straggler(&p);
    play(&mut g, &p, 6.3);
    assert!(!g.over);
    let events = play(&mut g, &p, 0.3);
    assert!(g.over);
    assert!(events.iter().any(|e| matches!(e, Event::Ended { .. })));
}

#[test]
fn ending_the_grace_period_must_be_continuous() {
    let p = Physics { centre_follow: 0.0, ..calm() };
    let mut g = straggler(&p);
    play(&mut g, &p, 5.0);
    let far = g.field.blobs.iter().position(|b| b.value == 4 && b.group == 2).unwrap();
    let out = g.field.blobs[far].pos;
    g.field.blobs[far].pos = Vec2::new(0.0, 60.0);
    play(&mut g, &p, 0.1);
    g.field.blobs[far].pos = out;
    play(&mut g, &p, 5.0);
    assert!(!g.over);
}

#[test]
fn ending_launches_stop_once_the_game_is_over() {
    let p = Physics { centre_follow: 0.0, ..calm() };
    let mut g = straggler(&p);
    play(&mut g, &p, 7.0);
    assert!(g.launch(&p, 0.0).is_none());
}

#[test]
fn a_saved_game_resumes_exactly() {
    let p = Physics::default();
    let mut game = Game::new(&p, Rules::default(), 5);
    for k in 0..6 {
        for _ in 0..90 {
            game.step(&p, 1.0 / 120.0);
        }
        game.launch(&p, k as f32);
    }
    // Between merges, so nothing in progress is dropped.
    for _ in 0..1200 {
        game.step(&p, 1.0 / 120.0);
        if game.field.merges.is_empty() && game.field.pending.is_empty() {
            break;
        }
    }
    let mut back = Game::from_save(Rules::default(), &game.to_save()).expect("a save");
    assert_eq!(back.to_save(), game.to_save());
    for _ in 0..240 {
        game.step(&p, 1.0 / 120.0);
        back.step(&p, 1.0 / 120.0);
    }
    assert_eq!(back.to_save(), game.to_save(), "and carries on the same");
}

#[test]
fn a_finished_or_broken_save_starts_fresh() {
    let p = Physics::default();
    let mut game = Game::new(&p, Rules::default(), 5);
    let save = game.to_save();
    assert!(Game::from_save(Rules::default(), &save[..save.len() / 2]).is_none());
    game.over = true;
    assert!(Game::from_save(Rules::default(), &game.to_save()).is_none());
}

/// Values double without end: a merge past every machine integer still
/// doubles exactly, scores exactly, and survives a save.
#[test]
fn merging_doubles_past_every_machine_integer() {
    let p = calm();
    let mut g = game(&p, &bystanders());
    // No nova to seed more merges, and the difficulty held still.
    g.charged = false;
    let huge = Value::pow2(200);
    for dx in [-40.0, 0.0, 40.0] {
        g.field.add(1, huge, Vec2::new(dx, 300.0));
    }
    let events = play(&mut g, &p, 1.0);
    let made = events.iter().find_map(|e| match e {
        Event::Merged { value, .. } => Some(*value),
        _ => None,
    });
    assert_eq!(made, Some(Value::pow2(201)));
    assert_eq!(g.peak(), Value::pow2(201));
    // Three blobs lift the combo to 3: 2^201 × 3, every digit kept.
    let points = (BigUint::from(1u8) << 201u32) * 3u32;
    assert!(events.iter().any(|e| matches!(e, Event::Scored { points: p, .. } if *p == points)));
    assert_eq!(g.score, points);
    // The pool follows the peak up.
    assert_eq!(g.pool().last(), Some(&Value::pow2(200)));

    let back = Game::from_save(Rules::default(), &g.to_save()).expect("a save");
    assert_eq!(back.peak(), Value::pow2(201));
    assert_eq!(back.score, g.score);
}

#[test]
fn values_read_and_write_as_exact_numbers() {
    assert_eq!(Value::from(8).to_string(), "8");
    assert_eq!(Value::pow2(64).to_string(), "18446744073709551616");
    assert_eq!("18446744073709551616".parse(), Ok(Value::pow2(64)));
    assert_eq!("1024".parse(), Ok(Value::pow2(10)));
    assert!("12".parse::<Value>().is_err(), "not a power of two");
    assert!("0".parse::<Value>().is_err());
    assert!(Value::pow2(40) > 1u32 << 31);
    assert!(Value::from(8) < 9);
}

#[test]
fn a_save_from_before_cooldowns_or_the_schedule_fix_loads() {
    let p = Physics::default();
    let game = Game::new(&p, Rules::default(), 5);
    let save = game.to_save();
    let t: Vec<&str> = save.split(' ').collect();
    // blob5: score combo rng groups record charged, then the field: centre,
    // jolt, next id, blob count, and 10 numbers per blob, its cooldown last.
    // blob4 blobs had no cooldown; blob3 had a level after the record; blob2
    // had widened before the record and raises after it.
    let blobs: usize = t[11].parse().unwrap();
    let mut rest: Vec<&str> = t[6..12].to_vec();
    for k in 0..blobs {
        rest.extend(&t[12 + 10 * k..12 + 10 * k + 9]);
    }
    rest.extend(&t[12 + 10 * blobs..]);
    let rest = rest.join(" ");
    let blob4 = format!("blob4 {} {} {} {} {} {rest}", t[1], t[2], t[3], t[4], t[5]);
    let blob3 = format!("blob3 {} {} {} {} {} 3 {rest}", t[1], t[2], t[3], t[4], t[5]);
    let blob2 = format!("blob2 {} {} {} {} 0 {} 0 {rest}", t[1], t[2], t[3], t[4], t[5]);
    for old in [blob4, blob3, blob2] {
        let back = Game::from_save(Rules::default(), &old).expect("an old save");
        assert_eq!(back.to_save(), save);
    }
}

#[test]
fn nova_seeds_each_sit_out_merging_for_their_own_cooldown() {
    let p = calm();
    let mut g = trio_among_others(&p);
    g.rules.nova_cooldown = 3.0;
    let before: Vec<u32> = g.field.blobs.iter().map(|b| b.id).collect();
    let events = play(&mut g, &p, 1.0);
    assert!(events.iter().any(|e| matches!(e, Event::Nova { .. })));
    let seeds: Vec<f32> = g.field.blobs.iter().filter(|b| !before.contains(&b.id)).map(|b| b.cooldown).collect();
    assert!(seeds.len() > 1 && seeds.iter().all(|&c| c < 3.0));
    let (lo, hi) = seeds.iter().fold((f32::MAX, 0.0f32), |(lo, hi), &c| (lo.min(c), hi.max(c)));
    assert!(hi - lo > 0.5, "cooldowns vary: {seeds:?}");
}

#[test]
fn merging_a_cooling_blob_is_in_no_neighborhood_until_its_cooldown_ends() {
    let p = Physics { m: 2, ..calm() };
    let mut f = Field::new();
    let ids = row(&mut f, &[(0, 8), (0, 8)], 39.0);
    f.blobs.iter_mut().find(|b| b.id == ids[1]).unwrap().cooldown = 0.5;
    let early = run(&mut f, &p, 0.3);
    assert!(!early.iter().any(|e| matches!(e, Event::MergeBegan { .. })), "not while cooling");
    let late = run(&mut f, &p, 1.0);
    assert!(late.iter().any(|e| matches!(e, Event::Merged { .. })), "then it merges");
}

/// A nova of many seeds merges a few at a time, so it can't balloon: no blob
/// ends up worth more than the seeds add up to.
#[test]
fn nova_a_big_seed_merges_in_steps_without_ballooning() {
    let p = Physics { m: 2, ..Physics::default() };
    let mut g = past_opening(&p, Rules { nova_blobs: 20, ..Rules::default() }, 3);
    (g.groups, g.record) = (1, 12);
    let v = Value::pow2(10);
    for x in [-30.0, 30.0] {
        g.field.add(0, v, Vec2::new(x, 0.0));
    }
    let events = play(&mut g, &p, 8.0);
    assert!(events.iter().any(|e| matches!(e, Event::Nova { .. })));
    let merges = events.iter().filter(|e| matches!(e, Event::Merged { .. })).count();
    assert!(merges > 3, "several merges, not one: {merges}");
    // 20 seeds of at most 2^11 add up to under 2^16.
    assert!(g.peak() < Value::pow2(16), "peak {}", g.peak());
}

#[test]
fn motion_the_wells_curve_shapes_the_pull_but_not_its_full_strength() {
    // How fast a blob is after one step, `share` of the way to full strength.
    let pull = |curve: f32, share: f32| {
        let p = Physics { well_curve: curve, damping: 0.0, ..Physics::default() };
        let mut f = Field::new();
        f.add(0, 1, Vec2::new(p.well_radius * share, 0.0));
        f.centre = Vec2::ZERO;
        f.step(&p, DT);
        -f.blobs[0].vel.x / (p.well * DT)
    };
    for (curve, half) in [(0.0, 1.0), (1.0, 0.5), (2.0, 0.25), (6.0, 0.015_625)] {
        assert!((pull(curve, 0.5) - half).abs() < 0.01, "curve {curve}: {} at half way", pull(curve, 0.5));
        assert!((pull(curve, 1.5) - 1.0).abs() < 0.01, "curve {curve}: {} past it", pull(curve, 1.5));
    }
}

#[test]
fn merging_the_less_it_brakes_the_sooner_it_ends_and_it_always_does() {
    let secs = |brake: f32| {
        let p = Physics { merge_brake: brake, ..calm() };
        let mut f = Field::new();
        row(&mut f, &[(0, 1), (0, 1), (0, 1)], 2.0 * p.radius);
        let mut t = 0.0;
        while f.blobs.len() > 1 {
            f.step(&p, DT);
            t += DT;
            assert!(t < 4.0 * p.merge_secs, "brake {brake}");
        }
        t
    };
    assert!(secs(0.0) < secs(1.0) && secs(1.0) < secs(4.0), "{} {} {}", secs(0.0), secs(1.0), secs(4.0));
}
