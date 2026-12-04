//! `mini_gpu_web` — the JavaScript-facing WebGPU renderer.
//!
//! The engine owns no event loop. JavaScript drives the frame loop with
//! `requestAnimationFrame` and calls [`Engine::renderFrame`], which keeps the
//! library composable: it can live inside a React component, a Svelte store, a
//! game loop, or a plain `<script type="module">`.
//!
//! Everything is exposed through flat, WASM-friendly methods so the generated
//! TypeScript definitions stay pleasant to use — no `any`, no `JsValue` in
//! signatures, no wrappers to write by hand.
//!
//! ```js
//! import init, { Engine } from "mini_gpu_web";
//!
//! await init();
//!
//! const engine = await Engine.createOnCanvasId("viewport");
//! engine.setBackground(0.05, 0.06, 0.09, 1);
//! engine.setCameraPosition(0, 2, 6);
//! engine.setCameraTarget(0, 0, 0);
//!
//! engine.addMesh(
//!   new Float32Array([0, 0.6, 0, -0.5, -0.4, 0, 0.5, -0.4, 0]),
//!   new Uint32Array([0, 1, 2]),
//!   1, 0.35, 0.2, 1,
//! );
//!
//! const pixels = await Engine.fetchImagePixels("/logo.png");
//! engine.addSpriteFromPixels(
//!   1.5, 0, 0, 1,
//!   pixels.width, pixels.height, pixels.rgba,
//! );
//!
//! function frame() {
//!   engine.renderFrame();
//!   requestAnimationFrame(frame);
//! }
//! requestAnimationFrame(frame);
//! ```
//!
//! ## Why loading and adding are separate
//!
//! Fetching an image is asynchronous, adding it to the scene is not. Rather
//! than hide that behind an `async` method that holds a mutable borrow of the
//! engine across an `await` — which lets JavaScript re-enter the engine in the
//! meantime — the two steps stay explicit:
//! [`Engine::fetch_image_pixels`] returns plain pixels, and
//! [`Engine::add_sprite_from_pixels`] uploads them. As a bonus the pixels can be
//! cached and reused for any number of sprites.

mod compute;
mod engine;
mod image;
mod logging;
mod scene_api;

pub use compute::run_compute_demo;
pub use engine::{Engine, ImagePixels};
pub use logging::set_level as set_log_level;
