//! An `.obj` model seen through an orthographic camera, with an axis gizmo.
//!
//! Orthographic projection + the map-style controller is the combination CAD
//! and map viewers want: pan and rotate without perspective distortion.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{
    components::{controller::map::MapController, orthographic_camera::OrthographicCamera},
    utils::{self, axis},
    MiniGPU,
};
use winit::event::WindowEvent;

struct OrthographicDemo {
    controller: MapController,
}

impl common::AppHooks for OrthographicDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        utils::camera::default_orthographic_camera(gpu);

        pollster::block_on(async {
            let path = std::path::Path::new("examples/models/cube/cube.obj");
            if let Err(error) = utils::obj::load_obj(path, gpu).await {
                eprintln!("failed to load {}: {error:?}", path.display());
            }
        });

        axis::add_xyz_line(gpu, Some(10.));

        let camera = gpu.scene.get_default_camera().unwrap();
        let orthographic = camera
            .as_any()
            .downcast_mut::<OrthographicCamera>()
            .unwrap();
        orthographic.config.width = 10.0;
        orthographic.config.aspect = gpu.renderer.viewport.aspect;
        orthographic.config.position.z = 10.0;
        camera.update_bind_group(&gpu.renderer);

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
        common::AppConfig::new("mini_gpu — orthographic camera"),
        OrthographicDemo {
            controller: MapController::default(),
        },
    );
}
