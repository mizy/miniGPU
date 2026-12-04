/**
 * Geometry — bigger meshes, and many of them.
 *
 * `examples/geometry.rs` (a sphere with an orbiting light), `examples/instance.rs`
 * (a 10×10 field of quads in one draw call) and `examples/graph.rs` (a 2D scene
 * under an orthographic camera).
 *
 * The three are together because they answer the same question from three
 * angles: "what does a mesh cost?" A sphere is one buffer with a lot of
 * vertices; a field of tiles is one buffer drawn 100 times; a graph is a lot of
 * tiny independent entities. Only the third one stresses the draw loop.
 */
import { defineStory, loadWasm } from "./_shared/engine.js";
import {
  makeSphere,
  makePlane,
  makeGround,
  makeCheckerPixels,
  makeGlowPixels,
  hexToRgba,
  orbit,
} from "./_shared/geometry.js";

export default {
  title: "Geometry",
};

/**
 * `examples/geometry.rs` — a sphere, shaded, with the light animating.
 *
 * The point of the example is `update` rewriting the directional light's uniform
 * every frame. Normals are per-vertex and get interpolated across each triangle,
 * which is why the sphere reads as a smooth surface instead of as a faceted
 * polyhedron — turn the subdivision count down and watch that stop being true.
 */
export const LitSphere = defineStory({
  title: "Lit sphere, orbiting light",
  note: "Per-vertex normals get interpolated; the light is a value rewritten every frame.",
  args: {
    tint: "#cf6b4a",
    segments: 48,
    lightSpeed: 0.5,
    lightPitch: -0.55,
    ground: true,
  },
  argTypes: {
    tint: { control: "color" },
    segments: {
      control: { type: "range", min: 4, max: 96, step: 2 },
      description: "Subdivisions. Low values expose the faceting.",
    },
    lightSpeed: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
    lightPitch: { control: { type: "range", min: -2, max: 2, step: 0.05 } },
    ground: { control: "boolean" },
  },
  setup: ({ engine, hud }, { tint, segments, ground }) => {
    const [r, g, b, a] = hexToRgba(tint);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);

    const sphere = makeSphere(1.2, segments);
    const meshId = engine.addLitMesh(sphere.positions, sphere.indices, sphere.normals, r, g, b, a);

    if (ground) {
      const plane = makeGround(18, -1.5);
      engine.addMesh(plane.positions, plane.indices, 0.13, 0.15, 0.22, 1);
    }

    hud.set("vertices", String(sphere.positions.length / 3));
    hud.set("triangles", String(sphere.indices.length / 3));
    hud.set("mesh", `entity ${meshId}`);

    return { meshId };
  },
  frame: ({ engine, t }, { lightSpeed, lightPitch, radius = 4.6, bob = 1.1 }) => {
    const angle = t * lightSpeed;
    engine.setLightDirection(Math.sin(angle), lightPitch, Math.cos(angle));

    const [x, y, z] = orbit(t, { radius, speed: 0.18, height: 1.6, bob });
    engine.setCameraPosition(x, y, z);
  },
});

/**
 * The same sphere, textured.
 *
 * `addTexturedMesh` is the unlit textured path — it samples the texture and
 * nothing else. That is deliberate: putting a texture *and* a light on a surface
 * needs a shader that does both, and the built-in basic material does not.
 *
 * The checkerboard makes the UV seam visible as it wraps around the sphere, and
 * the latitude bands reveal the pole where the UVs converge.
 */
export const TexturedSphere = defineStory({
  title: "Textured sphere (UV wrap)",
  note: "addTexturedMesh is unlit — texture sampling only. Rings show the UV seam and the pole.",
  args: { cells: 12, segments: 48, radius: 5, speed: 0.22 },
  argTypes: {
    cells: { control: { type: "range", min: 2, max: 32, step: 1 } },
    segments: { control: { type: "range", min: 8, max: 96, step: 2 } },
    radius: { control: { type: "range", min: 3, max: 14, step: 0.2 } },
    speed: { control: { type: "range", min: 0, max: 1, step: 0.01 } },
  },
  setup: ({ engine, hud }, { cells, segments }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);

    const texture = makeCheckerPixels(256, cells, [232, 236, 246], [52, 70, 130]);
    const sphere = makeSphere(1.2, segments);

    engine.addTexturedMesh(
      sphere.positions,
      sphere.indices,
      sphere.uvs,
      texture.width,
      texture.height,
      texture.rgba,
    );

    hud.set("uv pairs", String(sphere.uvs.length / 2));
  },
  frame: ({ engine, t }, { radius, speed }) => {
    // Declination is fixed rather than orbiting: the pole is where the UVs
    // converge, and a purely horizontal orbit never looks at it.
    const angle = t * speed;
    const pitch = -0.35 + Math.sin(t * 0.21) * 0.45;
    engine.setCameraPosition(
      Math.cos(pitch) * Math.sin(angle) * radius,
      Math.sin(pitch) * radius,
      Math.cos(pitch) * Math.cos(angle) * radius,
    );
  },
});

/**
 * `examples/instance.rs` — 100 quads, one draw call.
 *
 * `addInstancedMesh` takes the mesh once plus a flat array of column-major
 * transforms, and the vertex shader reads one column set per instance. The grid
 * here is deliberately not flat: each tile's height and tilt is computed from
 * its own distance from the middle, so every per-instance matrix really is
 * different.
 *
 * The transforms are baked in at creation, so changing the pattern waves below
 * rebuilds the mesh — there is no "update instance 47" call, because the whole
 * point is that the data lives on the GPU.
 */
export const InstancedTiles = defineStory({
  title: "Instanced field (100 draws → 1)",
  note: "addInstancedMesh + Engine.composeTransform. One draw call; the HUD counts entities, not tiles.",
  args: { cols: 10, rows: 10, spacing: 1.15, amplitude: 0.45, twist: 0.7, spin: 0.18 },
  argTypes: {
    cols: { control: { type: "range", min: 2, max: 24, step: 1 } },
    rows: { control: { type: "range", min: 2, max: 24, step: 1 } },
    spacing: { control: { type: "range", min: 0.6, max: 2.5, step: 0.05 } },
    amplitude: { control: { type: "range", min: 0, max: 1.5, step: 0.05 } },
    twist: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
    spin: { control: { type: "range", min: 0, max: 1, step: 0.01 } },
  },
  setup: async ({ engine, hud }, { cols, rows, spacing, amplitude, twist }) => {
    const { Engine } = await loadWasm();

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 400);
    engine.setCameraTarget(0, 0, 0);
    engine.setLightDirection(0.4, -1, 0.5);

    const quad = makePlane(1, 1);
    const texture = makeCheckerPixels(64, 4, [240, 214, 168], [40, 58, 92]);

    const transforms = [];
    const halfCols = (cols - 1) / 2;
    const halfRows = (rows - 1) / 2;

    for (let row = 0; row < rows; row += 1) {
      for (let col = 0; col < cols; col += 1) {
        const x = (col - halfCols) * spacing;
        const y = (row - halfRows) * spacing;
        const distance = Math.hypot(x, y);

        // A radial ripple for height, and a tilt that depends on the same
        // distance — so no two tiles share a matrix.
        const z = Math.cos(distance * 1.1) * amplitude;
        const tilt = Math.sin(distance * twist) * 0.6;

        transforms.push(
          ...Array.from(Engine.composeTransform(x, y, z, 1, 1, 1, tilt)),
        );
      }
    }

    engine.addInstancedMesh(
      quad.positions,
      quad.indices,
      quad.uvs,
      texture.width,
      texture.height,
      texture.rgba,
      new Float32Array(transforms),
    );

    hud.set("instances", String(cols * rows));
    hud.set("entities", String(engine.entityCount));
    hud.set("transforms", `${transforms.length / 16} × mat4`);

    return { radius: Math.max(cols, rows) * spacing * 1.05 };
  },
  frame: ({ engine, state, t }, { spin, cols, rows, spacing }) => {
    const width = Math.max(cols, rows) * spacing;
    const [x, y, z] = orbit(t, {
      radius: Math.max(state.radius, width * 0.9),
      speed: spin,
      height: width * 0.35,
      bob: width * 0.07,
    });
    engine.setCameraPosition(x, y, z);
  },
});

/**
 * `examples/graph.rs` — a 2D scene under an orthographic camera.
 *
 * This is the story that shows sprites and lines working *together*, which is
 * what a chart is: a grid and axes drawn as polylines, a series drawn as a
 * thicker polyline, and the sample points drawn as camera-facing sprites that
 * keep their size no matter where the camera is.
 *
 * Orthographic projection is what makes the horizontal and vertical scales
 * directly comparable; under perspective the grid would converge and the plot
 * would lie about its own aspect ratio.
 */
export const Graph2D = defineStory({
  title: "Ortho 2D graph",
  note: "Lines for the grid and series, sprites for the points, all under an ortho camera.",
  args: { width: 12, points: 24, amplitude: 2.2, frequency: 1.5, speed: 0.4, pointSize: 0.34 },
  argTypes: {
    width: { control: { type: "range", min: 4, max: 30, step: 0.5 } },
    points: { control: { type: "range", min: 4, max: 80, step: 1 } },
    amplitude: { control: { type: "range", min: 0.2, max: 4, step: 0.1 } },
    frequency: { control: { type: "range", min: 0.2, max: 4, step: 0.1 } },
    speed: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
    pointSize: { control: { type: "range", min: 0.05, max: 1, step: 0.01 } },
  },
  setup: ({ engine, hud }, { width, points, amplitude, frequency, pointSize }) => {
    engine.setBackground(0.04, 0.05, 0.09, 1);

    // World units map straight to screen, so the plot's aspect ratio is the
    // numbers' aspect ratio.
    engine.setCameraOrthographic(width);
    engine.setCameraPosition(0, 0, 12);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraClip(-200, 200);

    const halfWidth = width / 2;
    const halfHeight = halfWidth * 0.56;

    // Independent polylines for the grid — see the Grid story for why that
    // costs one entity each.
    for (let x = -halfWidth; x <= halfWidth + 1e-6; x += 1) {
      engine.addLine(new Float32Array([x, -halfHeight, 0, x, halfHeight, 0]), 0.012, 0.2, 0.24, 0.34, 1);
    }
    for (let y = -2; y <= 2 + 1e-6; y += 1) {
      engine.addLine(new Float32Array([-halfWidth, y, 0, halfWidth, y, 0]), 0.012, 0.2, 0.24, 0.34, 1);
    }

    // The axes are the same call with a heavier ribbon.
    engine.addLine(new Float32Array([-halfWidth, 0, 0, halfWidth, 0, 0]), 0.03, 0.42, 0.5, 0.68, 1);
    engine.addLine(new Float32Array([0, -halfHeight, 0, 0, halfHeight, 0]), 0.03, 0.42, 0.5, 0.68, 1);

    // The series, drawn once with the full sample count.
    const curve = [];
    for (let i = 0; i < points; i += 1) {
      const x = -halfWidth + (i / (points - 1)) * width;
      curve.push(x, Math.sin((i / (points - 1)) * Math.PI * frequency * 2) * amplitude, 0);
    }
    engine.addLine(new Float32Array(curve), 0.055, 0.36, 0.78, 0.62, 1);

    // One sprite per sample, plus a brighter one that runs along the curve.
    const glow = makeGlowPixels(96, [214, 240, 255], 2.4);
    const markerGlow = makeGlowPixels(96, [255, 236, 170], 2.0);

    const sprites = [];
    for (let i = 0; i < points; i += 1) {
      const x = -halfWidth + (i / (points - 1)) * width;
      sprites.push({ x, phase: (i / (points - 1)) * Math.PI * frequency * 2 });
    }

    const spriteIds = sprites.map(({ x, phase }) =>
      engine.addSpriteFromPixels(x, Math.sin(phase) * amplitude, 0, pointSize, glow.width, glow.height, glow.rgba),
    );

    const markerId = engine.addSpriteFromPixels(0, 0, 0, pointSize * 3.4, markerGlow.width, markerGlow.height, markerGlow.rgba);

    hud.set("entities", String(engine.entityCount));
    hud.set("points", String(points));

    return { spriteIds, markerId, halfWidth, amplitude, frequency };
  },
  frame: ({ engine, state, t }, { pointSize }) => {
    const sweep = (t * 0.3) % 1;
    const x = -state.halfWidth + sweep * state.halfWidth * 2;
    const y = Math.sin(sweep * Math.PI * state.frequency * 2) * state.amplitude;

    engine.setSpritePosition(state.markerId, x, y, 0);
    // A pulse is enough to prove `setSpriteSize` is live; the point size control
    // is applied to the base sprites so the two are visibly independent.
    engine.setSpriteSize(state.markerId, pointSize * (3.4 + Math.sin(t * 4) * 0.5));
  },
});
