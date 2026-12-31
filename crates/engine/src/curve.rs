//! How a motion spends its time: a familiar shape, and how strong it is.

/// The easings a [`Curve`] can take, in the order its card shows them.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Shape {
    Linear,
    /// Starts slow and speeds up.
    In,
    /// Starts fast and slows down.
    Out,
    /// Slow at both ends.
    InOut,
    /// Goes past the end and comes back.
    Overshoot,
}

impl Shape {
    pub const ALL: [Self; 5] = [Self::Linear, Self::In, Self::Out, Self::InOut, Self::Overshoot];

    pub fn name(self) -> &'static str {
        ["Linear", "Ease in", "Ease out", "Ease in-out", "Overshoot"][self as usize]
    }
}

/// A motion's easing. `strength` is the power the eases go by (2 is quadratic,
/// 3 cubic), and for an overshoot, how far past it goes.
///
/// [`Schema::curve`](crate::Schema::curve) puts one on a game's config panel.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Curve {
    pub shape: Shape,
    pub strength: f32,
}

impl Curve {
    pub const STRENGTH: std::ops::RangeInclusive<f32> = 1.0..=8.0;

    pub const fn new(shape: Shape, strength: f32) -> Self {
        Self { shape, strength }
    }

    /// The share of the way it has gone after the share `t` of its time.
    pub fn at(self, t: f32) -> f32 {
        let (t, p) = (t.clamp(0.0, 1.0), self.strength);
        let u = 1.0 - t;
        match self.shape {
            Shape::Linear => t,
            Shape::In => t.powf(p),
            Shape::Out => 1.0 - u.powf(p),
            Shape::InOut if t < 0.5 => 0.5 * (2.0 * t).powf(p),
            Shape::InOut => 1.0 - 0.5 * (2.0 * u).powf(p),
            Shape::Overshoot => 1.0 + u * u * (p - (p + 1.0) * u),
        }
    }

    /// As one number, for the config: 0 is linear, whatever its strength.
    pub(crate) fn code(self) -> f64 {
        if self.shape == Shape::Linear { 0.0 } else { self.shape as usize as f64 * CODE + self.strength as f64 }
    }

    /// Takes what [`Curve::code`] gave; linear keeps the strength it had.
    pub(crate) fn decode(&mut self, code: f64) {
        let shape = ((code / CODE).max(0.0) as usize).min(Shape::ALL.len() - 1);
        self.shape = Shape::ALL[shape];
        if shape > 0 {
            self.strength = ((code - shape as f64 * CODE) as f32).clamp(*Self::STRENGTH.start(), *Self::STRENGTH.end());
        }
    }

    /// Reads "Ease out 3", as [`Display`](std::fmt::Display) writes it.
    pub(crate) fn parse(text: &str) -> Option<Self> {
        let shape = Shape::ALL.into_iter().filter(|s| text.starts_with(s.name())).max_by_key(|s| s.name().len())?;
        if shape == Shape::Linear {
            return Some(Self::new(shape, 1.0));
        }
        let strength = text[shape.name().len()..].trim().parse().ok().filter(|v: &f32| v.is_finite())?;
        Some(Self::new(shape, strength))
    }
}

const CODE: f64 = 1000.0;

impl std::fmt::Display for Curve {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str(self.shape.name())?;
        if self.shape != Shape::Linear { write!(f, " {}", self.strength) } else { Ok(()) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_curve_goes_all_the_way() {
        for shape in Shape::ALL {
            for strength in [1.0, 1.7, 3.0, 8.0] {
                let c = Curve::new(shape, strength);
                assert_eq!((c.at(-1.0), c.at(0.0), c.at(1.0), c.at(2.0)), (0.0, 0.0, 1.0, 1.0), "{c}");
                let past = (0..100).map(|k| c.at(k as f32 / 100.0)).fold(0.0, f32::max);
                assert_eq!(past > 1.0, shape == Shape::Overshoot, "{c} gets to {past}");
            }
        }
    }

    #[test]
    fn shapes_do_what_their_names_say() {
        let half = |shape, strength| Curve::new(shape, strength).at(0.5);
        assert_eq!((half(Shape::In, 3.0), half(Shape::Out, 3.0), half(Shape::InOut, 3.0)), (0.125, 0.875, 0.5));
        assert_eq!(half(Shape::In, 1.0), 0.5, "at 1 an ease is linear");
        assert!(half(Shape::Out, 5.0) > half(Shape::Out, 3.0), "stronger is further from linear");
        // A smoothstep, to the eye.
        for t in (0..=20).map(|k| k as f32 / 20.0) {
            assert!((Curve::new(Shape::InOut, 1.7).at(t) - t * t * (3.0 - 2.0 * t)).abs() < 0.015);
        }
    }

    #[test]
    fn curves_survive_being_written_down() {
        for shape in Shape::ALL {
            let c = Curve::new(shape, 1.7);
            let mut coded = Curve::new(Shape::In, 1.7);
            coded.decode(c.code());
            assert_eq!(coded, c);
            assert_eq!(Curve::parse(&c.to_string()).unwrap().code(), c.code());
        }
        assert_eq!((Curve::parse("Ease sideways 2"), Curve::parse("Ease in x")), (None, None));
    }
}
