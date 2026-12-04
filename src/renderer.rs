//! The rendering backend: device/surface ownership, frame acquisition and the
//! per-frame system pipeline.
//!
//! The engine deliberately does **not** own an event loop. Whoever drives the
//! application — `winit` on desktop, `requestAnimationFrame` in the browser —
//! calls [`Renderer::render_frame`] whenever a new frame should be produced.

use std::collections::HashMap;

use crate::{
    components::viewport::Viewport, scene::Scene, system::system::System, utils::depth_texture,
};

/// Where the engine presents its frames.
///
/// On native this wraps a `winit` window; once compiled for `wasm32` it wraps
/// the `<canvas>` element handed in from JavaScript.
pub enum SurfaceSource {
    /// A native window. Kept alive by the surface.
    #[cfg(feature = "desktop")]
    Window(std::sync::Arc<winit::window::Window>),
    /// A `<canvas>` element from the browser DOM.
    #[cfg(all(feature = "web", target_arch = "wasm32"))]
    Canvas(web_sys::HtmlCanvasElement),
}

impl SurfaceSource {
    /// Logical surface size in physical pixels.
    pub fn size(&self) -> (u32, u32) {
        match self {
            #[cfg(feature = "desktop")]
            SurfaceSource::Window(window) => {
                let size = window.inner_size();
                (size.width.max(1), size.height.max(1))
            }
            #[cfg(all(feature = "web", target_arch = "wasm32"))]
            SurfaceSource::Canvas(canvas) => {
                let dpr = web_sys::window()
                    .map(|w| w.device_pixel_ratio())
                    .unwrap_or(1.0);
                let w = canvas.width();
                let h = canvas.height();
                if w > 0 && h > 0 {
                    (w, h)
                } else {
                    // A freshly created canvas may not have its backing store
                    // sized yet — fall back to the CSS box.
                    (
                        ((canvas.client_width() as f64 * dpr) as u32).max(1),
                        ((canvas.client_height() as f64 * dpr) as u32).max(1),
                    )
                }
            }
        }
    }

    /// Ratio between physical pixels and CSS/logical pixels.
    pub fn scale_factor(&self) -> f32 {
        match self {
            #[cfg(feature = "desktop")]
            SurfaceSource::Window(window) => window.scale_factor() as f32,
            #[cfg(all(feature = "web", target_arch = "wasm32"))]
            SurfaceSource::Canvas(_) => web_sys::window()
                .map(|w| w.device_pixel_ratio() as f32)
                .unwrap_or(1.0),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RendererConfig {
    pub width: u32,
    pub height: u32,
}

impl RendererConfig {
    pub fn new(width: u32, height: u32) -> Self {
        Self {
            width: width.max(1),
            height: height.max(1),
        }
    }
}

/// What happened during a [`Renderer::render_frame`] call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FrameStatus {
    /// A frame was drawn and presented.
    Rendered,
    /// The frame was skipped (surface busy, occluded or just resized). Call
    /// again on the next tick.
    Skipped,
}

pub struct Renderer {
    pub config: RendererConfig,
    pub swapchain_format: wgpu::TextureFormat,
    pub surface_config: wgpu::SurfaceConfiguration,
    pub adapter: wgpu::Adapter,
    pub device: wgpu::Device,
    pub queue: wgpu::Queue,
    pub surface: wgpu::Surface<'static>,
    pub systems_map: HashMap<String, Box<dyn System>>,
    pub depth_texture: depth_texture::DepthTexture,
    pub viewport: Viewport,
}

impl Renderer {
    /// Create a device + surface pair and configure the swap chain.
    pub async fn new(
        config: RendererConfig,
        source: SurfaceSource,
    ) -> anyhow::Result<Renderer> {
        let config = RendererConfig::new(config.width, config.height);
        let instance = wgpu::Instance::default();

        let surface: wgpu::Surface<'static> = match source {
            #[cfg(feature = "desktop")]
            SurfaceSource::Window(window) => instance
                .create_surface(window)
                .map_err(|e| anyhow::anyhow!("failed to create surface from window: {e}"))?,
            #[cfg(all(feature = "web", target_arch = "wasm32"))]
            SurfaceSource::Canvas(canvas) => instance
                .create_surface(wgpu::SurfaceTarget::Canvas(canvas))
                .map_err(|e| anyhow::anyhow!("failed to create surface from canvas: {e}"))?,
        };

        let adapter = instance
            .request_adapter(&wgpu::RequestAdapterOptions {
                power_preference: wgpu::PowerPreference::HighPerformance,
                force_fallback_adapter: false,
                compatible_surface: Some(&surface),
                ..Default::default()
            })
            .await
            .map_err(|e| anyhow::anyhow!("failed to find a suitable adapter: {e}"))?;

        let (device, queue) = adapter
            .request_device(&wgpu::DeviceDescriptor {
                label: Some("mini_gpu device"),
                required_features: wgpu::Features::empty(),
                // WebGL2-compatible limits keep the engine runnable in every
                // browser that can present a WebGPU/WebGL2 surface.
                required_limits: wgpu::Limits::downlevel_webgl2_defaults()
                    .using_resolution(adapter.limits()),
                ..Default::default()
            })
            .await
            .map_err(|e| anyhow::anyhow!("failed to create device: {e}"))?;

        let surface_config = surface
            .get_default_config(&adapter, config.width, config.height)
            .ok_or_else(|| anyhow::anyhow!("surface is not supported by the selected adapter"))?;

        // Shading runs in linear space — textures are uploaded as
        // `Rgba8UnormSrgb`, so `textureSample` hands back linear values — which
        // means the surface has to encode back to sRGB on write. Native window
        // surfaces already default to an sRGB format; ask for it explicitly so
        // platforms that default to plain UNORM behave the same way.
        //
        // WebGPU canvas contexts cannot be configured with an `-srgb` format
        // (only `Rgba8Unorm` / `Bgra8Unorm` / `Rgba16Float`), so in the browser
        // the values land in the canvas unconverted and mid-tones read darker.
        // Fixing that properly needs an sRGB resolve pass — see the README.
        let capabilities = surface.get_capabilities(&adapter);
        let srgb_format = surface_config.format.add_srgb_suffix();
        let mut surface_config = surface_config;
        if capabilities.formats.contains(&srgb_format) {
            surface_config.format = srgb_format;
        } else {
            log::debug!(
                "surface does not offer {srgb_format:?}; keeping {:?}",
                surface_config.format
            );
        }

        let swapchain_format = surface_config.format;
        surface.configure(&device, &surface_config);

        let depth_texture = depth_texture::DepthTexture::new(
            &device,
            surface_config.width,
            surface_config.height,
            "depth_texture",
        );

        Ok(Renderer {
            viewport: Viewport::new(config.width, config.height, 1.0),
            config,
            surface_config,
            swapchain_format,
            adapter,
            surface,
            device,
            queue,
            depth_texture,
            systems_map: HashMap::new(),
        })
    }

    /// Reconfigure the swap chain for a new surface size.
    pub fn resize(&mut self, width: u32, height: u32) {
        let width = width.max(1);
        let height = height.max(1);
        if width == self.config.width && height == self.config.height {
            return;
        }
        self.config = RendererConfig::new(width, height);
        self.viewport.width = width as f32;
        self.viewport.height = height as f32;
        self.viewport.aspect = width as f32 / height as f32;
        self.surface_config.width = width;
        self.surface_config.height = height;
        // Pipelines are cached per material and depend only on formats, so they
        // survive a resize; the depth buffer does not.
        self.surface.configure(&self.device, &self.surface_config);
        self.depth_texture = depth_texture::DepthTexture::new(
            &self.device,
            width,
            height,
            "depth_texture",
        );
    }

    /// Update the logical-to-physical pixel ratio (browser zoom, DPI change).
    pub fn set_scale_factor(&mut self, scale_factor: f32) {
        self.viewport.scale_factor = scale_factor;
    }

    /// Render exactly one frame of `scene` into the swap chain.
    ///
    /// Returns [`FrameStatus::Skipped`] when the surface could not hand out a
    /// texture this tick — that is normal during resizes and when the tab is
    /// occluded, and the caller should simply try again next frame.
    pub fn render_frame(&mut self, scene: &Scene) -> anyhow::Result<FrameStatus> {
        let frame = match self.surface.get_current_texture() {
            wgpu::CurrentSurfaceTexture::Success(frame)
            | wgpu::CurrentSurfaceTexture::Suboptimal(frame) => frame,
            // The swap chain no longer matches the surface: rebuild it and let
            // the caller retry on the next tick.
            wgpu::CurrentSurfaceTexture::Outdated | wgpu::CurrentSurfaceTexture::Lost => {
                // Logged because a *persistent* Outdated is the classic silently
                // blank canvas: every frame reconfigures and is then dropped, so
                // the app looks healthy (60 fps, no error) and draws nothing.
                log::debug!("surface out of date for {}x{}; reconfiguring", self.config.width, self.config.height);
                self.surface.configure(&self.device, &self.surface_config);
                return Ok(FrameStatus::Skipped);
            }
            // Occluded / timed out: nothing to draw right now.
            wgpu::CurrentSurfaceTexture::Timeout | wgpu::CurrentSurfaceTexture::Occluded => {
                log::debug!("surface did not hand out a texture this tick (occluded or timed out)");
                return Ok(FrameStatus::Skipped);
            }
            wgpu::CurrentSurfaceTexture::Validation => {
                anyhow::bail!("surface validation error while acquiring the next texture");
            }
        };

        let view = frame
            .texture
            .create_view(&wgpu::TextureViewDescriptor::default());
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor {
                label: Some("mini_gpu frame encoder"),
            });

        for system in self.systems_map.values() {
            system.update(self, &mut encoder, &view, scene);
        }

        self.queue.submit(Some(encoder.finish()));
        self.queue.present(frame);
        Ok(FrameStatus::Rendered)
    }

    pub fn add_system(&mut self, name: String, system: Box<dyn System>) -> Option<Box<dyn System>> {
        self.systems_map.insert(name, system)
    }

    pub fn remove_system(&mut self, name: &str) -> Option<Box<dyn System>> {
        self.systems_map.remove(name)
    }
}
