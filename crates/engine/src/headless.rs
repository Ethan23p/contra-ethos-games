//! Offscreen rendering to PNG, native only. Lets us check visuals without a
//! browser: render an [`App`] at chosen times and look at the images.

use std::path::Path;

use glam::Vec2;

use crate::gpu::request_device;
use crate::panel::Panel;
pub use crate::panel::snapshot as snapshot_panel;
use crate::runner::{App, Frame, Gpu};
use crate::shapes::{ShapeRenderer, Shapes, View};

const FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Rgba8Unorm;

/// Renders `app` at each time in `times` (seconds) and writes the frames side by
/// side, left to right, into one PNG strip at `path`.
pub fn snapshot_strip<A: App>(app: &mut A, width: u32, height: u32, times: &[f32], path: &Path) {
    strip(app, width, height, times, path, None);
}

/// The same with the config overlay over it, shut.
pub fn snapshot_overlay<A: App>(app: &mut A, width: u32, height: u32, times: &[f32], path: &Path) {
    let ctx = egui::Context::default();
    Panel::style(&ctx);
    strip(app, width, height, times, path, Some(Overlay { ctx, panel: Panel::unsaved(), renderer: None }));
}

struct Overlay {
    ctx: egui::Context,
    panel: Panel,
    renderer: Option<egui_wgpu::Renderer>,
}

impl Overlay {
    /// Runs it over the frame just described, and draws it into `view`.
    fn draw<A: App>(
        &mut self,
        app: &mut A,
        frame: &Frame,
        gpu: &Gpu,
        encoder: &mut wgpu::CommandEncoder,
        view: Option<&wgpu::TextureView>,
    ) {
        let rect = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(frame.size.x, frame.size.y));
        let raw = egui::RawInput { screen_rect: Some(rect), time: Some(frame.time as f64), ..Default::default() };
        let panel = &mut self.panel;
        let mut out = self.ctx.run_ui(raw, |ui| panel.show(ui.ctx(), app));
        let renderer =
            self.renderer.get_or_insert_with(|| egui_wgpu::Renderer::new(gpu.device, gpu.format, Default::default()));
        for (id, deltas) in &out.textures_delta.set {
            for delta in deltas {
                renderer.update_texture(gpu.device, gpu.queue, *id, delta);
            }
        }
        out.textures_delta.clear();
        let Some(view) = view else { return };
        let jobs = self.ctx.tessellate(out.shapes, out.pixels_per_point);
        let size_in_pixels = [frame.size.x as u32, frame.size.y as u32];
        let screen = egui_wgpu::ScreenDescriptor { size_in_pixels, pixels_per_point: out.pixels_per_point };
        renderer.update_buffers(gpu.device, gpu.queue, encoder, &jobs, &screen);
        let mut pass = encoder
            .begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("overlay"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view,
                    resolve_target: None,
                    depth_slice: None,
                    ops: wgpu::Operations { load: wgpu::LoadOp::Load, store: wgpu::StoreOp::Store },
                })],
                ..Default::default()
            })
            .forget_lifetime();
        renderer.render(&mut pass, &jobs, &screen);
    }
}

fn strip<A: App>(app: &mut A, width: u32, height: u32, times: &[f32], path: &Path, mut overlay: Option<Overlay>) {
    let instance = wgpu::Instance::default();
    let (_adapter, device, queue) = pollster::block_on(request_device(&instance, None));
    let mut renderer = ShapeRenderer::new(&device, &queue, FORMAT);
    app.gpu_init(&Gpu { device: &device, queue: &queue, format: FORMAT });

    let mut strip = image::RgbaImage::new(width * times.len() as u32, height);
    let mut shapes = Shapes::default();
    // Same fixed steps as the live loop, so a snapshot shows exactly what a
    // player would see at that moment.
    let step = app.step();
    let (mut last, mut simulated) = (0.0, 0.0);
    for (i, &time) in times.iter().enumerate() {
        while simulated + step <= time {
            app.update(step);
            simulated += step;
        }
        let size = Vec2::new(width as f32, height as f32);
        let frame = Frame { time, dt: time - last, size, scale: 1.0, alpha: (time - simulated) / step };
        last = time;
        if let Some(overlay) = &mut overlay {
            // The app lays out around what the overlay measured a frame before.
            let gpu = Gpu { device: &device, queue: &queue, format: FORMAT };
            let mut encoder = device.create_command_encoder(&Default::default());
            for _ in 0..3 {
                shapes.clear_shapes();
                app.frame(&Frame { dt: 0.0, ..frame }, &mut shapes);
                overlay.draw(app, &frame, &gpu, &mut encoder, None);
            }
        }
        shapes.clear_shapes();
        shapes.view = View::PIXELS;
        app.frame(&frame, &mut shapes);
        let pixels = render_once(&device, &queue, &mut renderer, &shapes, &frame, app, overlay.as_mut());
        let tile = image::RgbaImage::from_raw(width, height, pixels).expect("frame size");
        image::imageops::replace(&mut strip, &tile, (i as u32 * width) as i64, 0);
    }
    strip.save(path).expect("write png");
}

fn render_once<A: App>(
    device: &wgpu::Device,
    queue: &wgpu::Queue,
    renderer: &mut ShapeRenderer,
    shapes: &Shapes,
    frame: &Frame,
    app: &mut A,
    overlay: Option<&mut Overlay>,
) -> Vec<u8> {
    let (width, height) = (frame.size.x as u32, frame.size.y as u32);
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("snapshot"),
        size: wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: FORMAT,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    let view = texture.create_view(&Default::default());

    // Rows in a texture-to-buffer copy must be padded to 256 bytes.
    let row = width * 4;
    let padded_row = row.div_ceil(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT) * wgpu::COPY_BYTES_PER_ROW_ALIGNMENT;
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("snapshot readback"),
        size: (padded_row * height) as u64,
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });

    let mut encoder = device.create_command_encoder(&Default::default());
    let covered = app.gpu_frame(&Gpu { device, queue, format: FORMAT }, &mut encoder, &view, frame);
    renderer.render(device, queue, &mut encoder, &view, frame.size, shapes, !covered);
    if let Some(overlay) = overlay {
        overlay.draw(app, frame, &Gpu { device, queue, format: FORMAT }, &mut encoder, Some(&view));
    }
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded_row),
                rows_per_image: Some(height),
            },
        },
        wgpu::Extent3d { width, height, depth_or_array_layers: 1 },
    );
    queue.submit([encoder.finish()]);

    let slice = buffer.slice(..);
    slice.map_async(wgpu::MapMode::Read, |result| result.expect("map readback"));
    device.poll(wgpu::PollType::wait_indefinitely()).expect("poll");

    let data = slice.get_mapped_range().expect("mapped range");
    let mut pixels = Vec::with_capacity((row * height) as usize);
    for y in 0..height as usize {
        let start = y * padded_row as usize;
        pixels.extend_from_slice(&data[start..start + row as usize]);
    }
    pixels
}
