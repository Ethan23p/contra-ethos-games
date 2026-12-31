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
//! A slider moves only on the **active** card, the one last tapped, so a swipe
//! that scrolls the panel can't change a value (see `slider.rs`).
//!
//! Fields, groups and built-in profiles can have a **blurb** ([`Schema::about`],
//! [`Tunable::about_profile`]). A field's shows on the active card, or on every
//! card with "All blurbs" ticked; a group's shows while the group is open.
//!
//! Any number of fields can be **pinned**: they stay reachable in a small
//! floating widget while the panel is shut. The panel's layout lives in
//! `panel.rs`; the cards and the profile controls are drawn here.

use egui::{Color32, RichText, Ui};

use crate::curve::{Curve, Shape};
use crate::page::Page;
use crate::screen::EM;
use crate::slider::{self, Scale};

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
    /// What the built-in profile `name` ("Shipped" or a preset's) is for, shown
    /// under it in the profile list; empty for nothing.
    fn about_profile(_name: &str) -> &'static str {
        ""
    }
    /// The groups the built-in profile `name` covers; empty for all of them.
    /// Loading it leaves every other group as the player has it.
    fn profile_groups(_name: &str) -> &'static [&'static str] {
        &[]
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
    /// An easing: its shapes, drawn, and a slider for how strong it is.
    Curve {
        get: fn(&mut C) -> &mut Curve,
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
    /// Its blurb, or empty; see [`Schema::about`].
    pub about: &'static str,
    /// The value that means no effect; see [`Schema::off`].
    pub off: f64,
    /// What to draw on its card; see [`Schema::plot`].
    pub plot: Option<fn(&C, f32) -> f32>,
    pub control: Control<C>,
}

impl<C> Field<C> {
    fn get(&self, c: &mut C) -> f64 {
        match &self.control {
            Control::Float { get, .. } => *get(c) as f64,
            Control::Int { get, .. } => *get(c) as f64,
            Control::Toggle { get } => *get(c) as u8 as f64,
            Control::Choice { get, .. } => *get(c) as f64,
            Control::Curve { get } => get(c).code(),
        }
    }

    fn is_on(&self, c: &mut C) -> bool {
        self.get(c) != self.off
    }

    /// The slider's scale, for the fields that have one.
    fn scale(&self) -> Option<Scale> {
        match &self.control {
            Control::Float { min, max, step, .. } => Some(Scale::new(*min as f64, *max as f64, *step as f64)),
            Control::Int { min, max, .. } => Some(Scale::new(*min as f64, *max as f64, 1.0)),
            Control::Choice { options, notched: true, .. } => {
                Some(Scale::notched(0.0, options.len().saturating_sub(1) as f64))
            }
            _ => None,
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
            Control::Curve { get } => get(c).decode(v),
        }
    }

    /// The value as it reads in copied text: shortest form, no f32 noise.
    fn text(&self, c: &mut C) -> String {
        match &self.control {
            Control::Float { get, .. } => format!("{}", *get(c)),
            Control::Curve { get } => get(c).to_string(),
            _ => format!("{}", self.get(c)),
        }
    }

    /// The number that `text` stands for, copied or typed.
    fn read(&self, text: &str) -> Option<f64> {
        match &self.control {
            Control::Curve { .. } => Curve::parse(text).map(Curve::code),
            _ => text.parse().ok().filter(|v: &f64| v.is_finite()),
        }
    }

    /// Whether two of its values are different, beyond rounding.
    fn differs(&self, a: f64, b: f64) -> bool {
        let slack = if matches!(self.control, Control::Curve { .. }) { 1e-3 } else { 1e-4 * b.abs().max(1.0) };
        (a - b).abs() > slack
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
            Control::Curve { .. } => {
                let mut c = Curve::new(Shape::Linear, 1.0);
                c.decode(v);
                c.to_string()
            }
        }
    }
}

/// What a chart card shows: a bar per item, and under them the parts of a
/// whole. The game sets it with [`Tuner::set_chart`] as things change.
#[derive(Clone, Default, PartialEq)]
pub struct Chart {
    pub bars: Vec<Bar>,
    /// What the bars' marks stand for, shown when there are any.
    pub mark: &'static str,
    /// A label and a share of 1 for each part.
    pub parts: Vec<(String, f32)>,
}

#[derive(Clone, PartialEq)]
pub struct Bar {
    pub label: String,
    /// A share of 1, shown as a percentage.
    pub share: f32,
    /// Another share to compare with, drawn as a line across the bar.
    pub mark: Option<f32>,
    pub color: [f32; 4],
}

/// A chart's card: declared in the schema, filled in by the game.
struct ChartCard {
    id: &'static str,
    group: &'static str,
    label: &'static str,
    about: &'static str,
    chart: Chart,
    pinned: bool,
}

/// Builds a field list; fields join the most recent [`Schema::group`].
pub struct Schema<C> {
    fields: Vec<Field<C>>,
    charts: Vec<ChartCard>,
    views: &'static [&'static str],
    group: &'static str,
    /// The blurbs of the groups that have one, by group.
    group_blurbs: Vec<(&'static str, &'static str)>,
    last: Last,
}

/// What was declared last, for [`Schema::about`] to describe.
enum Last {
    Group,
    Field,
    Chart,
}

impl<C> Schema<C> {
    /// The app's views, the default first: a card at the top of the panel
    /// switches between them, and [`Tuner::view`] says which one is picked.
    /// It isn't a tunable: no profile holds it, and a visit starts on the first.
    pub fn views(&mut self, names: &'static [&'static str]) -> &mut Self {
        self.views = names;
        self
    }

    pub fn group(&mut self, name: &'static str) -> &mut Self {
        self.group = name;
        self.last = Last::Group;
        self
    }

    /// A blurb for whatever was declared just before it: a field, a chart or
    /// the group. It wraps, so any length works, but a sentence or two reads best.
    pub fn about(&mut self, text: &'static str) -> &mut Self {
        match self.last {
            Last::Group => self.group_blurbs.push((self.group, text)),
            Last::Field => self.fields.last_mut().expect("a field").about = text,
            Last::Chart => self.charts.last_mut().expect("a chart").about = text,
        }
        self
    }

    /// The value at which the field declared just before it has no effect, when
    /// that isn't 0 (a scale does nothing at 1): what a game's own toggle for it
    /// goes to.
    pub fn off(&mut self, value: f64) -> &mut Self {
        self.fields.last_mut().expect("a field").off = value;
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

    /// A motion's easing: its card draws the shapes to pick from, as strong
    /// as the slider under them says. Off is linear.
    pub fn curve(&mut self, id: &'static str, label: &'static str, get: fn(&mut C) -> &mut Curve) -> &mut Self {
        self.push(id, label, "", Control::Curve { get })
    }

    /// A graph on the card of the field declared just before it, of what the
    /// current values come to: from left to right as the number goes from 0 to
    /// 1, with 1 as the top.
    pub fn plot(&mut self, plot: fn(&C, f32) -> f32) -> &mut Self {
        self.fields.last_mut().expect("a field").plot = Some(plot);
        self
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

    /// A chart, shown at the top of its group; see [`Tuner::set_chart`]. The
    /// group needs a field too.
    pub fn chart(&mut self, id: &'static str, label: &'static str) -> &mut Self {
        self.charts.push(ChartCard { id, group: self.group, label, about: "", chart: Chart::default(), pinned: false });
        self.last = Last::Chart;
        self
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
        self.fields.push(Field { id, group: self.group, label, unit, about: "", off: 0.0, plot: None, control });
        self.last = Last::Field;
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
    /// The groups it covers, all if empty; see [`Tunable::profile_groups`].
    /// Outside them a built-in profile holds Shipped's values.
    groups: &'static [&'static str],
}

impl<C> Profile<C> {
    fn covers(&self, field: &Field<C>) -> bool {
        self.groups.is_empty() || self.groups.contains(&field.group)
    }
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
    /// The cards on a page of the app's own (the implementation zoo), under the panel.
    fn page(&mut self, ctx: &egui::Context);
    /// Called every frame: keeps the current values on the device once a
    /// change is finished (not on every frame of a drag).
    fn settle(&mut self, ctx: &egui::Context);
}

/// Rows in [`Config::profiles`].
pub(crate) const PROFILE_ROWS: usize = 4;

pub struct Tuner<C: Tunable> {
    pub current: C,
    fields: Vec<Field<C>>,
    charts: Vec<ChartCard>,
    views: &'static [&'static str],
    /// The view picked, an index into [`Schema::views`].
    pub view: usize,
    profiles: Vec<Profile<C>>,
    selected: usize,
    pinned: Vec<bool>,
    /// The profile a new visit starts from on this device.
    startup: Option<String>,
    /// The card whose slider answers, by field id.
    active: Option<&'static str>,
    /// Groups folded to their headings.
    folded: Vec<String>,
    group_blurbs: Vec<(&'static str, &'static str)>,
    /// Blurbs show on every card, not only the active one.
    all_blurbs: bool,
    /// The topmost card in view: its field and where its top is on screen.
    top_card: Option<(&'static str, f32)>,
    /// A card to keep at this height on screen while blurbs above it come and go.
    anchor: Option<(&'static str, f32)>,
    /// How many refinements have ever been started here, saved or not.
    refinements: u32,
    persist: bool,
    /// The selection or current values changed since they were last kept.
    unsettled: bool,
    /// The button that just did its job, and when, so it can say so.
    flash: Option<(&'static str, f64)>,
    /// What fields read before [`Tuner::switch`] turned them off.
    switched: Vec<(&'static str, f64)>,
    /// Cards on a page of the app's own.
    pub(crate) page: Page<C>,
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
        let mut schema = Schema {
            fields: Vec::new(),
            charts: Vec::new(),
            views: &[],
            group: "General",
            group_blurbs: Vec::new(),
            last: Last::Group,
        };
        C::schema(&mut schema);
        let shipped = Profile { name: "Shipped".into(), values: C::default(), builtin: true, saved: true, groups: &[] };
        let mut profiles = vec![shipped];
        for (name, values) in C::presets() {
            let groups = C::profile_groups(name);
            for group in groups {
                debug_assert!(schema.fields.iter().any(|f| f.group == *group), "{name} covers no such group: {group}");
            }
            let mut profile = Profile { name: name.into(), values, builtin: true, saved: true, groups };
            for field in &schema.fields {
                if !profile.covers(field) {
                    let v = field.get(&mut C::default());
                    field.set(&mut profile.values, v);
                }
            }
            profiles.push(profile);
        }
        Self {
            current: C::default(),
            pinned: vec![false; schema.fields.len()],
            fields: schema.fields,
            charts: schema.charts,
            views: schema.views,
            view: 0,
            profiles,
            selected: 0,
            startup: None,
            active: None,
            folded: Vec::new(),
            group_blurbs: schema.group_blurbs,
            all_blurbs: false,
            top_card: None,
            anchor: None,
            refinements: 0,
            persist: false,
            unsettled: false,
            flash: None,
            switched: Vec::new(),
            page: Page::default(),
        }
    }

    /// Fills in the chart `id` from the schema.
    pub fn set_chart(&mut self, id: &str, chart: Chart) {
        if let Some(card) = self.charts.iter_mut().find(|c| c.id == id) {
            card.chart = chart;
        }
    }

    /// Pins the field or chart `id`, as its card's pin does.
    pub fn pin(&mut self, id: &str) {
        if let Some(i) = self.fields.iter().position(|f| f.id == id) {
            self.pinned[i] = true;
        } else if let Some(c) = self.charts.iter_mut().find(|c| c.id == id) {
            c.pinned = true;
        }
    }

    fn index(&self, id: &str) -> usize {
        self.fields.iter().position(|f| f.id == id).unwrap_or_else(|| panic!("no field {id}"))
    }

    /// What the panel calls the field `id`.
    pub fn label(&self, id: &str) -> &'static str {
        self.fields[self.index(id)].label
    }

    /// Whether the field `id` is on, or for a number, anything but its off
    /// value (0, unless [`Schema::off`] says otherwise).
    pub fn is_on(&mut self, id: &str) -> bool {
        let i = self.index(id);
        self.fields[i].is_on(&mut self.current)
    }

    /// Turns fields on or off as a hand on their cards would, for a game's own
    /// toggles. A number goes to its off value, and comes back to what it was; if it
    /// wasn't on before, to the selected profile's value, or else `spare`'s.
    pub fn switch(&mut self, ids: &[&str], on: bool, spare: &C) {
        let mut spare = spare.clone();
        let before = self.current.clone();
        let mut changed = false;
        for id in ids {
            let i = self.index(id);
            let field = &self.fields[i];
            if field.is_on(&mut self.current) == on {
                continue;
            }
            let was = field.get(&mut self.current);
            let to = if on {
                let before = self.switched.iter().find(|(id, _)| *id == field.id).map_or(field.off, |(_, v)| *v);
                let theirs = field.get(&mut self.profiles[self.selected].values);
                [before, theirs, field.get(&mut spare)].into_iter().find(|v| *v != field.off).unwrap_or(field.off)
            } else {
                self.switched.retain(|(id, _)| *id != field.id);
                self.switched.push((field.id, was));
                field.off
            };
            field.set(&mut self.current, to);
            changed = true;
        }
        if changed {
            self.edited(before);
        }
    }

    /// The current values as `id = value` lines.
    pub fn to_text(&mut self) -> String {
        values_text(&self.fields, &mut self.current)
    }

    /// What pasted `id = value` lines would change in Shipped, as a report.
    /// Lines that can't be taken as they are get listed too: unknown ids,
    /// values that aren't numbers and values out of range. So do missing ids.
    pub fn diff_text(text: &str) -> String {
        let fields = Self::unsaved().fields;
        let (mut shipped, mut pasted) = (C::default(), C::default());
        let mut seen = vec![false; fields.len()];
        let mut notes = String::new();
        for line in text.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with("```") {
                continue;
            }
            let Some((id, value)) = line.split_once('=') else {
                notes += &format!("not a value: {line}\n");
                continue;
            };
            let (id, value) = (id.trim(), value.trim());
            let Some(i) = fields.iter().position(|f| f.id == id) else {
                notes += &format!("unknown id: {line}\n");
                continue;
            };
            seen[i] = true;
            let Some(v) = fields[i].read(value) else {
                notes += &format!("not a number: {line}\n");
                continue;
            };
            fields[i].set(&mut pasted, v);
            let taken = fields[i].get(&mut pasted);
            if (taken - v).abs() > 1e-6 * v.abs().max(1.0) {
                notes += &format!("out of range: {line}, taken as {}\n", fields[i].text(&mut pasted));
            }
        }
        let missing: Vec<&str> = fields.iter().zip(&seen).filter(|(_, seen)| !**seen).map(|(f, _)| f.id).collect();
        if !missing.is_empty() {
            notes += &format!("not in the paste: {}\n", missing.join(", "));
        }
        let mut report = String::new();
        let mut changes = 0;
        for f in &fields {
            let (was, now) = (f.text(&mut shipped), f.text(&mut pasted));
            if was != now {
                changes += 1;
                report += &format!("{} = {now}  # was {was}\n", f.id);
            }
        }
        report += &format!("{changes} changed, {} the same\n", seen.iter().filter(|s| **s).count() - changes);
        report + &notes
    }

    /// Applies `id = value` lines to current; unknown ids and bad lines are skipped.
    pub fn apply_text(&mut self, text: &str) {
        apply_values(&self.fields, &mut self.current, text);
        self.switched.clear();
    }

    /// Pins, the device default, the refinement count and the saved profiles, as text.
    fn store_text(&mut self) -> String {
        let charts = self.charts.iter().filter(|c| c.pinned).map(|c| c.id);
        let pins = self.fields.iter().zip(&self.pinned).filter(|(_, p)| **p).map(|(f, _)| f.id);
        let pins: Vec<&str> = charts.chain(pins).collect();
        let mut text = format!("pins = {}\nrefinements = {}\n", pins.join(", "), self.refinements);
        if !self.folded.is_empty() {
            text += &format!("folded = {}\n", self.folded.join(" | "));
        }
        if self.all_blurbs {
            text += "blurbs = all\n";
        }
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
                        self.pin(id);
                    }
                }
                None if key == "folded" => self.folded = value.split(" | ").map(String::from).collect(),
                None if key == "blurbs" => self.all_blurbs = value == "all",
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
        let (current, unsaved) = rest.split_once("[unsaved]\n").map_or((rest, None), |(c, u)| (c, Some(u)));
        if new_visit && let Some(i) = self.startup.as_deref().and_then(|name| self.find(name)) {
            self.selected = i;
            self.apply_text(current);
            self.load(false);
            return;
        }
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

    /// Puts the values profile `i` covers over `onto`'s.
    fn lay_over(&mut self, i: usize, onto: &mut C) {
        let profile = &mut self.profiles[i];
        for field in &self.fields {
            if profile.covers(field) {
                let v = field.get(&mut profile.values);
                field.set(onto, v);
            }
        }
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
        self.profiles.push(Profile { name: name.into(), values, builtin: false, saved: true, groups: &[] });
        self.profiles.len() - 1
    }

    /// The player changed a value by hand. On a built-in profile that starts
    /// new refinements; earlier ones that were never saved go. `before` is what
    /// was current until then: refinements start from it where the profile
    /// doesn't reach, so loading them back doesn't reset the rest.
    fn edited(&mut self, mut before: C) {
        self.unsettled = true;
        if !self.profiles[self.selected].builtin {
            return;
        }
        self.lay_over(self.selected, &mut before);
        // Built-ins come first, so dropping a player's profile can't move them.
        self.profiles.retain(|p| p.saved);
        let name = loop {
            self.refinements += 1;
            let name = format!("refinements {}", self.refinements);
            if self.find(&name).is_none() {
                break name;
            }
        };
        self.selected = self.add_profile(&name, before);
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

    /// Renames the selected profile; a name already taken does nothing.
    fn rename(&mut self, name: &str) {
        if self.profiles[self.selected].builtin || self.find(name).is_some() {
            return;
        }
        let old = std::mem::replace(&mut self.profiles[self.selected].name, name.into());
        if self.startup.as_deref() == Some(old.as_str()) {
            self.startup = Some(name.into());
        }
        self.unsettled = true;
        self.save();
    }

    /// Deletes the selected profile and selects Shipped. The current values stay.
    fn delete(&mut self) {
        if self.profiles[self.selected].builtin {
            return;
        }
        let gone = self.profiles.remove(self.selected);
        if self.startup.as_deref() == Some(gone.name.as_str()) {
            self.startup = None;
        }
        self.selected = 0;
        self.unsettled = true;
        self.save();
    }

    /// Loads the values the selected profile covers, all or only the pinned ones.
    fn load(&mut self, only_pinned: bool) {
        let mut from = self.current.clone();
        self.lay_over(self.selected, &mut from);
        Self::copy_values(&self.fields, &self.pinned, &mut from, &mut self.current, only_pinned);
        self.switched.clear();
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
        if !only_pinned && !self.views.is_empty() {
            ui.add_space(6.0);
            view_card(ui, self.views, &mut self.view);
        }
        let Self { fields, charts, pinned, current, profiles, selected, active, folded, .. } = self;
        let (group_blurbs, all_blurbs) = (&self.group_blurbs, self.all_blurbs);
        let (was_active, view_top) = (*active, ui.clip_rect().top());
        let before = current.clone();
        let mut top_card = None;
        let mut tapped = None;
        let profile = &mut profiles[*selected];
        let mut out = CardOut::default();
        let mut group = "";
        let mut fold_changed = false;
        // Pinned charts lead the widget, where there are no groups to put them in.
        for chart in charts.iter_mut().filter(|c| only_pinned && c.pinned) {
            out.pin_toggled |= chart_card(ui, chart, false);
        }
        for (i, (field, pin)) in fields.iter().zip(pinned.iter_mut()).enumerate() {
            if only_pinned && !*pin {
                continue;
            }
            if !only_pinned && field.group != group {
                group = field.group;
                ui.add_space(6.0);
                let at = folded.iter().position(|g| g == group);
                let count = fields[i..].iter().take_while(|f| f.group == group).count()
                    + charts.iter().filter(|c| c.group == group).count();
                if heading(ui, group, at.map(|_| count)).clicked() {
                    match at {
                        Some(at) => drop(folded.remove(at)),
                        None => folded.push(group.into()),
                    }
                    fold_changed = true;
                }
                if at.is_none() {
                    for (_, about) in group_blurbs.iter().filter(|(g, _)| *g == group) {
                        ui.add_space(-ui.spacing().item_spacing.y);
                        // In line with the heading's text.
                        let margin = egui::Margin { left: (1.25 * EM) as i8, ..Default::default() };
                        egui::Frame::new().inner_margin(margin).show(ui, |ui| blurb(ui, about));
                    }
                    for chart in charts.iter_mut().filter(|c| c.group == group) {
                        out.pin_toggled |= chart_card(ui, chart, true);
                    }
                }
            }
            if !only_pinned && folded.iter().any(|g| g == group) {
                continue;
            }
            let top = ui.cursor().top();
            if !only_pinned {
                if let Some((_, was)) = self.anchor.take_if(|(id, _)| *id == field.id)
                    && (top - was).abs() > 0.5
                {
                    // Scrolls before anything reaches the screen, so the card doesn't jump.
                    ui.scroll_with_delta_animation(egui::vec2(0.0, was - top), egui::style::ScrollAnimation::none());
                    ui.ctx().request_discard("a blurb came or went");
                }
                if top_card.is_none() && top >= view_top {
                    top_card = Some((field.id, top));
                }
            }
            let about = !only_pinned && (all_blurbs || *active == Some(field.id));
            // Where the profile doesn't reach, a card compares with Shipped.
            let name = if profile.covers(field) { profile.name.as_str() } else { "Shipped" };
            let card = card(ui, field, current, name, &mut profile.values, pin, active, about, None);
            if !only_pinned && *active != was_active && *active == Some(field.id) {
                tapped = Some((field.id, top));
            }
            out.pin_toggled |= card.pin_toggled;
            out.edited |= card.edited;
            out.loaded |= card.loaded;
        }
        if !only_pinned {
            self.top_card = top_card;
            // The card tapped before shuts its blurb, which may be above this one.
            self.anchor = tapped;
        }
        self.unsettled |= out.loaded;
        if out.edited {
            self.edited(before);
        }
        if out.pin_toggled || fold_changed {
            self.save();
        }
    }

    /// The cards of the fields `ids`, for a page of the app's own: the panel's,
    /// with a switch on each that turns its effect on or off. `active` is the
    /// one selected here. True if a value changed.
    pub(crate) fn section_cards(
        &mut self,
        ui: &mut Ui,
        ids: &[&str],
        spare: &C,
        active: &mut Option<&'static str>,
        mut placed: impl FnMut(&'static str, f32),
    ) -> bool {
        let before = self.current.clone();
        let (mut out, mut switch) = (CardOut::default(), None);
        for id in ids {
            let i = self.index(id);
            let field = &self.fields[i];
            placed(field.id, ui.cursor().top());
            let on = field.is_on(&mut self.current);
            // An on or off field is its own switch.
            let on = (!matches!(field.control, Control::Toggle { .. })).then_some(on);
            let about = self.all_blurbs || *active == Some(field.id);
            let profile = &mut self.profiles[self.selected];
            let name = if profile.covers(field) { profile.name.as_str() } else { "Shipped" };
            let pin = &mut self.pinned[i];
            let card = card(ui, field, &mut self.current, name, &mut profile.values, pin, active, about, on);
            out.pin_toggled |= card.pin_toggled;
            out.edited |= card.edited;
            out.loaded |= card.loaded;
            if card.switched {
                switch = Some((*id, on == Some(false)));
            }
        }
        self.unsettled |= out.loaded;
        if out.edited {
            self.edited(before);
        }
        if let Some((id, on)) = switch {
            self.switch(&[id], on, spare);
        }
        if out.pin_toggled {
            self.save();
        }
        out.edited || out.loaded || switch.is_some()
    }

    pub(crate) fn all_blurbs(&self) -> bool {
        self.all_blurbs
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
            if self.button(ui, "Pinned", done[1], half, enabled && self.pinned.contains(&true)) {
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
        let has_blurbs = self.fields.iter().any(|f| !f.about.is_empty());
        let now = ui.input(|i| i.time);
        let width = ui.available_width();
        let half = [(width - ui.spacing().item_spacing.x) / 2.0, row];
        let Profile { name, builtin, saved, .. } = &self.profiles[self.selected];
        let (name, builtin, saved) = (name.clone(), *builtin, *saved);

        ui.horizontal(|ui| {
            let mut sizes = [half; 2];
            if has_blurbs {
                // As wide as it needs; the buttons share the rest, in smaller
                // text where a narrow phone leaves them too little.
                ui.spacing_mut().icon_spacing = 4.0;
                let text = RichText::new("All blurbs").small();
                let check = ui.spacing().icon_width + ui.spacing().icon_spacing + text_width(ui, &text).ceil();
                let left = width - check - 2.0 * ui.spacing().item_spacing.x;
                let pad = 2.0 * ui.spacing().button_padding.x;
                let needs = ["Device default", "Copy values"].map(|t| text_width(ui, &t.into()).ceil() + pad);
                if needs[0] + needs[1] > left {
                    ui.style_mut().override_text_style = Some(egui::TextStyle::Small);
                    sizes = [[left / 2.0, row]; 2];
                } else {
                    let first = needs[0].max(left / 2.0);
                    sizes = [[first, row], [left - first, row]];
                }
                if ui.add_sized([check, row], egui::Checkbox::new(&mut self.all_blurbs, text)).changed() {
                    self.anchor = self.top_card;
                    self.save();
                }
            }
            let is_startup = self.startup.as_deref() == Some(name.as_str());
            let default = egui::Button::new("Device default").selected(is_startup).min_size(sizes[0].into());
            // Unsaved refinements may be gone by the next visit.
            if ui.add_enabled(saved, default).clicked() {
                self.startup = (!is_startup).then(|| name.clone());
                self.save();
            }
            if self.button(ui, "Copy values", "Copied", sizes[1], true) {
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
        let (mut new, mut rename, mut delete) = (false, false, false);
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
                    let about = if p.builtin { C::about_profile(&p.name) } else { "" };
                    if !about.is_empty() {
                        let margin = egui::Margin { left: ui.spacing().button_padding.x as i8, ..Default::default() };
                        egui::Frame::new().inner_margin(margin).show(ui, |ui| blurb(ui, about));
                    }
                }
                ui.separator();
                new = ui.selectable_label(false, "New profile…").clicked();
                if !builtin {
                    rename = ui.selectable_label(false, format!("Rename {name}…")).clicked();
                    delete = ui.selectable_label(false, format!("Delete {name}…")).clicked();
                }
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

        if rename && let Some(name) = ask_name(&name) {
            self.rename(&name);
        }
        if delete && confirm(&format!("Delete the profile \"{name}\"?")) {
            self.delete();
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
        self.pinned.contains(&true) || self.charts.iter().any(|c| c.pinned)
    }

    fn page(&mut self, ctx: &egui::Context) {
        self.page_cards(ctx);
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
    /// The switch was tapped.
    switched: bool,
}

/// A group's heading; tap to fold it to this one line or open it again.
/// `hidden` is how many cards it's hiding while folded.
fn heading(ui: &mut Ui, group: &str, hidden: Option<usize>) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size([ui.available_width(), ROW].into(), egui::Sense::click());
    let p = ui.painter();
    // A chevron: down while open, right while folded.
    let c = egui::pos2(rect.left() + 0.5 * EM, rect.center().y);
    let (a, b) = (0.28 * EM, 0.15 * EM);
    let points = match hidden {
        None => vec![c + egui::vec2(-a, -b), c + egui::vec2(0.0, b), c + egui::vec2(a, -b)],
        Some(_) => vec![c + egui::vec2(-b, -a), c + egui::vec2(b, 0.0), c + egui::vec2(-b, a)],
    };
    p.line(points, egui::Stroke::new(1.6, dim()));
    let text = match hidden {
        None => group.to_uppercase(),
        Some(n) => format!("{} · {n}", group.to_uppercase()),
    };
    let font = egui::TextStyle::Small.resolve(ui.style());
    p.with_clip_rect(rect).text(
        egui::pos2(rect.left() + 1.25 * EM, rect.center().y),
        egui::Align2::LEFT_CENTER,
        text,
        font,
        dim(),
    );
    response
}

/// A blurb: small, dim and wrapped, close under what it describes.
fn blurb(ui: &mut Ui, text: &str) {
    ui.add_space(-0.5 * ui.spacing().item_spacing.y);
    ui.add(egui::Label::new(RichText::new(text).small().color(dim())).wrap());
}

/// One parameter card: label, then the current value, the selected profile's
/// value in brackets and the pin; the control, with its range.
/// Tapping it makes it the active card, whose slider answers, whose value
/// can be tapped to type one and whose bracket can be tapped to use it. With `about`, the field's blurb shows too, and with
/// `on`, a switch before the label.
#[allow(clippy::too_many_arguments)]
fn card<C>(
    ui: &mut Ui,
    field: &Field<C>,
    current: &mut C,
    profile: &str,
    values: &mut C,
    pinned: &mut bool,
    active: &mut Option<&'static str>,
    about: bool,
    on: Option<bool>,
) -> CardOut {
    let mut out = CardOut::default();
    let live = *active == Some(field.id);
    let edge = if live { accent() } else { Color32::TRANSPARENT };
    let mut typed = false;
    // The whole card senses the tap that makes it active, under its controls.
    let tap = ui.scope_builder(egui::UiBuilder::new().id_salt(field.id).sense(egui::Sense::click()), |ui| {
        let frame = egui::Frame::new().fill(card_fill()).corner_radius(10.0).stroke(egui::Stroke::new(1.5, edge));
        frame.inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            let value = RichText::new(field.show(field.get(current))).color(accent());
            // The selected profile's value in brackets; tap it to use it.
            let theirs = field.get(values);
            let differs = field.differs(field.get(current), theirs);
            // A curve's is long, so it shows only where it says something new.
            let same = !differs && matches!(field.control, Control::Curve { .. });
            let bracket = if same { String::new() } else { format!("({})", field.show(theirs)) };
            let bracket = RichText::new(bracket).color(dim());
            // Drawn in the layout's direction: value, then bracket.
            let mut values = |ui: &mut Ui, right_to_left: bool| {
                let mut bracket_ui = |ui: &mut Ui| {
                    if differs && live {
                        let tip = format!("The value in {profile}. Tap to use it.");
                        if ui.add(egui::Button::new(bracket.clone()).frame(false)).on_hover_text(tip).clicked() {
                            field.set(current, theirs);
                            out.loaded = true;
                        }
                    } else {
                        let tip =
                            if differs { format!("The value in {profile}.") } else { format!("Same as {profile}.") };
                        ui.label(bracket.clone()).on_hover_text(tip);
                    }
                };
                let mut value_ui = |ui: &mut Ui| {
                    if live && CAN_TYPE && field.scale().is_some_and(|s| !s.named) {
                        let text = value.clone().underline();
                        let button = egui::Button::new(text).frame(false);
                        typed |= ui.add(button).on_hover_text("Tap to type a value.").clicked();
                    } else {
                        ui.label(value.clone());
                    }
                };
                if right_to_left {
                    bracket_ui(ui);
                    value_ui(ui);
                } else {
                    value_ui(ui);
                    bracket_ui(ui);
                }
            };
            let mut pin_toggled = false;
            // Label, values and pin share a row when the values leave the
            // label room; otherwise the values take their own row under it, so
            // nothing ever runs past the card's edge.
            let gap = ui.spacing().item_spacing.x;
            let switch_room = if on.is_some() { SWITCH + gap } else { 0.0 };
            let label = text_width(ui, &RichText::new(field.label).strong()).ceil().min(LABEL_ROOM);
            let needed = text_width(ui, &value) + text_width(ui, &bracket) + 3.0 * gap + ROW + switch_room + label;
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
                        if let Some(on) = on {
                            out.switched = switch(ui, on).clicked();
                        }
                        ui.add(egui::Label::new(RichText::new(field.label).strong()).truncate())
                            .on_hover_text(field.label);
                    });
                });
            });
            if !one_row {
                ui.horizontal_wrapped(|ui| values(ui, false));
            }
            if about && !field.about.is_empty() {
                blurb(ui, field.about);
            }
            if let Some(plot) = field.plot {
                let (rect, _) = ui.allocate_exact_size([ui.available_width(), PLOT].into(), egui::Sense::hover());
                graph(ui, rect, accent(), |t| plot(current, t));
            }
            out.pin_toggled = pin_toggled;
            out.edited = controls(ui, field, current, theirs, live);
        });
    });
    if typed && let Some(v) = ask_value(field, current) {
        let old = field.get(current);
        field.set(current, v);
        out.edited |= field.get(current) != old;
    }
    if tap.response.clicked() || out.edited || out.loaded {
        *active = Some(field.id);
    }
    ui.add_space(4.0);
    out
}

/// The card that switches the app's view.
fn view_card(ui: &mut Ui, views: &[&str], view: &mut usize) {
    let frame = egui::Frame::new().fill(card_fill()).corner_radius(10.0);
    frame.inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new("View").strong());
        ui.horizontal_wrapped(|ui| {
            for (i, name) in views.iter().enumerate() {
                ui.selectable_value(view, i, *name);
            }
        });
    });
    ui.add_space(4.0);
}

/// A chart's card: the label and the pin, then the bars, then the parts.
/// A chart can't be active, so with `about` its blurb always shows.
/// True if the pin was tapped.
fn chart_card(ui: &mut Ui, card: &mut ChartCard, about: bool) -> bool {
    let mut pin_toggled = false;
    let frame = egui::Frame::new().fill(card_fill()).corner_radius(10.0);
    frame.inner_margin(egui::Margin::symmetric(10, 8)).show(ui, |ui| {
        ui.set_width(ui.available_width());
        let ChartCard { label, chart, pinned, about: text, .. } = card;
        ui.horizontal(|ui| {
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if pin_button(ui, *pinned).clicked() {
                    *pinned = !*pinned;
                    pin_toggled = true;
                }
                if chart.bars.iter().any(|b| b.mark.is_some()) {
                    let (key, _) = ui.allocate_exact_size([0.9 * EM, ROW].into(), egui::Sense::hover());
                    ui.painter().hline(key.x_range(), key.center().y, mark_stroke());
                    ui.label(RichText::new(chart.mark).small().color(dim()));
                }
                ui.with_layout(egui::Layout::left_to_right(egui::Align::Center), |ui| {
                    ui.add(egui::Label::new(RichText::new(*label).strong()).truncate());
                });
            });
        });
        if about && !text.is_empty() {
            blurb(ui, text);
        }
        bars(ui, &chart.bars);
        parts(ui, &chart.parts);
    });
    ui.add_space(4.0);
    pin_toggled
}

fn mark_stroke() -> egui::Stroke {
    egui::Stroke::new(2.0, crate::palette::egui_color(crate::palette::role::TEXT, 1.0))
}

/// A share as text: whole percents, and "<1" for a sliver.
fn percent(share: f32) -> String {
    let p = share * 100.0;
    if p > 0.0 && p < 0.5 { "<1".into() } else { format!("{p:.0}") }
}

/// The bars, side by side across the card and tall enough that the largest
/// share fills the height, each with its percentage above and label below.
fn bars(ui: &mut Ui, bars: &[Bar]) {
    let (rect, _) = ui.allocate_exact_size([ui.available_width(), 6.5 * EM].into(), egui::Sense::hover());
    let most = bars.iter().flat_map(|b| [b.share, b.mark.unwrap_or(0.0)]).fold(0.0, f32::max);
    if most <= 0.0 {
        return;
    }
    let p = ui.painter();
    let text = 1.1 * EM;
    let slot = rect.width() / bars.len() as f32;
    let font = egui::FontId::proportional((slot * 0.5).clamp(0.5 * EM, 0.8 * EM));
    let (floor, height) = (rect.bottom() - text, rect.height() - 2.0 * text);
    let width = (slot * 0.72).min(3.0 * EM);
    for (i, bar) in bars.iter().enumerate() {
        let x = rect.left() + (i as f32 + 0.5) * slot;
        let y = |share: f32| floor - height * share / most;
        // A hairline stays, so a value that can't come up still has its place.
        let top = y(bar.share).min(floor - 1.0);
        let body = egui::Rect::from_min_max([x - width * 0.5, top].into(), [x + width * 0.5, floor].into());
        let [r, g, b, _] = bar.color.map(|v| (v.clamp(0.0, 1.0) * 255.0).round() as u8);
        p.rect_filled(body, (width * 0.15).min(body.height() * 0.5), Color32::from_rgb(r, g, b));
        let mut above = top;
        if let Some(mark) = bar.mark {
            p.hline(x - slot * 0.45..=x + slot * 0.45, y(mark), mark_stroke());
            above = above.min(y(mark) - 1.0);
        }
        let ink = if bar.share > 0.0 { accent() } else { dim() };
        p.text([x, above - 1.0].into(), egui::Align2::CENTER_BOTTOM, percent(bar.share), font.clone(), ink);
        p.text([x, floor + 2.0].into(), egui::Align2::CENTER_TOP, &bar.label, font.clone(), dim());
    }
}

/// The parts of a whole, as one strip split by share, labelled inside.
fn parts(ui: &mut Ui, parts: &[(String, f32)]) {
    if parts.is_empty() {
        return;
    }
    ui.add_space(4.0);
    let (rect, _) = ui.allocate_exact_size([ui.available_width(), 1.4 * EM].into(), egui::Sense::hover());
    let font = egui::TextStyle::Small.resolve(ui.style());
    let mut left = rect.left();
    for (label, share) in parts.iter().filter(|(_, share)| *share > 0.0) {
        let right = left + rect.width() * share;
        let part = egui::Rect::from_min_max([left, rect.top()].into(), [right - 2.0, rect.bottom()].into());
        let p = ui.painter().with_clip_rect(part);
        p.rect_filled(part, 4.0, dim().gamma_multiply(0.3));
        // The label if it fits, else just the percentage.
        let texts = [format!("{label} {}%", percent(*share)), format!("{}%", percent(*share))];
        let ink = ui.visuals().strong_text_color();
        let mut lines = texts.map(|t| p.layout_no_wrap(t, font.clone(), ink)).into_iter();
        if let Some(line) = lines.find(|l| l.size().x <= part.width() - 4.0) {
            p.galley(part.center() - line.size() * 0.5, line, ink);
        }
        left = right;
    }
}

/// The least width a card's label keeps beside its values, if it's that long,
/// before they move to their own row.
const LABEL_ROOM: f32 = 6.0 * EM;

/// How wide `text` lays out in one line of body text.
fn text_width(ui: &Ui, text: &RichText) -> f32 {
    egui::WidgetText::from(text.clone())
        .into_galley(ui, Some(egui::TextWrapMode::Extend), f32::INFINITY, egui::TextStyle::Body)
        .size()
        .x
}

/// Draws the field's control; true if the player changed the value. `theirs`
/// is the selected profile's value, marked on the slider. A slider answers only
/// while its card is `live`; buttons, which a scroll can't press, always do.
fn controls<C>(ui: &mut Ui, field: &Field<C>, current: &mut C, theirs: f64, live: bool) -> bool {
    let old = field.get(current);
    match &field.control {
        Control::Toggle { get } => {
            let v = get(current);
            ui.horizontal(|ui| {
                ui.selectable_value(v, false, "Off");
                ui.selectable_value(v, true, "On");
            });
        }
        Control::Curve { get } => {
            let curve = get(current);
            let gap = 0.375 * EM;
            ui.horizontal(|ui| {
                ui.spacing_mut().item_spacing.x = gap;
                let count = Shape::ALL.len() as f32;
                let size = egui::vec2((ui.available_width() - gap * (count - 1.0)) / count, PLOT);
                for shape in Shape::ALL {
                    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
                    let picked = curve.shape == shape;
                    let ink = crate::palette::egui_color(crate::palette::role::INK, if picked { 0.7 } else { 0.25 });
                    ui.painter().rect_filled(rect, 6.0, ink);
                    graph(ui, rect.shrink(0.3 * EM), if picked { accent() } else { dim() }, |t| {
                        Curve { shape, ..*curve }.at(t)
                    });
                    if response.on_hover_text(shape.name()).clicked() {
                        curve.shape = shape;
                    }
                }
            });
            // A straight line has no strength.
            let live = live && curve.shape != Shape::Linear;
            let scale = Scale::new(*Curve::STRENGTH.start() as f64, *Curve::STRENGTH.end() as f64, 0.1);
            let mut profiles = Curve { ..*curve };
            profiles.decode(theirs);
            let ends = ["Soft", "Strong"].map(String::from);
            let strength = curve.strength as f64;
            if let Some(v) = slider::show(ui, &scale, strength, profiles.strength as f64, &ends, live) {
                curve.strength = v as f32;
            }
        }
        Control::Choice { get, options, notched: false } => {
            let v = get(current);
            ui.horizontal_wrapped(|ui| {
                for (i, option) in options.iter().enumerate() {
                    ui.selectable_value(v, i, *option);
                }
            });
        }
        _ => {
            let Some(scale) = field.scale() else { return false };
            let ends = [scale.min, scale.max].map(|v| match scale.named {
                true => String::new(),
                false => field.show(v).split(' ').next().unwrap_or("").to_string(),
            });
            if let Some(v) = slider::show(ui, &scale, old, theirs, &ends, live) {
                field.set(current, v);
            }
        }
    }
    field.get(current) != old
}

/// How wide a switch is.
const SWITCH: f32 = 1.9 * EM;

/// An effect's switch, as in the games' menus.
fn switch(ui: &mut Ui, on: bool) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size([SWITCH, ROW].into(), egui::Sense::click());
    let text = |alpha| crate::palette::egui_color(crate::palette::role::TEXT, alpha);
    let ink = crate::palette::egui_color(crate::palette::role::BACKGROUND, 1.0);
    let half = 0.52 * EM;
    let track = egui::Rect::from_center_size(rect.center(), [SWITCH, 2.0 * half].into());
    let knob = if on { track.right() - half } else { track.left() + half };
    let p = ui.painter();
    p.rect_filled(track, half, text(if on { 0.6 } else { 0.15 }));
    p.circle_filled([knob, track.center().y].into(), 0.38 * EM, if on { ink } else { text(1.0) });
    response
}

/// How tall a graph on a card is.
const PLOT: f32 = 2.25 * EM;

/// Draws `f` across `rect`, from 0 at its foot to 1 at the top, or to the most
/// `f` comes to.
fn graph(ui: &Ui, rect: egui::Rect, color: Color32, f: impl Fn(f32) -> f32) {
    const STEPS: usize = 40;
    let values: Vec<f32> = (0..=STEPS).map(|k| f(k as f32 / STEPS as f32)).collect();
    let (least, most) = values.iter().fold((0.0f32, 1.0f32), |(a, b), v| (a.min(*v), b.max(*v)));
    let y = |v: f32| rect.bottom() - rect.height() * (v - least) / (most - least);
    let p = ui.painter();
    if most > 1.0 {
        // Where it ends up, to see how far past it goes.
        p.hline(rect.x_range(), y(1.0), egui::Stroke::new(1.0, dim().gamma_multiply(0.5)));
    }
    let x = |k: usize| rect.left() + rect.width() * k as f32 / STEPS as f32;
    p.line(values.iter().enumerate().map(|(k, v)| egui::pos2(x(k), y(*v))).collect(), egui::Stroke::new(2.0, color));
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

/// Whether values can be typed: only the browser has a prompt to type in.
const CAN_TYPE: bool = cfg!(target_arch = "wasm32");

/// Asks for a line of text. On the web the canvas can't raise a phone's
/// keyboard, so this asks with the browser's own prompt; natively there's
/// nothing to ask with.
fn prompt(_message: &str, _suggested: &str) -> Option<String> {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window()?.prompt_with_message_and_default(_message, _suggested).ok()?;
    #[cfg(not(target_arch = "wasm32"))]
    None
}

/// A name for a profile; natively, the one suggested.
fn ask_name(suggested: &str) -> Option<String> {
    if !CAN_TYPE {
        return Some(suggested.to_string());
    }
    let name = prompt("Profile name", suggested)?.trim().replace(['[', ']', '\n'], "");
    (!name.is_empty()).then_some(name)
}

/// A typed value for `field`; anything that isn't a number is ignored.
fn ask_value<C>(field: &Field<C>, current: &mut C) -> Option<f64> {
    let scale = field.scale()?;
    let message = format!("{} ({} to {})", field.label, field.show(scale.min), field.show(scale.max));
    prompt(&message, &field.text(current))?.trim().replace(',', ".").parse().ok()
}

/// Asks a yes or no question with the browser's own dialog; natively, yes.
pub fn confirm(_message: &str) -> bool {
    #[cfg(target_arch = "wasm32")]
    return web_sys::window().is_some_and(|w| w.confirm_with_message(_message).unwrap_or(false));
    #[cfg(not(target_arch = "wasm32"))]
    true
}

fn values_text<C>(fields: &[Field<C>], c: &mut C) -> String {
    fields.iter().map(|f| format!("{} = {}\n", f.id, f.text(c))).collect()
}

/// `--diff [file]`: prints how pasted "Copy values" text differs from the
/// shipped values, and returns true. Reads stdin without a file.
#[cfg(not(target_arch = "wasm32"))]
pub fn diff_command<C: Tunable>(args: &[String]) -> bool {
    let Some(i) = args.iter().position(|a| a == "--diff") else { return false };
    let text = match args.get(i + 1) {
        Some(path) => std::fs::read_to_string(path),
        None => std::io::read_to_string(std::io::stdin()),
    };
    match text {
        Ok(text) => print!("{}", Tuner::<C>::diff_text(&text)),
        Err(e) => {
            eprintln!("can't read the values: {e}");
            std::process::exit(1);
        }
    }
    true
}

fn apply_values<C>(fields: &[Field<C>], c: &mut C, text: &str) {
    for line in text.lines() {
        let Some((id, value)) = line.split_once('=') else { continue };
        let (id, value) = (id.trim(), value.trim());
        if let Some(field) = fields.iter().find(|f| f.id == id)
            && let Some(v) = field.read(value)
        {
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
            s.group("Motion").chart("odds", "Odds").float("speed", "Speed", "px/s", 0.0..=10.0, 0.1, |c| &mut c.speed);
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
    fn about_describes_what_came_just_before_it() {
        let mut s = Schema::<Config> {
            fields: Vec::new(),
            charts: Vec::new(),
            views: &[],
            group: "General",
            group_blurbs: Vec::new(),
            last: Last::Group,
        };
        s.group("Motion").about("group").chart("odds", "Odds").about("chart");
        s.float("speed", "Speed", "", 0.0..=1.0, 0.1, |c| &mut c.speed).about("field");
        s.toggle("gravity", "Gravity", |c| &mut c.gravity);
        assert_eq!(s.group_blurbs, [("Motion", "group")]);
        assert_eq!(s.charts[0].about, "chart");
        assert_eq!([s.fields[0].about, s.fields[1].about], ["field", ""]);
    }

    /// A look and a simulation, each with a profile that covers only itself.
    #[derive(Clone, Debug, PartialEq, Default)]
    struct Halves {
        glow: f32,
        drag: f32,
    }

    impl Tunable for Halves {
        const KEY: &'static str = "test-halves";
        fn schema(s: &mut Schema<Self>) {
            s.group("Look").float("glow", "Glow", "", 0.0..=9.0, 1.0, |c| &mut c.glow);
            s.group("Sim").float("drag", "Drag", "", 0.0..=9.0, 1.0, |c| &mut c.drag);
        }
        fn presets() -> Vec<(&'static str, Self)> {
            vec![("Bright", Self { glow: 5.0, drag: 8.0 }), ("Thick", Self { glow: 0.0, drag: 6.0 })]
        }
        fn profile_groups(name: &str) -> &'static [&'static str] {
            match name {
                "Bright" => &["Look"],
                "Thick" => &["Sim"],
                _ => &[],
            }
        }
    }

    #[test]
    fn a_partial_profile_loads_only_its_groups() {
        let mut t = Tuner::<Halves>::unsaved();
        for name in ["Bright", "Thick"] {
            t.selected = t.find(name).unwrap();
            t.load(false);
        }
        assert_eq!(t.current, Halves { glow: 5.0, drag: 6.0 }, "one of each, and neither undid the other");
        assert_eq!(t.profiles[1].values.drag, 0.0, "outside its groups it holds Shipped's values");
        t.selected = 0;
        t.load(false);
        assert_eq!(t.current, Halves::default(), "Shipped covers everything");
    }

    #[test]
    fn refining_a_partial_profile_keeps_the_rest_as_it_was() {
        let mut t = Tuner::<Halves>::unsaved();
        t.current = Halves { glow: 5.0, drag: 3.0 };
        t.selected = 1;
        let before = t.current.clone();
        t.current.glow = 7.0;
        t.edited(before);
        assert_eq!(t.profiles[t.selected].name, "refinements 1");
        t.load(false);
        assert_eq!(t.current, Halves { glow: 5.0, drag: 3.0 });
    }

    #[test]
    fn a_partial_device_default_keeps_the_rest_as_it_was() {
        let mut t = Tuner::<Halves>::unsaved();
        t.current = Halves { glow: 1.0, drag: 3.0 };
        let session = t.session_text("b1");
        let mut next = Tuner::<Halves>::unsaved();
        next.startup = Some("Bright".into());
        next.start(Some(&session), "b1", true);
        assert_eq!(next.current, Halves { glow: 5.0, drag: 3.0 });
    }

    #[test]
    fn copied_floats_carry_no_f32_noise() {
        let mut t = Tuner::<Config>::unsaved();
        t.current.speed = 0.82;
        assert!(t.to_text().contains("speed = 0.82\n"), "{}", t.to_text());
    }

    #[test]
    fn diff_lists_changes_and_what_it_could_not_take() {
        let diff = Tuner::<Config>::diff_text;
        assert_eq!(diff(&Tuner::<Config>::unsaved().to_text()), "0 changed, 4 the same\n");
        let report = diff("```\nspeed = 2.5\nsize = 99\ngone = 3\ngravity = yes\n```\n");
        let expect = "speed = 2.5  # was 1.5\nsize = 6  # was 5\n2 changed, 1 the same\n\
                      out of range: size = 99, taken as 6\nunknown id: gone = 3\nnot a number: gravity = yes\n\
                      not in the paste: direction\n";
        assert_eq!(report, expect);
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
        t.all_blurbs = true;
        let text = t.store_text();
        assert!(!text.contains("[profile Shipped]"), "built-ins aren't saved");

        let mut back = Tuner::<Config>::unsaved();
        back.load_store(&text);
        assert_eq!(back.pinned, vec![true, false, false, true]);
        assert_eq!(back.startup.as_deref(), Some("Mine"));
        assert_eq!(back.refinements, 7);
        assert!(back.all_blurbs);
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
    fn a_pinned_chart_is_kept_like_a_pinned_field() {
        let mut t = Tuner::<Config>::unsaved();
        assert!(!super::Config::has_pins(&t));
        t.charts[0].pinned = true;
        t.pinned[1] = true;
        let text = t.store_text();
        assert!(text.starts_with("pins = odds, size\n"), "{text}");
        let mut back = Tuner::<Config>::unsaved();
        back.load_store(&text);
        assert!(super::Config::has_pins(&back) && back.charts[0].pinned && back.pinned == t.pinned);
        // A chart isn't a value: it stays out of copied text.
        assert!(!t.to_text().contains("odds"));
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
        let before = t.current.clone();
        t.current.speed = speed;
        t.edited(before);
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
    fn switching_off_and_on_brings_a_value_back() {
        let spare = Config { gravity: true, ..Config::default() };
        let mut t = Tuner::<Config>::unsaved();
        edit(&mut t, 4.0);
        t.switch(&["speed"], false, &spare);
        assert!(!t.is_on("speed"));
        t.switch(&["speed", "gravity"], true, &spare);
        assert_eq!((t.current.speed, t.current.gravity), (4.0, true), "what it was, and the spare's");
        t.switch(&["speed"], false, &spare);
        t.load(false);
        t.current.speed = 0.0;
        t.switch(&["speed"], true, &spare);
        assert_eq!(t.current.speed, Config::default().speed, "a loaded profile's own value, not one from before");
    }

    #[test]
    fn switching_goes_to_the_off_value() {
        let mut t = Tuner::<Config>::unsaved();
        let i = t.index("size");
        t.fields[i].off = 4.0;
        assert!(t.is_on("size"));
        t.switch(&["size"], false, &Config::default());
        assert!(!t.is_on("size") && t.current.size == 4);
        t.switch(&["size"], true, &Config::default());
        assert_eq!(t.current.size, 5);
    }

    #[test]
    fn switching_is_an_edit_only_if_it_changes_something() {
        let mut t = Tuner::<Config>::unsaved();
        t.switch(&["speed"], true, &Config::default());
        assert_eq!(name(&t), "Shipped");
        t.switch(&["speed"], false, &Config::default());
        assert_eq!(name(&t), "refinements 1");
        t.keep(false);
        let i = t.find("refinements 1").unwrap();
        assert_eq!(t.profiles[i].values.speed, 0.0, "a saved profile holds it");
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

    #[test]
    fn folded_groups_and_renames_are_kept() {
        let mut t = Tuner::<Config>::unsaved();
        t.folded = vec!["Restitution (off: by mass, the keep)".into(), "Board".into()];
        edit(&mut t, 2.0);
        t.keep(false);
        t.startup = Some("refinements 1".into());
        t.rename("Fast");
        assert_eq!(name(&t), "refinements 1", "Fast is taken");
        t.rename("Slow");
        let back = reload(&mut t, "a", false);
        assert_eq!((name(&back), back.startup.as_deref()), ("Slow", Some("Slow")));
        assert_eq!(back.folded, t.folded);
    }

    #[test]
    fn deleting_a_profile_keeps_the_current_values() {
        let mut t = Tuner::<Config>::unsaved();
        t.delete();
        assert_eq!(name(&t), "Shipped", "built-ins can't go");
        edit(&mut t, 2.0);
        t.keep(false);
        t.startup = Some("refinements 1".into());
        t.delete();
        assert_eq!((name(&t), t.current.speed, t.startup.as_deref()), ("Shipped", 2.0, None));
        assert!(t.find("refinements 1").is_none());
    }
}
