/**
 * Materials — what a mesh surface is made of.
 *
 * `examples/blinn.rs`, `examples/image.rs`, and the lighting half of
 * `examples/geometry.rs`.
 */
import { defineStory } from "./_shared/engine.js";
import {
  makeCube,
  makeGround,
  makePlane,
  makeCheckerPixels,
  hexToRgba,
  orbit,
} from "./_shared/geometry.js";

export default {
  title: "Materials",
};

/**
 * `examples/blinn.rs` — Blinn-Phong shading.
 *
 * A lit mesh needs two things: per-vertex normals, and a material. The normals
 * are what the shader interpolates to get a smooth surface; without them the
 * face would be flat-shaded (or, with the wrong vertex layout, not drawn at
 * all).
 */
export const BlinnPhong = defineStory({
  title: "Blinn-Phong",
  note: "Per-face normals + one directional light. The light direction is a value you can animate.",
  args: {
    tint: "#d95c47",
    lightSpeed: 0.6,
    lightHeight: -0.8,
    ground: true,
  },
  argTypes: {
    tint: { control: "color" },
    lightSpeed: { control: { type: "range", min: 0, max: 3, step: 0.05 } },
    lightHeight: {
      control: { type: "range", min: -2, max: 2, step: 0.05 },
      description: "Y of the light's travel direction — negative puts the sun above",
    },
    ground: { control: "boolean" },
  },
  setup: ({ engine }, { tint, ground }) => {
    const [r, g, b, a] = hexToRgba(tint);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(55);
    engine.setCameraClip(0.1, 200);
    engine.setCameraPosition(3.4, 2.4, 4.6);
    engine.setCameraTarget(0, 0, 0);

    const cube = makeCube(1.8);
    engine.addLitMesh(cube.positions, cube.indices, cube.normals, r, g, b, a);

    if (ground) {
      const plane = makeGround(16, -1.4);
      engine.addMesh(plane.positions, plane.indices, 0.13, 0.15, 0.22, 1);
    }
  },
  frame: ({ engine, t }, { lightSpeed, lightHeight }) => {
    const angle = t * lightSpeed;
    engine.setLightDirection(Math.sin(angle), lightHeight, Math.cos(angle));
  },
});

/**
 * The same mesh, shaded flatly.
 *
 * `addMesh` is the unlit path: no normals, no light, a single colour. Compare
 * the two and the difference between "a material" and "a colour" is obvious.
 */
export const Unlit = defineStory({
  title: "Unlit (flat colour)",
  note: "addMesh takes no normals and ignores the light entirely.",
  args: { tint: "#7c86a8" },
  argTypes: { tint: { control: "color" } },
  setup: ({ engine }, { tint }) => {
    const [r, g, b, a] = hexToRgba(tint);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraPosition(3.4, 2.4, 4.6);
    engine.setCameraTarget(0, 0, 0);

    const cube = makeCube(1.8);
    engine.addMesh(cube.positions, cube.indices, r, g, b, a);
  },
});

/**
 * `examples/image.rs` — a texture on a plane.
 *
 * The plane is built to the image's aspect ratio so the picture is not
 * stretched, and the texture is generated in JavaScript rather than fetched, so
 * the story has no dependency on a file.
 *
 * `addTexturedMesh` is the unlit textured path: it samples the texture and
 * nothing else. Lighting a textured surface needs a shader of your own — see
 * the `Custom WGSL` story for how to supply one.
 */
export const Textured = defineStory({
  title: "Textured plane",
  note: "addTexturedMesh with a generated checkerboard — UVs, sampling, and aspect ratio.",
  args: { cells: 8, spin: true },
  argTypes: {
    cells: { control: { type: "range", min: 2, max: 32, step: 1 } },
    spin: { control: "boolean" },
  },
  setup: ({ engine }, { cells }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraPosition(0, 0, 2.6);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraFov(60);

    const texture = makeCheckerPixels(256, cells);
    const aspect = texture.width / texture.height;
    const plane = makePlane(aspect, 1);

    engine.addTexturedMesh(
      plane.positions,
      plane.indices,
      plane.uvs,
      texture.width,
      texture.height,
      texture.rgba,
    );
  },
});

/**
 * `examples/geometry.rs` — more than one light.
 *
 * The default light is already in the scene; `addLight` returns the entity id of
 * an *additional* one, and `setLight` aims it. This is the story that shows why
 * lights are entities and not scene properties.
 */
export const TwoLights = defineStory({
  title: "Two directional lights",
  note: "addLight takes the next free bind index automatically; the default light is untouched.",
  args: {
    tint: "#d95c47",
    secondColour: "#ffcc66",
    secondIntensity: 1.1,
    speed: 0.7,
  },
  argTypes: {
    tint: { control: "color" },
    secondColour: { control: "color" },
    secondIntensity: { control: { type: "range", min: 0, max: 3, step: 0.05 } },
    speed: { control: { type: "range", min: 0, max: 3, step: 0.05 } },
  },
  setup: ({ engine, hud }, { tint, secondColour }) => {
    const [r, g, b, a] = hexToRgba(tint);
    const [sr, sg, sb] = hexToRgba(secondColour);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraPosition(3.4, 2.2, 4.8);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraFov(55);

    const cube = makeCube(1.8);
    engine.addLitMesh(cube.positions, cube.indices, cube.normals, r, g, b, a);

    const plane = makeGround(16, -1.4);
    engine.addMesh(plane.positions, plane.indices, 0.13, 0.15, 0.22, 1);

    // The default light is warm and comes from behind; the added one is cool
    // and orbits, so the two are easy to tell apart.
    engine.setLightDirection(-0.6, -0.9, -0.4);

    const lightId = engine.addLight(1, -1, -1, sr, sg, sb, 1.1);
    hud.set("extra light", `entity ${lightId}`);

    return { lightId };
  },
  frame: ({ engine, state, t }, { secondColour, secondIntensity, speed }) => {
    const [sr, sg, sb] = hexToRgba(secondColour);
    const angle = t * speed;
    engine.setLight(state.lightId, Math.sin(angle), -1, Math.cos(angle), secondIntensity);
    // `setLight` only carries direction and intensity, so the colour is applied
    // once at setup. Changing it live would mean re-creating the light.
    void sr;
    void sg;
    void sb;
  },
});

/**
 * Light intensity, swept from nothing to full.
 *
 * Worth its own story because `intensity` multiplies the light's colour, so a
 * value above 1 blows out to white rather than brightening the hue — the same
 * clamp a physical renderer would apply.
 */
export const LightIntensity = defineStory({
  title: "Light intensity sweep",
  note: "intensity multiplies the light colour; past 1.0 the surface clips to white.",
  args: { tint: "#3f6fb5" },
  argTypes: { tint: { control: "color" } },
  setup: ({ engine, hud }, { tint }) => {
    const [r, g, b, a] = hexToRgba(tint);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraPosition(0, 0, 4.2);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraFov(60);

    // Three cubes, each with its own light, so three intensities are on screen
    // at once.
    const cube = makeCube(1.1);
    const ids = [];
    for (let index = 0; index < 3; index += 1) {
      const offset = (index - 1) * 1.4;
      const positions = Float32Array.from(cube.positions, (value, i) =>
        i % 3 === 0 ? value + offset : value,
      );
      const meshId = engine.addLitMesh(positions, cube.indices, cube.normals, r, g, b, a);

      // Each cube gets its own light aimed from the front, and the light is
      // what varies — the material stays identical.
      const lightId = engine.addLight(0.2, -1, -0.6, 1, 1, 1, 1);
      ids.push({ meshId, lightId, offset });
    }

    hud.set("lights", String(ids.length + 1));

    return { ids };
  },
  frame: ({ engine, state, t }, { speed }) => {
    const rate = speed ?? 0.5;
    state.ids.forEach((entry, index) => {
      const phase = t * rate + index * 0.7;
      const intensity = Math.max(0, Math.sin(phase) * 1.8);
      engine.setLight(entry.lightId, 0.2, -1, -0.6, intensity);
    });
  },
  args: { tint: "#3f6fb5", speed: 0.5 },
  argTypes: {
    tint: { control: "color" },
    speed: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
  },
});
