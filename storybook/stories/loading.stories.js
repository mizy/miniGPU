/**
 * Loading — getting real assets in.
 *
 * `examples/image.rs` (a JPEG on a plane), `examples/objloader.rs` (`.obj` +
 * `.mtl` + textures) and `examples/gltf.rs` (a binary glTF).
 *
 * Three different mechanisms, deliberately:
 *
 * * An **image** never touches the model loaders. `Engine.fetchImagePixels`
 *   hands back `{ width, height, rgba }` and the texture goes up through the
 *   same `addTexturedMesh` call the generated textures use.
 * * An **`.obj`** needs its `.mtl` and every texture the `.mtl` references. A
 *   browser has no filesystem, so all of them have to arrive as a bundle of
 *   bytes — there is nothing to fall back to.
 * * A **`.glb`** is self-contained: one fetch, and the meshes, materials and
 *   embedded textures all come out of it.
 *
 * `make storybook-assets` copies `examples/models/` and `examples/case.jpg` into
 * `public/examples/`, so these stories load the same files the desktop examples do.
 */
import { defineStory, loadWasm, assetUrl, fetchBytes } from "./_shared/engine.js";
import { makePlane, makeGround } from "./_shared/geometry.js";

export default {
  title: "Loading",
};

/**
 * `examples/image.rs` — a JPEG on a plane, sized to the image.
 *
 * `fetchImagePixels` decodes in the browser (via `createImageBitmap` and a 2D
 * canvas) rather than in Rust, so every format the browser reads works and the
 * wasm module stays small.
 *
 * The plane is built at the image's aspect ratio. Skipping that step is the
 * classic "why is my picture stretched" bug, and `ImagePixels` carries an
 * `aspect` accessor for exactly this.
 */
export const ImageTexture = defineStory({
  title: "Image on a plane",
  note: "Engine.fetchImagePixels → addTexturedMesh, with the plane built at the image's aspect ratio.",
  args: { height: 2.6, spin: 0.3, ground: true },
  argTypes: {
    height: { control: { type: "range", min: 0.5, max: 8, step: 0.1 } },
    spin: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
    ground: { control: "boolean" },
  },
  setup: async ({ engine, hud }, { height, ground }) => {
    const { Engine } = await loadWasm();

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);

    hud.set("source", "case.jpg");

    const pixels = await Engine.fetchImagePixels(assetUrl("case.jpg"));

    // `aspect` is width / height, so the height control drives the width.
    const plane = makePlane(height * pixels.aspect, height);

    engine.addTexturedMesh(
      plane.positions,
      plane.indices,
      plane.uvs,
      pixels.width,
      pixels.height,
      pixels.rgba,
    );

    if (ground) {
      const floor = makeGround(18, -1.5);
      engine.addMesh(floor.positions, floor.indices, 0.13, 0.15, 0.22, 1);
    }

    hud.set("decoded", `${pixels.width}×${pixels.height}`);
    hud.set("aspect", pixels.aspect.toFixed(3));

    return { pixels };
  },
  frame: ({ engine, t }, { spin }) => {
    const angle = t * spin * 0.5;
    engine.setCameraPosition(Math.sin(angle) * 4.6, 0.6 + Math.sin(t * 0.4) * 0.5, Math.cos(angle) * 4.6);
  },
});

/**
 * `examples/objloader.rs` — an `.obj` assembled from bytes.
 *
 * `loadObj` is **synchronous**, and that is a deliberate constraint rather than
 * an oversight: on the web everything has to already be in the bundle, and
 * keeping it synchronous means no `await` can happen while the engine is
 * borrowed — which is precisely when JavaScript could otherwise re-enter it.
 *
 * The bundle is keyed the way the file refers to things. `cube.obj` says
 * `mtllib cube.mtl`, and `cube.mtl` says `map_Kd cube-diffuse.jpg`, so all four
 * names have to be present. Miss one and the error names it.
 */
export const ObjModel = defineStory({
  title: "Wavefront .obj (bundled)",
  note: "loadObj with the .obj, .mtl and textures as a byte bundle. Synchronous by design.",
  args: { distance: 4.4, speed: 0.25, ground: true },
  argTypes: {
    distance: { control: { type: "range", min: 2, max: 16, step: 0.1 } },
    speed: { control: { type: "range", min: 0, max: 1.5, step: 0.01 } },
    ground: { control: "boolean" },
  },
  setup: async ({ engine, hud, notice }, { ground }) => {
    const { Engine } = await loadWasm();

    if (!Engine.hasLoaders()) {
      notice.hidden = false;
      notice.textContent =
        "This build was compiled without the `loaders` feature, so loadObj is not " +
        "available.\n\nRebuild with `make storybook-wasm` (which passes --features loaders).";
      return undefined;
    }

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);
    engine.setLightDirection(0.5, -1, 0.6);

    // Every name the obj/mtl reference, plus the relative paths, so the lookup
    // succeeds whichever form the parser asks for.
    const bundle = {};
    const started = performance.now();
    for (const name of ["cube.obj", "cube.mtl", "cube-diffuse.jpg", "cube-normal.png"]) {
      const url = assetUrl(`models/cube/${name}`);
      const bytes = await fetchBytes(url);
      bundle[name] = bytes;
      bundle[`models/cube/${name}`] = bytes;
    }
    const fetched = performance.now() - started;

    const loadStarted = performance.now();
    const entityId = engine.loadObj("cube.obj", bundle);
    const loaded = performance.now() - loadStarted;

    if (ground) {
      const floor = makeGround(18, -1.5);
      engine.addMesh(floor.positions, floor.indices, 0.13, 0.15, 0.22, 1);
    }

    hud.set("fetched", `${fetched.toFixed(0)} ms`);
    hud.set("loadObj", `${loaded.toFixed(0)} ms`);
    hud.set("entities", String(engine.entityCount));
    hud.set("root", `entity ${entityId}`);

    return { entityId };
  },
  frame: ({ engine, t }, { distance, speed }) => {
    const angle = t * speed * 0.5;
    engine.setCameraPosition(Math.sin(angle) * distance, 1.6, Math.cos(angle) * distance);
  },
});

/**
 * Read the bounding box out of a `.glb` without decoding the binary chunk.
 *
 * glTF requires every `POSITION` accessor to carry `min` and `max`, so the
 * header plus the JSON chunk is enough to frame the model. That means this story
 * does not hard-code a camera distance that would break if the asset changed.
 *
 * Caveat worth stating: accessor bounds are in **mesh** space and node
 * transforms are not applied, so this is a framing estimate rather than a
 * culling box.
 */
function glbBounds(bytes) {
  const view = new DataView(bytes.buffer, bytes.byteOffset, bytes.byteLength);
  if (view.getUint32(0, true) !== 0x46546c67) {
    throw new Error("not a .glb — the magic does not read `glTF`");
  }

  let offset = 12;
  let json = null;

  while (offset + 8 <= bytes.byteLength) {
    const chunkLength = view.getUint32(offset, true);
    const chunkType = view.getUint32(offset + 4, true);
    const start = offset + 8;

    if (chunkType === 0x4e4f534a) {
      json = JSON.parse(new TextDecoder().decode(bytes.subarray(start, start + chunkLength)));
    }

    // GLB guarantees 4-byte-aligned chunks, so no re-padding is needed.
    if (chunkLength <= 0) break;
    offset = start + chunkLength;
  }

  if (!json) return null;

  const min = [Infinity, Infinity, Infinity];
  const max = [-Infinity, -Infinity, -Infinity];
  let found = false;

  for (const mesh of json.meshes ?? []) {
    for (const primitive of mesh.primitives ?? []) {
      const accessor = json.accessors?.[primitive.attributes?.POSITION];
      if (!accessor?.min || !accessor?.max) continue;
      for (let axis = 0; axis < 3; axis += 1) {
        min[axis] = Math.min(min[axis], accessor.min[axis]);
        max[axis] = Math.max(max[axis], accessor.max[axis]);
        found = true;
      }
    }
  }

  return found ? { min, max } : null;
}

/**
 * `examples/gltf.rs` — a binary glTF, framed from its own metadata.
 *
 * `loadGltf` takes the file's bytes and nothing else: textures are embedded, so
 * there is no bundle to assemble and no second fetch.
 *
 * `Scene` and `Animation` are reported for context — the loader reads meshes,
 * materials and textures, and a `.glb` with no primitives would load "fine" and
 * draw nothing, which is otherwise indistinguishable from a camera problem.
 */
export const GltfModel = defineStory({
  title: "Binary glTF (.glb)",
  note: "loadGltf from bytes. The camera is framed from the file's own accessor bounds.",
  args: { zoom: 1, speed: 0.22, ground: true },
  argTypes: {
    zoom: { control: { type: "range", min: 0.4, max: 3, step: 0.05 } },
    speed: { control: { type: "range", min: 0, max: 1.5, step: 0.01 } },
    ground: { control: "boolean" },
  },
  setup: async ({ engine, hud, notice }, { ground }) => {
    const { Engine } = await loadWasm();

    if (!Engine.hasLoaders()) {
      notice.hidden = false;
      notice.textContent =
        "This build was compiled without the `loaders` feature, so loadGltf is not " +
        "available.\n\nRebuild with `make storybook-wasm` (which passes --features loaders).";
      return undefined;
    }

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.05, 500);
    engine.setLightDirection(0.4, -1, 0.5);

    hud.set("source", "SheenChair.glb");

    const fetchStarted = performance.now();
    const bytes = await fetchBytes(assetUrl("models/SheenChair.glb"));
    const fetched = performance.now() - fetchStarted;

    const loadStarted = performance.now();
    const entityId = engine.loadGltf(bytes);
    const loaded = performance.now() - loadStarted;

    const bounds = glbBounds(bytes);
    let radius = 2;
    let centre = [0, 0, 0];

    if (bounds) {
      centre = [0, 1, 2].map((axis) => (bounds.min[axis] + bounds.max[axis]) / 2);
      const extent = [0, 1, 2].map((axis) => bounds.max[axis] - bounds.min[axis]);
      radius = Math.hypot(...extent) / 2;
      hud.set("bounds", `${extent.map((value) => value.toFixed(2)).join(" × ")}`);
    } else {
      hud.set("bounds", "no POSITION min/max");
    }

    engine.setCameraTarget(centre[0], centre[1], centre[2]);

    if (ground) {
      const floor = makeGround(Math.max(12, radius * 6), bounds ? bounds.min[1] : -1.5);
      engine.addMesh(floor.positions, floor.indices, 0.13, 0.15, 0.22, 1);
    }

    hud.set("file", `${(bytes.byteLength / 1024 / 1024).toFixed(2)} MiB`);
    hud.set("fetched", `${fetched.toFixed(0)} ms`);
    hud.set("loadGltf", `${loaded.toFixed(0)} ms`);
    hud.set("entities", String(engine.entityCount));

    // Distance that fits a sphere of `radius` into the vertical field of view,
    // with a little margin.
    return { entityId, radius, centre, fit: (radius * 1.25) / Math.tan((50 * Math.PI) / 360) };
  },
  frame: ({ engine, state, t }, { zoom, speed }) => {
    const angle = t * speed * 0.5;
    const distance = (state.fit / (zoom || 1)) * 1.1;
    engine.setCameraPosition(
      state.centre[0] + Math.sin(angle) * distance,
      state.centre[1] + distance * 0.35,
      state.centre[2] + Math.cos(angle) * distance,
    );
    engine.setCameraTarget(state.centre[0], state.centre[1], state.centre[2]);
  },
});

/**
 * The feature gate, stated explicitly.
 *
 * `loaders` pulls in `tobj` + `gltf` + `image`, which costs **+237 KiB gzip** —
 * 407 KiB → 644 KiB of wasm. That is a real decision for a library whose whole
 * selling point is that it is small, so it is off by default and the Storybook
 * build is the one place it is switched on (there is nowhere better to
 * demonstrate a loader than a demo).
 *
 * This story reports which build it is looking at, so a failure in the two
 * stories above is never ambiguous.
 */
export const LoaderFeature = defineStory({
  title: "Loader feature gate",
  domOnly: true,
  note: "What the `loaders` Cargo feature buys, and what it costs.",
  setup: async ({ host, hud }) => {
    const { Engine } = await loadWasm();
    const available = Engine.hasLoaders();

    hud.set("loaders", available ? "compiled in" : "off");
    hud.set("webgpu", Engine.isWebGpuAvailable() ? "available" : "missing");

    const panel = document.createElement("div");
    panel.className = "story-panel";
    panel.innerHTML = `
      <h3>Engine.hasLoaders() → <span class="${available ? "ok" : "bad"}">${available}</span></h3>
      <p>
        When this is <code>false</code>, <code>loadObj</code> and
        <code>loadGltf</code> do not exist on the engine at all — the Javascript
        wrapper is <code>#[cfg]</code>-gated, so calling one is a
        <code>TypeError</code> rather than a rejected promise. Check first.
      </p>
      <table>
        <tr><th>Build</th><th>Command</th><th>wasm gzip</th></tr>
        <tr><td>default</td><td><code>make wasm</code></td><td>407 KiB</td></tr>
        <tr><td>with loaders</td><td><code>make wasm-loaders</code></td><td>644 KiB</td></tr>
      </table>
      <p>
        Everything else — meshes, textures from pixels, sprites, lines, instancing,
        lights, compute — is in the default build. The feature only adds the
        <code>tobj</code> / <code>gltf</code> / <code>image</code> parsers.
      </p>
    `;
    host.append(panel);

    return undefined;
  },
});
