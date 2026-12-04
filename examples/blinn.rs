//! Blinn-Phong shading with the scene's default directional light.
//!
//! Shows the two things a lit mesh needs: per-vertex normals, and a
//! [`BlinnPhongMaterial`](mini_gpu::components::materials::blinn_phong::BlinnPhongMaterial)
//! whose colour comes from `diffuse_color`.

#[path = "common/mod.rs"]
mod common;

use glam::Vec3;
use mini_gpu::{
    components::{
        controller::map::MapController,
        material::MaterialTrait,
        materials::blinn_phong::{BlinnPhongMaterial, BlinnPhongMaterialConfig},
        mesh::{Mesh, VertexFormat, VertexPositionNormal},
        perspective_camera::PerspectiveCamera,
    },
    entity::Entity,
    MiniGPU,
};
use winit::event::WindowEvent;

struct BlinnDemo {
    controller: MapController,
}

impl common::AppHooks for BlinnDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);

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
        common::AppConfig::new("mini_gpu — blinn-phong"),
        BlinnDemo {
            controller: MapController::default(),
        },
    );
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    let vertices = [
        VertexPositionNormal {
            position: [0.5, 0.5, 0.],
            normal: [0., 0., 1.],
        },
        VertexPositionNormal {
            position: [-0.5, 0.5, 0.],
            normal: [0., 0., 1.],
        },
        VertexPositionNormal {
            position: [0., 0., 0.],
            normal: [0., 0., 1.],
        },
    ];

    let mesh = Mesh::new(
        bytemuck::cast_slice(&vertices),
        vec![0, 1, 2],
        VertexFormat::PositionNormal,
        &gpu.renderer,
    );

    let material = BlinnPhongMaterial::new(
        BlinnPhongMaterialConfig {
            diffuse_color: Vec3::new(1.0, 0.0, 0.0),
            ..Default::default()
        },
        &gpu.renderer,
    );

    let entity_id = gpu.scene.add_entity(Entity::new());
    gpu.scene
        .set_entity_component::<Mesh>(entity_id, mesh, "mesh");
    gpu.scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );

    // Pull the camera back so the triangle is comfortably in frame.
    let camera = gpu.scene.get_default_camera().unwrap();
    let perspective = camera.as_any().downcast_mut::<PerspectiveCamera>().unwrap();
    perspective.config.position.z = 10.0;
    camera.update_bind_group(&gpu.renderer);
}
