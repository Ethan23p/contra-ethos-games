//! Colours, the board's geometry, and how a die is drawn.

use dice::Pos;
use engine::glam::Vec2;
use engine::palette::{self, role};
use engine::{Anchor, Screen, Shapes, View};

use crate::config::Config;

/// The palette Dice Merge draws in. The page's `<meta name="palette">` names it too.
pub const PALETTE: &str = "chasm";

// The roles Dice Merge draws in. Colours come from the current palette
// (`palettes/`), never from here.
pub const BG: &str = role::BACKGROUND;
pub const LINE: &str = role::LINE;
pub const CELL: &str = role::CELL;
pub const SURFACE: &str = role::SURFACE;
pub const DIM: &str = role::DIM;
pub const TEXT: &str = role::TEXT;
pub const ACCENT: &str = role::ACCENT;
pub const RED: &str = role::DANGER;
pub const INK: &str = role::INK;
pub const SHINE: &str = role::SHINE;

/// A role's colour in the current palette.
pub fn rgb(role: &str) -> [f32; 4] {
    palette::color(role)
}

/// A role's colour in the current palette, at `alpha`.
pub fn rgba(role: &str, alpha: f32) -> [f32; 4] {
    palette::rgba(role, alpha)
}

/// The board in world units. The screen fits the board as large as it can
/// go, and the staging area takes the space under it (see `Hud`).
const BOARD_SIDE: f32 = 90.0;
const BOARD_CENTER: Vec2 = Vec2::new(0.0, -15.0);
const BOARD_PAD: f32 = 1.5;
/// The gap between cells, in world units.
pub const GAP: f32 = 0.75;
/// A cluster spans at most this many cells, in any rotation.
const CLUSTER_SPAN: f32 = 3.0;

/// A die's face: the palette's piece colours in order of value, wrapping past
/// the end of the sequence.
pub fn die_color(value: u32) -> [f32; 4] {
    palette::nth(role::PIECES, value.max(1) as usize - 1)
}

pub fn with_alpha(mut color: [f32; 4], alpha: f32) -> [f32; 4] {
    color[3] *= alpha;
    color
}

/// Traditional pip layouts, on a grid from −1 to 1.
pub fn pips(value: u32) -> &'static [(f32, f32)] {
    match value {
        1 => &[(0.0, 0.0)],
        2 => &[(-1.0, -1.0), (1.0, 1.0)],
        3 => &[(-1.0, -1.0), (0.0, 0.0), (1.0, 1.0)],
        4 => &[(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)],
        5 => &[(-1.0, -1.0), (1.0, -1.0), (0.0, 0.0), (-1.0, 1.0), (1.0, 1.0)],
        6 => &[(-1.0, -1.0), (-1.0, 0.0), (-1.0, 1.0), (1.0, -1.0), (1.0, 0.0), (1.0, 1.0)],
        _ => &[],
    }
}

/// A die of `size` (its side, world units): pips up to 6, digits from 7.
pub fn draw_die(s: &mut Shapes, c: &Config, center: Vec2, size: f32, value: u32, angle: f32, alpha: f32) {
    let corner = size * c.die_corner;
    s.rounded_rect(center + Vec2::new(0.0, size * 0.08), Vec2::splat(size), corner, rgba(INK, 0.35 * alpha))
        .soft(size * 0.15)
        .rotate(angle);
    s.rounded_rect(center, Vec2::splat(size), corner, with_alpha(die_color(value), alpha))
        .outline(size * 0.045, rgba(INK, 0.18 * alpha))
        .rotate(angle);
    let ink = rgba(INK, 0.68 * alpha);
    if value <= 6 {
        let r = Vec2::from_angle(angle);
        for &(x, y) in pips(value) {
            s.circle(center + r.rotate(Vec2::new(x, y) * size * 0.25), size * c.pip_size * 0.5, ink);
        }
    } else {
        s.text(center, size * 0.42, &value.to_string(), rgba(INK, 0.72 * alpha)).rotate(angle);
    }
}

/// The board's geometry for a W × H grid, whose longer side spans the
/// board's full world size. Cell coordinates are fractional: integer
/// coordinates are cell centres.
#[derive(Clone, Copy)]
pub struct Layout {
    pub width: usize,
    pub height: usize,
    pub pitch: f32,
    origin: Vec2,
}

impl Layout {
    pub fn new(width: usize, height: usize) -> Self {
        let pitch = (BOARD_SIDE - 2.0 * BOARD_PAD) / width.max(height).max(1) as f32;
        let cells = Vec2::new(width as f32, height as f32) * pitch;
        Self { width, height, pitch, origin: BOARD_CENTER - cells * 0.5 }
    }

    /// The board's outer size in world units, padding included.
    pub fn extent(&self) -> Vec2 {
        Vec2::new(self.width as f32, self.height as f32) * self.pitch + Vec2::splat(2.0 * BOARD_PAD)
    }

    pub fn at(&self, cell: Vec2) -> Vec2 {
        self.origin + (cell + 0.5) * self.pitch
    }

    pub fn center(&self, p: Pos) -> Vec2 {
        self.at(cell(p))
    }

    /// World point to fractional cell coordinates.
    pub fn cell_of(&self, world: Vec2) -> Vec2 {
        (world - self.origin) / self.pitch - 0.5
    }

    pub fn cell_at(&self, world: Vec2) -> Pos {
        let c = self.cell_of(world).round();
        Pos::new(c.x as i32, c.y as i32)
    }

    pub fn die(&self, c: &Config) -> f32 {
        (self.pitch - GAP) * c.die_size
    }

    pub fn draw(&self, s: &mut Shapes) {
        let extent = self.extent();
        s.rounded_rect(BOARD_CENTER + Vec2::new(0.0, 3.0), extent, 2.5, rgba(INK, 0.5)).soft(8.0);
        s.rounded_rect(BOARD_CENTER, extent, 2.5, rgb(LINE));
        for y in 0..self.height as i32 {
            for x in 0..self.width as i32 {
                self.cell_rect(s, Pos::new(x, y), Vec2::ZERO, rgb(CELL));
            }
        }
    }

    pub fn cell_rect<'a>(&self, s: &'a mut Shapes, p: Pos, nudge: Vec2, color: [f32; 4]) -> engine::Styled<'a> {
        s.rounded_rect(self.center(p) + nudge, Vec2::splat(self.pitch - GAP), 1.0, color)
    }
}

pub fn cell(p: Pos) -> Vec2 {
    Vec2::new(p.x as f32, p.y as f32)
}

pub fn ease_out(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    1.0 - (1.0 - t).powi(3)
}

pub fn smooth(t: f32) -> f32 {
    let t = t.clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Text colour helper for the HUD.
pub fn text_color(alpha: f32) -> [f32; 4] {
    rgba(TEXT, alpha)
}

/// Where the HUD goes: the score band anchored to the top in ems, the board
/// fitted as large as it can go below it, and the staging area under that.
/// The board keeps its shape; the staging area is as wide as a square board's.
pub struct Hud {
    pub screen: Screen,
    pub view: View,
    pub staging: Staging,
}

/// The staging area's slots, in world units.
#[derive(Clone)]
pub struct Staging {
    pub centers: Vec<Vec2>,
    /// Each slot's half extent.
    pub half: Vec2,
    /// The cell pitch staged clusters are drawn at: each fits its slot, inside
    /// the slot's padding, in any rotation, and is never larger than on the board.
    pub pitch: f32,
}

impl Staging {
    /// The slot under `p`, if any.
    pub fn slot_at(&self, p: Vec2) -> Option<usize> {
        self.centers.iter().position(|&c| ((p - c).abs() - self.half).max_element() <= 0.0)
    }
}

impl Hud {
    /// Height of the score band at the top, in ems.
    const BAND: f32 = 5.5;
    /// Room for the hint line at the bottom, in ems.
    const HINT: f32 = 2.0;

    pub fn new(screen: Screen, slots: usize, board: &Layout, c: &Config) -> Self {
        let board_pitch = board.pitch;
        let top = screen.em(Self::BAND);
        let pad = screen.em(c.board_pad);
        let floor = screen.size.y - screen.em(Self::HINT);
        let room = Vec2::new(screen.size.x - 2.0 * pad, floor - top - screen.em(c.staging_min));
        let side = room.min_element().max(screen.em(4.0));
        // The board keeps its shape and grows into the room it has, so a tall
        // board takes height a square one would leave to the staging area.
        let extent = board.extent();
        let shown = extent * (room / extent).min_element().max(screen.em(4.0) / extent.max_element());
        let view = View::fit_area(extent, BOARD_CENTER, Vec2::new((screen.size.x - shown.x) * 0.5, top), shown);

        // Slots split a square board's width, from just under the board to the hint.
        let stage_top = top + shown.y + pad.min(screen.em(1.0));
        let stage = Vec2::new(side, (floor - stage_top).max(0.0));
        let n = slots.max(1) as f32;
        let slot = Vec2::new(stage.x / n, stage.y);
        let inner = (slot - Vec2::splat(2.0 * screen.em(c.slot_pad))).max(Vec2::ZERO);
        let left = (screen.size.x - side) * 0.5;
        let centers = (0..slots)
            .map(|i| view.to_world(Vec2::new(left + (i as f32 + 0.5) * slot.x, stage_top + stage.y * 0.5)))
            .collect();
        let pitch = (inner.min_element() / CLUSTER_SPAN / view.scale).min(board_pitch);
        let staging = Staging { centers, half: slot * 0.5 / view.scale, pitch };
        Self { screen, view, staging }
    }

    pub fn hint(&self, s: &mut Shapes, text: &str) {
        let sc = &self.screen;
        s.view = View::PIXELS;
        s.text(sc.at(Anchor::BOTTOM, Vec2::new(0.0, -sc.em(Self::HINT * 0.5))), sc.em(0.75), text, rgb(DIM));
        s.view = self.view;
    }

    pub fn score(&self, s: &mut Shapes, score: f64, best: f64, mode: &str) {
        let sc = &self.screen;
        s.view = View::PIXELS;
        s.text(sc.at(Anchor::TOP, Vec2::new(0.0, sc.em(2.4))), sc.em(2.75), &format!("{}", score.round()), rgb(ACCENT));
        s.text(
            sc.at(Anchor::TOP, Vec2::new(0.0, sc.em(4.4))),
            sc.em(0.8),
            &format!("{mode} · BEST {}", best.round()),
            rgb(DIM),
        );
        s.view = self.view;
    }

    pub fn game_over(&self, s: &mut Shapes, score: f64) {
        let sc = &self.screen;
        s.view = View::PIXELS;
        s.rect(sc.at(Anchor::CENTER, Vec2::ZERO), sc.size, rgba(INK, 0.82));
        let c = self.view.to_screen(Vec2::new(0.0, -10.0));
        s.rounded_rect(c, Vec2::new(sc.em(15.0), sc.em(9.5)), sc.em(1.0), rgb(SURFACE)).outline(sc.em(0.1), rgb(LINE));
        s.text(c - Vec2::new(0.0, sc.em(2.6)), sc.em(1.6), "Game over", text_color(1.0));
        s.text(c + Vec2::new(0.0, sc.em(0.2)), sc.em(2.2), &format!("{}", score.round()), rgb(ACCENT));
        s.text(c + Vec2::new(0.0, sc.em(2.9)), sc.em(0.8), "TAP TO PLAY AGAIN", rgb(DIM));
        s.view = self.view;
    }
}
