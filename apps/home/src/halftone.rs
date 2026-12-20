//! The background: a halftone, like a comic book's print. Two screens of dots,
//! each on its own rotated grid and in its own Chasm role, overlap the way a
//! press lays inks. A dot's area follows a tone field: light behind the site's
//! name in the top left, heavy towards the bottom right, with slow swells
//! drifting through it so the print breathes.

use engine::glam::Vec2;
use engine::palette::{self, role};
use engine::{Schema, Screen, Shapes, Tunable};

/// The roles a screen can print in.
pub const INKS: &[&str] = &[role::ACCENT, role::DANGER, role::DIM, role::GOLD, role::LINE, role::SURFACE];

#[derive(Clone, Debug, PartialEq)]
pub struct Halftone {
    /// Distance between dot centres, in ems.
    pub spacing: f32,
    /// A full-tone dot's radius, as a share of the spacing. Past 0.71 neighbours merge.
    pub dot: f32,
    pub first_ink: usize,
    pub first_angle: f32,
    pub first_alpha: f32,
    pub second_ink: usize,
    pub second_angle: f32,
    pub second_alpha: f32,
    /// How much the second screen is shifted against the first, along both axes, as a share of the spacing.
    pub offset: f32,
    /// How far along the diagonal from the top left the print stays clear, 0 to 1.
    pub clear: f32,
    /// Tone at the top left and at the bottom right, 0 to 1.
    pub tone_light: f32,
    pub tone_heavy: f32,
    /// How far the swells move the tone, 0 to 1.
    pub swell: f32,
    /// The swells' size, in ems.
    pub swell_size: f32,
    /// How fast the swells drift, in ems per second.
    pub drift: f32,
}

impl Default for Halftone {
    fn default() -> Self {
        Self {
            spacing: 1.0,
            dot: 0.62,
            first_ink: 1,
            first_angle: 45.0,
            first_alpha: 0.34,
            second_ink: 0,
            second_angle: 15.0,
            second_alpha: 0.16,
            offset: 0.5,
            clear: 0.3,
            tone_light: 0.0,
            tone_heavy: 0.8,
            swell: 0.3,
            swell_size: 16.0,
            drift: 0.5,
        }
    }
}

impl Tunable for Halftone {
    const KEY: &'static str = "home";

    fn schema(s: &mut Schema<Self>) {
        s.group("Dots")
            .float("spacing", "Spacing", "em", 0.2..=6.0, 0.05, |c| &mut c.spacing)
            .float("dot", "Full dot", "× spacing", 0.0..=1.5, 0.01, |c| &mut c.dot)
            .float("offset", "Second screen shift", "× spacing", 0.0..=1.0, 0.01, |c| &mut c.offset);
        s.group("First screen")
            .choice("first_ink", "Ink", INKS, |c| &mut c.first_ink)
            .float("first_angle", "Angle", "°", 0.0..=180.0, 1.0, |c| &mut c.first_angle)
            .float("first_alpha", "Strength", "", 0.0..=1.0, 0.01, |c| &mut c.first_alpha);
        s.group("Second screen")
            .choice("second_ink", "Ink", INKS, |c| &mut c.second_ink)
            .float("second_angle", "Angle", "°", 0.0..=180.0, 1.0, |c| &mut c.second_angle)
            .float("second_alpha", "Strength", "", 0.0..=1.0, 0.01, |c| &mut c.second_alpha);
        s.group("Tone")
            .float("clear", "Clear corner", "", 0.0..=0.95, 0.01, |c| &mut c.clear)
            .float("tone_light", "Top left", "", 0.0..=1.0, 0.01, |c| &mut c.tone_light)
            .float("tone_heavy", "Bottom right", "", 0.0..=1.0, 0.01, |c| &mut c.tone_heavy)
            .float("swell", "Swells", "", 0.0..=1.0, 0.01, |c| &mut c.swell)
            .float("swell_size", "Swell size", "em", 1.0..=80.0, 0.5, |c| &mut c.swell_size)
            .float("drift", "Drift", "em/s", 0.0..=10.0, 0.05, |c| &mut c.drift);
    }
}

impl Halftone {
    /// The tone at pixel `p`, 0 (no dot) to 1 (a full dot).
    fn tone(&self, screen: Screen, p: Vec2, time: f32) -> f32 {
        let size = screen.size.max(Vec2::ONE);
        // Along the diagonal, eased so the light corner stays clear a while.
        let along = ((p / size).dot(Vec2::ONE) * 0.5 - self.clear) / (1.0 - self.clear.min(0.95));
        let along = along.clamp(0.0, 1.0);
        let along = along * along * (3.0 - 2.0 * along);
        let base = self.tone_light + (self.tone_heavy - self.tone_light) * along;
        // Two slow waves crossing at an angle, drifting opposite ways.
        let k = std::f32::consts::TAU / screen.em(self.swell_size.max(0.1));
        let d = screen.em(self.drift) * time;
        let a = (k * (p.x * 0.8 + p.y * 0.6) - k * d).sin();
        let b = (k * 0.7 * (p.x * -0.5 + p.y * 0.87) + k * 0.6 * d + 1.3).sin();
        let wave = (a + b) * 0.25 + 0.5;
        (base + self.swell * (wave - 0.5) * along.sqrt()).clamp(0.0, 1.0)
    }

    pub fn draw(&self, s: &mut Shapes, screen: Screen, time: f32) {
        let screens = [
            (self.first_ink, self.first_angle, self.first_alpha, 0.0),
            (self.second_ink, self.second_angle, self.second_alpha, self.offset),
        ];
        for (ink, angle, alpha, shift) in screens {
            if alpha <= 0.0 {
                continue;
            }
            let color = palette::rgba(INKS[ink.min(INKS.len() - 1)], alpha);
            self.screen(s, screen, angle.to_radians(), shift, color, time);
        }
    }

    /// One screen of dots: a square grid turned by `angle`, covering the viewport.
    fn screen(&self, s: &mut Shapes, screen: Screen, angle: f32, shift: f32, color: [f32; 4], time: f32) {
        let step = screen.em(self.spacing).max(2.0);
        let full = step * self.dot;
        let (u, v) = (Vec2::from_angle(angle), Vec2::from_angle(angle).perp());
        let center = screen.size * 0.5;
        // Every grid point within the viewport's circumcircle.
        let reach = (screen.size.length() * 0.5 / step).ceil() as i32 + 1;
        let origin = center + (u + v) * step * shift;
        for j in -reach..=reach {
            for i in -reach..=reach {
                let p = origin + (u * i as f32 + v * j as f32) * step;
                if p.x < -full || p.y < -full || p.x > screen.size.x + full || p.y > screen.size.y + full {
                    continue;
                }
                // A dot's area carries the tone, so its radius goes as the square root.
                let r = full * self.tone(screen, p, time).sqrt();
                if r > 0.3 {
                    s.circle(p, r, color);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use engine::glam::vec2;

    #[test]
    fn halftone_tone_runs_light_to_heavy() {
        let h = Halftone { swell: 0.0, ..Halftone::default() };
        let screen = Screen::new(vec2(400.0, 800.0), 1.0);
        let light = h.tone(screen, Vec2::ZERO, 0.0);
        let heavy = h.tone(screen, screen.size, 0.0);
        assert!((light - h.tone_light).abs() < 1e-5 && (heavy - h.tone_heavy).abs() < 1e-5);
    }

    #[test]
    fn halftone_inks_are_roles_of_the_palette() {
        palette::use_palette(crate::PALETTE);
        for ink in INKS {
            assert!(palette::current().roles.rules.iter().any(|r| r.name == *ink), "{ink}");
        }
    }
}
