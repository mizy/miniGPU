//! Shared desktop harness for the `mini_gpu` examples.
//!
//! Every example used to hand-roll the same `winit` 0.29 boilerplate: create a
//! window, build the renderer, pump the event loop, resize the swap chain. With
//! `winit` 0.30 that boilerplate is `ApplicationHandler`-based and tedious, so
//! it lives here once.
//!
//! An example only implements [`AppHooks`]:
//!
//! ```no_run
//! #[path = "common/mod.rs"]
//! mod common;
//!
//! struct MyApp;
//!
//! impl common::AppHooks for MyApp {
//!     fn setup(&mut self, gpu: &mut MiniGPU) { /* build the scene */ }
//! }
//!
//! fn main() {
//!     common::run(common::AppConfig::new("my example"), MyApp);
//! }
//! ```

#![allow(dead_code)]

use std::sync::Arc;

use mini_gpu::{
    mini_gpu::{MiniGPU, MiniGPUConfig},
    renderer::SurfaceSource,
    system::mesh_render::MeshRender,
};
use winit::{
    application::ApplicationHandler,
    dpi::PhysicalSize,
    event::WindowEvent,
    event_loop::{ActiveEventLoop, EventLoop},
    window::{Window, WindowId},
};

/// Window description for an example.
pub struct AppConfig {
    pub title: String,
    pub width: u32,
    pub height: u32,
}

impl AppConfig {
    /// A 960x640 window with the given title.
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            title: title.into(),
            width: 960,
            height: 640,
        }
    }

    pub fn size(mut self, width: u32, height: u32) -> Self {
        self.width = width;
        self.height = height;
        self
    }
}

/// The per-example callbacks.
///
/// All three have default no-op bodies, so an example only overrides what it
/// actually needs.
pub trait AppHooks {
    /// Called once, after the device exists and the default mesh-render system
    /// is installed. Build your scene here.
    fn setup(&mut self, _gpu: &mut MiniGPU) {}

    /// Forwarded for every window event that the harness does not consume
    /// itself (everything except close / resize / redraw).
    fn event(&mut self, _event: &WindowEvent, _gpu: &mut MiniGPU) {}

    /// Called right before each frame is drawn — animate lights, step camera
    /// controllers, advance time here.
    fn update(&mut self, _gpu: &mut MiniGPU) {}
}

struct State {
    window: Arc<Window>,
    gpu: MiniGPU,
}

struct Runner<A> {
    config: AppConfig,
    app: A,
    state: Option<State>,
}

impl<A: AppHooks> ApplicationHandler for Runner<A> {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        // `resumed` can fire more than once on some platforms; the GPU state
        // must only be created once.
        if self.state.is_some() {
            return;
        }

        let attributes = Window::default_attributes()
            .with_title(self.config.title.clone())
            .with_inner_size(PhysicalSize::new(self.config.width, self.config.height));

        let window = Arc::new(
            event_loop
                .create_window(attributes)
                .expect("failed to create the example window"),
        );

        let size = window.inner_size();
        let mut gpu = pollster::block_on(MiniGPU::new(
            MiniGPUConfig::new(size.width.max(1), size.height.max(1)),
            SurfaceSource::Window(window.clone()),
        ))
        .expect("failed to initialise mini_gpu");

        // Every example wants to draw meshes.
        gpu.renderer
            .add_system("render".to_string(), Box::new(MeshRender {}));

        self.app.setup(&mut gpu);

        self.state = Some(State { window, gpu });
    }

    fn window_event(&mut self, event_loop: &ActiveEventLoop, _id: WindowId, event: WindowEvent) {
        let Some(state) = self.state.as_mut() else {
            return;
        };

        match event {
            WindowEvent::CloseRequested => event_loop.exit(),
            WindowEvent::Resized(size) => {
                // `MiniGPU::resize` also keeps the default camera's aspect ratio
                // in sync, so examples never have to touch `set_aspect`.
                state.gpu.resize(size.width, size.height);
            }
            WindowEvent::RedrawRequested => {
                self.app.update(&mut state.gpu);
                match state.gpu.render_frame() {
                    Ok(_) => {}
                    Err(error) => log::error!("render frame failed: {error:#}"),
                }
            }
            // Everything else (keyboard, mouse, wheel) goes to the example so
            // camera controllers keep working.
            other => self.app.event(&other, &mut state.gpu),
        }
    }

    fn about_to_wait(&mut self, _event_loop: &ActiveEventLoop) {
        // Free-running redraw loop: keeps animating and keeps the camera
        // controller responsive.
        if let Some(state) = self.state.as_ref() {
            state.window.request_redraw();
        }
    }
}

/// Run an example until its window is closed.
pub fn run<A: AppHooks + 'static>(config: AppConfig, app: A) {
    env_logger::init();

    let event_loop = EventLoop::new().expect("failed to create the event loop");
    let mut runner = Runner {
        config,
        app,
        state: None,
    };

    event_loop
        .run_app(&mut runner)
        .expect("event loop terminated with an error");
}
