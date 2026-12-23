//! Typed entity storage, hierarchical transforms and shared GPU resources.
use crate::renderer;
pub mod component_storage;
pub mod components {
    pub mod camera;
    #[cfg(feature = "desktop")]
    pub mod controller;
    pub mod instance;
    pub mod lights;
    pub mod mesh_renderer;
    pub mod transform;
}
pub mod entity;
pub mod resources {
    pub mod env_bind_group_manager;
    pub mod mesh;
    pub mod resource_manager;
    pub use crate::components::material;
}
pub mod system;
pub mod world;
pub use entity::Entity;
pub use world::World;

#[cfg(test)]
mod tests {
    use super::{
        components::transform::Transform,
        system::{hierarchy::HierarchySystem, transform::TransformSystem},
        World,
    };
    use glam::Vec3;

    #[test]
    fn reparent_reject_cycle_and_detach_on_removal() {
        let mut world = World::new();
        let [a, b, c] = std::array::from_fn(|_| world.create_entity());
        for (id, v) in [(a, Vec3::X), (b, Vec3::Y), (c, Vec3::Z)] {
            world.add_component(id, Transform::from_translation(v));
        }
        let h = HierarchySystem::new();
        h.add_child(&mut world, a, c);
        h.add_child(&mut world, b, c);
        h.add_child(&mut world, c, b);
        assert!(h.get_descendants(&world, a).is_empty());
        assert_eq!(h.get_path_to_root(&world, c), [b, c]);
        TransformSystem::new().update(&mut world);
        let position = |w: &World| {
            w.get_component::<Transform>(c)
                .unwrap()
                .get_world_matrix()
                .transform_point3(Vec3::ZERO)
        };
        assert_eq!(position(&world), Vec3::Y + Vec3::Z);
        world.remove_entity(b);
        TransformSystem::new().update(&mut world);
        assert_eq!(position(&world), Vec3::Z);
        assert!(!world.has_component::<Transform>(b));
    }

    #[test]
    fn replace_and_swap_remove_preserve_other_components() {
        let mut w = World::new();
        let a = w.create_entity();
        let b = w.create_entity();
        w.add_component(a, 1u32);
        w.add_component(b, 2u32);
        w.add_component(a, 3u32);
        assert_eq!(w.remove_component::<u32>(a), Some(3));
        assert_eq!(w.get_component::<u32>(b), Some(&2));
        assert!(w
            .resource_manager()
            .get_buffer_layout_by_name("instance")
            .is_some());
    }
}
