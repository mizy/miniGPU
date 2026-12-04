//! The default perspective camera plus an interactive map-style controller.
//!
//! Left-drag pans, right-drag orbits, wheel zooms — see
//! [`MapController`](mini_gpu::components::controller::map::MapController).
//!
//! A controller is just a value: the example owns it, feeds it window events
//! through [`common::AppHooks::event`], and applies it in
//! [`common::AppHooks::update`] before each frame.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{components::controller::map::MapController, utils::axis, MiniGPU};
use winit::event::WindowEvent;

struct CameraDemo {
    controller: MapController,
}

impl common::AppHooks for CameraDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        // A three-axis gizmo, sized to the scene.
        axis::add_xyz_line(gpu, None);
        self.controller.config.width = gpu.renderer.viewport.width;
        self.controller.config.height = gpu.renderer.viewport.height;
        self.controller.config.scale_factor = gpu.renderer.viewport.scale_factor;
    }

    fn event(&mut self, event: &WindowEvent, _gpu: &mut MiniGPU) {
        self.controller.process_events(event);
    }

    fn update(&mut self, gpu: &mut MiniGPU) {
        let camera = gpu.scene.get_default_camera().unwrap();
        self.controller.update(camera);
        camera.update_bind_group(&gpu.renderer);
    }
}

fn main() {
    common::run(
        common::AppConfig::new("mini_gpu — camera"),
        CameraDemo {
            controller: MapController::default(),
        },
    );
}
