//! The config overlay: a floating button in a bottom corner, the config panel
//! it opens, and a small widget of pinned cards while the panel is shut.
//!
//! The panel is one column down the button's side of the screen: a third of
//! the width, or all of it on a phone. The cards scroll at the top; the bottom
//! fifth is the global section (palette, the app's own buttons, profiles), with
//! the button in its corner. The button looks the same and stays put whether
//! the panel is open or not; a long press moves it, and the panel with it, to
//! the other side. The overlay takes every touch that lands on it and none
//! that doesn't, so the game stays playable beside an open panel. Sizes are in
//! ems (see `screen.rs`).

use egui::{Align2, Context, Pos2, Rect, Ui, vec2};

use crate::palette::{egui_color as role_color, role};
use crate::runner::App;
use crate::screen::EM;
use crate::tune::{PROFILE_ROWS, storage};

const BUTTON: f32 = 3.0 * EM;
const MARGIN: f32 = 0.75 * EM;
const LONG_PRESS: f64 = 0.5;
/// Narrower than this, the panel takes the whole width.
const PHONE: f32 = 40.0 * EM;
/// The panel's share of a wider screen, and the least that keeps cards usable.
const WIDTH: f32 = 1.0 / 3.0;
const MIN_WIDTH: f32 = 20.0 * EM;
/// The global section's share of the height. It gets more only where its rows
/// would be too short to tap.
const GLOBAL: f32 = 0.2;
const GLOBAL_ROWS: f32 = 1.0 + PROFILE_ROWS as f32;
const MIN_ROW: f32 = 1.625 * EM;
const MAX_ROW: f32 = 2.25 * EM;
const GAP: f32 = 0.25 * EM;
const PAD: f32 = 0.5 * EM;
/// How much of the height the palette's controls take while open.
const PALETTE: f32 = 0.35;
const WIDGET_WIDTH: f32 = 22.0 * EM;

pub(crate) struct Panel {
    pub open: bool,
    /// The side the button and panel are on: right, or left.
    right: bool,
    held: Option<f64>,
    swapped: bool,
    palette_open: bool,
    /// Where the overlay is on screen, from the last frame, in points: a press
    /// landing here is the overlay's, not the game's.
    zones: Vec<Rect>,
    persist: bool,
}

impl Panel {
    pub fn new() -> Self {
        let right = storage::load("config-side").is_none_or(|s| s.trim() != "left");
        Self { right, persist: true, ..Self::unsaved() }
    }

    /// On the right, and a long press isn't remembered (tests, snapshots).
    pub(crate) fn unsaved() -> Self {
        Self {
            open: false,
            right: true,
            held: None,
            swapped: false,
            palette_open: false,
            zones: Vec::new(),
            persist: false,
        }
    }

    /// The game's font, and larger touch targets and text than egui's desktop
    /// defaults. egui's own fonts would add about 2 MB to every web build.
    pub fn style(ctx: &Context) {
        let mut fonts = egui::FontDefinitions::empty();
        let game = egui::FontData::from_static(crate::text::FONT_BYTES);
        fonts.font_data.insert("game".into(), std::sync::Arc::new(game));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.insert(family, vec!["game".into()]);
        }
        ctx.set_fonts(fonts);
        ctx.all_styles_mut(|style| {
            use egui::{FontId, TextStyle};
            style.visuals = egui::Visuals::dark();
            // Text that can be selected would take the taps meant for its card.
            style.interaction.selectable_labels = false;
            style.spacing.interact_size.y = 1.875 * EM;
            style.spacing.button_padding = vec2(10.0, 6.0);
            style.spacing.item_spacing = vec2(8.0, 6.0);
            style.spacing.slider_rail_height = 6.0;
            style.text_styles = [
                (TextStyle::Heading, FontId::proportional(20.0)),
                (TextStyle::Body, FontId::proportional(16.0)),
                (TextStyle::Button, FontId::proportional(16.0)),
                (TextStyle::Small, FontId::proportional(13.0)),
                (TextStyle::Monospace, FontId::proportional(15.0)),
            ]
            .into();
        });
    }

    /// Whether a press at `pos` (points) belongs to the overlay.
    pub fn takes(&self, ctx: &Context, pos: Pos2) -> bool {
        // An open list (profiles, a role's colours) can reach past the panel.
        let list = || ctx.layer_id_at(pos).is_some_and(|layer| layer.order == egui::Order::Foreground);
        self.zones.iter().any(|z| z.contains(pos)) || (self.open && list())
    }

    pub fn show<A: App>(&mut self, ctx: &Context, app: &mut A) {
        self.zones.clear();
        if !app.overlay() {
            self.open = false;
            return;
        }
        let Some(config) = app.config() else { return };
        config.settle(ctx);
        config.page(ctx);
        let screen = ctx.content_rect();
        let side = if self.right { 1.0 } else { -1.0 };
        let corner = if self.right { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM };

        if self.open {
            let rect = Self::rect(screen, self.right);
            egui::Area::new(egui::Id::unique("config panel"))
                .fixed_pos(rect.min)
                .order(egui::Order::Middle)
                .show(ctx, |ui| self.column(ui, rect, app));
            self.zones.push(rect);
        } else if app.config().is_some_and(|c| c.has_pins()) {
            let width = (screen.width() - MARGIN * 2.0).min(WIDGET_WIDTH);
            let (anchor, offset) = if app.config_widget_top() {
                (if self.right { Align2::RIGHT_TOP } else { Align2::LEFT_TOP }, vec2(-side * MARGIN, MARGIN))
            } else {
                (corner, vec2(-side * MARGIN, -(MARGIN * 2.0 + BUTTON)))
            };
            let widget = egui::Area::new(egui::Id::unique("config widget"))
                .anchor(anchor, offset)
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(role_color(role::BACKGROUND, 0.8))
                        .corner_radius(12.0)
                        .inner_margin(6.0)
                        .show(ui, |ui| {
                            ui.set_width(width - 12.0);
                            if let Some(config) = app.config() {
                                config.widget(ui);
                            }
                        });
                });
            self.zones.push(widget.response.rect);
        }

        let button = egui::Area::new(egui::Id::unique("config button"))
            .anchor(corner, vec2(-side * MARGIN, -MARGIN))
            .order(egui::Order::Tooltip)
            .show(ctx, |ui| self.button(ui));
        self.zones.push(button.response.rect);
    }

    /// The open panel's place on `screen`.
    fn rect(screen: Rect, right: bool) -> Rect {
        let width = if screen.width() < PHONE { screen.width() } else { (screen.width() * WIDTH).max(MIN_WIDTH) };
        let x = if right { screen.right() - width } else { screen.left() };
        Rect::from_min_size(Pos2::new(x, screen.top()), vec2(width, screen.height()))
    }

    /// The panel's contents: the cards, then the global section.
    fn column<A: App>(&mut self, ui: &mut Ui, rect: Rect, app: &mut A) {
        // Takes the presses that miss every control.
        ui.allocate_rect(rect, egui::Sense::click_and_drag());
        ui.painter().rect_filled(rect, 0.0, role_color(role::BACKGROUND, 0.94));

        let gaps = GAP * (GLOBAL_ROWS - 1.0) + PAD * 2.0;
        let height = (rect.height() * GLOBAL).max(MIN_ROW * GLOBAL_ROWS + gaps);
        let row = ((height - gaps) / GLOBAL_ROWS).min(MAX_ROW);
        let palette = if self.palette_open { rect.height() * PALETTE } else { 0.0 };
        let (cards, global) = rect.split_top_bottom_at_y(rect.bottom() - height - palette);

        ui.scope_builder(egui::UiBuilder::new().max_rect(cards.shrink2(vec2(PAD, 0.0))), |ui| {
            ui.set_clip_rect(cards);
            if let Some(config) = app.config() {
                config.field(ui);
            }
        });

        ui.painter().rect_filled(global, 0.0, role_color(role::SURFACE, 0.98));
        let mut inner = global.shrink(PAD);
        if self.palette_open {
            let (top, rest) = inner.split_top_bottom_at_y(inner.top() + palette);
            ui.scope_builder(egui::UiBuilder::new().max_rect(top), crate::palette::controls);
            inner = rest;
        }
        // The button's corner stays clear.
        if self.right {
            inner.max.x -= BUTTON + MARGIN;
        } else {
            inner.min.x += BUTTON + MARGIN;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
            ui.spacing_mut().item_spacing = vec2(6.0, GAP);
            // Narrow enough for three buttons in a row on a phone.
            ui.spacing_mut().button_padding = vec2(6.0, 0.0);
            ui.spacing_mut().interact_size.y = row;
            ui.horizontal(|ui| {
                crate::palette::header(ui, &mut self.palette_open);
                app.config_actions(ui);
            });
            if let Some(config) = app.config() {
                config.profiles(ui, row);
            }
        });
    }

    /// Tap: open or shut. Hold: move to the other side.
    fn button(&mut self, ui: &mut Ui) {
        let (rect, response) = ui.allocate_exact_size(vec2(BUTTON, BUTTON), egui::Sense::click());
        let now = ui.input(|i| i.time);
        let down = response.is_pointer_button_down_on();
        if down {
            let start = *self.held.get_or_insert(now);
            if !self.swapped && now - start > LONG_PRESS {
                self.right = !self.right;
                self.swapped = true;
                if self.persist {
                    storage::save("config-side", if self.right { "right" } else { "left" });
                }
            }
        }
        if response.clicked() && !self.swapped {
            self.open = !self.open;
        }
        if !down {
            self.held = None;
            self.swapped = false;
        }

        // Three slider rails with knobs, on a translucent disc.
        let p = ui.painter();
        let c = rect.center();
        p.circle_filled(c, BUTTON * 0.5, role_color(role::INK, 0.5));
        let ink = role_color(role::TEXT, 0.7);
        for (i, knob) in [(-1.0, 0.35), (0.0, -0.3), (1.0, 0.1)] {
            let (y, half) = (c.y + i * BUTTON * 0.15, BUTTON * 0.23);
            p.line_segment([Pos2::new(c.x - half, y), Pos2::new(c.x + half, y)], egui::Stroke::new(1.6, ink));
            p.circle_filled(Pos2::new(c.x + knob * half, y), BUTTON * 0.06, ink);
        }
    }
}

/// Renders `app`'s panel, or with `open` false its pinned cards, on a
/// `w` × `h` screen at double density, to look at. TAP=x,y in the environment
/// taps there first, and SCROLL=points scrolls the cards down.
#[cfg(not(target_arch = "wasm32"))]
pub fn snapshot<A: App>(app: &mut A, (w, h): (f32, f32), open: bool, path: &std::path::Path) {
    let ppp = 2.0;
    let ctx = Context::default();
    Panel::style(&ctx);
    let mut panel = Panel::unsaved();
    let mut time = 0.0;
    let mut run = |events: Vec<egui::Event>, panel: &mut Panel| {
        time += 1.0 / 60.0;
        let mut raw = egui::RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
            time: Some(time),
            events,
            ..Default::default()
        };
        raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
        ctx.run_ui(raw, |ui| panel.show(ui.ctx(), app))
    };
    let mut textures = Vec::new();
    for _ in 0..3 {
        textures.push(run(vec![], &mut panel).textures_delta);
    }
    panel.open = open;
    // Long enough for the panel to fade in.
    for _ in 0..30 {
        textures.push(run(vec![egui::Event::PointerGone], &mut panel).textures_delta);
    }
    // TAP=x,y taps there, to select a card.
    if let Some((x, y)) = std::env::var("TAP").ok().as_deref().and_then(|s| s.split_once(',')) {
        let pos = Pos2::new(x.parse().unwrap(), y.parse().unwrap());
        let press = |pressed| egui::Event::PointerButton {
            pos,
            button: egui::PointerButton::Primary,
            pressed,
            modifiers: Default::default(),
        };
        for events in
            [vec![egui::Event::PointerMoved(pos), press(true)], vec![press(false), egui::Event::PointerGone], vec![]]
        {
            textures.push(run(events, &mut panel).textures_delta);
        }
    }
    // SCROLL=points scrolls the field down first.
    let scroll: f32 = std::env::var("SCROLL").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
    if scroll > 0.0 {
        let at = Pos2::new(w * 0.5, h * 0.3);
        let wheel = egui::Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -scroll),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        };
        textures.push(run(vec![egui::Event::PointerMoved(at), wheel], &mut panel).textures_delta);
        for _ in 0..30 {
            textures.push(run(vec![], &mut panel).textures_delta);
        }
    }
    let mut out = run(vec![], &mut panel);
    textures.push(std::mem::take(&mut out.textures_delta));

    let instance = wgpu::Instance::default();
    let (_adapter, device, queue) = pollster::block_on(crate::gpu::request_device(&instance, None));
    let format = wgpu::TextureFormat::Rgba8Unorm;
    let mut renderer = egui_wgpu::Renderer::new(&device, format, Default::default());
    for mut delta in textures {
        for (id, ds) in &delta.set {
            for d in ds {
                renderer.update_texture(&device, &queue, *id, d);
            }
        }
        delta.clear();
    }
    let (pw, ph) = ((w * ppp) as u32, (h * ppp) as u32);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: None,
        size: wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());
    let jobs = ctx.tessellate(out.shapes, out.pixels_per_point);
    let screen = egui_wgpu::ScreenDescriptor { size_in_pixels: [pw, ph], pixels_per_point: out.pixels_per_point };
    let mut encoder = device.create_command_encoder(&Default::default());
    renderer.update_buffers(&device, &queue, &mut encoder, &jobs, &screen);
    {
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: None,
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color { r: 0.1, g: 0.12, b: 0.16, a: 1.0 }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
    let row = pw * 4;
    let padded = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (padded * ph) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout { offset: 0, bytes_per_row: Some(padded), rows_per_image: Some(ph) },
        },
        wgpu::Extent3d { width: pw, height: ph, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |r| r.expect("map"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");
    let data = slice.get_mapped_range().expect("mapped");
    let mut pixels = Vec::with_capacity((row * ph) as usize);
    for y in 0..ph as usize {
        pixels.extend_from_slice(&data[y * padded as usize..y * padded as usize + row as usize]);
    }
    image::RgbaImage::from_raw(pw, ph, pixels).unwrap().save(path).unwrap();
}

#[cfg(test)]
pub(super) mod tests {
    use super::*;
    use crate::tune::{Schema, Tunable, Tuner};
    use crate::{Frame, Shapes};
    use egui::{Event, PointerButton, RawInput};

    #[derive(Clone, Default, PartialEq, Debug)]
    pub(super) struct Knobs {
        a: f32,
        b: i32,
        c: bool,
        d: usize,
        pub e: usize,
    }

    const DENSITY: &[&str] = &[
        "30 × 30 nodes (900)",
        "60 × 60 nodes (3,600)",
        "90 × 90 nodes (8,100)",
        "120 × 120 nodes (14,400)",
        "240 × 240 nodes (57,600)",
        "720 × 720 nodes (518,400)",
    ];

    impl Tunable for Knobs {
        const KEY: &'static str = "panel-test";
        fn schema(s: &mut Schema<Self>) {
            s.float("a", "A", "", 0.0..=10.0, 0.5, |k| &mut k.a).int("b", "B", "", 0..=9, |k| &mut k.b);
            s.toggle("c", "C", |k| &mut k.c);
            s.choice("d", "Density of the play field (rebuilds)", DENSITY, |k| &mut k.d);
            s.steps("e", "Density as steps", DENSITY, |k| &mut k.e);
        }
    }

    /// Knobs with blurbs, a long one among them.
    #[derive(Clone, Default)]
    pub(super) struct Described(Knobs);

    impl Tunable for Described {
        const KEY: &'static str = "panel-blurbs-test";
        fn schema(s: &mut Schema<Self>) {
            s.group("Motion").about("How packets move through the cells, and what moving costs them.");
            s.float("a", "Drag", "", 0.0..=10.0, 0.5, |k| &mut k.0.a)
                .about("Simulation. The share of momentum that moving costs.");
            s.int("b", "Gravity", "", 0..=9, |k| &mut k.0.b).about(
                "Simulation. What each packet gains downward every phase. This one runs long on purpose, to see that \
                 a blurb of several lines wraps and stretches its card instead of being cut off or pushing past the \
                 edge of the panel.",
            );
            s.toggle("c", "No blurb", |k| &mut k.0.c);
            s.group("Look").steps("e", "Density", DENSITY, |k| &mut k.0.e).about("Look. How fine the field is drawn.");
        }
        fn presets() -> Vec<(&'static str, Self)> {
            vec![("Floaty", Self::default())]
        }
        fn about_profile(name: &str) -> &'static str {
            if name == "Floaty" { "Low gravity and little drag, to watch single packets." } else { "" }
        }
    }

    pub(super) struct Game<C: Tunable = Knobs> {
        pub tuner: Tuner<C>,
    }

    impl<C: Tunable> App for Game<C> {
        fn frame(&mut self, _: &Frame, _: &mut Shapes) {}
        fn config(&mut self) -> Option<&mut dyn crate::tune::Config> {
            Some(&mut self.tuner)
        }
    }

    /// Drives the overlay through egui alone, a frame per call.
    struct Rig<C: Tunable = Knobs> {
        ctx: Context,
        panel: Panel,
        game: Game<C>,
        time: f64,
        size: egui::Vec2,
    }

    impl Rig {
        fn new() -> Self {
            Self::sized(vec2(390.0, 800.0))
        }

        fn press(pos: Pos2, pressed: bool) -> Event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
        }
    }

    impl<C: Tunable> Rig<C> {
        fn sized(size: egui::Vec2) -> Self {
            let ctx = Context::default();
            Panel::style(&ctx);
            let mut rig =
                Self { ctx, panel: Panel::unsaved(), game: Game { tuner: Tuner::unsaved() }, time: 0.0, size };
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.time += 1.0 / 60.0;
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, self.size)),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (panel, game) = (&mut self.panel, &mut self.game);
            let mut out = self.ctx.run_ui(raw, |ui| panel.show(ui.ctx(), game));
            out.textures_delta.clear();
            out
        }

        /// A tap spread over frames, as a finger makes it.
        fn tap(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos), Rig::press(pos, true)]);
            self.frame(vec![]);
            self.frame(vec![Rig::press(pos, false), Event::PointerGone]);
            self.frame(vec![]);
        }

        /// Where `text` is drawn, if it is.
        fn find(&mut self, text: &str) -> Option<Rect> {
            fn look(shape: &egui::Shape, text: &str) -> Option<Rect> {
                match shape {
                    egui::Shape::Text(t) if t.galley.text() == text => Some(t.visual_bounding_rect()),
                    egui::Shape::Vec(v) => v.iter().find_map(|s| look(s, text)),
                    _ => None,
                }
            }
            self.frame(vec![]).shapes.iter().find_map(|s| look(&s.shape, text))
        }

        fn takes(&self, pos: Pos2) -> bool {
            self.panel.takes(&self.ctx, pos)
        }

        fn button(&self) -> Pos2 {
            self.panel.zones.last().unwrap().center()
        }
    }

    #[test]
    fn the_button_toggles_the_panel_every_time() {
        let mut rig = Rig::new();
        for i in 0..20 {
            let at = rig.button();
            rig.tap(at);
            assert_eq!(rig.panel.open, i % 2 == 0, "tap {i}");
        }
    }

    #[test]
    fn a_press_and_release_in_one_frame_still_counts() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.frame(vec![Event::PointerMoved(at), Rig::press(at, true), Rig::press(at, false)]);
        assert!(rig.panel.open);
    }

    #[test]
    fn a_long_press_moves_the_button_and_does_not_toggle() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.frame(vec![Event::PointerMoved(at), Rig::press(at, true)]);
        for _ in 0..45 {
            rig.frame(vec![]);
        }
        rig.frame(vec![Rig::press(at, false), Event::PointerGone]);
        rig.frame(vec![]);
        assert!(!rig.panel.right);
        assert!(!rig.panel.open);
        assert!(rig.button().x < 100.0, "now bottom left");
        let at = rig.button();
        rig.tap(at);
        assert!(rig.panel.open, "and still taps open from there");
    }

    #[test]
    fn the_panel_keeps_answering_after_many_tweaks() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.tap(at);
        // Tap and drag all over the field: buttons, sliders, toggles, pins.
        for y in (60..520).step_by(14) {
            for x in (20..380).step_by(45) {
                let p = Pos2::new(x as f32, y as f32);
                rig.tap(p);
            }
            let (from, to) = (Pos2::new(40.0, y as f32), Pos2::new(340.0, y as f32));
            rig.frame(vec![Event::PointerMoved(from), Rig::press(from, true)]);
            rig.frame(vec![Event::PointerMoved(to)]);
            rig.frame(vec![Rig::press(to, false), Event::PointerGone]);
        }
        assert_ne!(rig.game.tuner.current, Knobs::default(), "the taps tweaked something");
        assert!(rig.panel.open);
        let at = rig.button();
        rig.tap(at);
        assert!(!rig.panel.open, "the button still shuts the panel");
    }

    #[test]
    fn the_overlay_takes_presses_on_itself_and_no_others() {
        let mut rig = Rig::<Knobs>::sized(vec2(1200.0, 800.0));
        let button = rig.button();
        assert!(rig.takes(button));
        assert!(!rig.takes(Pos2::new(1000.0, 300.0)), "shut, the game has the screen");
        rig.tap(button);
        assert_eq!(rig.button(), button, "the button stays put");
        for y in [5.0, 300.0, 795.0] {
            assert!(rig.takes(Pos2::new(805.0, y)), "the panel is the right third");
            assert!(!rig.takes(Pos2::new(795.0, y)), "the game plays on beside it");
        }
        rig.tap(button);
        assert!(!rig.takes(Pos2::new(1000.0, 300.0)));

        let mut phone = Rig::new();
        let at = phone.button();
        phone.tap(at);
        assert!(phone.takes(Pos2::new(5.0, 5.0)), "on a phone it's the whole width");
    }

    /// The first card's slider, in the phone rig: its middle, and its "+".
    const TRACK: Pos2 = Pos2::new(195.0, 103.0);
    const PLUS: Pos2 = Pos2::new(355.0, 103.0);

    /// Drags from `from` to `to` over ten frames.
    fn drag(rig: &mut Rig, from: Pos2, to: Pos2) {
        rig.frame(vec![Event::PointerMoved(from), Rig::press(from, true)]);
        for i in 1..=10 {
            rig.frame(vec![Event::PointerMoved(from + (to - from) * (i as f32 / 10.0))]);
        }
        rig.frame(vec![Rig::press(to, false), Event::PointerGone]);
        rig.frame(vec![]);
    }

    #[test]
    fn a_slider_sets_only_once_its_card_is_selected() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.tap(at);
        drag(&mut rig, TRACK, TRACK + vec2(80.0, 0.0));
        rig.tap(PLUS);
        assert_eq!(rig.game.tuner.current.a, 0.0, "the drag and the tap only met an unselected card");
        // That tap selected it.
        drag(&mut rig, TRACK, TRACK + vec2(80.0, 0.0));
        let a = rig.game.tuner.current.a;
        assert!(a > 5.0, "{a}");
        rig.tap(PLUS);
        assert_eq!(rig.game.tuner.current.a, a + 0.5, "one step");
    }

    #[test]
    fn tapping_a_cards_label_selects_it() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.tap(at);
        rig.frame(vec![]);
        rig.tap(Pos2::new(24.0, 67.0));
        rig.tap(PLUS);
        assert_eq!(rig.game.tuner.current.a, 0.5);
    }

    const DRAG: &str = "Simulation. The share of momentum that moving costs.";
    const DENSITY_BLURB: &str = "Look. How fine the field is drawn.";
    const GROUP_BLURB: &str = "How packets move through the cells, and what moving costs them.";

    fn described(size: egui::Vec2) -> Rig<Described> {
        let mut rig = Rig::sized(size);
        let at = rig.button();
        rig.tap(at);
        rig.frame(vec![]);
        rig
    }

    #[test]
    fn a_blurb_shows_on_the_selected_card_or_on_all() {
        let mut rig = described(vec2(390.0, 800.0));
        assert!(rig.find(GROUP_BLURB).is_some(), "a group's always shows");
        assert!(rig.find(DRAG).is_none(), "nothing is selected yet");
        let at = rig.find("Drag").unwrap().center();
        rig.tap(at);
        assert!(rig.find(DRAG).is_some());
        assert!(rig.find(DENSITY_BLURB).is_none());
        let at = rig.find("All blurbs").unwrap().center();
        rig.tap(at);
        assert!(rig.find(DRAG).is_some());
        assert!(rig.find(DENSITY_BLURB).is_some());
        // Folding the group takes its blurb along.
        let at = rig.find("MOTION").unwrap().center();
        rig.tap(at);
        assert!(rig.find(GROUP_BLURB).is_none());
    }

    #[test]
    fn a_tapped_card_stays_put_as_the_last_blurb_shuts() {
        // Short enough that the cards scroll.
        let mut rig = described(vec2(390.0, 520.0));
        let at = rig.find("Gravity").unwrap().center();
        rig.tap(at);
        let wheel = Event::MouseWheel {
            unit: egui::MouseWheelUnit::Point,
            delta: vec2(0.0, -200.0),
            phase: egui::TouchPhase::Move,
            source: egui::MouseWheelSource::Unknown,
            modifiers: Default::default(),
        };
        rig.frame(vec![Event::PointerMoved(Pos2::new(195.0, 150.0)), wheel]);
        for _ in 0..60 {
            rig.frame(vec![]);
        }
        let before = rig.find("No blurb").unwrap();
        rig.tap(before.center());
        let after = rig.find("No blurb").unwrap();
        assert!((after.top() - before.top()).abs() < 1.0, "{before:?} to {after:?}");
    }

    #[test]
    fn the_checkbox_needs_blurbs_and_everything_fits_a_phone() {
        let mut plain = Rig::new();
        let at = plain.button();
        plain.tap(at);
        assert!(plain.find("All blurbs").is_none());

        let mut rig = described(vec2(360.0, 740.0));
        let at = rig.find("All blurbs").unwrap().center();
        rig.tap(at);
        for clipped in &rig.frame(vec![]).shapes {
            let r = clipped.shape.visual_bounding_rect();
            if r.is_positive() {
                assert!(r.left() >= -0.5 && r.right() <= 360.5, "drawn off screen: {r:?}");
            }
        }
        let (copy, button) = (rig.find("Copy values").unwrap(), rig.button());
        assert!(copy.right() < button.x - BUTTON * 0.5, "clear of the panel's button");
    }

    #[test]
    fn the_profiles_value_answers_only_on_the_selected_card() {
        let mut rig = Rig::new();
        rig.game.tuner.current.a = 4.0;
        let at = rig.button();
        rig.tap(at);
        rig.frame(vec![]);
        let bracket = rig.find("(0.0)").unwrap().center();
        rig.tap(bracket);
        assert_eq!(rig.game.tuner.current.a, 4.0, "the first tap only selects the card");
        let moved = rig.find("(0.0)").unwrap().center() - bracket;
        assert!(moved.length() < 1.0, "and nothing moves under the finger: {moved:?}");
        rig.tap(bracket);
        assert_eq!(rig.game.tuner.current.a, 0.0);
    }

    #[test]
    fn holding_plus_repeats() {
        let mut rig = Rig::new();
        let at = rig.button();
        rig.tap(at);
        // egui measures a new panel for a frame before it answers.
        rig.frame(vec![]);
        rig.frame(vec![]);
        rig.tap(PLUS);
        rig.frame(vec![Event::PointerMoved(PLUS), Rig::press(PLUS, true)]);
        for _ in 0..60 {
            rig.frame(vec![]);
        }
        rig.frame(vec![Rig::press(PLUS, false), Event::PointerGone]);
        let a = rig.game.tuner.current.a;
        assert!((3.0..=6.0).contains(&a), "{a} after a second");
        rig.frame(vec![]);
        assert_eq!(rig.game.tuner.current.a, a, "letting go stops it");
    }

    #[test]
    fn drawing_the_panel_edits_nothing() {
        let mut rig = Rig::new();
        // Off the slider's half steps, which egui would snap.
        rig.game.tuner.current.a = 1.2;
        let at = rig.button();
        rig.tap(at);
        for _ in 0..10 {
            rig.frame(vec![]);
        }
        assert_eq!(rig.game.tuner.current.a, 1.2);
    }

    #[test]
    fn on_a_phone_the_open_panel_stays_on_screen() {
        let mut rig = Rig::new();
        // A choice far from the first, so its long value and the profile's differ.
        rig.game.tuner.current.d = 0;
        let at = rig.button();
        rig.tap(at);
        let out = rig.frame(vec![]);
        for clipped in &out.shapes {
            let r = clipped.shape.visual_bounding_rect();
            if r.is_positive() {
                assert!(r.left() >= -0.5 && r.right() <= 390.5, "drawn off screen: {r:?}");
            }
        }
    }
}

/// Renders the open panel (BLURBS=1: one whose options have blurbs) as a phone shows it, to look at:
/// `cargo test -p engine --lib snapshot_phone_panel -- --ignored` writes
/// `target/panel/phone.png`.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod snapshot_test {
    use super::tests::{Described, Game};
    use crate::tune::Tuner;

    #[test]
    #[ignore]
    fn snapshot_phone_panel() {
        // SIZE=1280x800 renders another screen.
        let size = std::env::var("SIZE").unwrap_or("390x844".into());
        let (w, h) = size.split_once('x').expect("SIZE=WxH");
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/panel");
        std::fs::create_dir_all(&dir).unwrap();
        if std::env::var("BLURBS").is_ok() {
            let mut game = Game::<Described> { tuner: Tuner::unsaved() };
            super::snapshot(&mut game, (w.parse().unwrap(), h.parse().unwrap()), true, &dir.join("blurbs.png"));
            return;
        }
        let mut game = Game::<super::tests::Knobs> { tuner: Tuner::unsaved() };
        game.tuner.current.e = 3;
        super::snapshot(&mut game, (w.parse().unwrap(), h.parse().unwrap()), true, &dir.join("phone.png"));
    }
}
