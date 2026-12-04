//! Load an `.obj` model (plus its `.mtl` materials) and display it.
//!
//! `load_obj` is async and resolves textures relative to the model directory,
//! so the whole asset tree under `examples/models/` is picked up.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{components::perspective_camera::PerspectiveCamera, utils, MiniGPU};

struct ObjDemo;

impl common::AppHooks for ObjDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        // The harness is synchronous, so block on the async loader here.
        pollster::block_on(async {
            let path = std::path::Path::new("examples/models/cube/cube.obj");
            match utils::obj::load_obj(path, gpu).await {
                Ok(entity_id) => println!("loaded {} as entity {entity_id}", path.display()),
                Err(error) => eprintln!("failed to load {}: {error:?}", path.display()),
            }
        });

        let camera = gpu.scene.get_default_camera().unwrap();
        let perspective = camera.as_any().downcast_mut::<PerspectiveCamera>().unwrap();
        perspective.config.position.z = 10.0;
        camera.update_bind_group(&gpu.renderer);
    }
}

fn main() {
    common::run(common::AppConfig::new("mini_gpu — obj"), ObjDemo);
}
