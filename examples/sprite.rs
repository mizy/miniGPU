//! A camera-facing sprite, built with the `sprite_entity` helpers.
//!
//! Unlike a plane, a sprite's quad is generated in the vertex shader from a
//! single centre point, so it always faces the camera. With the default
//! `size_attenuation: true` the quad sits at the sprite's own depth, so it also
//! shrinks with distance like any other world-space object; setting
//! `size_attenuation: false` pins it to a constant screen size instead.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{
    components::{
        controller::map::MapController,
        materials::sprite::SpriteMaterialConfig,
    },
    entity::{sprite_entity, Entity},
    utils::texture::Texture,
    MiniGPU,
};
use winit::event::WindowEvent;

struct SpriteDemo {
    controller: MapController,
}

impl common::AppHooks for SpriteDemo {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);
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
        common::AppConfig::new("mini_gpu — sprite"),
        SpriteDemo {
            controller: MapController::default(),
        },
    );
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    let texture = Texture::from_bytes(
        &gpu.renderer.device,
        &gpu.renderer.queue,
        include_bytes!("./case.jpg"),
        "case.jpg",
    )
    .unwrap();

    // Sprite sizes are expressed in normalised screen units, so divide the
    // pixel size by the renderer width.
    let width = texture.size.width as f32 / gpu.config.width as f32;
    let height = texture.size.height as f32 / gpu.config.width as f32;

    let entity_id = gpu.scene.add_entity(Entity::new());
    sprite_entity::make_mesh(glam::Vec3::ZERO, &gpu.renderer, &mut gpu.scene, entity_id);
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
}
