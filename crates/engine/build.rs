//! Bakes the glyph atlas from the embedded font (see `src/atlas.rs`), so the
//! game loads it ready-made instead of building it on every page load.

use std::fmt::Write;
use std::path::Path;

#[path = "src/atlas.rs"]
mod atlas;

fn main() {
    println!("cargo::rerun-if-changed=src/atlas.rs");
    println!("cargo::rerun-if-changed=assets/Fredoka-SemiBold.ttf");
    let font = std::fs::read("assets/Fredoka-SemiBold.ttf").expect("font");
    let baked = atlas::bake(&font);

    let out = std::env::var("OUT_DIR").unwrap();
    std::fs::write(Path::new(&out).join("atlas.bin"), &baked.pixels).unwrap();
    let mut code = String::new();
    writeln!(code, "pub const RASTER_PX: f32 = {:?};", atlas::RASTER_PX).unwrap();
    writeln!(code, "pub const SPREAD: f32 = {:?};", atlas::SPREAD).unwrap();
    writeln!(code, "pub const CAP_HEIGHT: f32 = {:?};", baked.cap_height).unwrap();
    writeln!(code, "pub const ATLAS_SIZE: (u32, u32) = {:?};", baked.size).unwrap();
    writeln!(code, "/// (char, uv, size, offset, advance)").unwrap();
    writeln!(code, "pub static GLYPHS: &[(char, [f32; 4], [f32; 2], [f32; 2], f32)] = &[").unwrap();
    for g in &baked.glyphs {
        writeln!(code, "    ({:?}, {:?}, {:?}, {:?}, {:?}),", g.ch, g.uv, g.size, g.offset, g.advance).unwrap();
    }
    writeln!(code, "];").unwrap();
    std::fs::write(Path::new(&out).join("atlas.rs"), code).unwrap();
}
