# MiniGPU

A small, web-first 3D rendering engine written in Rust, compiled to WebAssembly, and
built on [wgpu](https://wgpu.rs). It ships a hand-tuned JavaScript API: an ECS scene
graph, materials with include-able WGSL, sprites, instancing, glTF/OBJ loading, and a
GPU compute path — all usable from a `<script type="module">`.

```js
import init, { Engine } from "./pkg/mini_gpu_web.js";

await init();
const engine = await Engine.createOnCanvasId("viewport");

engine.setBackground(0.03, 0.04, 0.07, 1);
engine.setCameraPosition(3, 2, 5);
engine.setCameraTarget(0, 0, 0);

const cube = makeCube(); // Float32Array positions / Uint32Array indices / normals
engine.addLitMesh(cube.positions, cube.indices, cube.normals, 0.85, 0.36, 0.28, 1);

function frame(t) {
  engine.setLightDirection(Math.sin(t / 1000), -0.5, Math.cos(t / 1000));
  engine.renderFrame();
  requestAnimationFrame(frame);
}
requestAnimationFrame(frame);
```

## The demo is a Storybook

Every engine capability is a story — an isolated canvas that boots the engine, draws
something specific, and reports its own diagnostics in the corner. There is no
hand-written demo page to keep in sync, and no build step between the library and what
you see.

```sh
make storybook        # -> http://127.0.0.1:6006
```

![A story rendering](docs/storybook.png)

<sub>Not a mockup: a headless Chrome screenshot of the wasm build on WebGPU, captured by
`make probe`. Regenerate it with `make probe`.</sub>

| section | what it covers |
| --- | --- |
| **Basics** | clearing, the frame loop, hand-written WGSL, the shader preprocessor |
| **Camera** | perspective orbit, a pointer-driven controller, orthographic, axis gizmo, line grid |
| **Materials** | Blinn-Phong, unlit, textures, multiple lights, intensity |
| **Geometry** | spheres (lit and textured), 100 instanced quads in one draw, an ortho 2D graph |
| **Sprites** | the default disc, generated textures, depth attenuation, a swarm |
| **Loading** | a JPEG, a bundled `.obj` + `.mtl`, a `.glb`, and the loader feature gate |
| **Compute** | a standalone compute dispatch, and the workgroup-boundary counts |

Every story exposes its parameters as Storybook controls, so the interesting values —
subdivision count, light speed, instance spacing, ortho width — are things you can drag
rather than hard-coded numbers you have to edit.

> The wasm package is **not** bundled. `storybook/public/pkg` is a plain static
> directory, so the stories run against byte-for-byte the artifact you would ship.

## Why web-first

The engine deliberately owns **no event loop and no window**. Whoever drives the
application — `requestAnimationFrame` in the browser, `winit` on the desktop — decides
when a frame happens:

```rust
renderer.render_frame(&scene)?; // one frame in, one frame out
```

That single decision is what makes the same renderer work as a browser library, inside
a React component, behind a `winit` app, or headless in a test. `MiniGPU` additionally
bundles a scene with a default camera and directional light, so a first frame needs
almost no setup.

The one thing the engine *does* own is teardown, and on the web it matters: a browser
hands out well under a hundred WebGPU devices, so a leaked `Engine` eventually makes
every later `createOnCanvas` fail to find an adapter. Call `engine.free()`.

## Quick start

```sh
make storybook         # build the wasm (with loaders), copy assets, serve on :6006
make storybook-static  # build a deployable Storybook into storybook/storybook-static
make probe             # verify every story in headless Chrome
make wasm              # the minimal package -> dist/pkg (no model loaders)
```

By hand:

```sh
# 1. The package the stories run against. `loaders` is what makes the
#    Loading/ stories able to load a .obj or a .glb.
#    Note the argument order: wasm-pack forwards anything it does not recognise
#    to `cargo build`, so `--features` has to come last or it swallows the
#    wasm-pack flags that follow it.
wasm-pack build crates/mini_gpu_web --target web --release \
    --out-dir ../../storybook/public/pkg --features loaders
cp -R examples/models storybook/public/examples/models
cp examples/case.jpg storybook/public/examples/case.jpg

# 2. Storybook (ES modules and .wasm need a real origin, not file://)
cd storybook && npm install && npm run storybook
```

To ship the library rather than the demo, use `make wasm`, which leaves the parsers out
and writes to `dist/pkg`.

### Verifying it renders

`scripts/probe.mjs` drives a headless Chrome over the DevTools protocol. It reads the
story list from the Storybook's own `index.json` — so there is no second list to keep in
sync — then walks every story, waiting for it to boot, letting the animation loop run,
and screenshotting each one. A story fails if it never booted, showed an error notice,
rendered fewer than five frames, threw, or logged to `console.error`.

Screenshots alone cannot answer "did it actually draw anything" — a clear-only frame, a
black canvas and a rendered scene all look the same to a "no exception" check.
`scripts/png.mjs` decodes the PNG in pure JavaScript (`node:zlib` plus all five filter
types, no dependencies) so the run can count unique quantised colours and tell a scene
from a clear colour on its own.

`make probe` is self-contained: it builds the static Storybook, starts a server, launches
Chrome, runs the probe, tears both down, and propagates the exit code. On a working build:

```
[ ok ] basics--clear                      frames=  152 fps= 60 unique=    9 mean=13,16,23
[ ok ] compute--workgroup-boundary        panels=    1 unique=  158 mean=10,13,20
[ ok ] camera--perspective-orbit          frames=  153 fps= 60 unique=   23 mean=50,42,52
[ ok ] geometry--instanced-tiles          frames=  148 fps= 60 unique=   34 mean=51,43,37
[ ok ] loading--gltf-model                frames=  154 fps= 60 unique=   93 mean=57,61,76
[ ok ] sprites--textured-disc             frames=  151 fps= 60 unique=  179 mean=21,15,21

=== summary ===
adapter: Other · BrowserWebGpu
stories: 29, failed: 0
```

The DOM-only stories print `panels=` instead of `frames=`, because having no canvas and no
frame loop is precisely what they are demonstrating.

The run writes its screenshots to `/tmp/mini_gpu-stories`, and on success copies one to
`docs/storybook.png` — the image above.

> A WebGPU canvas reads back **transparent** through `drawImage`/`getImageData`, so pixel
> checks have to go through the compositor screenshot, not canvas readback. And a story
> that leaks its `Engine` makes a *later* story fail to find an adapter, which looks
> exactly like a bug in the engine.

### Bundle size

| artifact | minimal | with `loaders` |
| --- | --- | --- |
| `mini_gpu_web_bg.wasm` | 1085 KiB | 1652 KiB |
| … gzip -6 | **407 KiB** | **644 KiB** |
| `mini_gpu_web.js` (glue) | 112 KiB | 118 KiB |
| `mini_gpu_web.d.ts` | 19 KiB | 20 KiB |

Measured with `make wasm` and `make wasm-loaders`. Release builds use `opt-level = "s"`,
full LTO, one codegen unit, `panic = "abort"`, and `wasm-opt -Oz`. Image decoding is
delegated to the browser rather than compiled in, which is why the module is as small as
it is — `addTexturedMesh` and `addSpriteFromPixels` take raw RGBA, and
`Engine.fetchImagePixels` hands you exactly that.

Model parsing is the one thing that is genuinely expensive: `tobj` + `gltf` + `image`
cost **+237 KiB gzip**, which is why it sits behind a Cargo feature and is off by
default. Everything else in the API — meshes, textures from pixels, sprites, lines,
instancing, lights, compute — is in the minimal build.

## JavaScript API

Everything is generated by `wasm-bindgen` into `pkg/mini_gpu_web.d.ts` — real TypeScript
types, no `any` in signatures.

### Creating an engine

| | |
| --- | --- |
| `Engine.isWebGpuAvailable(): boolean` | `true` when `navigator.gpu` exists. Call **after** `await init()`. |
| `Engine.createOnCanvas(canvas: HTMLCanvasElement)` | Boot on an existing canvas. |
| `Engine.createOnCanvasId(id: string)` | Boot on `<canvas id="…">`. |
| `Engine.createFullWindow()` | Create a full-window canvas and append it to `<body>`. |

All three constructors return `Promise<Engine>` and reject with a descriptive message
when no adapter is available.

### Frame loop and surface

| | |
| --- | --- |
| `renderFrame(): boolean` | Draw and present one frame. `false` means "nothing was acquired this tick" (tab hidden, resize, surface busy) — try again next tick. |
| `free()` | Release the GPU device. Call it when the canvas goes away. |
| `resize(w, h)` | Resize the render target. Usually unnecessary. |
| `fitToDisplaySize()` | Match the canvas backing store to its CSS box × DPR. |
| `autoResize: boolean` | When `true` (default) the above happens automatically each frame. |
| `width`, `height` | Renderer size in physical pixels. |
| `frameCount` | Frames presented so far. |
| `surfaceFormat`, `adapter`, `backend` | Diagnostics, e.g. `"Bgra8Unorm"`, `"Apple M3 (Metal)"`, `"BrowserWebGpu"`. |
| `lastError: string \| undefined` | The last fatal frame error, so `renderFrame()` stays exception-free. |

### Scene and camera

| | |
| --- | --- |
| `setBackground(r, g, b, a)` | Clear colour, components in `0..=1`. |
| `setCameraPosition(x, y, z)` / `setCameraTarget(x, y, z)` | Aim the default camera. Works for either projection. |
| `cameraPosition(): Float32Array` | Read the camera position back. |
| `setCameraFov(degrees)` / `setCameraClip(near, far)` | Lens controls. Loud (a `log::warn`) rather than silent if the camera is orthographic. |
| `setCameraOrthographic(width)` | Replace the default camera's projection. World units map straight to screen. |
| `setCameraPerspective(fov)` | Switch back. |
| `setCameraZoom(zoom)` | Orthographic only; no-ops with a warning otherwise. |
| `cameraProjection: string` | `"perspective"` or `"orthographic"`. |
| `removeEntity(id): boolean` | Delete a previously added entity. |
| `entityCount: number` | How many entities the scene holds — the cheapest way to see that an instanced mesh is one entity and not a hundred. |

### Meshes

| | |
| --- | --- |
| `addMesh(positions, indices, r, g, b, a): number` | Unlit solid-coloured mesh. |
| `addLitMesh(positions, indices, normals, r, g, b, a): number` | Blinn-Phong, lit by the scene's directional lights. |
| `addTexturedMesh(positions, indices, uvs, w, h, rgba): number` | Samples a texture and nothing else. |
| `addShaderMesh(positions, indices, wgsl, uniforms): number` | Your own WGSL; `uniforms` is a flat `f32` array for group 0. |
| `addInstancedMesh(positions, indices, uvs, w, h, rgba, transforms): number` | One mesh, one draw call, N transforms. |
| `addLine(points, width, r, g, b, a): number` | A width-aware polyline through a flat `xyz` point list. |

`positions` is a flat `xyz` array, `indices` indexes into it, and `normals` must match
`positions` in length. Instance transforms are **column-major** `mat4`s, 16 floats each —
`Engine.composeTransform(x, y, z, sx, sy, sz, rotationX)` builds one, and anything more
elaborate is better composed in JavaScript and passed straight through.

Attribute locations are fixed by the engine, so a custom shader reads them at known
slots:

| attribute | location |
| --- | --- |
| position | `@location(0)` |
| normal | `@location(1)` |
| uv | `@location(2)` |
| instance columns | `@location(5..8)` |

### Lights

| | |
| --- | --- |
| `setLightDirection(x, y, z)` | Aim the default directional light. |
| `addLight(x, y, z, r, g, b, intensity): number` | Add a second directional light; returns its entity id. |
| `setLight(id, x, y, z, intensity)` | Re-aim and re-scale one. |

The scene ships with one light at group 1, binding 1. `addLight` takes the next free
binding automatically. `intensity` multiplies the light's colour, so a value above `1.0`
clips to white rather than brightening the hue. Colour is fixed at creation —
`setLight` carries direction and intensity only.

### Sprites

| | |
| --- | --- |
| `addSprite(x, y, z, size): number` | Camera-facing quad with the built-in 1×1 white texture. |
| `addSpriteFromPixels(x, y, z, size, w, h, rgba): number` | The same, with your own RGBA8 pixels. |
| `setSpritePosition(id, x, y, z)` | Move a sprite. |
| `setSpriteSize(id, size)` | Resize a sprite. |

A sprite is a camera-facing quad generated in the vertex shader from a single centre
point, so it billboards for free. Two things are worth knowing before sizing one:

- `size` is in **view-space units** — the same units as the camera's distance, not a
  fraction of the viewport. The default material attenuates, so a sprite at `z = -20`
  looks a fifth the size of one at `z = -4`.
- The quad is masked to a **disc**. `sprite.wgsl` computes a radial SDF and discards
  outside it, so an `addSprite` "white square" comes out as a white circle roughly
  `0.95 × size` across. That is unconditional; use a mesh for rectangular images.

### Loading

Fetching and adding are two steps on purpose:

```js
const pixels = await Engine.fetchImagePixels("/logo.png");   // async, no engine needed
engine.addTexturedMesh(plane, indices, uvs,
                       pixels.width, pixels.height, pixels.rgba); // sync
```

`Engine.decodeImagePixels(bytes)` does the same for bytes you already have (a file input,
IndexedDB, a WebSocket). Decoding happens in the browser via `createImageBitmap`, so PNG,
JPEG, WebP and AVIF all work without adding a codec to the wasm module — and the returned
`ImagePixels` can be cached and reused for any number of meshes or sprites.

The alternative — `async addSpriteFromUrl()` holding a mutable borrow of the engine across
an `await` — would let JavaScript re-enter the engine mid-flight, which is undefined
behaviour in Rust terms. Keeping the two steps apart removes that hazard entirely. It also
means `await init()` must come before any static helper, since the helpers live in the
wasm module.

Models need the `loaders` feature (`Engine.hasLoaders()` tells you at runtime):

```js
// .obj + .mtl + textures, all as bytes. Synchronous by design: a browser has no
// filesystem to fall back to, so everything must already be in the bundle.
const bundle = {};
for (const name of ["cube.obj", "cube.mtl", "cube-diffuse.jpg"]) {
  bundle[name] = new Uint8Array(await (await fetch(`/models/cube/${name}`)).arrayBuffer());
}
engine.loadObj("cube.obj", bundle);

// .glb is self-contained: one fetch, and meshes, materials and embedded
// textures all come out of it.
engine.loadGltf(new Uint8Array(await (await fetch("/models/SheenChair.glb")).arrayBuffer()));
```

Both return the parent entity id. A missing bundle entry is an error that names the file.

### Diagnostics

| | |
| --- | --- |
| `Engine.setLogLevel("off" \| "error" \| "warn" \| "info" \| "debug")` | Route the engine's own `log::` output to the console. Defaults to `warn`. |
| `Engine.runComputeDemo(count): Promise<Uint32Array>` | A standalone compute dispatch, engine-free. See below. |

The engine logs through `log`, which has no wasm backend by default — so without
installing one, every `log::warn!` in the renderer goes nowhere and a blank canvas has no
diagnostic. `setLogLevel("debug")` is the first thing to reach for when a story draws
nothing: it reports surface reconfiguration and skipped frames.

`runComputeDemo` is the browser port of `examples/compute.rs`, and the readback is where
the two targets genuinely differ. Native blocks:

```rust
slice.map_async(MapMode::Read, move |r| sender.send(r));
device.poll(PollType::wait_indefinitely());   // blocks the thread
```

On the web that deadlocks — the callback can only run when the browser's event loop turns,
and returning to the event loop is the one thing a blocked thread cannot do. `device.poll`
does not block on wasm, so the channel never receives. The web version bridges the
callback to a promise and awaits it.

## Desktop (Rust)

The same engine runs natively through `winit`. These examples are the **headless/batch
reference** — every capability they show is also a Storybook story, and the story is the
better place to *look* at it. Reach for the Rust examples when you want to run something
outside a browser, or step through it in a debugger.

They share one harness ([`examples/common/mod.rs`](examples/common/mod.rs)) that owns the
window and the event loop, so each example is just scene construction plus optional
per-frame logic:

```rust
#[path = "common/mod.rs"]
mod common;

struct MyApp;

impl common::AppHooks for MyApp {
    fn setup(&mut self, gpu: &mut MiniGPU) { /* build the scene */ }
    fn update(&mut self, gpu: &mut MiniGPU) { /* per frame */ }
}

fn main() {
    common::run(common::AppConfig::new("my app"), MyApp);
}
```

```sh
make triangle      # a hand-written WGSL shader           → Basics/CustomShader
make window        # the smallest possible app             → Basics/Clear
make image         # textured plane from a JPEG            → Loading/ImageTexture
make camera        # interactive map-style camera          → Camera/PerspectiveOrbit
make sprite        # camera-facing quad                    → Sprites/WhiteDisc
make blinn         # Blinn-Phong shading                   → Materials/BlinnPhong
make geometry      # sphere with an orbiting light         → Geometry/LitSphere
make instance      # 100 quads in one draw call            → Geometry/InstancedTiles
make graph         # orthographic 2D scene                 → Geometry/Graph2D
make objloader     # .obj + .mtl                           → Loading/ObjModel
make gltf          # .glb                                  → Loading/GltfModel
make orthographic_camera                                   → Camera/Orthographic
make compute       # raw wgpu compute shader, no engine    → Compute/ComputeReadback
```

## Cargo features

```toml
[features]
default = ["desktop", "assets"]  # native: window + image/obj/gltf loaders
web     = [...]                  # wasm-bindgen, js-sys, web-sys
desktop = [...]                  # winit, pollster, env_logger
assets-image = ["dep:image"]     # PNG + JPEG decoding
assets-obj   = ["dep:tobj"]      # .obj/.mtl
assets-gltf  = ["dep:gltf"]      # .glb/.gltf
```

The `mini_gpu_web` crate depends on `mini_gpu` with `default-features = false,
features = ["web"]`, so none of `winit`, `image`, `tobj` or `gltf` reach the wasm bundle
unless `mini_gpu_web`'s own `loaders` feature turns them on. `.cargo/config.toml` scopes
`--cfg=web_sys_unstable_apis` to `wasm32-unknown-unknown` only.

`loaders` also enables `getrandom`'s `js` feature, because `tobj` pulls in `ahash`, which
pulls in `getrandom`, which refuses to build for `wasm32-unknown-unknown` without it.

## Writing WGSL

Group 0 belongs to your material, group 1 is the engine-owned environment bind group
(camera at binding 0, one binding per light after it), and group 10+ is free for
application bindings.

```wgsl
@group(0) @binding(0) var<uniform> material: MyMaterial;

#include <CameraUniform>   // emits `struct CameraUniform` — and *only* that
#include <LightStruct>      // emits the struct *and* its binding

// The include above brings the type in; declaring the binding is still your job.
// Forgetting this produces `unresolved value 'camera'` at pipeline creation.
@group(1) @binding(0) var<uniform> camera: CameraUniform;

#define HAS_TEXTURE
#ifdef HAS_TEXTURE
@group(0) @binding(1) var t_diffuse: texture_2d<f32>;
#endif

@vertex
fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> { … }

@fragment
fn fs_main() -> @location(0) vec4<f32> { … }
```

`vs_main` and `fs_main` are the entry points. The three snippets are:

| include | emits |
| --- | --- |
| `<CameraUniform>` | the `CameraUniform` struct |
| `<VertexStruct>` | `VertexInput` / `VertexOutput` |
| `<LightStruct>` | `DirectionLight` **+ its binding** |

The asymmetry is deliberate: `CameraUniform` and `VertexStruct` are pure types, while
`<LightStruct>` owns a fixed slot (group 1, binding 1) assigned by `DirectionalLight`, so
shipping the binding with the type is the only version that cannot be misused.

`#include`, `#define`, `#ifdef`, `#elseif`, `#else` and `#endif` are resolved by a small
line-based preprocessor in `src/components/materials/shader.rs`. Every directive is
anchored to the start of the line, so one mentioned in a comment is inert. An unknown
include name is a hard panic, not a silent no-op — `ShaderPreprocessor` in the Storybook
shows both working.

> Watch uniform alignment: WGSL rounds `vec3<f32>` up to 16 bytes, so
> `direction: vec3<f32>` followed by `color: vec4<f32>` leaves `color` at offset 16 —
> not 12. Rust-side structs must match with explicit padding (see
> `DirectionalLightUniform`). The same trap is why a light's colour is a `vec4<f32>` in
> WGSL: `vec4 * vec3` is not legal, so shaders take `.rgb` first.

## Architecture

```
src/                        the engine (native + wasm)
  renderer.rs               device / surface / frame acquisition — no event loop
  mini_gpu.rs               engine handle: renderer + scene
  scene.rs                  ECS world, default camera and light
  components/               mesh, materials, lights, cameras, instances, controllers
    materials/shader.rs     the WGSL include/define preprocessor
  system/mesh_render.rs     the draw system
  utils/                    textures, depth buffer, obj/gltf, resources, axis gizmo
crates/mini_gpu_web/        the wasm_bindgen surface
  engine.rs                 the JS-facing class
  scene_api.rs              JS-shaped arguments -> scene components
  image.rs                  createImageBitmap-based decoding
  logging.rs                a log::Log impl over the browser console
  compute.rs                the engine-free compute demo
storybook/                  the demo: one .stories.js per capability
  .storybook/               config, preview, and the story chrome
  stories/_shared/          the mount harness and the geometry generators
  public/                   static: the built wasm package and the example assets
scripts/probe.mjs           headless-Chrome verification of every story
scripts/png.mjs             a dependency-free PNG decoder, for the pixel check
examples/                   desktop examples sharing one harness
dist/pkg/                   the publishable wasm package (`make wasm`)
```

## Roadmap

- [x] Web-first positioning: wasm bundle + typed JS API
- [x] wgpu 30, winit 0.30, glam 0.34
- [x] Storybook as the demo, with a headless verification pass
- [ ] sRGB resolve pass, so the web path matches native colour (see limitations)
- [ ] Per-entity transforms (`Transform` exists but `MeshRender` does not consume it yet
      — today, sprite meshes move by rewriting their vertex data, and everything else
      moves via instancing)
- [ ] Make `SpriteMaterialConfig::radial` do something (currently inert)
- [ ] PBR material
- [ ] Deferred rendering
- [ ] Shadow maps
- [ ] Frustum culling

## Known limitations

- **Colour space on the web.** Shaders write linear values. On native targets the surface
  is configured with an `-srgb` format, so the GPU encodes on write. A WebGPU canvas
  cannot be configured with an `-srgb` format — the web backend offers only
  `Rgba8Unorm`, `Bgra8Unorm` and `Rgba16Float` — so in the browser the linear values land
  in the canvas unconverted and mid-tones read darker (`0.03` → `8/255` instead of
  `~48/255`). Fixing this properly needs an sRGB resolve pass. It is *not* currently
  implemented; `Renderer::new` prefers an `-srgb` format whenever the surface offers one,
  which is what makes native correct.
- **No transform component in the draw path.** Moving a non-instanced mesh means rebuilding
  its vertices; `setSpritePosition` is the position-only fast path. There is no
  `setMeshPosition`, and an instanced mesh's transforms are fixed at creation.
- **Sprites are discs.** The radial SDF mask in `sprite.wgsl` is unconditional, and
  `SpriteMaterialConfig::radial` is a field nothing reads. A rectangular image needs a mesh.
- **Sprite alpha** goes through a premultiply round trip when you load from a file (see the
  note in `crates/mini_gpu_web/src/image.rs`). Fully opaque images are unaffected.
- **`SIZE_ATTENUATION` is named backwards.** In `sprite.wgsl` it is the branch that
  *disables* size attenuation, so `SpriteMaterialConfig` negates the flag when inserting it.
  The behaviour is right; the macro name is a trap. Choosing `size_attenuation: false` also
  flips the quad 180° through the projection, so a texture comes out rotated — nothing in
  the built-in API or the examples takes that path, but a native user could.
- **`renderFrame()` reports a fatal error once** via `lastError` rather than throwing, so the
  animation loop keeps running.

## License

MIT
