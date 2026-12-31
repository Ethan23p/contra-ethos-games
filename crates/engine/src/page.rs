//! Config cards on a page of the app's own, such as the implementation zoo: the
//! page says where each section's cards go and how far down they're clipped,
//! and the overlay draws them there with the panel's own card. The page keeps
//! the scrolling, so a drag that starts on a card still moves it.
//!
//! The page is laid out before the overlay runs, so what the cards did (how
//! tall they are, what changed) reaches it a frame later.

use egui::{Context, Rect, Ui, UiBuilder, pos2};

use crate::screen::EM;
use crate::slider::live_track;
use crate::tune::{Tunable, Tuner};

/// A card's height until it has been drawn once.
const GUESS: f32 = 5.9 * EM;

/// Where a section's cards go this frame, in points.
pub(crate) struct Slot {
    pub section: usize,
    pub ids: &'static [&'static str],
    pub left: f32,
    pub top: f32,
    pub width: f32,
    /// Nothing shows over this.
    pub clip: f32,
}

pub(crate) struct Page<C> {
    slots: Vec<Slot>,
    /// Placed since the overlay last ran; if not, the page is gone.
    fresh: bool,
    /// What a switch that has never been on goes to.
    spare: Option<C>,
    /// The cards don't answer: the page is gliding, and a touch only stops it.
    gliding: bool,
    /// How tall each section's cards came out, for the width and the blurbs then.
    heights: Vec<Option<(f32, bool, f32)>>,
    /// The card selected, in the one section it was tapped in.
    active: Option<(usize, &'static str)>,
    /// A card just tapped, to keep at this height while a blurb above it shuts.
    anchor: Option<(usize, &'static str, f32)>,
    /// How far down the cards moved to keep it there, for the page to follow.
    shift: f32,
    /// A section whose values are changing, and once the finger is up, changed.
    changing: Option<usize>,
    changed: Option<usize>,
    /// The selected card's slider, if it's in view.
    track: Option<Rect>,
}

impl<C> Default for Page<C> {
    fn default() -> Self {
        Self {
            slots: Vec::new(),
            fresh: false,
            spare: None,
            gliding: false,
            heights: Vec::new(),
            active: None,
            anchor: None,
            shift: 0.0,
            changing: None,
            changed: None,
            track: None,
        }
    }
}

impl<C: Tunable> Tuner<C> {
    /// Puts cards at `slots`, for this frame.
    pub(crate) fn place_cards(&mut self, slots: Vec<Slot>, spare: C, gliding: bool) {
        self.page.slots = slots;
        self.page.fresh = true;
        self.page.spare = Some(spare);
        self.page.gliding = gliding;
    }

    /// How tall `count` cards are in `section`, as far as is known, and
    /// whether that was measured.
    pub(crate) fn cards_height(&self, section: usize, count: usize, width: f32) -> (f32, bool) {
        match self.page.heights.get(section) {
            Some(Some((w, blurbs, h))) if (w - width).abs() < 0.5 && *blurbs == self.all_blurbs() => (*h, true),
            _ => (count as f32 * GUESS, false),
        }
    }

    /// How far the cards moved down by themselves since the last call, and the
    /// section whose values changed, if one did.
    pub(crate) fn cards_moved(&mut self) -> (f32, Option<usize>) {
        (std::mem::take(&mut self.page.shift), self.page.changed.take())
    }

    /// Whether a press at `x`, `y` (points) is on the slider that answers.
    pub(crate) fn on_slider(&self, x: f32, y: f32) -> bool {
        self.page.track.is_some_and(|r| r.contains(pos2(x, y)))
    }

    /// Draws the cards placed for this frame.
    pub(crate) fn page_cards(&mut self, ctx: &Context) {
        self.page.track = None;
        // A second pass of the same frame draws the same slots.
        if ctx.current_pass_index() == 0 && !std::mem::take(&mut self.page.fresh) {
            self.page.slots.clear();
        }
        let slots = std::mem::take(&mut self.page.slots);
        let Some(spare) = self.page.spare.clone() else { return };
        let screen = ctx.content_rect();
        let layer = egui::LayerId::background();
        let mut ui =
            Ui::new(ctx.clone(), egui::Id::unique("page cards"), UiBuilder::new().layer_id(layer).max_rect(screen));
        if self.page.gliding {
            ui.visuals_mut().disabled_alpha = 1.0;
            ui.disable();
        }
        let was = self.page.active;
        for slot in &slots {
            let top = slot.top + self.page.shift;
            let clip = screen.intersect(Rect::everything_below(slot.clip));
            let room = Rect::from_min_size(pos2(slot.left, top), egui::vec2(slot.width, f32::INFINITY));
            let mut active = was.and_then(|(section, id)| (section == slot.section).then_some(id));
            let before = active;
            let (mut anchor, mut moved, mut tops) = (self.page.anchor, 0.0, Vec::new());
            ctx.data_mut(|d| d.remove::<Rect>(live_track()));
            let builder = UiBuilder::new().id_salt(slot.section).max_rect(room);
            let inner = ui.scope_builder(builder, |ui| {
                ui.set_clip_rect(clip);
                ui.set_width(slot.width);
                let start = ui.cursor().top();
                let changed = self.section_cards(ui, slot.ids, &spare, &mut active, |id, top| {
                    if let Some((_, _, was)) =
                        anchor.take_if(|(section, card, _)| (*section, *card) == (slot.section, id))
                    {
                        moved = was - top;
                    }
                    tops.push((id, top));
                });
                (changed, ui.cursor().top() - start)
            });
            let (changed, height) = inner.inner;
            self.page.anchor = anchor;
            if moved.abs() > 0.5 {
                self.page.shift += moved;
                ctx.request_discard("a blurb came or went");
            }
            if active != before {
                self.page.active = active.map(|id| (slot.section, id));
                self.page.anchor =
                    tops.iter().find(|(id, _)| Some(*id) == active).map(|(id, top)| (slot.section, *id, *top));
            }
            if let Some(track) = ctx.data(|d| d.get_temp::<Rect>(live_track())) {
                self.page.track = Some(track.intersect(clip)).filter(|r| r.is_positive());
            }
            if self.page.heights.len() <= slot.section {
                self.page.heights.resize(slot.section + 1, None);
            }
            self.page.heights[slot.section] = Some((slot.width, self.all_blurbs(), height));
            if changed {
                self.page.changing = Some(slot.section);
            }
        }
        self.page.slots = slots;
        if !ctx.input(|i| i.pointer.any_down()) && self.page.changing.is_some() {
            self.page.changed = self.page.changing.take();
        }
    }
}
