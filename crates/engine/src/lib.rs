//! The shared platform layer. A game implements [`App`] and hands it to [`run`];
//! the engine owns the window or canvas, the GPU and the frame loop.
//!
//! Everything a player sees is drawn from our own primitives (see CLAUDE.md), so
//! this crate grows by adding primitives to [`Shapes`], not by wrapping UI kits.

/// Baked by build.rs; compiled here only so its tests run.
#[cfg(test)]
#[allow(dead_code)]
mod atlas;
mod curve;
mod goo;
mod gpu;
mod input;
mod menu;
pub mod number;
mod page;
pub mod palette;
mod panel;
mod runner;
mod screen;
mod shapes;
mod slider;
mod text;
pub mod tune;
pub mod version;
pub mod zoo;

#[cfg(not(target_arch = "wasm32"))]
pub mod headless;

pub use curve::{Curve, Shape};
pub use goo::Goo;
pub use input::{GestureConfig, Input, Phase, Pointer};
pub use menu::{Menu, Reply};
pub use runner::{App, Frame, Gpu, run};
pub use screen::{Anchor, EM, Screen};
pub use shapes::{Shapes, Styled, View, rgb, rgba};
pub use tune::{Bar, Chart, Schema, Tunable, Tuner};
pub use {egui, glam, wgpu};

/// Leaves the app for `url` (relative to the page): in the browser the tab goes
/// there; natively there's nowhere to go, so it's logged.
pub fn open(url: &str) {
    #[cfg(target_arch = "wasm32")]
    if let Some(window) = web_sys::window() {
        let _ = window.location().set_href(url);
    }
    #[cfg(not(target_arch = "wasm32"))]
    log::info!("open {url}");
}
