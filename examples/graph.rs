//! A 2D "graph" scene: sprites and lines under an orthographic camera.
//!
//! Orthographic projection means world units map straight to screen, which is
//! what chart-like views want. The default perspective camera is swapped out
//! with `utils::camera::default_orthographic_camera`.

#[path = "common/mod.rs"]
mod common;

use image::{ImageBuffer, Rgba};
use mini_gpu::{
    components::{controller::map::MapController, materials::sprite::SpriteMaterialConfig},
    entity::{mesh_line, sprite_entity, Entity},
    utils::{camera, texture::Texture},
    MiniGPU,
};
use winit::event::WindowEvent;

struct GraphDemo {
    controller: MapController,
}

impl common::AppHooks for GraphDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);

        // Replace the perspective camera with an orthographic one.
        camera::default_orthographic_camera(gpu);

        self.controller.config.pan_speed = 0.007;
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
        common::AppConfig::new("mini_gpu — graph"),
        GraphDemo {
            controller: MapController::default(),
        },
    );
}

/// A flat colour, generated in memory — no file needed.
fn create_solid_color_image(width: u32, height: u32, color: [u8; 4]) -> image::DynamicImage {
    let buffer = ImageBuffer::from_fn(width, height, |_, _| Rgba(color));
    image::DynamicImage::ImageRgba8(buffer)
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    // --- sprite -----------------------------------------------------------------
    let entity_id = gpu.scene.add_entity(Entity::new());
    sprite_entity::make_mesh(glam::Vec3::ZERO, &gpu.renderer, &mut gpu.scene, entity_id);

    let image = create_solid_color_image(256, 256, [255, 0, 0, 255]);
    let texture = Texture::from_image(
        &gpu.renderer.device,
        &gpu.renderer.queue,
        &image,
        Some("generated red"),
    )
    .unwrap();

    let width = texture.size.width as f32 / gpu.config.width as f32;
    let height = texture.size.height as f32 / gpu.config.width as f32;
    sprite_entity::make_material(
        &gpu.renderer,
        &mut gpu.scene,
        SpriteMaterialConfig {
            width,
            height,
            radial: true,
            texture: Some(texture),
            ..Default::default()
        },
        entity_id,
    );

    // --- second sprite, sharing the first one's material -------------------------
    let material_index = gpu.scene.get_entity_component_index(entity_id, "material");
    let entity_id2 = gpu.scene.add_entity(Entity::new());
    sprite_entity::make_mesh(
        glam::Vec3::new(1.0, 0.0, 0.0),
        &gpu.renderer,
        &mut gpu.scene,
        entity_id2,
    );
    gpu.scene
        .set_entity_component_index(entity_id2, material_index, "material");

    // --- line --------------------------------------------------------------------
    let entity_line_id = gpu.scene.add_entity(Entity::new());
    mesh_line::make_mesh(
        &vec![
            glam::Vec3::new(0.1, 0.0, 0.0),
            glam::Vec3::new(0.9, 0.0, 0.0),
        ],
        60.0 / gpu.config.width as f32,
        &gpu.renderer,
        &mut gpu.scene,
        entity_line_id,
    );
    mesh_line::make_material(
        &gpu.renderer,
        &mut gpu.scene,
        vec![1.0, 1.0, 1.0, 1.0],
        entity_line_id,
    );
}
