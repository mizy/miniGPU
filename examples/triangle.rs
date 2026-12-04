//! A single triangle with a hand-written WGSL shader and a uniform colour.
//!
//! The two triangles share one material: the second entity is pointed at the
//! first one's material index instead of building a duplicate pipeline.

#[path = "common/mod.rs"]
mod common;

use mini_gpu::{
    components::{
        material::{Material, MaterialConfig, MaterialTrait},
        mesh::Mesh,
    },
    entity::Entity,
    MiniGPU,
};

struct Triangle;

impl common::AppHooks for Triangle {
    fn setup(&mut self, gpu: &mut MiniGPU) {
        make_test_mesh(gpu);
    }
}

fn main() {
    common::run(common::AppConfig::new("mini_gpu — triangle"), Triangle);
}

fn make_test_mesh(gpu: &mut MiniGPU) {
    let mesh = Mesh::new_position_only(
        vec![0.5, 0.5, 0., -0.5, 0.5, 0., 0., 0., 0.],
        vec![0, 1, 2],
        &gpu.renderer,
    );
    let material = Material::new(
        MaterialConfig {
            shader: include_str!("./triangle.wgsl").to_string(),
            topology: wgpu::PrimitiveTopology::TriangleList,
            uniforms: vec![1., 0., 0.5, 1.],
        },
        &gpu.renderer,
    );

    let entity_id = gpu.scene.add_entity(Entity::new());
    gpu.scene
        .set_entity_component::<Mesh>(entity_id, mesh, "mesh");
    let material_index = gpu.scene.set_entity_component::<Box<dyn MaterialTrait>>(
        entity_id,
        Box::new(material),
        "material",
    );

    // Second triangle, reusing the material above.
    let mesh_2 = Mesh::new_position_only(
        vec![-1., -1., 1., 1., 1., 0., 1., -1., 1.],
        vec![0, 1, 2],
        &gpu.renderer,
    );
    let entity_3 = gpu.scene.add_entity(Entity::new());
    gpu.scene
        .set_entity_component::<Mesh>(entity_3, mesh_2, "mesh");
    gpu.scene
        .set_entity_component_index(entity_3, material_index, "material");
}
