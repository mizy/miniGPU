//! A 10x10 grid of textured quads drawn with a single instanced draw call.
//!
//! The material uses the instance-aware shader (`instance.wgsl`), and the
//! per-instance transforms live in an [`Instance`] component.

#[path = "common/mod.rs"]
mod common;

use std::f32::consts::PI;

use mini_gpu::{
    components::{
        controller::map::MapController,
        instance::{self, Instance},
        material::MaterialTrait,
        materials::basic::{BasicMaterial, BasicMaterialConfig},
        perspective_camera::PerspectiveCamera,
    },
    entity::Entity,
    geometry::plane::{make_plane_mesh, MakePlaneConfig},
    utils::texture::Texture,
    MiniGPU,
};
use winit::event::WindowEvent;

struct InstanceDemo {
    controller: MapController,
}

impl common::AppHooks for InstanceDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);
        self.controller.config.scale_factor = gpu.renderer.viewport.scale_factor;
        self.controller.config.width = gpu.renderer.viewport.width;
        self.controller.config.height = gpu.renderer.viewport.height;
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
        common::AppConfig::new("mini_gpu — instancing"),
        InstanceDemo {
            controller: MapController::default(),
        },
    );
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    let image = image::load_from_memory(include_bytes!("./case.jpg")).unwrap();
    let texture = Texture::from_image(
        &gpu.renderer.device,
        &gpu.renderer.queue,
        &image,
        Some("case.jpg"),
    )
    .unwrap();

    let material = BasicMaterial::new(
        BasicMaterialConfig {
            texture: Some(texture),
            shader: Some(include_str!("./instance.wgsl").to_string()),
            ..Default::default()
        },
        &gpu.renderer,
    );

    let aspect = image.width() as f32 / image.height() as f32;
    let mesh = make_plane_mesh(
        MakePlaneConfig {
            width: aspect,
            height: 1.0,
            ..Default::default()
        },
        &gpu.renderer,
    );

    let camera = gpu.scene.get_default_camera().unwrap();
    let perspective = camera.as_any().downcast_mut::<PerspectiveCamera>().unwrap();
    perspective.config.position = glam::Vec3::new(0., 0., 2.);
    camera.update_bind_group(&gpu.renderer);

    let entity_id = gpu.scene.add_entity(Entity::new());
    gpu.scene.set_entity_component(entity_id, mesh, "mesh");
    gpu.scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );

    // One transform per instance.
    let mut instance_data = Vec::new();
    for i in 0..10 {
        for j in 0..10 {
            let transform = glam::Mat4::from_scale_rotation_translation(
                glam::vec3(
                    (i + 1) as f32 / 10.,
                    (i + 1) as f32 / 10.,
                    (i + 1) as f32 / 10.,
                ),
                glam::Quat::from_euler(glam::EulerRot::XYZ, i as f32 / 10. * PI, 0., 0.),
                glam::vec3(i as f32, j as f32, 0.0),
            );
            instance_data.push(instance::InstanceData {
                data: transform.to_cols_array_2d(),
            });
        }
    }

    let instance = Instance::new(instance_data, &gpu.renderer);
    gpu.scene
        .set_entity_component(entity_id, instance, "instance");
}
