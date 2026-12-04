/**
 * Basics — the smallest things the engine can do.
 *
 * Mirrors `examples/window.rs` (a bare clear) and `examples/triangle.rs` (a
 * hand-written WGSL material).
 */
import { defineStory } from "./_shared/engine.js";
import { hexToRgba } from "./_shared/geometry.js";

export default {
  title: "Basics",
};

/**
 * `examples/window.rs` — open a surface and clear it.
 *
 * There is no geometry and no draw system doing anything: this is the cost of
 * *existing*, which is what makes it a useful baseline when a later story looks
 * unexpectedly slow.
 */
export const Clear = defineStory({
  title: "Clear only",
  note: "No geometry, no draws — just the clear colour. The frame counter still runs.",
  args: { colour: "#0d1017" },
  argTypes: {
    colour: { control: "color", description: "Clear colour" },
  },
  setup: async ({ engine }, { colour }) => {
    const [r, g, b, a] = hexToRgba(colour);
    engine.setBackground(r, g, b, a);
  },
});

/**
 * The clear colour is a value in the scene, not a CSS property, so writing it
 * every frame is free — and this story proves the frame loop really does run
 * even when nothing is drawn.
 */
export const ClearThenPresent = defineStory({
  title: "Clear, with a moving value",
  note: "The scene's background is a plain value you can rewrite every frame.",
  args: { hue: 0.58 },
  argTypes: {
    hue: { control: { type: "range", min: 0, max: 1, step: 0.01 } },
  },
  setup: ({ engine }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
  },
  frame: ({ engine, t }, { hue }) => {
    const pulse = 0.5 + 0.5 * Math.sin(t * 0.5);
    const value = 0.06 + pulse * 0.1;
    engine.setBackground(value * Math.cos(hue * 6.28) * 0.5, value * 0.7, value, 1);
  },
});

/**
 * `examples/triangle.rs` — a material that is nothing but your own WGSL.
 *
 * The shader writes clip-space coordinates directly, so there is no camera
 * involved at all: the two triangles are hand-placed in normalised device
 * coordinates. `uniforms` is a flat `f32` array that lands in the material's
 * group-0 uniform buffer, which is how the colour gets in.
 *
 * Note the alpha of `0.4` the shader returns: the raw `Material` path enables
 * alpha blending, so the triangles are translucent against the clear colour.
 */
export const CustomShader = defineStory({
  title: "Custom WGSL",
  note: "addShaderMesh: position-only vertices, no camera, one vec4 uniform for the colour.",
  args: { tint: "#ff0080", alpha: 0.4 },
  argTypes: {
    tint: { control: "color" },
    alpha: { control: { type: "range", min: 0.05, max: 1, step: 0.05 } },
  },
  setup: ({ engine }, { tint, alpha }) => {
    const [r, g, b] = hexToRgba(tint);

    engine.setBackground(0.04, 0.05, 0.08, 1);

    // A uniform buffer is 16 bytes minimum, so a `vec4` is the natural shape.
    const shader = `
      @group(0) @binding(0) var<uniform> tint: vec4<f32>;

      @vertex
      fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
        return vec4<f32>(pos, 1.0);
      }

      @fragment
      fn fs_main() -> @location(0) vec4<f32> {
        return vec4<f32>(tint.rgb, tint.a);
      }
    `;

    const uniforms = [r, g, b, alpha];

    // First triangle.
    engine.addShaderMesh(
      new Float32Array([0.5, 0.5, 0, -0.5, 0.5, 0, 0, 0, 0]),
      new Uint32Array([0, 1, 2]),
      shader,
      uniforms,
    );

    // Second triangle, offset to the left. The Rust example points this one at
    // the first triangle's material index rather than building a second
    // pipeline; the JS API has no material handle to share, so it gets its own.
    engine.addShaderMesh(
      new Float32Array([-1, -1, 1, 1, 1, 0, 1, -1, 1]),
      new Uint32Array([0, 1, 2]),
      shader,
      uniforms,
    );
  },
});

/**
 * The shader preprocessor, reachable from JavaScript.
 *
 * `#include <CameraUniform>` pulls in the engine's own struct, and `#define` /
 * `#ifdef` let one source serve several variants. This is the same parser the
 * built-in materials go through, so a user shader and a built-in one are on
 * equal footing.
 */
export const ShaderPreprocessor = defineStory({
  title: "Shader preprocessor",
  note: "#include <CameraUniform> plus #define/#ifdef, resolved before the module reaches wgpu.",
  args: { useCamera: true, tint: "#8fd6ff" },
  argTypes: {
    useCamera: { control: "boolean", description: "Toggle the #ifdef branch" },
    tint: { control: "color" },
  },
  setup: ({ engine }, { useCamera, tint }) => {
    const [r, g, b] = hexToRgba(tint);

    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraPosition(0, 0, 3);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraFov(60);

    const shader = `
      #include <CameraUniform>

      // The include emits the struct, not the binding — declaring it is still
      // the shader's job, and forgetting it fails at pipeline creation.
      @group(1) @binding(0) var<uniform> camera: CameraUniform;
      @group(0) @binding(0) var<uniform> tint: vec4<f32>;

      #define USE_CAMERA

      @vertex
      fn vs_main(@location(0) pos: vec3<f32>) -> @builtin(position) vec4<f32> {
        #ifdef USE_CAMERA
          return camera.projection_matrix * camera.view_matrix * vec4<f32>(pos, 1.0);
        #else
          return vec4<f32>(pos, 1.0);
        #endif
      }

      @fragment
      fn fs_main() -> @location(0) vec4<f32> {
        return vec4<f32>(tint.rgb, 1.0);
      }
    `;

    // Whether the camera path is live is decided by the *source*, so this
    // control rewrites the source rather than the uniform.
    const source = useCamera ? shader : shader.replace("#define USE_CAMERA", "");

    engine.addShaderMesh(
      new Float32Array([-1, -1, 0, 1, -1, 0, 1, 1, 0, -1, -1, 0, 1, 1, 0, -1, 1, 0]),
      new Uint32Array([0, 1, 2, 3, 4, 5]),
      source,
      [r, g, b, 1],
    );
  },
});
