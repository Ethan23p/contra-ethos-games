//! Live tuning, one schema for every game. A game's config is a plain struct
//! whose `Default` is the shipped value of every tunable; the schema lists
//! which fields the config panel shows and how.
//!
//! A [`Tuner`] holds three sets of values: the **current** ones the game reads
//! (e.g. `tuner.current.gravity`), the selected **profile**'s, and **Shipped**,
//! the code's `Default`. Shipped and the game's presets are built in and never
//! change, so the first edit made on one of them starts a new profile,
//! "refinements 1", "refinements 2" and so on. The count goes up each time one
//! starts, but the profile is kept only if it's saved.
//!
//! What a reload starts from ([`Tuner::new`]):
//! - a new build of the app: Shipped, always;
//! - otherwise, on a new visit (a fresh tab) with a **device default** set: that;
//! - otherwise the profile and the current values as they were left.
//!
//! Any number of fields can be **pinned**: they stay reachable in a small
//! floating widget while the panel is shut. The panel's layout lives in
//! `panel.rs`; the cards and the profile controls are drawn here.

use egui::{Color32, RichText, Ui};

use crate::screen::EM;

/// Height of a touchable row in the panel.
const ROW: f32 = 1.875 * EM;

/// A config the panel can tune.
pub trait Tunable: Clone + Default + 'static {
    /// Names the saved profiles and pins, e.g. "dice". Change it to discard old saves.
    const KEY: &'static str;
    fn schema(s: &mut Schema<Self>);
    /// Built-in profiles offered besides Shipped.
    fn presets() -> Vec<(&'static str, Self)> {
        Vec::new()
    }
}

pub enum Control<C> {
    Float {
        get: fn(&mut C) -> &mut f32,
        min: f32,
        max: f32,
        step: f32,
    },
    Int {
        get: fn(&mut C) -> &mut i32,
        min: i32,
        max: i32,
    },
    Toggle {
        get: fn(&mut C) -> &mut bool,
    },
    /// One of a list of named options: a grid of chips, or with `notched`
    /// a slider that snaps to one notch per option (for ordered steps).
    Choice {
        get: fn(&mut C) -> &mut usize,
        options: &'static [&'static str],
        notched: bool,
    },
}

pub struct Field<C> {
    /// Stable name in saves and copied text; match the struct field.
    pub id: &'static str,
    pub group: &'static str,
    pub label: &'static str,
    pub unit: &'static str,
    pub control: Control<C>,
}

impl<C> Field<C> {
    fn get(&self, c: &mut C) -> f64 {
        match &self.control {
            Control::Float { get, .. } => *get(c) as f64,
            Control::Int { get, .. } => *get(c) as f64,
            Control::Toggle { get } => *get(c) as u8 as f64,
            Control::Choice { get, .. } => *get(c) as f64,
        }
    }

    /// Sets from a saved or pasted number, clamped into range.
    fn set(&self, c: &mut C, v: f64) {
        if !v.is_finite() {
            return;
        }
        match &self.control {
            Control::Float { get, min, max, .. } => *get(c) = (v as f32).clamp(*min, *max),
            Control::Int { get, min, max } => *get(c) = (v.round() as i32).clamp(*min, *max),
            Control::Toggle { get } => *get(c) = v != 0.0,
            Control::Choice { get, options, .. } => *get(c) = (v.max(0.0) as usize).min(options.len() - 1),
        }
    }

    /// The value as it reads in copied text: shortest form, no f32 noise.
    fn text(&self, c: &mut C) -> String {
        match &self.control {
            Control::Float { get, .. } => format!("{}", *get(c)),
            _ => format!("{}", self.get(c)),
        }
    }

    /// The value as the panel shows it, with its unit.
    fn show(&self, v: f64) -> String {
        let unit = if self.unit.is_empty() { String::new() } else { format!(" {}", self.unit) };
        match &self.control {
            Control::Float { step, .. } => {
                let decimals = if *step >= 1.0 { 0 } else { (-step.log10()).ceil() as usize };
                format!("{v:.decimals$}{unit}")
            }
            Control::Int { .. } => format!("{v}{unit}"),
            Control::Toggle { .. } => (if v != 0.0 { "On" } else { "Off" }).into(),
            Control::Choice { options, .. } => options[(v.max(0.0) as usize).min(options.len() - 1)].into(),
        }
    }
}

/// Builds a field list; fields join the most recent [`Schema::group`].
pub struct Schema<C> {
    fields: Vec<Field<C>>,
    group: &'static str,
}

impl<C> Schema<C> {
    pub fn group(&mut self, name: &'static str) -> &mut Self {
        self.group = name;
        self
    }

    pub fn float(
        &mut self,
        id: &'static str,
        label: &'static str,
        unit: &'static str,
        range: std::ops::RangeInclusive<f32>,
        step: f32,
        get: fn(&mut C) -> &mut f32,
    ) -> &mut Self {
        let control = Control::Float { get, min: *range.start(), max: *range.end(), step };
        self.push(id, label, unit, control)
    }

    pub fn int(
        &mut self,
        id: &'static str,
        label: &'static str,
        unit: &'static str,
        range: std::ops::RangeInclusive<i32>,
        get: fn(&mut C) -> &mut i32,
    ) -> &mut Self {
        self.push(id, label, unit, Control::Int { get, min: *range.start(), max: *range.end() })
    }

    pub fn toggle(&mut self, id: &'static str, label: &'static str, get: fn(&mut C) -> &mut bool) -> &mut Self {
        self.push(id, label, "", Control::Toggle { get })
    }

    pub fn choice(
        &mut self,
        id: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        get: fn(&mut C) -> &mut usize,
    ) -> &mut Self {
        self.push(id, label, "", Control::Choice { get, options, notched: false })
    }

    /// A choice among ordered steps (sizes, levels), drawn as a notched
    /// slider: one notch per option, the knob snapping to the nearest.
    pub fn steps(
        &mut self,
        id: &'static str,
        label: &'static str,
        options: &'static [&'static str],
        get: fn(&mut C) -> &mut usize,
    ) -> &mut Self {
        self.push(id, label, "", Control::Choice { get, options, notched: true })
    }

    fn push(&mut self, id: &'static str, label: &'static str, unit: &'static str, control: Control<C>) -> &mut Self {
        self.fields.push(Field { id, group: self.group, label, unit, control });
        self
    }
}

pub struct Profile<C> {
    pub name: String,
    pub values: C,
    /// Shipped and the game's presets: always there, never overwritten.
    pub builtin: bool,
    /// False for refinements not saved yet; their values are what they started from.
    pub saved: bool,
}

/// What the runner's panel needs from a game's tuner, whatever its config type.
pub trait Config {
    /// Every parameter's card, scrolling.
    fn field(&mut self, ui: &mut Ui);
    /// The profile controls: four rows, each `row` high.
    fn profiles(&mut self, ui: &mut Ui, row: f32);
    /// The floating widget's contents: the pinned fields' cards.
    fn widget(&mut self, ui: &mut Ui);
    fn has_pins(&self) -> bool;
    /// Called every frame: keeps the current values on the device once a
    /// change is finished (not on every frame of a drag).
    fn settle(&mut self, ctx: &egui::Context);
}

/// Rows in [`Config::profiles`].
pub(crate) const PROFILE_ROWS: usize = 4;

pub struct Tuner<C: Tunable> {
    pub current: C,
    fields: Vec<Field<C>>,
    profiles: Vec<Profile<C>>,
    selected: usize,
    pinned: Vec<bool>,
    /// The profile a new visit starts from on this device.
    startup: Option<String>,
    /// How many refinements have ever been started here, saved or not.
    refinements: u32,
    persist: bool,
    /// The selection or current values changed since they were last kept.
    unsettled: bool,
    /// The button that just did its job, and when, so it can say so.
    flash: Option<(&'static str, f64)>,
}

impl<C: Tunable> Default for Tuner<C> {
    fn default() -> Self {
        Self::new()
    }
}

impl<C: Tunable> Tuner<C> {
    /// Loads saved profiles and pins, and picks up where this device left off
    /// (see the module docs for the rules).
    pub fn new() -> Self {
        let mut tuner = Self::unsaved();
        tuner.persist = true;
        if let Some(text) = storage::load(C::KEY) {
            tuner.load_store(&text);
        }
        let session = storage::load(&Self::session_key());
        tuner.start(session.as_deref(), &storage::build(), storage::new_visit(C::KEY));
        tuner.unsettled = true;
        tuner
    }

    fn session_key() -> String {
        format!("{}-session", C::KEY)
    }

    /// Shipped values and built-in profiles only; saves nothing (tests, snapshots).
    pub fn unsaved() -> Self {
        let mut schema = Schema { fields: Vec::new(), group: "General" };
        C::schema(&mut schema);
        let mut profiles = vec![Profile { name: "Shipped".into(), values: C::default(), builtin: true, saved: true }];
        for (name, values) in C::presets() {
            profiles.push(Profile { name: name.into(), values, builtin: true, saved: true });
        }
        Self {
            current: C::default(),
            pinned: vec![false; schema.fields.len()],
            fields: schema.fields,
            profiles,
            selected: 0,
            startup: None,
            refinements: 0,
            persist: false,
            unsettled: false,
            flash: None,
        }
    }

    /// The current values as `id = value` lines.
    pub fn to_text(&mut self) -> String {
        values_text(&self.fields, &mut self.current)
    }

    /// Applies `id = value` lines to current; unknown ids and bad lines are skipped.
    pub fn apply_text(&mut self, text: &str) {
        apply_values(&self.fields, &mut self.current, text);
    }

    /// Pins, the device default, the refinement count and the saved profiles, as text.
    fn store_text(&mut self) -> String {
        let pins: Vec<&str> = self.fields.iter().zip(&self.pinned).filter(|(_, p)| **p).map(|(f, _)| f.id).collect();
        let mut text = format!("pins = {}\nrefinements = {}\n", pins.join(", "), self.refinements);
        if let Some(name) = &self.startup {
            text += &format!("default = {name}\n");
        }
        for p in self.profiles.iter_mut().filter(|p| !p.builtin && p.saved) {
            text += &format!("[profile {}]\n{}", p.name, values_text(&self.fields, &mut p.values));
        }
        text
    }

    fn load_store(&mut self, text: &str) {
        let mut profile: Option<usize> = None;
        for line in text.lines() {
            if let Some(name) = line.strip_prefix("[profile ").and_then(|l| l.strip_suffix(']')) {
                profile = Some(self.add_profile(name, C::default()));
                continue;
            }
            let Some((key, value)) = line.split_once('=') else { continue };
            let (key, value) = (key.trim(), value.trim());
            match profile {
                Some(i) => apply_values(&self.fields, &mut self.profiles[i].values, line),
                None if key == "pins" => {
                    for id in value.split(',').map(str::trim) {
                        if let Some(i) = self.fields.iter().position(|f| f.id == id) {
                            self.pinned[i] = true;
                        }
                    }
                }
                None if key == "default" => self.startup = Some(value.to_string()),
                None if key == "refinements" => self.refinements = value.parse().unwrap_or(0),
                None => {}
            }
        }
    }

    /// The build, the selected profile and the current values, as text.
    fn session_text(&mut self, build: &str) -> String {
        let profile = &mut self.profiles[self.selected];
        let mut text = format!("build = {build}\nselected = {}\n", profile.name);
        text += &format!("[current]\n{}", values_text(&self.fields, &mut self.current));
        if !profile.saved {
            text += &format!("[unsaved]\n{}", values_text(&self.fields, &mut profile.values));
        }
        text
    }

    /// Picks what to start from, given what was kept, this build and whether
    /// this is a new visit.
    fn start(&mut self, session: Option<&str>, build: &str, new_visit: bool) {
        let Some((head, rest)) = session.and_then(|s| s.split_once("[current]\n")) else { return };
        let line = |key: &str| head.lines().find_map(|l| l.strip_prefix(key)?.strip_prefix(" = "));
        if line("build") != Some(build) {
            return;
        }
        if new_visit && let Some(i) = self.startup.as_deref().and_then(|name| self.find(name)) {
            self.selected = i;
            self.current = self.profiles[i].values.clone();
            return;
        }
        let (current, unsaved) = rest.split_once("[unsaved]\n").map_or((rest, None), |(c, u)| (c, Some(u)));
        let name = line("selected").unwrap_or_default();
        self.selected = match (self.find(name), unsaved) {
            (Some(i), _) => i,
            (None, Some(text)) => {
                let i = self.add_profile(name, C::default());
                self.profiles[i].saved = false;
                apply_values(&self.fields, &mut self.profiles[i].values, text);
                i
            }
            (None, None) => 0,
        };
        self.apply_text(current);
    }

    fn find(&self, name: &str) -> Option<usize> {
        self.profiles.iter().position(|p| p.name == name)
    }

    fn save(&mut self) {
        if self.persist {
            let text = self.store_text();
            storage::save(C::KEY, &text);
        }
    }

    /// Adds a profile, or overwrites the player's own one of that name.
    /// Returns its index.
    fn add_profile(&mut self, name: &str, values: C) -> usize {
        if let Some(i) = self.profiles.iter().position(|p| p.name == name) {
            if !self.profiles[i].builtin {
                self.profiles[i].values = values;
            }
            return i;
        }
        self.profiles.push(Profile { name: name.into(), values, builtin: false, saved: true });
        self.profiles.len() - 1
    }

    /// The player changed a value by hand. On a built-in profile that starts
    /// new refinements; earlier ones that were never saved go.
    fn edited(&mut self) {
        self.unsettled = true;
        if !self.profiles[self.selected].builtin {
            return;
        }
        let from = self.profiles[self.selected].values.clone();
        // Built-ins come first, so dropping a player's profile can't move them.
        self.profiles.retain(|p| p.saved);
        let name = loop {
            self.refinements += 1;
            let name = format!("refinements {}", self.refinements);
            if self.find(&name).is_none() {
                break name;
            }
        };
        self.selected = self.add_profile(&name, from);
        self.profiles[self.selected].saved = false;
        self.save();
    }

    /// Selects a profile; its values reach the game only through Load.
    fn select(&mut self, i: usize) {
        let old = &mut self.profiles[self.selected];
        if i != self.selected && !old.saved {
            // Unsaved refinements remember where they got to, to come back to.
            old.values = self.current.clone();
        }
        self.selected = i;
        self.unsettled = true;
    }

    /// Loads the selected profile's values, all or only the pinned ones.
    fn load(&mut self, only_pinned: bool) {
        let from = &mut self.profiles[self.selected].values;
        Self::copy_values(&self.fields, &self.pinned, from, &mut self.current, only_pinned);
        self.unsettled = true;
    }

    /// Saves the current values into the selected profile, all or only the pinned ones.
    fn keep(&mut self, only_pinned: bool) {
        let profile = &mut self.profiles[self.selected];
        if profile.builtin {
            return;
        }
        Self::copy_values(&self.fields, &self.pinned, &mut self.current, &mut profile.values, only_pinned);
        profile.saved = true;
        self.unsettled = true;
        self.save();
    }

    /// Copies `from`'s values into `to`, every field or only the pinned ones.
    fn copy_values(fields: &[Field<C>], pinned: &[bool], from: &mut C, to: &mut C, only_pinned: bool) {
        for (f, &pin) in fields.iter().zip(pinned) {
            if pin || !only_pinned {
                let v = f.get(from);
                f.set(to, v);
            }
        }
    }
}

impl<C: Tunable> Tuner<C> {
    /// The cards, every one or only the pinned, under their group headings.
    fn cards(&mut self, ui: &mut Ui, only_pinned: bool) {
        let Self { fields, pinned, current, profiles, selected, .. } = self;
        let profile = &mut profiles[*selected];
        let mut out = CardOut::default();
        let mut group = "";
        for (field, pin) in fields.iter().zip(pinned.iter_mut()) {
            if only_pinned && !*pin {
                continue;
            }
            if !only_pinned && field.group != group {
                group = field.group;
                ui.add_space(6.0);
                ui.label(RichText::new(group.to_uppercase()).small().color(dim()));
            }
            let card = card(ui, field, current, &profile.name, &mut profile.values, pin);
            out.pin_toggled |= card.pin_toggled;
            out.edited |= card.edited;
            out.loaded |= card.loaded;
        }
        self.unsettled |= out.loaded;
        if out.edited {
            self.edited();
        }
        if out.pin_toggled {
            self.save();
        }
    }

    /// A button that says `done` for a moment after `flash` was set to it.
    fn button(&self, ui: &mut Ui, label: &'static str, done: &'static str, size: [f32; 2], enabled: bool) -> bool {
        let now = ui.input(|i| i.time);
        let flashing = self.flash.is_some_and(|(id, at)| id == done && now - at < 1.5);
        let text = if flashing { done } else { label };
        ui.add_enabled(enabled, egui::Button::new(text).min_size(size.into())).clicked()
    }

    /// Load or Save: the label, then All and Pinned. `Some(only_pinned)` when tapped.
    fn all_or_pinned(
        &self,
        ui: &mut Ui,
        label: &str,
        done: [&'static str; 2],
        row: f32,
        enabled: bool,
    ) -> Option<bool> {
        let gap = ui.spacing().item_spacing.x;
        let half = [(ui.available_width() - gap * 2.0 - 2.5 * EM) / 2.0, row];
        let mut tapped = None;
        ui.horizontal(|ui| {
            ui.add_sized([2.5 * EM, row], egui::Label::new(label));
            if self.button(ui, "All", done[0], half, enabled) {
                tapped = Some(false);
            }
            if self.button(ui, "Pinned", done[1], half, enabled && self.has_pins()) {
                tapped = Some(true);
            }
        });
        tapped
    }
}

impl<C: Tunable> Config for Tuner<C> {
    fn field(&mut self, ui: &mut Ui) {
        egui::ScrollArea::vertical().id_salt("config cards").auto_shrink([false, false]).show(ui, |ui| {
            self.cards(ui, false);
            ui.add_space(8.0);
        });
    }

    fn profiles(&mut self, ui: &mut Ui, row: f32) {
        let now = ui.input(|i| i.time);
        let width = ui.available_width();
        let half = [(width - ui.spacing().item_spacing.x) / 2.0, row];
        let Profile { name, builtin, saved, .. } = &self.profiles[self.selected];
        let (name, builtin, saved) = (name.clone(), *builtin, *saved);

        ui.horizontal(|ui| {
            let is_startup = self.startup.as_deref() == Some(name.as_str());
            let default = egui::Button::new("Device default").selected(is_startup).min_size(half.into());
            // Unsaved refinements may be gone by the next visit.
            if ui.add_enabled(saved, default).clicked() {
                self.startup = (!is_startup).then(|| name.clone());
                self.save();
            }
            if self.button(ui, "Copy values", "Copied", half, true) {
                let text = self.to_text();
                ui.ctx().copy_text(text);
                self.flash = Some(("Copied", now));
            }
        });

        let done = ["Loaded all", "Loaded pins"];
        if let Some(only_pinned) = self.all_or_pinned(ui, "Load", done, row, true) {
            self.load(only_pinned);
            self.flash = Some((done[only_pinned as usize], now));
        }

        let label = |p: &Profile<C>| if p.saved { p.name.clone() } else { format!("{} (unsaved)", p.name) };
        let mut pick = self.selected;
        let mut new = false;
        egui::ComboBox::from_id_salt("config profile")
            .selected_text(label(&self.profiles[self.selected]))
            .width(width)
            .height(20.0 * EM)
            .truncate()
            .show_ui(ui, |ui| {
                for (i, p) in self.profiles.iter().enumerate() {
                    let mut text = label(p);
                    if self.startup.as_deref() == Some(p.name.as_str()) {
                        text += " · device default";
                    }
                    ui.selectable_value(&mut pick, i, text);
                }
                new = ui.selectable_label(false, "New profile…").clicked();
            });
        if pick != self.selected {
            self.select(pick);
        }
        if new {
            let suggested = format!("Profile {}", self.profiles.iter().filter(|p| !p.builtin).count() + 1);
            if let Some(name) = ask_name(&suggested) {
                let i = self.add_profile(&name, self.current.clone());
                self.select(i);
                self.save();
            }
        }

        let done = ["Saved all", "Saved pins"];
        if let Some(only_pinned) = self.all_or_pinned(ui, "Save", done, row, !builtin) {
            self.keep(only_pinned);
            self.flash = Some((done[only_pinned as usize], now));
        }
    }

    fn widget(&mut self, ui: &mut Ui) {
        let max = ui.ctx().content_rect().height() * 0.5;
        egui::ScrollArea::vertical().id_salt("config pins").max_height(max).show(ui, |ui| self.cards(ui, true));
    }

    fn has_pins(&self) -> bool {
        self.pinned.iter().any(|&p| p)
    }

    fn settle(&mut self, ctx: &egui::Context) {
        if self.unsettled && self.persist && !ctx.input(|i| i.pointer.any_down()) {
            let text = self.session_text(&storage::build());
            storage::save(&Self::session_key(), &text);
            self.unsettled = false;
        }
    }
}

// The panel's colours, from the current palette's roles.
fn card_fill() -> Color32 {
    crate::palette::egui_color(crate::palette::role::SURFACE, 0.92)
}

fn dim() -> Color32 {
    crate::palette::egui_color(crate::palette::role::DIM, 1.0)
}

fn accent() -> Color32 {
    crate::palette::egui_color(crate::palette::role::ACCENT, 1.0)
}

#[derive(Default)]
struct CardOut {
    pin_toggled: bool,
    /// The control changed the value.
    edited: bool,
    /// The profile's value was put back.
    loaded: bool,
}

/// One parameter card: label, then the current value, the selected profile's
/// value in brackets (tap to use it) and the pin; the control, with its range.
fn card<C>(
    ui: &mut Ui,
    field: &Field<C>,
    current: &mut C,
    profile: &str,
    values: &mut C,
    pinned: &mut bool,
) -> CardOut {
    let mut out = CardOut::default();
    egui::Frame::new().fill(card_fill()).corner_radius(10.0).inner_margin(egui::Margin::symmetric(10, 8)).show(
        ui,
        |ui| {
            ui.set_width(ui.available_width());
            let value = RichText::new(field.show(field.get(current))).color(accent());
            // The selected profile's value in brackets; tap it to use it.
            let theirs = field.get(values);
            let differs = (field.get(current) - theirs).abs() > 1e-4 * theirs.abs().max(1.0);
            let bracket = RichText::new(format!("({})", field.show(theirs))).color(dim());
            // Drawn in the layout's direction: value, then bracket.
            let mut values = |ui: &mut Ui, right_to_left: bool| {
                let mut bracket_ui = |ui: &mut Ui| {
                    if differs {
                        let tip = format!("The value in {profile}. Tap to use it.");
                        if ui.add(egui::Button::new(bracket.clone()).frame(false)).on_hover_text(tip).clicked() {
                            field.set(current, theirs);
                            out.loaded = true;
                        }
                    } else {
                        ui.label(bracket.clone()).on_hover_text(format!("Same as {profile}."));
                    }
                };
                if right_to_left {
                    bracket_ui(ui);
                    ui.label(value.clone());
                } else {
                    ui.label(value.clone());
                    bracket_ui(ui);
                }
            };
            let mut pin_toggled = false;
            // Label, values and pin share a row when the values leave the
            // label room; otherwise the values take their own row under it, so
            // nothing ever runs past the card's edge.
            let gap = ui.spacing().item_spacing.x;
            let needed = text_width(ui, &value) + gap + text_width(ui, &bracket) + gap + ROW + gap + LABEL_ROOM;
            let one_row = needed <= ui.available_width();
            ui.horizontal(|ui| {
                // From the right; the label takes what's left and truncates.
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    if pin_button(ui, *pinned).clicked() {
                        *pinned = !*pinned;
                        pin_toggled = true;
                    }
                    if one_row {
                        values(ui, true);
                    }
                    ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                        ui.add(egui::Label::new(RichText::new(field.label).strong()).truncate())
                            .on_hover_text(field.label);
                    });
                });
            });
            if !one_row {
                ui.horizontal_wrapped(|ui| values(ui, false));
            }
            out.pin_toggled = pin_toggled;
            out.edited = controls(ui, field, current);
        },
    );
    ui.add_space(4.0);
    out
}

/// The least width a card's label keeps beside its values before they move
/// to their own row.
const LABEL_ROOM: f32 = 6.0 * EM;

/// How wide `text` lays out in one line of body text.
fn text_width(ui: &Ui, text: &RichText) -> f32 {
    egui::WidgetText::from(text.clone())
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
        .size()
        .x
}

/// Whether the player is moving this slider now. egui's slider also snaps its
/// value to the step just by being drawn, and that mustn't count as an edit.
fn moved(ui: &Ui, r: &egui::Response) -> bool {
    let keys = || ui.input(|i| i.key_pressed(egui::Key::ArrowLeft) || i.key_pressed(egui::Key::ArrowRight));
    r.changed() && (r.interact_pointer_pos().is_some() || (r.has_focus() && keys()))
}

/// "-", the slider filling the room between, "+". Returns -1, 0 or 1 for the
/// buttons; `ends` are the range's labels.
fn stepper(ui: &mut Ui, ends: Option<[&str; 2]>, slider: impl FnOnce(&mut Ui)) -> i32 {
    let button = |ui: &mut Ui, text: &str| ui.add(egui::Button::new(text).min_size([ROW, ROW].into())).clicked();
    let end = |ui: &mut Ui, text: &str| ui.label(RichText::new(text).small().color(dim()));
    let mut by = 0;
    ui.horizontal(|ui| {
        by -= button(ui, "-") as i32;
        if let Some([lo, _]) = ends {
            end(ui, lo);
        }
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            by += button(ui, "+") as i32;
            if let Some([_, hi]) = ends {
                end(ui, hi);
            }
            ui.spacing_mut().slider_width = ui.available_width().max(4.0 * EM);
            slider(ui);
        });
    });
    by
}

/// Draws the field's control; true if the player changed the value.
fn controls<C>(ui: &mut Ui, field: &Field<C>, current: &mut C) -> bool {
    match &field.control {
        Control::Float { get, min, max, step } => {
            let v = get(current);
            let old = *v;
            let (lo, hi) = (field.show(*min as f64), field.show(*max as f64));
            let ends = [&lo, &hi].map(|s| s.split(' ').next().unwrap_or(""));
            let by = stepper(ui, Some(ends), |ui| {
                let mut new = *v;
                let r = ui.add(egui::Slider::new(&mut new, *min..=*max).step_by(*step as f64).show_value(false));
                if moved(ui, &r) {
                    *v = new;
                }
            });
            if by != 0 {
                *v = (((*v + by as f32 * step) / step).round() * step).clamp(*min, *max);
            }
            *v != old
        }
        Control::Int { get, min, max } => {
            let v = get(current);
            let old = *v;
            let (lo, hi) = (min.to_string(), max.to_string());
            let by = stepper(ui, Some([&lo, &hi]), |ui| {
                let mut new = *v;
                let r = ui.add(egui::Slider::new(&mut new, *min..=*max).show_value(false));
                if moved(ui, &r) {
                    *v = new;
                }
            });
            if by != 0 {
                *v = (*v + by).clamp(*min, *max);
            }
            *v != old
        }
        Control::Toggle { get } => {
            let v = get(current);
            let old = *v;
            ui.horizontal(|ui| {
                ui.selectable_value(v, false, "Off");
                ui.selectable_value(v, true, "On");
            });
            *v != old
        }
        Control::Choice { get, options, notched: true } => {
            let v = get(current);
            let old = *v;
            let last = options.len().saturating_sub(1);
            let by = stepper(ui, None, |ui| {
                notched(ui, v, last, ui.available_width().max(4.0 * EM));
            });
            *v = v.saturating_add_signed(by as isize).min(last);
            *v != old
        }
        Control::Choice { get, options, .. } => {
            let v = get(current);
            let old = *v;
            ui.horizontal_wrapped(|ui| {
                for (i, option) in options.iter().enumerate() {
                    ui.selectable_value(v, i, *option);
                }
            });
            *v != old
        }
    }
}

/// A slider with a notch per step, 0 to `last`: tap or drag anywhere on it
/// and the knob snaps to the nearest notch. Notches up to the knob are lit.
fn notched(ui: &mut Ui, v: &mut usize, last: usize, width: f32) -> egui::Response {
    let (rect, mut response) = ui.allocate_exact_size([width, ROW].into(), egui::Sense::click_and_drag());
    let knob_r = 0.5 * EM;
    let (left, right) = (rect.left() + knob_r, rect.right() - knob_r);
    let at = |i: usize| if last == 0 { left } else { left + (right - left) * i as f32 / last as f32 };
    if let Some(p) = response.interact_pointer_pos()
        && last > 0
    {
        let t = ((p.x - left) / (right - left)).clamp(0.0, 1.0);
        let i = (t * last as f32).round() as usize;
        if i != *v {
            *v = i;
            response.mark_changed();
        }
    }
    *v = (*v).min(last);

    let p = ui.painter();
    let y = rect.center().y;
    let rail = ui.spacing().slider_rail_height;
    let off = crate::palette::egui_color(crate::palette::role::LINE, 1.0);
    p.rect_filled(egui::Rect::from_min_max([left, y - rail / 2.0].into(), [right, y + rail / 2.0].into()), rail, off);
    p.rect_filled(
        egui::Rect::from_min_max([left, y - rail / 2.0].into(), [at(*v), y + rail / 2.0].into()),
        rail,
        accent(),
    );
    for i in 0..=last {
        let lit = i <= *v;
        p.circle_filled([at(i), y].into(), 0.25 * EM, if lit { accent() } else { dim() });
    }
    let knob = if response.dragged() || response.hovered() { knob_r * 1.1 } else { knob_r };
    p.circle_filled([at(*v), y].into(), knob, crate::palette::egui_color(crate::palette::role::TEXT, 1.0));
    p.circle_filled([at(*v), y].into(), knob * 0.45, accent());
    response
}

/// A thumbtack: filled when pinned.
fn pin_button(ui: &mut Ui, pinned: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size([ROW, ROW].into(), egui::Sense::click());
    let color = if pinned { accent() } else { dim() };
    let p = ui.painter();
    let c = rect.center();
    let head = c + egui::vec2(0.0, -4.0);
    if pinned {
        p.circle_filled(head, 5.0, color);
    } else {
        p.circle_stroke(head, 5.0, egui::Stroke::new(1.5, color));
    }
    p.line_segment([c + egui::vec2(0.0, 1.0), c + egui::vec2(0.0, 9.0)], egui::Stroke::new(1.8, color));
    response.on_hover_text(if pinned { "Unpin" } else { "Pin" })
}

/// A name for a new profile. On the web the canvas can't raise a phone's
/// keyboard, so this asks with the browser's own prompt.
fn ask_name(suggested: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    {
        let name = web_sys::window()?.prompt_with_message_and_default("Profile name", suggested).ok()??;
        let name = name.trim().replace(['[', ']', '\n'], "");
        (!name.is_empty()).then_some(name)
    }
    #[cfg(not(target_arch = "wasm32"))]
    Some(suggested.to_string())
}

fn values_text<C>(fields: &[Field<C>], c: &mut C) -> String {
    fields.iter().map(|f| format!("{} = {}\n", f.id, f.text(c))).collect()
}

fn apply_values<C>(fields: &[Field<C>], c: &mut C, text: &str) {
    for line in text.lines() {
        let Some((id, value)) = line.split_once('=') else { continue };
        let (id, value) = (id.trim(), value.trim());
        if let (Some(field), Ok(v)) = (fields.iter().find(|f| f.id == id), value.parse::<f64>()) {
            field.set(c, v);
        }
    }
}

/// Small strings that outlive the page: localStorage on the web, a temp-dir
/// file natively. Tunables use it; games may too (a best score, say).
pub mod storage {
    #[cfg(target_arch = "wasm32")]
    fn local() -> Option<web_sys::Storage> {
        web_sys::window()?.local_storage().ok()?
    }

    #[cfg(target_arch = "wasm32")]
    pub fn load(key: &str) -> Option<String> {
        local()?.get_item(&format!("contra-ethos:tune:{key}")).ok()?
    }

    #[cfg(target_arch = "wasm32")]
    pub fn save(key: &str, text: &str) {
        if let Some(s) = local() {
            let _ = s.set_item(&format!("contra-ethos:tune:{key}"), text);
        }
    }

    /// Names this build of the app: on the web, the wasm file's name, which
    /// Trunk gives a hash of the build; natively, when the program was built.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn build() -> String {
        web_sys::window()
            .and_then(|w| w.document())
            .and_then(|d| d.query_selector("link[rel=preload][as=fetch]").ok()?)
            .and_then(|e| e.get_attribute("href"))
            .unwrap_or_default()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn build() -> String {
        std::env::current_exe()
            .and_then(|p| p.metadata()?.modified())
            .ok()
            .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
            .map(|d| d.as_millis().to_string())
            .unwrap_or_default()
    }

    /// Whether `key` is asking for the first time in this tab; a reload isn't
    /// a new visit. Natively every launch is one.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn new_visit(key: &str) -> bool {
        let Some(s) = web_sys::window().and_then(|w| w.session_storage().ok()?) else { return true };
        let key = format!("contra-ethos:visit:{key}");
        let seen = s.get_item(&key).ok().flatten().is_some();
        let _ = s.set_item(&key, "1");
        !seen
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn new_visit(_key: &str) -> bool {
        true
    }

    #[cfg(not(target_arch = "wasm32"))]
    fn path(key: &str) -> std::path::PathBuf {
        std::env::temp_dir().join("contra-ethos").join(format!("{key}.tune"))
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn load(key: &str) -> Option<String> {
        std::fs::read_to_string(path(key)).ok()
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn save(key: &str, text: &str) {
        let path = path(key);
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        let _ = std::fs::write(path, text);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Clone, Debug, PartialEq)]
    struct Config {
        speed: f32,
        size: i32,
        gravity: bool,
        direction: usize,
    }

    impl Default for Config {
        fn default() -> Self {
            Self { speed: 1.5, size: 5, gravity: false, direction: 1 }
        }
    }

    impl Tunable for Config {
        const KEY: &'static str = "test";
        fn schema(s: &mut Schema<Self>) {
            s.group("Motion").float("speed", "Speed", "px/s", 0.0..=10.0, 0.1, |c| &mut c.speed);
            s.group("Board").int("size", "Board size", "", 4..=6, |c| &mut c.size);
            s.toggle("gravity", "Gravity", |c| &mut c.gravity);
            s.choice("direction", "Direction", &["Up", "Down"], |c| &mut c.direction);
        }
        fn presets() -> Vec<(&'static str, Self)> {
            vec![("Fast", Self { speed: 9.0, ..Self::default() })]
        }
    }

    #[test]
    fn text_round_trips() {
        let mut t = Tuner::<Config>::unsaved();
        t.current = Config { speed: 2.25, size: 6, gravity: true, direction: 0 };
        let text = t.to_text();
        let mut other = Tuner::<Config>::unsaved();
        other.apply_text(&text);
        assert_eq!(other.current, t.current);
    }

    #[test]
    fn copied_floats_carry_no_f32_noise() {
        let mut t = Tuner::<Config>::unsaved();
        t.current.speed = 0.82;
        assert!(t.to_text().contains("speed = 0.82\n"), "{}", t.to_text());
    }

    #[test]
    fn pasted_values_are_clamped_and_junk_skipped() {
        let mut t = Tuner::<Config>::unsaved();
        t.apply_text("speed = 99\nsize = 1\nnonsense\nmissing = 3\ngravity = 1\ndirection = 7");
        assert_eq!(t.current, Config { speed: 10.0, size: 4, gravity: true, direction: 1 });
    }

    #[test]
    fn kept_profiles_pins_and_default_round_trip() {
        let mut t = Tuner::<Config>::unsaved();
        t.add_profile("Mine", Config { speed: 4.0, ..Config::default() });
        t.add_profile("Other", Config { speed: 6.0, ..Config::default() });
        t.pinned[0] = true;
        t.pinned[3] = true;
        t.startup = Some("Mine".into());
        t.refinements = 7;
        let text = t.store_text();
        assert!(!text.contains("[profile Shipped]"), "built-ins aren't saved");

        let mut back = Tuner::<Config>::unsaved();
        back.load_store(&text);
        assert_eq!(back.pinned, vec![true, false, false, true]);
        assert_eq!(back.startup.as_deref(), Some("Mine"));
        assert_eq!(back.refinements, 7);
        assert_eq!(
            back.profiles.iter().map(|p| p.name.as_str()).collect::<Vec<_>>(),
            ["Shipped", "Fast", "Mine", "Other"]
        );
    }

    #[test]
    fn builtin_profiles_are_never_overwritten() {
        let mut t = Tuner::<Config>::unsaved();
        let i = t.add_profile("Shipped", Config { speed: 7.0, ..Config::default() });
        assert_eq!(i, 0);
        assert_eq!(t.profiles[0].values.speed, 1.5);
    }

    #[test]
    fn loading_pinned_touches_only_pinned_fields() {
        let mut t = Tuner::<Config>::unsaved();
        t.pinned[0] = true;
        let mut from = Config { speed: 9.0, size: 6, ..Config::default() };
        Tuner::copy_values(&t.fields, &t.pinned, &mut from, &mut t.current, true);
        assert_eq!((t.current.speed, t.current.size), (9.0, 5));
    }

    fn name(t: &Tuner<Config>) -> &str {
        &t.profiles[t.selected].name
    }

    /// Sets the speed as a hand on its slider would.
    fn edit(t: &mut Tuner<Config>, speed: f32) {
        t.current.speed = speed;
        t.edited();
    }

    /// The next load of the page, with what this one kept.
    fn reload(t: &mut Tuner<Config>, build: &str, new_visit: bool) -> Tuner<Config> {
        let mut back = Tuner::<Config>::unsaved();
        back.load_store(&t.store_text());
        back.start(Some(&t.session_text("a")), build, new_visit);
        back
    }

    #[test]
    fn editing_shipped_starts_refinements_and_counts_every_start() {
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 2.0);
        assert_eq!((name(&t), t.current.speed), ("refinements 1", 2.0));
        edit(&mut t, 3.0);
        assert_eq!(name(&t), "refinements 1", "further edits stay in it");
        t.select(0);
        t.load(false);
        assert_eq!(name(&t), "Shipped", "loading isn't an edit");
        edit(&mut t, 4.0);
        assert_eq!(name(&t), "refinements 2");
        assert!(t.find("refinements 1").is_none(), "never saved, so it goes");
        assert_eq!(t.profiles[0].values, Config::default());
        assert!(!t.store_text().contains("[profile"), "nothing was saved");
        assert_eq!(reload(&mut t, "b", false).refinements, 2, "the count is kept anyway");
    }

    #[test]
    fn saved_refinements_stay() {
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 2.0);
        t.keep(false);
        t.select(0);
        edit(&mut t, 3.0);
        assert_eq!(name(&t), "refinements 2");
        let mut back = reload(&mut t, "b", false);
        let i = back.find("refinements 1").expect("saved");
        back.select(i);
        back.load(false);
        assert_eq!(back.current.speed, 2.0);
    }

    #[test]
    fn unsaved_refinements_can_be_returned_to() {
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 2.0);
        t.select(1);
        t.load(false);
        assert_eq!(t.current.speed, 9.0);
        t.select(t.find("refinements 1").unwrap());
        t.load(false);
        assert_eq!(t.current.speed, 2.0);
    }

    #[test]
    fn a_reload_keeps_the_selection_and_values() {
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 2.0);
        let mut back = reload(&mut t, "a", true);
        assert_eq!((name(&back), back.current.speed), ("refinements 1", 2.0));
        assert!(!back.profiles[back.selected].saved, "still unsaved");
        assert_eq!(back.profiles[back.selected].values, Config::default(), "and compared with where it started");
        back.keep(false);
        back.current.speed = 5.0;
        let again = reload(&mut back, "a", false);
        assert_eq!((name(&again), again.current.speed), ("refinements 1", 5.0));
        assert_eq!(again.profiles[again.selected].values.speed, 2.0);
    }

    #[test]
    fn a_new_build_resets_to_shipped_whatever_was_set() {
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 2.0);
        t.keep(false);
        t.startup = Some("refinements 1".into());
        for new_visit in [false, true] {
            let back = reload(&mut t, "b", new_visit);
            assert_eq!((name(&back), &back.current), ("Shipped", &Config::default()));
            assert!(back.find("refinements 1").is_some(), "saved profiles survive");
        }
    }

    #[test]
    fn a_new_visit_starts_from_the_device_default() {
        let mut t = Tuner::<Config>::unsaved();
        t.startup = Some("Fast".into());
        edit(&mut t, 2.0);
        assert_eq!(name(&reload(&mut t, "a", true)), "Fast");
        assert_eq!(reload(&mut t, "a", true).current.speed, 9.0);
        assert_eq!(reload(&mut t, "a", false).current.speed, 2.0, "a reload isn't a new visit");
    }
}
