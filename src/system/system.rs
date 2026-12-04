use crate::{renderer::Renderer, scene::Scene};

/// A unit of per-frame work (render passes, compute dispatches, ...).
///
/// Systems run in insertion order inside a single command encoder that the
/// renderer submits once per frame.
pub trait System {
    fn update(
        &self,
        renderer: &Renderer,
        encoder: &mut wgpu::CommandEncoder,
        view: &wgpu::TextureView,
        scene: &Scene,
    );
}
