//! The top-level engine handle.
//!
//! [`MiniGPU`] bundles the device/surface ([`Renderer`]) together with a
//! [`Scene`] that already contains a default perspective camera and a default
//! directional light, so the first frame renders with zero extra setup.

use crate::{
    renderer::{FrameStatus, Renderer, RendererConfig, SurfaceSource},
    scene,
};

pub struct MiniGPU {
    pub config: MiniGPUConfig,
    pub renderer: Renderer,
    pub scene: scene::Scene,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MiniGPUConfig {
    pub width: u32,
    pub height: u32,
}

impl MiniGPUConfig {
    pub fn new(width: u32, height: u32) -> Self {
        Self { width, height }
    }
}

impl MiniGPU {
    /// Boot the engine against `source`, creating a scene with a default
    /// camera and light.
    pub async fn new(config: MiniGPUConfig, source: SurfaceSource) -> anyhow::Result<MiniGPU> {
        let renderer = Renderer::new(
            RendererConfig::new(config.width, config.height),
            source,
        )
        .await?;
        let mut scene = scene::Scene::new();
        scene.add_default_camera(&renderer);
        scene.add_default_directional_light(&renderer);
        Ok(MiniGPU {
            config,
            renderer,
            scene,
        })
    }

    /// Draw and present a single frame.
    pub fn render_frame(&mut self) -> anyhow::Result<FrameStatus> {
        self.renderer.render_frame(&self.scene)
    }

    /// Resize the surface and keep the default camera's aspect ratio in sync.
    pub fn resize(&mut self, width: u32, height: u32) {
        self.renderer.resize(width, height);
        self.config = MiniGPUConfig::new(self.renderer.config.width, self.renderer.config.height);
        if let Some(camera) = self.scene.get_default_camera() {
            camera.set_aspect(
                self.renderer.config.width as f32 / self.renderer.config.height as f32,
                &self.renderer,
            );
        }
    }

    pub fn get_default_scene(&mut self) -> &scene::Scene {
        &self.scene
    }
}
