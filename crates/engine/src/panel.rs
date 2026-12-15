//! The config overlay: a floating button in a bottom corner, the config panel
//! it opens, and a small widget of pinned cards while the panel is shut.
//!
//! The button stays put whether the panel is open or not, so it toggles in
//! place; a long press moves it to the other bottom corner. The panel's option
//! island sits in the corner opposite the button. With nothing pinned, the
//! button is the only thing over the game. Sizes are in ems (see `screen.rs`).

use egui::{Align2, Context, Pos2, Rect, Ui, vec2};

use crate::palette::{egui_color as role_color, role};
use crate::runner::App;
use crate::screen::EM;
use crate::tune::storage;

const BUTTON: f32 = 3.0 * EM;
const MARGIN: f32 = 0.75 * EM;
const LONG_PRESS: f64 = 0.5;
/// Narrower than this, the panel takes the whole width.
const PHONE: f32 = 40.0 * EM;
const PANEL_WIDTH: f32 = 26.0 * EM;
const ISLAND_WIDTH: f32 = 22.0 * EM;
const WIDGET_WIDTH: f32 = 22.0 * EM;

pub(crate) struct Panel {
    pub open: bool,
    /// The button's corner: bottom right, or bottom left.
    right: bool,
    held: Option<f64>,
    swapped: bool,
    island_height: f32,
    /// Where the overlay took the screen last frame while shut, in points: a
    /// press landing here is the overlay's, not the game's.
    zones: Vec<Rect>,
    persist: bool,
}

impl Panel {
    pub fn new() -> Self {
        let right = storage::load("config-button").is_none_or(|s| s.trim() != "left");
        Self { right, persist: true, ..Self::unsaved() }
    }

    /// Bottom right, and a long press isn't remembered (tests).
    fn unsaved() -> Self {
        Self {
            open: false,
            right: true,
            held: None,
            swapped: false,
            island_height: 0.0,
            zones: Vec::new(),
            persist: false,
        }
    }

    /// Larger touch targets and text than egui's desktop defaults.
    pub fn style(ctx: &Context) {
        ctx.all_styles_mut(|style| {
            use egui::{FontId, TextStyle};
            style.visuals = egui::Visuals::dark();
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
    pub fn takes(&self, pos: Pos2) -> bool {
        self.open || self.zones.iter().any(|z| z.contains(pos))
    }

    pub fn show<A: App>(&mut self, ctx: &Context, app: &mut A) {
        self.zones.clear();
        if !app.overlay() {
            self.open = false;
            return;
        }
        if app.config().is_none() {
            return;
        }
        let screen = ctx.content_rect();
        let side = if self.right { 1.0 } else { -1.0 };
        let corner = if self.right { Align2::RIGHT_BOTTOM } else { Align2::LEFT_BOTTOM };
        let opposite = if self.right { Align2::LEFT_BOTTOM } else { Align2::RIGHT_BOTTOM };

        if self.open {
            // A light veil says the game is paused under the panel.
            ctx.layer_painter(egui::LayerId::new(egui::Order::Background, egui::Id::unique("config veil")))
                .rect_filled(screen, 0.0, role_color(role::INK, 0.35));

            let phone = screen.width() < PHONE;
            let width = if phone { screen.width() } else { PANEL_WIDTH };
            let x = if phone || !self.right { screen.left() } else { screen.right() - width };
            // Side by side with the island when wide; above it on a phone.
            let below = if phone { self.island_height.max(BUTTON) } else { BUTTON };
            let field_height = screen.height() - below - MARGIN * 3.0;
            egui::Area::new(egui::Id::unique("config field"))
                .fixed_pos(Pos2::new(x, screen.top()))
                .order(egui::Order::Middle)
                .show(ctx, |ui| {
                    let frame = egui::Frame::new()
                        .fill(role_color(role::BACKGROUND, 0.94))
                        .inner_margin(egui::Margin { left: 12, right: 12, top: 10, bottom: 0 });
                    frame.show(ui, |ui| {
                        ui.set_width(width - 24.0);
                        ui.set_height(field_height);
                        if let Some(config) = app.config() {
                            config.field(ui);
                        }
                    });
                });

            let island_width = (screen.width() - BUTTON - MARGIN * 3.0).min(ISLAND_WIDTH);
            let island = egui::Area::new(egui::Id::unique("config island"))
                .anchor(opposite, vec2(-side * MARGIN, -MARGIN))
                .order(egui::Order::Foreground)
                .show(ctx, |ui| {
                    egui::Frame::new()
                        .fill(role_color(role::SURFACE, 0.98))
                        .stroke(egui::Stroke::new(1.0, role_color(role::LINE, 1.0)))
                        .corner_radius(14.0)
                        .inner_margin(10.0)
                        .show(ui, |ui| {
                            ui.set_width(island_width - 20.0);
                            app.config_actions(ui);
                            crate::palette::controls(ui);
                            if let Some(config) = app.config() {
                                config.island(ui);
                            }
                        });
                });
            self.island_height = island.response.rect.height();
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

    /// Tap: open or shut. Hold: move to the other corner.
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
                    storage::save("config-button", if self.right { "right" } else { "left" });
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
        let lit = self.open || down;
        p.circle_filled(c, BUTTON * 0.5, role_color(role::INK, if lit { 0.67 } else { 0.35 }));
        let ink = role_color(role::TEXT, if lit { 0.9 } else { 0.47 });
        for (i, knob) in [(-1.0, 0.35), (0.0, -0.3), (1.0, 0.1)] {
            let (y, half) = (c.y + i * BUTTON * 0.15, BUTTON * 0.23);
            p.line_segment([Pos2::new(c.x - half, y), Pos2::new(c.x + half, y)], egui::Stroke::new(1.6, ink));
            p.circle_filled(Pos2::new(c.x + knob * half, y), BUTTON * 0.06, ink);
        }
    }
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

    pub(super) struct Game {
        pub tuner: Tuner<Knobs>,
    }

    impl App for Game {
        fn frame(&mut self, _: &Frame, _: &mut Shapes) {}
        fn config(&mut self) -> Option<&mut dyn crate::tune::Config> {
            Some(&mut self.tuner)
        }
    }

    /// Drives the overlay through egui alone, a frame per call.
    struct Rig {
        ctx: Context,
        panel: Panel,
        game: Game,
        time: f64,
    }

    impl Rig {
        fn new() -> Self {
            let ctx = Context::default();
            Panel::style(&ctx);
            let mut rig = Self { ctx, panel: Panel::unsaved(), game: Game { tuner: Tuner::unsaved() }, time: 0.0 };
            rig.frame(vec![]);
            rig.frame(vec![]);
            rig
        }

        fn frame(&mut self, events: Vec<Event>) -> egui::FullOutput {
            self.time += 1.0 / 60.0;
            let raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(390.0, 800.0))),
                time: Some(self.time),
                events,
                ..Default::default()
            };
            let (panel, game) = (&mut self.panel, &mut self.game);
            let mut out = self.ctx.run_ui(raw, |ui| panel.show(ui.ctx(), game));
            out.textures_delta.clear();
            out
        }

        fn press(pos: Pos2, pressed: bool) -> Event {
            Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Default::default() }
        }

        /// A tap spread over frames, as a finger makes it.
        fn tap(&mut self, pos: Pos2) {
            self.frame(vec![Event::PointerMoved(pos), Self::press(pos, true)]);
            self.frame(vec![]);
            self.frame(vec![Self::press(pos, false), Event::PointerGone]);
            self.frame(vec![]);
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
    fn shut_only_the_button_and_widget_take_presses() {
        let mut rig = Rig::new();
        assert!(rig.panel.takes(rig.button()));
        assert!(!rig.panel.takes(Pos2::new(200.0, 300.0)));
        let at = rig.button();
        rig.tap(at);
        assert!(rig.panel.takes(Pos2::new(200.0, 300.0)), "open, the panel is modal");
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

/// Renders the open panel as a phone shows it, to look at:
/// `cargo test -p engine --lib snapshot_phone_panel -- --ignored` writes
/// `target/panel/phone.png`.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod snapshot {
    use super::tests::Game;
    use super::*;
    use crate::tune::Tuner;
    use egui::{Event, RawInput};
    use std::sync::Arc;

    #[test]
    #[ignore]
    fn snapshot_phone_panel() {
        let (w, h, ppp) = (390.0, 844.0, 2.0);
        let ctx = Context::default();
        let mut fonts = egui::FontDefinitions::empty();
        fonts.font_data.insert("game".into(), Arc::new(egui::FontData::from_static(crate::text::FONT_BYTES)));
        for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
            fonts.families.insert(family, vec!["game".into()]);
        }
        ctx.set_fonts(fonts);
        Panel::style(&ctx);
        let (mut panel, mut game) = (Panel::unsaved(), Game { tuner: Tuner::unsaved() });
        let mut time = 0.0;
        let mut run = |events: Vec<Event>, panel: &mut Panel, game: &mut Game| {
            time += 1.0 / 60.0;
            let mut raw = RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, h))),
                time: Some(time),
                events,
                ..Default::default()
            };
            raw.viewports.entry(egui::ViewportId::ROOT).or_default().native_pixels_per_point = Some(ppp);
            ctx.run_ui(raw, |ui| panel.show(ui.ctx(), game))
        };
        let mut textures = Vec::new();
        for _ in 0..3 {
            textures.push(run(vec![], &mut panel, &mut game).textures_delta);
        }
        panel.open = true;
        game.tuner.current.e = 3;
        for _ in 0..3 {
            textures.push(run(vec![Event::PointerGone], &mut panel, &mut game).textures_delta);
        }
        // SCROLL=points scrolls the field down first.
        let scroll: f32 = std::env::var("SCROLL").ok().and_then(|s| s.parse().ok()).unwrap_or(0.0);
        if scroll > 0.0 {
            let at = Pos2::new(w * 0.5, h * 0.3);
            let wheel = Event::MouseWheel {
                unit: egui::MouseWheelUnit::Point,
                delta: vec2(0.0, -scroll),
                phase: egui::TouchPhase::Move,
                source: egui::MouseWheelSource::Unknown,
                modifiers: Default::default(),
            };
            textures.push(run(vec![Event::PointerMoved(at), wheel], &mut panel, &mut game).textures_delta);
            for _ in 0..30 {
                textures.push(run(vec![], &mut panel, &mut game).textures_delta);
            }
        }
        let mut out = run(vec![], &mut panel, &mut game);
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
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(padded),
                    rows_per_image: Some(ph),
                },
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
        let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../target/panel");
        std::fs::create_dir_all(&dir).unwrap();
        image::RgbaImage::from_raw(pw, ph, pixels).unwrap().save(dir.join("phone.png")).unwrap();
    }
}
