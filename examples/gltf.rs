//! Load a binary glTF (`.glb`) model and display it.
//!
//! glTF is the format DCC tools export to these days; `load_gltf` reads meshes,
//! materials and embedded textures and adds them all to the scene.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{components::perspective_camera::PerspectiveCamera, utils, MiniGPU};

struct GltfDemo;

impl common::AppHooks for GltfDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        let path = std::path::Path::new("examples/models/SheenChair.glb");

        match std::fs::read(path) {
            Ok(bytes) => match utils::gltf::load_gltf(&bytes, gpu) {
                Ok(entity_id) => println!("loaded {} as entity {entity_id}", path.display()),
                Err(error) => eprintln!("failed to load {}: {error:?}", path.display()),
            },
            Err(error) => eprintln!("failed to read {}: {error}", path.display()),
        }

        let camera = gpu.scene.get_default_camera().unwrap();
        let perspective = camera.as_any().downcast_mut::<PerspectiveCamera>().unwrap();
        perspective.config.position.z = 10.0;
        camera.update_bind_group(&gpu.renderer);
    }
}

fn main() {
    common::run(common::AppConfig::new("mini_gpu — gltf"), GltfDemo);
}
