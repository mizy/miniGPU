//! The smallest possible example: open a window and clear it.
//!
//! Everything the once-per-example `winit` boilerplate used to do (window,
//! event loop, resize, redraw) lives in [`common`]; the example only describes
//! its scene.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::MiniGPU;

struct ClearOnly;

impl common::AppHooks for ClearOnly {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        gpu.scene.background_color = wgpu::Color {
            r: 0.05,
            g: 0.06,
            b: 0.09,
            a: 1.0,
        };
    }
}

fn main() {
    common::run(
        common::AppConfig::new("mini_gpu — clear").size(600, 400),
        ClearOnly,
    );
}
