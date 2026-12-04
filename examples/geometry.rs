//! A textured sphere with a light that orbits it.
//!
//! The interesting part is [`common::AppHooks::update`]: the directional
//! light's uniform is rewritten every frame, showing that lights are just
//! values you can animate.

#[path = "common/mod.rs"]
mod common;

use std::f64::consts::PI;

use mini_gpu::{
    components::{
        controller::map::MapController,
        lights::{
            directional_light::{DirectionalLight, DirectionalLightUniform},
            light::LightTrait,
        },
        material::MaterialTrait,
        materials::basic::{BasicMaterial, BasicMaterialConfig},
        mesh::Mesh,
    },
    entity::Entity,
    geometry::sphere,
    utils::texture::Texture,
    MiniGPU,
};
use winit::event::WindowEvent;

struct GeometryDemo {
    controller: MapController,
    light_index: usize,
}

impl common::AppHooks for GeometryDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);

        // A second, stronger light for this scene.
        let entity_id = gpu.scene.add_entity(Entity::new());
        let light = DirectionalLight::new(
            &gpu.renderer,
            2,
            DirectionalLightUniform {
                intensity: 1.,
                direction: [1., 1., -1.],
                color: [1., 1., 0.8, 1.0],
                ..Default::default()
            },
        );
        self.light_index = gpu.scene.set_entity_component::<Box<dyn LightTrait>>(
            entity_id,
            Box::new(light),
            "light",
        );

        self.controller.config.width = gpu.renderer.viewport.width;
        self.controller.config.height = gpu.renderer.viewport.height;
        self.controller.config.scale_factor = gpu.renderer.viewport.scale_factor;
    }

    fn event(&mut self, event: &WindowEvent, _gpu: &mut MiniGPU) {
        self.controller.process_events(event);
    }

    fn update(&mut self, gpu: &mut MiniGPU) {
        orbit_light(gpu, self.light_index);

        let camera = gpu.scene.get_default_camera().unwrap();
        self.controller.update(camera);
        camera.update_bind_group(&gpu.renderer);
    }
}

fn main() {
    common::run(
        common::AppConfig::new("mini_gpu — geometry"),
        GeometryDemo {
            controller: MapController::default(),
            light_index: 0,
        },
    );
}

/// Sweep the light around the scene once every two seconds.
fn orbit_light(gpu: &MiniGPU, light_index: usize) {
    let light_trait = gpu.scene.get_component::<Box<dyn LightTrait>>(light_index);
    let elapsed_ms = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_millis();
    let angle = (elapsed_ms as f64 / 1000.) % (2. * PI);

    if let Some(light) = light_trait.as_any_mut().downcast_mut::<DirectionalLight>() {
        light.uniform.direction = [angle.sin() as f32, 0.4, angle.cos() as f32];
        light.update_buffer(&gpu.renderer);
    }
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    let mesh = sphere::make_sphere_mesh(
        sphere::MakeSphereConfig {
            width_segments: 64,
            height_segments: 64,
            ..Default::default()
        },
        &gpu.renderer,
    );

    let texture = Texture::from_bytes(
        &gpu.renderer.device,
        &gpu.renderer.queue,
        include_bytes!("./case.jpg"),
        "case.jpg",
    )
    .unwrap();

    let material = Box::new(BasicMaterial::new(
        BasicMaterialConfig {
            shader: Some(include_str!("./geometry.wgsl").to_string()),
            texture: Some(texture),
            ..Default::default()
        },
        &gpu.renderer,
    ));

    let entity_id = gpu.scene.add_entity(Entity::new());
    gpu.scene
        .set_entity_component::<Mesh>(entity_id, mesh, "mesh");
    gpu.scene
        .set_entity_component::<Box<dyn MaterialTrait>>(entity_id, material, "material");
}
