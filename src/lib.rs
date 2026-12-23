// a principal: that the user own the user-created struct otherwise it's owned by the creater
pub mod components;
pub mod ecs;
pub mod entity;
pub mod geometry;
pub mod mini_gpu;
pub mod renderer;
pub mod scene;
pub mod system;
mod tests;
pub mod utils;

// ---- crate-root re-exports -------------------------------------------------
//
// The module tree mirrors the source layout, which reads badly from the
// outside — the engine handle would live at `mini_gpu::mini_gpu::MiniGPU`.
// Re-exporting the handful of types every application touches gives them a
// flat, obvious path instead.

pub use crate::mini_gpu::{MiniGPU, MiniGPUConfig};
pub use crate::renderer::{FrameStatus, Renderer, RendererConfig, SurfaceSource};
pub use crate::scene::Scene;
