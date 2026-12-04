pub mod axis;
pub mod camera;
pub mod depth_texture;
#[cfg(feature = "assets-gltf")]
pub mod gltf;
#[cfg(feature = "assets-obj")]
pub mod obj; // i need a group first, so i can pack the meshes into a group
pub mod resource;
pub mod texture;
