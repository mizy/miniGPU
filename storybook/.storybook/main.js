/**
 * Storybook configuration for mini_gpu.
 *
 * The wasm package is **not** bundled. Vite would try to turn
 * `mini_gpu_web_bg.wasm` into an asset and trip over `wasm-pack --target web`
 * glue, which is fetch-based ES module code that has no business going through a
 * bundler. Instead `storybook/public/pkg` is a plain static directory — built
 * directly by `make storybook-wasm`, with the `loaders` feature on so the
 * `Loading/` stories have something to load — and the stories load it at runtime
 * from `${BASE_URL}pkg/mini_gpu_web.js`.
 *
 * That has a pleasant side effect: what Storybook renders is byte-for-byte the
 * artifact you would ship to a browser.
 */
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";

const here = dirname(fileURLToPath(import.meta.url));

/** @type {import('@storybook/html-vite').StorybookConfig} */
export default {
  stories: ["../stories/**/*.stories.js"],

  // `public/` holds `pkg/` (the wasm package) and `assets/` (obj/gltf/textures).
  staticDirs: ["../public"],

  // A storybook about a renderer needs exactly zero addons to be useful; the
  // controls panel is core.
  addons: [],

  framework: {
    name: "@storybook/html-vite",
    options: {},
  },

  core: {
    disableTelemetry: true,
  },

  docs: {
    // Autodocs would try to render a canvas-less copy of every story.
    autodocs: false,
  },

  async viteFinal(config) {
    // The stories sit above the Storybook project root, so the dev server has to
    // be allowed to read past it.
    config.server ??= {};
    config.server.fs ??= {};
    config.server.fs.allow = Array.from(
      new Set([...(config.server.fs.allow ?? []), resolve(here, ".."), resolve(here, "../..")]),
    );

    // WebGPU needs a real cross-origin-isolated-ish origin in some browsers;
    // serving on a normal origin is enough for Chrome/Edge/Safari.
    return config;
  },
};
