//! Load a JPEG from disk, upload it as a texture and draw it on a plane.
//!
//! Demonstrates `Texture::from_image` plus a plane sized to the image's aspect
//! ratio so the picture is not stretched.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{
    components::{
        material::MaterialTrait,
        materials::basic::{BasicMaterial, BasicMaterialConfig},
        perspective_camera::PerspectiveCamera,
    },
    entity::Entity,
    geometry::plane::{make_plane_mesh, MakePlaneConfig},
    utils::texture::Texture,
    MiniGPU,
};

struct TexturedPlane;

impl common::AppHooks for TexturedPlane {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);
    }
}

fn main() {
    common::run(
        common::AppConfig::new("mini_gpu — image"),
        TexturedPlane,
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
            ..Default::default()
        },
        &gpu.renderer,
    );

    // Square pixels: match the plane to the image's aspect ratio.
    let aspect = image.width() as f32 / image.height() as f32;
    let mesh = make_plane_mesh(
        MakePlaneConfig {
            width: aspect,
            height: 1.0,
            ..Default::default()
        },
        &gpu.renderer,
    );

    let entity_id = gpu.scene.add_entity(Entity::new());
    gpu.scene
        .set_entity_component(entity_id, mesh, "mesh");
    gpu.scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );

    let camera = gpu.scene.get_default_camera().unwrap();
    let perspective = camera.as_any().downcast_mut::<PerspectiveCamera>().unwrap();
    perspective.config.position = glam::Vec3::new(0., 0., 2.);
    camera.update_bind_group(&gpu.renderer);

    println!("image is {}x{}", image.width(), image.height());
}
