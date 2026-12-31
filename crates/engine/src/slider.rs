//! The config panel's slider: "-", a track with the range at its ends, "+".
//!
//! Dragging moves in **logical units**: the roundest amount (1, 2 or 5 times a
//! power of ten) that still leaves room for a finger between two positions, so
//! a drag lands on 250 or 260 and not on 253.7. "-" and "+" take the field's own
//! step, finer than a drag, and repeat while held. A range with few steps shows
//! a notch for each. A range spanning a factor of 100 or more is logarithmic, so
//! its low end is as easy to set as its high end.

use egui::{Color32, Response, RichText, Sense, Ui, pos2, vec2};

use crate::palette::{egui_color, role};
use crate::screen::EM;

/// Height of the slider and size of its buttons.
const ROW: f32 = 1.875 * EM;
const KNOB: f32 = 0.5 * EM;
/// About how many positions a drag has across the track.
const POSITIONS: f64 = 50.0;
/// The most steps drawn as notches.
const NOTCHES: f64 = 25.0;
/// A range whose ends are this factor apart is logarithmic.
const LOG_FROM: f64 = 100.0;
/// Holding "-" or "+": seconds before it repeats, between repeats, and before
/// it repeats in the drag's larger units.
const HOLD: f64 = 0.4;
const REPEAT: f64 = 0.07;
const FAST: f64 = 1.6;

pub(crate) struct Scale {
    pub min: f64,
    pub max: f64,
    step: f64,
    log: bool,
    /// Positions stand for named options, not numbers.
    pub named: bool,
}

/// `v` without the noise of a step such as 0.01 held in an f32.
fn tidy(v: f64) -> f64 {
    (v * 1e6).round() / 1e6
}

impl Scale {
    pub fn new(min: f64, max: f64, step: f64) -> Self {
        let (min, max) = (tidy(min), tidy(max));
        Self { min, max, step: tidy(step), log: min > 0.0 && max / min >= LOG_FROM, named: false }
    }

    /// One position per option, 0 to `last`.
    pub fn notched(min: f64, last: f64) -> Self {
        Self { min, max: last, step: 1.0, log: false, named: true }
    }

    /// Where `v` sits along the track, 0 to 1.
    fn place(&self, v: f64) -> f64 {
        let v = v.clamp(self.min, self.max);
        if self.max <= self.min {
            0.0
        } else if self.log {
            (v / self.min).ln() / (self.max / self.min).ln()
        } else {
            (v - self.min) / (self.max - self.min)
        }
    }

    /// The value at `t` along the track, on a logical unit.
    fn value(&self, t: f64) -> f64 {
        let t = t.clamp(0.0, 1.0);
        if t == 0.0 || t == 1.0 {
            return if t == 0.0 { self.min } else { self.max };
        }
        let v = if self.log { self.min * (self.max / self.min).powf(t) } else { self.min + (self.max - self.min) * t };
        let unit = self.unit(v);
        tidy((v / unit).round() * unit).clamp(self.min, self.max)
    }

    /// What a drag moves by around `v`: the smallest 1, 2 or 5 times a power of
    /// ten that is a whole number of steps and at least one position long.
    fn unit(&self, v: f64) -> f64 {
        let position =
            if self.log { v * ((self.max / self.min).ln() / POSITIONS) } else { (self.max - self.min) / POSITIONS };
        if self.named || position <= self.step {
            return self.step;
        }
        let mut ten = 10f64.powf(self.step.log10().floor());
        loop {
            for unit in [ten, 2.0 * ten, 5.0 * ten] {
                let steps = unit / self.step;
                if unit >= position * 0.999 && (steps - steps.round()).abs() < 1e-6 {
                    return tidy(unit);
                }
            }
            ten *= 10.0;
        }
    }

    /// `v` moved `by` lots of `size`, landing on whole ones.
    fn nudge(&self, v: f64, by: f64, size: f64) -> f64 {
        // From between two, the next one along, not the one after it.
        let at = tidy(v / size);
        let to = if by > 0.0 { at.floor() + by } else { at.ceil() + by };
        tidy(to * size).clamp(self.min, self.max)
    }

    /// The values to draw a notch at: every step, if they're few.
    fn notches(&self) -> Vec<f64> {
        let steps = (self.max - self.min) / self.step;
        if self.log || (steps > NOTCHES && !self.named) {
            return Vec::new();
        }
        (0..=steps.round() as i64).map(|i| (self.min + i as f64 * self.step).min(self.max)).collect()
    }
}

/// Draws the slider at `v`; the new value if the player set one. `theirs` gets
/// a mark on the track. Unless `live` it only shows the value: its buttons are
/// away and it leaves every touch to whatever is under it.
pub(crate) fn show(ui: &mut Ui, scale: &Scale, v: f64, theirs: f64, ends: &[String; 2], live: bool) -> Option<f64> {
    let dim = egui_color(role::DIM, 1.0);
    let end = |ui: &mut Ui, text: &str| {
        if !text.is_empty() {
            ui.label(RichText::new(text).small().color(dim));
        }
    };
    let mut new = None;
    ui.horizontal(|ui| {
        if let Some(size) = stepper(ui, "-", scale, v, live) {
            new = Some(scale.nudge(v, -1.0, size));
        }
        end(ui, &ends[0]);
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if let Some(size) = stepper(ui, "+", scale, v, live) {
                new = Some(scale.nudge(v, 1.0, size));
            }
            end(ui, &ends[1]);
            if let Some(v) = track(ui, scale, v, theirs, live) {
                new = Some(v);
            }
        });
    });
    new.filter(|new| *new != v)
}

/// "-" or "+": how far to move now, if at all. A tap moves one step; held, it
/// repeats, and after a while in the drag's units.
fn stepper(ui: &mut Ui, text: &str, scale: &Scale, v: f64, live: bool) -> Option<f64> {
    if !live {
        ui.allocate_exact_size(vec2(ROW, ROW), Sense::hover());
        return None;
    }
    let r = ui.push_id(text, |ui| ui.add(egui::Button::new(text).min_size(vec2(ROW, ROW)))).inner;
    let now = ui.input(|i| i.time);
    // When the hold began and how many times it has repeated.
    let (start, fired) = ui.data(|d| d.get_temp::<(f64, u32)>(r.id)).unwrap_or((now, 0));
    if !r.is_pointer_button_down_on() {
        ui.data_mut(|d| d.remove::<(f64, u32)>(r.id));
        return (r.clicked() && fired == 0).then_some(scale.step);
    }
    let held = now - start;
    let due = held >= HOLD + fired as f64 * REPEAT;
    ui.data_mut(|d| d.insert_temp(r.id, (start, fired + due as u32)));
    due.then(|| if held > FAST { scale.unit(v) } else { scale.step })
}

/// Where the last live track drawn is kept (a `Rect`), for a page that scrolls
/// under it to leave its drags alone.
pub(crate) fn live_track() -> egui::Id {
    egui::Id::unique("live track")
}

/// The track, filling the room left; the new value while it's dragged.
fn track(ui: &mut Ui, scale: &Scale, v: f64, theirs: f64, live: bool) -> Option<f64> {
    let sense = if live { Sense::click_and_drag() } else { Sense::hover() };
    let width = ui.available_width().max(4.0 * EM);
    let (rect, r) = ui.allocate_exact_size(vec2(width, ROW), sense);
    let (left, right) = (rect.left() + KNOB, rect.right() - KNOB);
    let x = |v: f64| left + (right - left) * scale.place(v) as f32;
    if live {
        ui.data_mut(|d| d.insert_temp(live_track(), rect));
    }
    let new = if live { drag(ui, &r, scale, v, left, right) } else { None };
    let v = new.unwrap_or(v);

    let color = |role, live_alpha: f32| egui_color(role, if live { live_alpha } else { live_alpha * 0.6 });
    let (lit, off): (Color32, Color32) = (color(role::ACCENT, 1.0), color(role::INK, 0.6));
    let y = rect.center().y;
    let half = 0.19 * EM;
    let bar = |a: f32, b: f32| egui::Rect::from_min_max(pos2(a, y - half), pos2(b, y + half));
    let p = ui.painter();
    p.rect_filled(bar(left, right), half, off);
    p.rect_filled(bar(left, x(v)), half, lit);
    let notches = scale.notches();
    let notch = ((right - left) / notches.len().max(1) as f32 * 0.2).min(0.2 * EM);
    for n in notches {
        p.circle_filled(pos2(x(n), y), notch, if n <= v { lit } else { color(role::DIM, 1.0) });
    }
    // The profile's value: a tick above and below the track.
    if theirs != v {
        let stroke = egui::Stroke::new(2.0, color(role::DIM, 1.0));
        p.line_segment([pos2(x(theirs), y - 0.6 * EM), pos2(x(theirs), y + 0.6 * EM)], stroke);
    }
    if live {
        let size = if r.is_pointer_button_down_on() { KNOB * 1.15 } else { KNOB };
        p.circle_filled(pos2(x(v), y), size, egui_color(role::TEXT, 1.0));
        p.circle_filled(pos2(x(v), y), size * 0.45, egui_color(role::ACCENT, 1.0));
    } else {
        p.circle_filled(pos2(x(v), y), KNOB * 0.6, color(role::TEXT, 1.0));
    }
    new
}

/// Follows the finger. Taking the knob moves it by as much as the finger moves,
/// so just touching it changes nothing; a press elsewhere brings the knob there.
fn drag(ui: &Ui, r: &Response, scale: &Scale, v: f64, left: f32, right: f32) -> Option<f64> {
    let Some(at) = r.interact_pointer_pos() else {
        ui.data_mut(|d| d.remove::<(f32, f32)>(r.id));
        return None;
    };
    let knob = left + (right - left) * scale.place(v) as f32;
    // Where the finger went down, and where the knob was put then.
    let (from, base) = ui.data(|d| d.get_temp::<(f32, f32)>(r.id)).unwrap_or_else(|| {
        let from = ui.input(|i| i.pointer.press_origin()).unwrap_or(at).x;
        (from, if (from - knob).abs() < KNOB * 1.6 { knob } else { from })
    });
    ui.data_mut(|d| d.insert_temp(r.id, (from, base)));
    if base != from && (at.x - from).abs() < 2.0 {
        return None;
    }
    Some(scale.value(((base + at.x - from - left) / (right - left)) as f64))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn drags_land_on_round_units() {
        for (min, max, step, unit) in [
            (0.0, 1000.0, 10.0, 20.0),
            (0.0, 1.0, 0.01, 0.02),
            (0.0, 5000.0, 5.0, 100.0),
            (0.0, 6.0, 0.25, 0.25),
            (0.0, 30.0, 0.25, 1.0),
            (2.0, 12.0, 1.0, 1.0),
            (-0.4, 0.4, 0.005, 0.02),
        ] {
            let s = Scale::new(min, max, step);
            assert_eq!(s.unit(min), unit, "{min}..{max} by {step}");
            let v = s.value(0.37);
            assert!(((v / unit) - (v / unit).round()).abs() < 1e-6, "{v} isn't on {unit}");
            assert_eq!((s.value(0.0), s.value(1.0)), (s.min, s.max), "both ends can be reached");
        }
    }

    #[test]
    fn wide_ranges_give_their_low_end_room() {
        let s = Scale::new(1000.0, 2_000_000.0, 1000.0);
        assert!(s.log);
        assert!(s.place(50_000.0) > 0.4);
        assert_eq!(s.unit(2000.0), 1000.0);
        assert_eq!(s.unit(1_000_000.0), 200_000.0);
        for v in [1000.0, 40_000.0, 2_000_000.0] {
            assert_eq!(s.value(s.place(v)), v);
        }
        assert!(!Scale::new(0.0, 1000.0, 1.0).log, "a range from zero can't be");
    }

    #[test]
    fn steps_are_the_fields_own_and_stay_in_range() {
        let s = Scale::new(0.0, 1.0, 0.01f32 as f64);
        assert_eq!(s.nudge(0.82, 1.0, s.step), 0.83);
        assert_eq!(s.nudge(0.055, 1.0, s.step), 0.06, "from between two steps, the next one");
        assert_eq!(s.nudge(0.055, -1.0, s.step), 0.05);
        assert_eq!(s.nudge(1.0, 1.0, s.step), 1.0);
    }

    #[test]
    fn short_ranges_are_notched() {
        assert_eq!(Scale::new(2.0, 12.0, 1.0).notches().len(), 11);
        assert_eq!(Scale::new(0.0, 6.0, 0.25).notches().len(), 25);
        assert!(Scale::new(0.0, 1000.0, 10.0).notches().is_empty());
        assert_eq!(Scale::notched(0.0, 5.0).notches().len(), 6);
    }
}
