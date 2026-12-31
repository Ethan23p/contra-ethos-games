//! How a motion spends its time, as two numbers a slider can set.

/// A motion's speed as it starts and as it ends, × its average speed. (1, 1) is
/// steady, (0, 0) eases at both ends, (3, 0) starts fast and settles, (0, 3)
/// builds up. A start past 3 or a negative end overshoots and comes back; a
/// negative start or an end past 3 backs off first.
///
/// [`Schema::curve`](crate::Schema::curve) puts one on a game's config panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub start: f32,
    pub end: f32,
}

impl Curve {
    pub const STEADY: Self = Self::new(1.0, 1.0);
    /// Fast, then settling: a cubic ease-out.
    pub const SETTLE: Self = Self::new(3.0, 0.0);
    /// From rest to rest: a smoothstep.
    pub const EASE: Self = Self::new(0.0, 0.0);

    pub const fn new(start: f32, end: f32) -> Self {
        Self { start, end }
    }

    /// The share of the way it has gone after the share `t` of its time: the
    /// cubic from 0 to 1 with those speeds at its ends.
    pub fn at(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        let u = 1.0 - t;
        self.start * t * u * u + t * t * (3.0 - 2.0 * t) - self.end * t * t * u
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_go_all_the_way_at_the_speeds_they_say() {
        for (start, end) in [(1.0, 1.0), (3.0, 0.0), (0.0, 0.0), (0.0, 3.0), (-3.0, 6.0)] {
            let c = Curve::new(start, end);
            assert_eq!((c.at(-1.0), c.at(0.0), c.at(1.0), c.at(2.0)), (0.0, 0.0, 1.0, 1.0));
            assert!((c.at(0.01) / 0.01 - start).abs() < 0.2, "{c:?} starts at {start}");
            assert!(((1.0 - c.at(0.99)) / 0.01 - end).abs() < 0.2, "{c:?} ends at {end}");
        }
    }

    #[test]
    fn named_curves_are_the_usual_ones() {
        for t in (0..=20).map(|k| k as f32 / 20.0) {
            assert!((Curve::STEADY.at(t) - t).abs() < 1e-6);
            assert!((Curve::SETTLE.at(t) - (1.0 - (1.0 - t).powi(3))).abs() < 1e-6);
            assert!((Curve::EASE.at(t) - t * t * (3.0 - 2.0 * t)).abs() < 1e-6);
        }
        assert!(Curve::new(4.7, 0.0).at(0.7) > 1.05, "it overshoots and comes back");
    }
}
