//! The `Engine` class exported to JavaScript.

use glam::Vec3;
use mini_gpu::{
    components::perspective_camera::CameraTrait,
    entity::Entity,
    mini_gpu::{MiniGPU, MiniGPUConfig},
    renderer::{FrameStatus, SurfaceSource},
    system::mesh_render::MeshRender,
    utils::texture::Texture,
};
use wasm_bindgen::prelude::*;

use crate::image;
use crate::scene_api;

/// Raw, decoded RGBA8 pixels ready to be handed to the GPU.
///
/// Produced by [`Engine::fetch_image_pixels`] / [`Engine::decode_image_pixels`].
/// The object owns its bytes, so it can be cached on the JavaScript side and
/// reused for as many sprites as you like.
#[wasm_bindgen]
pub struct ImagePixels {
    width: u32,
    height: u32,
    rgba: Vec<u8>,
}

#[wasm_bindgen]
impl ImagePixels {
    /// Image width in pixels.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.width
    }

    /// Image height in pixels.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.height
    }

    /// Tightly packed RGBA8 data, `width * height * 4` bytes.
    ///
    /// Returns a copy; store it in a variable if you need it more than once.
    #[wasm_bindgen(getter)]
    pub fn rgba(&self) -> Vec<u8> {
        self.rgba.clone()
    }

    /// Aspect ratio (`width / height`), the usual value for a sprite's width.
    #[wasm_bindgen(getter)]
    pub fn aspect(&self) -> f64 {
        if self.height == 0 {
            1.0
        } else {
            self.width as f64 / self.height as f64
        }
    }
}

/// The JavaScript entry point.
///
/// The engine never takes over the event loop: call [`Engine::render_frame`]
/// from your own `requestAnimationFrame` loop.
#[wasm_bindgen]
pub struct Engine {
    inner: MiniGPU,
    canvas: web_sys::HtmlCanvasElement,
    textures: Vec<Texture>,
    frames_rendered: u64,
    auto_resize: bool,
    last_error: Option<String>,
}

#[wasm_bindgen]
impl Engine {
    /// Boot the engine on an existing `<canvas>` element.
    #[wasm_bindgen(js_name = createOnCanvas)]
    pub async fn create_on_canvas(canvas: web_sys::HtmlCanvasElement) -> Result<Engine, JsValue> {
        Engine::boot(canvas).await
    }

    /// Boot the engine on `<canvas id="...">`, looked up in the document.
    #[wasm_bindgen(js_name = createOnCanvasId)]
    pub async fn create_on_canvas_id(id: &str) -> Result<Engine, JsValue> {
        Engine::boot(resolve_canvas_id(id)?).await
    }

    /// Boot the engine on a new full-window canvas appended to `<body>`.
    ///
    /// Handy for demos and full-screen tools where the canvas is the whole
    /// page. Give it a CSS class of your own if you need to style it.
    #[wasm_bindgen(js_name = createFullWindow)]
    pub async fn create_full_window() -> Result<Engine, JsValue> {
        let canvas = create_full_window_canvas()?;
        Engine::boot(canvas).await
    }

    /// `true` when the browser exposes WebGPU (`navigator.gpu`).
    #[wasm_bindgen(js_name = isWebGpuAvailable)]
    pub fn is_web_gpu_available() -> bool {
        web_sys::window()
            .map(|w| js_sys::Reflect::has(&w.navigator(), &JsValue::from_str("gpu")).unwrap_or(false))
            .unwrap_or(false)
    }

    /// Set how much the engine writes to the browser console.
    ///
    /// One of `"off"`, `"error"`, `"warn"` (the default), `"info"` or
    /// `"debug"`. Anything unrecognised is treated as `"debug"`.
    ///
    /// Worth reaching for when a canvas stays blank: at `"debug"` the renderer
    /// narrates the surface handshake (including *why* a frame was skipped),
    /// which is otherwise indistinguishable from a frame that drew nothing.
    #[wasm_bindgen(js_name = setLogLevel)]
    pub fn set_log_level(level: &str) {
        crate::logging::set_level(level);
    }

    /// Fetch a URL and decode it into RGBA8 pixels.
    ///
    /// Decoding happens in the browser, so every format it understands works
    /// (PNG, JPEG, WebP, AVIF…) and the wasm module stays free of image codecs.
    #[wasm_bindgen(js_name = fetchImagePixels)]
    pub async fn fetch_image_pixels(url: &str) -> Result<ImagePixels, JsValue> {
        image::fetch_rgba(url).await.map(Into::into)
    }

    /// Decode encoded image bytes (PNG/JPEG/WebP/…) into RGBA8 pixels.
    ///
    /// Use this when the bytes came from somewhere other than `fetch` — a
    /// `<input type="file">`, IndexedDB, a WebSocket…
    #[wasm_bindgen(js_name = decodeImagePixels)]
    pub async fn decode_image_pixels(bytes: &[u8]) -> Result<ImagePixels, JsValue> {
        image::decode_encoded(bytes).await.map(Into::into)
    }

    /// Draw and present one frame.
    ///
    /// Returns `false` when no frame could be acquired (tab hidden, surface
    /// busy, mid-resize) — just try again next tick. A hard failure (device
    /// lost, validation error) is also reported as `false`, but the reason is
    /// kept in [`Engine::last_error`].
    #[wasm_bindgen(js_name = renderFrame)]
    pub fn render_frame(&mut self) -> bool {
        if self.auto_resize {
            self.sync_canvas_size();
        }
        match self.inner.render_frame() {
            Ok(FrameStatus::Rendered) => {
                self.frames_rendered += 1;
                self.last_error = None;
                true
            }
            Ok(FrameStatus::Skipped) => false,
            Err(e) => {
                let message = format!("{e:#}");
                log::error!("renderFrame failed: {message}");
                self.last_error = Some(message);
                false
            }
        }
    }

    /// The most recent fatal error message, or `undefined` after a good frame.
    ///
    /// Lets `renderFrame()` stay exception-free for the animation loop while
    /// still surfacing real breakage.
    #[wasm_bindgen(getter, js_name = lastError)]
    pub fn last_error(&self) -> Option<String> {
        self.last_error.clone()
    }

    /// Resize the render target (usually handled automatically from the canvas
    /// backing store).
    pub fn resize(&mut self, width: u32, height: u32) {
        self.inner.resize(width, height);
    }

    /// Resize the canvas backing store to match its CSS box times the device
    /// pixel ratio. Call this from a `resize` listener when `autoResize` is off.
    #[wasm_bindgen(js_name = fitToDisplaySize)]
    pub fn fit_to_display_size(&mut self) {
        fit_canvas_to_display(&self.canvas);
        self.sync_canvas_size();
    }

    /// Whether the canvas backing store is kept in sync with its CSS box on
    /// every frame. Defaults to `true`.
    #[wasm_bindgen(getter, js_name = autoResize)]
    pub fn auto_resize(&self) -> bool {
        self.auto_resize
    }

    #[wasm_bindgen(setter, js_name = autoResize)]
    pub fn set_auto_resize(&mut self, value: bool) {
        self.auto_resize = value;
    }

    /// Renderer width in physical pixels.
    #[wasm_bindgen(getter)]
    pub fn width(&self) -> u32 {
        self.inner.renderer.config.width
    }

    /// Renderer height in physical pixels.
    #[wasm_bindgen(getter)]
    pub fn height(&self) -> u32 {
        self.inner.renderer.config.height
    }

    /// Number of frames presented so far.
    ///
    /// Returned as a `number` (not a `BigInt`) so it prints and compares
    /// naturally in JavaScript; the counter resets if the engine is dropped.
    #[wasm_bindgen(getter, js_name = frameCount)]
    pub fn frame_count(&self) -> f64 {
        self.frames_rendered as f64
    }

    /// Swap chain format, e.g. `"Bgra8UnormSrgb"`.
    #[wasm_bindgen(getter, js_name = surfaceFormat)]
    pub fn surface_format(&self) -> String {
        format!("{:?}", self.inner.renderer.swapchain_format)
    }

    /// Human readable adapter description.
    ///
    /// WebGPU deliberately hides the GPU model, so on the web this is the
    /// device class plus the backend (e.g. `"IntegratedGpu · BrowserWebGpu"`).
    /// On native the real adapter name leads.
    #[wasm_bindgen(getter)]
    pub fn adapter(&self) -> String {
        let info = self.inner.renderer.adapter.get_info();
        let mut parts: Vec<String> = Vec::with_capacity(3);

        let name = info.name.trim();
        if !name.is_empty() {
            parts.push(name.to_string());
        }
        parts.push(format!("{:?}", info.device_type));
        parts.push(format!("{:?}", info.backend));

        parts.join(" · ")
    }

    /// Backend in use, e.g. `"BrowserWebGpu"` or `"Metal"`.
    #[wasm_bindgen(getter)]
    pub fn backend(&self) -> String {
        format!("{:?}", self.inner.renderer.adapter.get_info().backend)
    }

    // ---------------------------------------------------------------- scene

    /// Clear colour, components in `0..=1`.
    #[wasm_bindgen(js_name = setBackground)]
    pub fn set_background(&mut self, r: f64, g: f64, b: f64, a: f64) {
        self.inner.scene.background_color = wgpu::Color { r, g, b, a };
    }

    /// Delete an entity created by one of the `add*` methods.
    #[wasm_bindgen(js_name = removeEntity)]
    pub fn remove_entity(&mut self, entity_id: usize) -> bool {
        if entity_id >= self.inner.scene.entities.len() {
            return false;
        }
        // Keep entity indices stable: the scene indexes entities by position,
        // so removing in place would shift every later entity.
        self.inner.scene.entities[entity_id] = Entity::new();
        true
    }

    // --------------------------------------------------------------- camera

    #[wasm_bindgen(js_name = setCameraPosition)]
    pub fn set_camera_position(&mut self, x: f32, y: f32, z: f32) {
        if let Err(error) = scene_api::set_default_camera_position(
            &self.inner.scene,
            &self.inner.renderer,
            Vec3::new(x, y, z),
        ) {
            log::warn!("setCameraPosition: {error}");
        }
    }

    #[wasm_bindgen(js_name = cameraPosition)]
    pub fn camera_position(&self) -> Vec<f32> {
        scene_api::default_camera_position(&self.inner.scene, &self.inner.renderer)
            .map(|position| position.to_array().to_vec())
            .unwrap_or_else(|| vec![0.0, 0.0, 0.0])
    }

    #[wasm_bindgen(js_name = setCameraTarget)]
    pub fn set_camera_target(&mut self, x: f32, y: f32, z: f32) {
        if let Err(error) = scene_api::set_default_camera_target(
            &self.inner.scene,
            &self.inner.renderer,
            Vec3::new(x, y, z),
        ) {
            log::warn!("setCameraTarget: {error}");
        }
    }

    #[wasm_bindgen(js_name = setCameraFov)]
    pub fn set_camera_fov(&mut self, degrees: f32) {
        if !(degrees.is_finite() && degrees > 0.0 && degrees < 180.0) {
            log::warn!("setCameraFov: {degrees} is not a sane field of view");
            return;
        }
        if self.update_camera(|camera| camera.config.fov = degrees).is_none() {
            log::warn!(
                "setCameraFov: the default camera is {} — FOV only applies to a perspective camera",
                self.camera_projection()
            );
        }
    }

    #[wasm_bindgen(js_name = setCameraClip)]
    pub fn set_camera_clip(&mut self, near: f32, far: f32) {
        let applied = scene_api::with_default_camera_any_mut(
            &self.inner.scene,
            &self.inner.renderer,
            |camera| {
                if let Some(perspective) = camera
                    .as_any()
                    .downcast_mut::<mini_gpu::components::perspective_camera::PerspectiveCamera>()
                {
                    perspective.config.near = near;
                    perspective.config.far = far;
                    return true;
                }
                if let Some(orthographic) = camera
                    .as_any()
                    .downcast_mut::<mini_gpu::components::orthographic_camera::OrthographicCamera>()
                {
                    orthographic.config.near = near;
                    orthographic.config.far = far;
                    return true;
                }
                false
            },
        );

        if applied == Some(false) {
            log::warn!("setCameraClip: unrecognised camera type");
        }
    }

    /// Replace the default camera with an orthographic one.
    ///
    /// `width` is the visible world width; world units then map straight to
    /// screen. This is a *replacement*, not a second camera — see the note in
    /// `scene_api::use_orthographic_camera`.
    #[wasm_bindgen(js_name = setCameraOrthographic)]
    pub fn set_camera_orthographic(&mut self, width: f32) -> Result<(), JsValue> {
        let aspect = self.viewport_aspect();
        scene_api::use_orthographic_camera(&mut self.inner.scene, &self.inner.renderer, width, aspect)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// Replace the default camera with a perspective one of the given FOV.
    ///
    /// The default camera already is perspective, so this is for swapping back
    /// after [`Engine::set_camera_orthographic`].
    #[wasm_bindgen(js_name = setCameraPerspective)]
    pub fn set_camera_perspective(&mut self, fov: f32) -> Result<(), JsValue> {
        let aspect = self.viewport_aspect();
        scene_api::use_perspective_camera(&mut self.inner.scene, &self.inner.renderer, fov, aspect)
            .map_err(|e| JsValue::from_str(&e))
    }

    /// `"perspective"`, `"orthographic"` or `"none"` if the scene lost its camera.
    #[wasm_bindgen(getter, js_name = cameraProjection)]
    pub fn camera_projection(&self) -> String {
        scene_api::camera_projection_name(&self.inner.scene, &self.inner.renderer)
    }

    /// Zoom an orthographic camera; a no-op for perspective.
    #[wasm_bindgen(js_name = setCameraZoom)]
    pub fn set_camera_zoom(&mut self, zoom: f32) {
        if !(zoom.is_finite() && zoom > 0.0) {
            log::warn!("ignoring non-positive zoom {zoom}");
            return;
        }

        let Some(entity_id) = self.inner.scene.default_camera else {
            return;
        };
        let Some(entity) = self.inner.scene.entities.get(entity_id) else {
            return;
        };
        if !entity.has_component("camera") {
            return;
        }

        let camera = self
            .inner
            .scene
            .get_entity_component_mut::<Box<dyn mini_gpu::components::perspective_camera::CameraTrait>>(
                entity, "camera",
            );
        if let Some(orthographic) = camera
            .as_any()
            .downcast_mut::<mini_gpu::components::orthographic_camera::OrthographicCamera>()
        {
            orthographic.set_zoom(zoom);
            orthographic.update_bind_group(&self.inner.renderer);
        }
    }

    // -------------------------------------------------------------- sprites

    /// Add a sprite with the built-in 1×1 white texture.
    ///
    /// A sprite is a camera-facing quad generated in the vertex shader from a
    /// single centre point, so it is a billboard by construction — there is no
    /// rotation to set.
    ///
    /// Two things about `size` are worth knowing before you pick one:
    ///
    /// * It is in **view-space units**, i.e. the same units as the camera's
    ///   distance. It is not a fraction of the viewport.
    /// * The default sprite material attenuates with distance, so a sprite at
    ///   `z = -20` looks a fifth the size of one at `z = -4`.
    ///
    /// The quad is then masked to a disc: `sprite.wgsl` computes a radial SDF
    /// and discards outside it, so a "white square" comes out as a white circle
    /// roughly `0.95 × size` across. That is unconditional — there is no flag to
    /// get the square corners back.
    #[wasm_bindgen(js_name = addSprite)]
    pub fn add_sprite(&mut self, x: f32, y: f32, z: f32, size: f32) -> Result<usize, JsValue> {
        let texture = self.default_texture()?;
        self.spawn_sprite(Vec3::new(x, y, z), size, size, texture)
    }

    /// Add a sprite backed by a texture decoded from `rgba` (length must be
    /// `width * height * 4`).
    ///
    /// Pair this with [`Engine::fetch_image_pixels`] or
    /// [`Engine::decode_image_pixels`]:
    ///
    /// ```js
    /// const pixels = await Engine.fetchImagePixels("/logo.png");
    /// const id = engine.addSpriteFromPixels(0, 0, 0, 1.5,
    ///                                       pixels.width, pixels.height, pixels.rgba);
    /// ```
    ///
    /// `size` is the square quad's extent in view-space units, and the disc mask
    /// described on [`Engine::add_sprite`] applies here too — so a sprite is a
    /// circular window onto your texture, not a rectangle. Use a mesh for
    /// rectangular images.
    #[wasm_bindgen(js_name = addSpriteFromPixels)]
    pub fn add_sprite_from_pixels(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        size: f32,
        width: u32,
        height: u32,
        rgba: &[u8],
    ) -> Result<usize, JsValue> {
        let texture = self.texture_from_pixels(width, height, rgba, "sprite texture")?;
        self.spawn_sprite(Vec3::new(x, y, z), size, size, texture)
    }

    /// Move a sprite (or any position-only mesh).
    #[wasm_bindgen(js_name = setSpritePosition)]
    pub fn set_sprite_position(
        &mut self,
        entity_id: usize,
        x: f32,
        y: f32,
        z: f32,
    ) -> Result<(), JsValue> {
        scene_api::set_mesh_position(
            &self.inner.scene,
            &self.inner.renderer.queue,
            entity_id,
            Vec3::new(x, y, z),
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Resize a live sprite (`size` is in world units).
    #[wasm_bindgen(js_name = setSpriteSize)]
    pub fn set_sprite_size(&mut self, entity_id: usize, size: f32) -> Result<(), JsValue> {
        scene_api::set_sprite_size(
            &self.inner.scene,
            &self.inner.renderer.queue,
            entity_id,
            size,
            size,
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    // --------------------------------------------------------------- meshes

    /// Add an unlit, solid-coloured triangle mesh.
    /// `positions` is a flat `xyz` array, `indices` indexes into it.
    #[wasm_bindgen(js_name = addMesh)]
    pub fn add_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> Result<usize, JsValue> {
        scene_api::create_colored_mesh(
            &mut self.inner.scene,
            &self.inner.renderer,
            positions,
            indices,
            [r, g, b, a],
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Add a Blinn-Phong shaded mesh.
    ///
    /// `positions` is a flat `xyz` array, `normals` must match it in length, and
    /// the scene's default directional light does the shading.
    #[wasm_bindgen(js_name = addLitMesh)]
    pub fn add_lit_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        normals: &[f32],
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> Result<usize, JsValue> {
        scene_api::create_lit_mesh(
            &mut self.inner.scene,
            &self.inner.renderer,
            positions,
            indices,
            normals,
            [r, g, b, a],
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Add a textured mesh.
    ///
    /// `positions` is a flat `xyz` array, `indices` indexes into it, and `uvs` is
    /// a flat `uv` array with two components per vertex. The mesh is drawn with
    /// the built-in basic material, which samples the texture and nothing else —
    /// no lighting.
    #[wasm_bindgen(js_name = addTexturedMesh)]
    pub fn add_textured_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        uvs: &[f32],
        texture_width: u32,
        texture_height: u32,
        rgba: &[u8],
    ) -> Result<usize, JsValue> {
        let texture = self.texture_from_pixels(texture_width, texture_height, rgba, "mesh texture")?;
        scene_api::create_textured_mesh(
            &mut self.inner.scene,
            &self.inner.renderer,
            positions,
            indices,
            uvs,
            texture,
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Add a mesh drawn by your own WGSL.
    ///
    /// The source goes through the engine's preprocessor, so `#include
    /// <CameraUniform>` and `#define` / `#ifdef` work. `uniforms` is a flat
    /// `f32` array written to the material's group-0 uniform buffer.
    ///
    /// ```js
    /// const id = engine.addShaderMesh(positions, indices, `
    ///   @group(0) @binding(0) var<uniform> tint: vec4<f32>;
    ///   @vertex fn vs_main(@location(0) pos: vec3f) -> @builtin(position) vec4f {
    ///     return vec4f(pos, 1.0);
    ///   }
    ///   @fragment fn fs_main() -> @location(0) vec4f { return tint; }
    /// `, [1, 0.4, 0.2, 1]);
    /// ```
    ///
    /// `vs_main` / `fs_main` are the entry points, and the mesh's vertex buffer
    /// is bound at slot 0 with position at `@location(0)`.
    #[wasm_bindgen(js_name = addShaderMesh)]
    pub fn add_shader_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        wgsl: &str,
        uniforms: &[f32],
    ) -> Result<usize, JsValue> {
        scene_api::create_shader_mesh(
            &mut self.inner.scene,
            &self.inner.renderer,
            positions,
            indices,
            wgsl,
            uniforms,
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Add a textured mesh drawn once per transform, in a single draw call.
    ///
    /// `transforms` is a flat array of **column-major** `mat4`s, 16 floats per
    /// instance. [`Engine.composeTransform`] builds one without hand-writing
    /// matrix elements.
    #[wasm_bindgen(js_name = addInstancedMesh)]
    pub fn add_instanced_mesh(
        &mut self,
        positions: &[f32],
        indices: &[u32],
        uvs: &[f32],
        texture_width: u32,
        texture_height: u32,
        rgba: &[u8],
        transforms: &[f32],
    ) -> Result<usize, JsValue> {
        let texture = self.texture_from_pixels(texture_width, texture_height, rgba, "instance texture")?;
        scene_api::create_instanced_mesh(
            &mut self.inner.scene,
            &self.inner.renderer,
            positions,
            indices,
            uvs,
            texture,
            transforms,
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Build a column-major `mat4` for [`Engine.add_instanced_mesh`].
    ///
    /// Returns 16 floats: a uniform scale, then an X-axis rotation, then a
    /// translation. Anything more elaborate is better done by composing matrices
    /// in JavaScript and passing the flat array straight through.
    #[wasm_bindgen(js_name = composeTransform)]
    pub fn compose_transform(
        x: f32,
        y: f32,
        z: f32,
        scale_x: f32,
        scale_y: f32,
        scale_z: f32,
        rotation_x: f32,
    ) -> Vec<f32> {
        scene_api::compose_transform([x, y, z], [scale_x, scale_y, scale_z], rotation_x)
            .to_cols_array()
            .to_vec()
    }

    /// Add a width-aware polyline through `points` (flat `xyz`).
    ///
    /// The ribbon is laid out in the XY plane, so a line that should keep its
    /// apparent thickness wants an orthographic camera.
    #[wasm_bindgen(js_name = addLine)]
    pub fn add_line(
        &mut self,
        points: &[f32],
        width: f32,
        r: f32,
        g: f32,
        b: f32,
        a: f32,
    ) -> Result<usize, JsValue> {
        scene_api::create_line(
            &mut self.inner.scene,
            &self.inner.renderer,
            points,
            width,
            [r, g, b, a],
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    /// Aim the default directional light.
    #[wasm_bindgen(js_name = setLightDirection)]
    pub fn set_light_direction(&mut self, x: f32, y: f32, z: f32) {
        let Some(light_entity) = self.inner.scene.default_light else {
            log::warn!("scene has no default light");
            return;
        };
        let _ = scene_api::update_directional_light(
            &self.inner.scene,
            &self.inner.renderer,
            light_entity,
            |uniform, _| uniform.direction = [x, y, z],
        );
    }

    /// Add a second directional light and return its entity id.
    ///
    /// The default light is already at group 1, binding 1; extra lights take the
    /// next free binding. `intensity` is a multiplier, so `1.0` matches the
    /// default light's brightness.
    #[wasm_bindgen(js_name = addLight)]
    pub fn add_light(
        &mut self,
        x: f32,
        y: f32,
        z: f32,
        r: f32,
        g: f32,
        b: f32,
        intensity: f32,
    ) -> usize {
        scene_api::create_directional_light(
            &mut self.inner.scene,
            &self.inner.renderer,
            mini_gpu::components::lights::directional_light::DirectionalLightUniform {
                direction: [x, y, z],
                color: [r, g, b, 1.0],
                intensity,
                ..Default::default()
            },
        )
    }

    /// Aim a light added by [`Engine::add_light`].
    #[wasm_bindgen(js_name = setLight)]
    pub fn set_light(
        &mut self,
        entity_id: usize,
        x: f32,
        y: f32,
        z: f32,
        intensity: f32,
    ) -> Result<(), JsValue> {
        scene_api::update_directional_light(
            &self.inner.scene,
            &self.inner.renderer,
            entity_id,
            |uniform, _| {
                uniform.direction = [x, y, z];
                uniform.intensity = intensity;
            },
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    // -------------------------------------------------------------- loaders

    /// `true` when this build can load models.
    ///
    /// The `.obj`/`.gltf` parsers are a Cargo feature (`loaders`), off by
    /// default because they roughly double the bundle. Check this before
    /// offering a "load a model" affordance.
    #[wasm_bindgen(js_name = hasLoaders)]
    pub fn has_loaders() -> bool {
        cfg!(feature = "loaders")
    }

    /// Load a `.obj` and its `.mtl` + textures from an in-memory bundle.
    ///
    /// `files` maps a path to its bytes, keyed the way the `.obj` refers to it:
    ///
    /// ```js
    /// engine.loadObj("cube.obj", {
    ///   "cube.obj": objBytes,
    ///   "cube.mtl": mtlBytes,
    ///   "cube-diffuse.jpg": imageBytes,
    /// });
    /// ```
    ///
    /// Synchronous — every file has to be in the bundle, because a browser has
    /// no filesystem to fall back to. That is also what keeps it safe: an
    /// `await` inside a `&mut self` method would let JavaScript re-enter the
    /// engine mid-load.
    #[cfg(feature = "loaders")]
    #[wasm_bindgen(js_name = loadObj)]
    pub fn load_obj(&mut self, obj_path: &str, files: JsValue) -> Result<usize, JsValue> {
        let bundle = bundle_from_js(files)?;
        mini_gpu::utils::obj::load_obj_from_buffers_sync(obj_path, &bundle, &mut self.inner)
            .map_err(|error| JsValue::from_str(&format!("{error:#}")))
    }

    /// Load a binary glTF (`.glb`) from bytes.
    ///
    /// Textures, materials and the node hierarchy all come from the file.
    #[cfg(feature = "loaders")]
    #[wasm_bindgen(js_name = loadGltf)]
    pub fn load_gltf(&mut self, bytes: &[u8]) -> Result<usize, JsValue> {
        mini_gpu::utils::gltf::load_gltf(bytes, &mut self.inner)
            .map_err(|error| JsValue::from_str(&format!("{error:#}")))
    }

    // ------------------------------------------------------------ diagnostics

    /// How many entities the scene currently holds.
    ///
    /// Worth exposing: it is the cheapest way to see that an instanced mesh is
    /// one entity and not a hundred, which is the whole argument for instancing.
    /// It counts entities, not draw calls or vertices.
    #[wasm_bindgen(js_name = entityCount)]
    pub fn entity_count(&self) -> usize {
        self.inner.scene.entities.len()
    }

    // ------------------------------------------------------------ internals

    fn update_camera<R>(
        &mut self,
        f: impl FnOnce(&mut mini_gpu::components::perspective_camera::PerspectiveCamera) -> R,
    ) -> Option<R> {
        scene_api::with_default_camera(&self.inner.scene, &self.inner.renderer, f)
    }

    /// The render target's aspect ratio, for cameras created at runtime.
    fn viewport_aspect(&self) -> f32 {
        let height = self.inner.renderer.config.height.max(1) as f32;
        self.inner.renderer.config.width as f32 / height
    }

    fn spawn_sprite(
        &mut self,
        position: Vec3,
        width: f32,
        height: f32,
        texture: Texture,
    ) -> Result<usize, JsValue> {
        scene_api::create_sprite(
            &mut self.inner.scene,
            &self.inner.renderer,
            position,
            width,
            height,
            texture,
        )
        .map_err(|e| JsValue::from_str(&e))
    }

    fn register_texture(&mut self, texture: Texture) -> Result<Texture, JsValue> {
        // Textures are reference counted handles, so handing out a clone is
        // free — the cache just keeps them alive.
        self.textures.push(texture.clone());
        Ok(texture)
    }

    /// Upload RGBA8 pixels and keep the result alive in the texture cache.
    fn texture_from_pixels(
        &mut self,
        width: u32,
        height: u32,
        rgba: &[u8],
        label: &str,
    ) -> Result<Texture, JsValue> {
        let texture = Texture::from_rgba8(
            &self.inner.renderer.device,
            &self.inner.renderer.queue,
            width,
            height,
            rgba,
            Some(label),
        )
        .map_err(|e| JsValue::from_str(&format!("could not upload texture: {e}")))?;
        self.register_texture(texture)
    }

    fn default_texture(&mut self) -> Result<Texture, JsValue> {
        let texture = Texture::create_default_texture(
            &self.inner.renderer.device,
            &self.inner.renderer.queue,
            [255, 255, 255, 255],
        )
        .map_err(|e| JsValue::from_str(&format!("could not create the default texture: {e}")))?;
        self.register_texture(texture)
    }

    fn sync_canvas_size(&mut self) {
        let width = self.canvas.width().max(1);
        let height = self.canvas.height().max(1);
        if width != self.inner.renderer.config.width || height != self.inner.renderer.config.height {
            self.inner.resize(width, height);
        }
        if let Some(window) = web_sys::window() {
            let scale = window.device_pixel_ratio() as f32;
            if (scale - self.inner.renderer.viewport.scale_factor).abs() > f32::EPSILON {
                self.inner.renderer.set_scale_factor(scale);
            }
        }
    }
}

impl From<crate::image::DecodedImage> for ImagePixels {
    fn from(decoded: crate::image::DecodedImage) -> Self {
        ImagePixels {
            width: decoded.width,
            height: decoded.height,
            rgba: decoded.rgba,
        }
    }
}

impl Engine {
    /// Shared startup path for the three `createOn*` constructors.
    async fn boot(canvas: web_sys::HtmlCanvasElement) -> Result<Engine, JsValue> {
        // Install diagnostics before anything else: the interesting failures all
        // happen below this line, and a logger installed afterwards would miss
        // them.
        crate::logging::install();
        console_error_panic_hook::set_once();
        fit_canvas_to_display(&canvas);

        let width = canvas.width().max(1);
        let height = canvas.height().max(1);

        let mut inner = MiniGPU::new(
            MiniGPUConfig::new(width, height),
            SurfaceSource::Canvas(canvas.clone()),
        )
        .await
        .map_err(|e| JsValue::from_str(&format!("mini_gpu failed to start: {e}")))?;

        // Without a draw system the frame loop happily presents empty frames —
        // the canvas just stays black. Install it once, up front.
        inner
            .renderer
            .add_system("render".to_string(), Box::new(MeshRender {}));

        let engine = Engine {
            inner,
            canvas,
            textures: Vec::new(),
            frames_rendered: 0,
            auto_resize: true,
            last_error: None,
        };

        log::info!(
            "mini_gpu ready — {} · {} · {}x{}",
            engine.adapter(),
            engine.surface_format(),
            width,
            height
        );

        Ok(engine)
    }
}

/// Look up `<canvas id="...">` in the document.
fn resolve_canvas_id(id: &str) -> Result<web_sys::HtmlCanvasElement, JsValue> {    let document = document()?;
    document
        .get_element_by_id(id)
        .ok_or_else(|| JsValue::from_str(&format!("no element with id `{id}`")))?
        .dyn_into::<web_sys::HtmlCanvasElement>()
        .map_err(|_| JsValue::from_str(&format!("element `{id}` is not a <canvas>")))
}

/// Create a borderless, full-window canvas and append it to `<body>`.
fn create_full_window_canvas() -> Result<web_sys::HtmlCanvasElement, JsValue> {
    let document = document()?;
    let canvas: web_sys::HtmlCanvasElement = document.create_element("canvas")?.dyn_into()?;

    let style = canvas.style();
    style.set_property("display", "block")?;
    style.set_property("width", "100%")?;
    style.set_property("height", "100%")?;
    style.set_property("margin", "0")?;

    document
        .body()
        .ok_or_else(|| JsValue::from_str("document has no <body>"))?
        .append_child(&canvas)?;

    Ok(canvas)
}

fn document() -> Result<web_sys::Document, JsValue> {
    web_sys::window()
        .ok_or_else(|| JsValue::from_str("no global `window`"))?
        .document()
        .ok_or_else(|| JsValue::from_str("no global `document`"))
}

/// Match the canvas backing store to its CSS box (times device pixel ratio).
fn fit_canvas_to_display(canvas: &web_sys::HtmlCanvasElement) {
    let scale = web_sys::window()
        .map(|w| w.device_pixel_ratio())
        .unwrap_or(1.0);

    let css_width = canvas.client_width();
    let css_height = canvas.client_height();

    let width = if css_width > 0 {
        (css_width as f64 * scale).round() as u32
    } else {
        canvas.width().max(1)
    };
    let height = if css_height > 0 {
        (css_height as f64 * scale).round() as u32
    } else {
        canvas.height().max(1)
    };

    if canvas.width() != width {
        canvas.set_width(width);
    }
    if canvas.height() != height {
        canvas.set_height(height);
    }
}

/// Turn a JavaScript `{ path: Uint8Array }` object into the bundle the model
/// loaders expect.
///
/// Values must be typed arrays rather than `ArrayBuffer`s because a buffer has
/// no view onto its own bytes; `new Uint8Array(await blob.arrayBuffer())` is the
/// usual way one arrives here.
#[cfg(feature = "loaders")]
fn bundle_from_js(
    files: JsValue,
) -> Result<std::collections::HashMap<String, Vec<u8>>, JsValue> {
    use std::collections::HashMap;

    if files.is_null() || files.is_undefined() {
        return Err(JsValue::from_str(
            "loadObj expects an object mapping path -> Uint8Array",
        ));
    }

    let object: js_sys::Object = files
        .dyn_into()
        .map_err(|_| JsValue::from_str("loadObj expects an object mapping path -> Uint8Array"))?;

    let entries = js_sys::Object::entries(&object);
    let mut bundle = HashMap::with_capacity(entries.length() as usize);

    for index in 0..entries.length() {
        let pair: js_sys::Array = entries.get(index).dyn_into()?;
        let key = pair
            .get(0)
            .as_string()
            .ok_or_else(|| JsValue::from_str("the bundle keys must be strings"))?;

        let value = pair.get(1);
        if !value.is_instance_of::<js_sys::Uint8Array>() {
            return Err(JsValue::from_str(&format!(
                "`{key}` must be a Uint8Array, got {}",
                value.js_typeof().as_string().unwrap_or_default()
            )));
        }

        bundle.insert(key, js_sys::Uint8Array::from(value).to_vec());
    }

    if bundle.is_empty() {
        return Err(JsValue::from_str("the bundle is empty"));
    }
    Ok(bundle)
}
