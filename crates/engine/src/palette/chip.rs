//! A colour chip: a swatch with its name, for dropping a colour into any
//! screen (the gallery, a debug view, the config panel).

use glam::Vec2;

use super::{Theme, contrast, role};
use crate::Shapes;

/// Draws swatch `index` of the theme's palette as a chip, `size` wide, in the
/// current view's units: a rounded square centred on `center`, with the name
/// under it and the nickname (if any) under that. The labels take about
/// `0.55 × size` below the square. Swatches close to the background get an edge
/// so they still read as a chip.
pub fn chip(s: &mut Shapes, theme: &Theme, index: usize, center: Vec2, size: f32) {
    let swatch = &theme.palette.swatches[index];
    let bg = theme.hex(role::BACKGROUND);
    let square = s.rounded_rect(center, Vec2::splat(size), size * 0.14, swatch.color());
    if contrast(swatch.hex, bg) < 1.4 {
        square.outline(size * 0.03, theme.color(role::LINE));
    }
    let label = size * 0.17;
    let below = center.y + size * 0.5;
    s.text(Vec2::new(center.x, below + label * 1.1), label, &swatch.name, theme.color(role::TEXT));
    if let Some(nick) = &swatch.nickname {
        s.text(Vec2::new(center.x, below + label * 2.4), label * 0.85, nick, theme.color(role::DIM));
    }
}
