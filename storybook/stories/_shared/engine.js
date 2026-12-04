/**
 * Shared plumbing for every mini_gpu story.
 *
 * A story is "an isolated canvas that boots the engine and drives it". All of
 * the repetitive parts — instantiating the wasm module once, creating the
 * canvas, the `requestAnimationFrame` loop, the diagnostics panel, resize
 * handling, tearing the GPU device down again — live here so a story file is
 * only ever scene construction plus an optional per-frame hook.
 *
 * ## Why the module is loaded lazily
 *
 * `pkg/` is a static directory, not a bundle input (see `.storybook/main.js`).
 * Loading it through a runtime `import()` means Storybook never tries to parse
 * the `.wasm`, and the artifact on screen is exactly the one you would ship.
 *
 * ## Why teardown is not optional
 *
 * A browser will only hand out so many WebGPU devices at once (Chrome tops out
 * well under a hundred). Navigating between stories would exhaust them within a
 * minute if each one leaked its device, and the failure mode — "no adapter on
 * story #31" — looks exactly like a broken story. So every mount registers a
 * teardown, and the previous mount for the same root is torn down before the
 * next one starts.
 */

/**
 * Root-relative URL for a file served out of `storybook/public/`.
 *
 * Deliberately **not** `import.meta.env.BASE_URL`. Storybook's static build sets
 * Vite's `base` to a relative `./`, so `BASE_URL` resolves against the importing
 * chunk's own directory — which is `/assets/` — and a `pkg/mini_gpu_web.js`
 * import ends up requesting `/assets/pkg/mini_gpu_web.js`, a 404. It only looks
 * fine in the dev server, where `BASE_URL` happens to be `/`.
 *
 * `document.baseURI` is the iframe's own URL, so resolving a root-absolute path
 * against it gives `/pkg/…` in both the dev server and the static build. The
 * trade-off is that a Storybook served from a sub-path would need this to be
 * configurable — but `storybook build` has no `--base` flag to match, so
 * sub-path hosting is unsupported either way.
 */
function staticUrl(path) {
  return new URL(`/${String(path).replace(/^\//, "")}`, document.baseURI).href;
}

/** The wasm module, instantiated once for the whole Storybook session. */
let wasmModule = null;

/**
 * Load and instantiate the wasm package.
 *
 * Resolves to the module namespace, so callers can reach `Engine`,
 * `ImagePixels` and the default `init` export.
 */
export async function loadWasm() {
  if (wasmModule) return wasmModule;

  const mod = await import(/* @vite-ignore */ staticUrl("pkg/mini_gpu_web.js"));

  // Static helpers (`Engine.isWebGpuAvailable`, `Engine.fetchImagePixels`) live
  // in the wasm module, so instantiation has to come first — otherwise they come
  // back as `undefined` and throw an unhelpful TypeError.
  await mod.default();

  // Reachable from the browser console: `__miniGpuWasm.Engine.setLogLevel("debug")`
  // turns on the engine's own diagnostics without a rebuild. Worth having,
  // because a blank canvas and a healthy-looking frame counter are otherwise
  // impossible to tell apart from the outside.
  globalThis.__miniGpuWasm = mod;

  wasmModule = mod;
  return mod;
}

/** Teardown callbacks, keyed by the story root they belong to. */
const activeMounts = new WeakMap();

export const WEBGPU_HELP = [
  "This browser does not expose navigator.gpu, so no story can run.",
  "",
  "WebGPU needs Chrome/Edge 113+, Safari 18+ or Firefox 141+",
  "on a machine with a supported GPU.",
].join("\n");

/**
 * Boot a story.
 *
 * @param {HTMLElement} root           Storybook's story root.
 * @param {object}      spec
 * @param {string}      spec.title     Shown in the diagnostics panel.
 * @param {Function}    spec.setup     `async ({ engine, hud, host, notice }) => state`
 * @param {Function}   [spec.frame]    `({ engine, state, t, dt, frame }) => void`
 * @param {boolean}    [spec.domOnly]  Skip the canvas and the engine entirely.
 *   For stories that are about something *other* than a render pass — the
 *   compute one creates its own device, exactly like `examples/compute.rs`,
 *   which is the whole point it is making.
 */
export async function mountStory(root, spec) {
  // Storybook re-runs `play` when a control changes, on the *same* root, so the
  // previous mount has to go first — otherwise every knob tweak leaks a device.
  activeMounts.get(root)?.();

  const host = document.createElement("div");
  host.className = spec.domOnly ? "story-host story-host--dom" : "story-host";
  host.dataset.state = "booting";

  const hud = createHud(spec.title, spec.note);
  const notice = document.createElement("div");
  notice.className = "story-notice";
  notice.hidden = true;

  let canvas = null;
  if (!spec.domOnly) {
    canvas = document.createElement("canvas");
    canvas.className = "story-canvas";
    canvas.width = 960;
    canvas.height = 540;
    host.append(canvas);
  }
  host.append(hud.element, notice);
  root.replaceChildren(host);

  let engine = null;
  let rafId = 0;
  let disposed = false;
  let cleanup = null;

  const dispose = () => {
    if (disposed) return;
    disposed = true;
    if (rafId) cancelAnimationFrame(rafId);
    observer.disconnect();
    // A story that attached pointer or key listeners gets to detach them here.
    try {
      cleanup?.();
    } catch (error) {
      console.warn("story cleanup failed", error);
    }
    // Releases the WebGPU device. Without this, story #30 fails to find an
    // adapter and looks like a bug in the engine.
    try {
      engine?.free();
    } catch (error) {
      console.warn("engine teardown failed", error);
    }
    activeMounts.delete(root);
  };

  // Storybook unmounts the story root asynchronously; watch for it.
  const observer = new MutationObserver(() => {
    if (!host.isConnected) dispose();
  });
  observer.observe(root.isConnected ? document.body : root, {
    childList: true,
    subtree: true,
  });

  activeMounts.set(root, dispose);

  function fail(message) {
    notice.hidden = false;
    notice.textContent = message;
    console.error(message);
  }

  try {
    if (spec.domOnly) {
      // No wasm needed up front; the story decides what to load.
      const result = await spec.setup?.({ host, hud, notice, canvas: null });
      if (disposed) return;
      cleanup = result?.cleanup ?? null;
      host.dataset.state = "ready";
      return;
    }

    const { Engine } = await loadWasm();
    if (disposed) return;

    if (!Engine.isWebGpuAvailable()) {
      fail(WEBGPU_HELP);
      return;
    }

    engine = await Engine.createOnCanvas(canvas);
    if (disposed) {
      engine.free();
      return;
    }

    hud.set("adapter", engine.adapter);
    hud.set("backend", engine.backend);
    hud.set("surface", engine.surfaceFormat);

    const state = (await spec.setup?.({ engine, hud, notice, host, canvas })) ?? undefined;
    cleanup = state?.cleanup ?? null;

    host.dataset.state = "ready";

    const started = performance.now();
    let previous = started;
    let frame = 0;
    let fpsFrames = 0;
    let fpsSince = started;

    const tick = (now) => {
      if (disposed) return;
      const t = (now - started) / 1000;
      const dt = Math.min((now - previous) / 1000, 0.1);
      previous = now;
      frame += 1;

      try {
        // The story gets to move things first (light, camera, sprites…), then the
        // harness asks the engine for one frame. The engine owns no loop, so if
        // this call is missing the canvas simply never changes — while the fps
        // counter happily reports 60.
        spec.frame?.({ engine, state, t, dt, frame });
        engine.renderFrame();
      } catch (error) {
        fail(String(error?.stack ?? error));
        return;
      }

      // A hard failure is reported once through `lastError` rather than thrown,
      // so the loop can keep going and the screenshot still shows the last
      // good frame.
      if (engine.lastError && notice.hidden) {
        fail(`renderFrame failed:\n${engine.lastError}`);
      }

      fpsFrames += 1;
      if (now - fpsSince >= 500) {
        hud.set("fps", ((fpsFrames * 1000) / (now - fpsSince)).toFixed(0));
        hud.set("canvas", `${engine.width}×${engine.height}`);
        hud.set("frames", String(engine.frameCount));
        fpsFrames = 0;
        fpsSince = now;
      }

      rafId = requestAnimationFrame(tick);
    };

    rafId = requestAnimationFrame(tick);
  } catch (error) {
    fail(String(error?.stack ?? error));
  }
}

/**
 * The diagnostics panel in the corner of every story.
 *
 * The one-line note is the story's own explanation of what it is showing. It
 * lives in the canvas rather than in a docs pane so that a screenshot — and the
 * headless verification run — carries the context with it.
 */
function createHud(title, note) {
  const element = document.createElement("div");
  element.className = "story-hud";

  const heading = document.createElement("h2");
  heading.textContent = title ?? "mini_gpu";
  element.append(heading);

  if (note) {
    const paragraph = document.createElement("p");
    paragraph.className = "story-note";
    paragraph.textContent = note;
    element.append(paragraph);
  }

  const list = document.createElement("dl");
  const values = new Map();

  const appendRow = (key) => {
    const dt = document.createElement("dt");
    dt.textContent = key;
    const dd = document.createElement("dd");
    dd.textContent = "—";
    // Stable hook for the headless verification run (`make probe` at the repo
    // root), which reads these back out of the DOM.
    dd.dataset.hud = key;
    list.append(dt, dd);
    values.set(key, dd);
  };

  /**
   * Write a cell, creating it on first use.
   *
   * Stories add their own rows — a projection mode, a load duration, a compute
   * result — so the harness does not have to guess what they will want to report.
   */
  const set = (key, value) => {
    if (!values.has(key)) appendRow(key);
    values.get(key).textContent = value;
  };

  for (const key of ["adapter", "backend", "surface", "canvas", "fps", "frames"]) {
    appendRow(key);
  }
  element.append(list);

  return { element, set };
}

/**
 * Build a story's exports from a terse description.
 *
 * Keeps each story file down to what it actually demonstrates:
 *
 * ```js
 * export const Lit = defineStory({
 *   title: "Blinn-Phong",
 *   note: "Per-vertex normals, one directional light.",
 *   args: { tint: "#d95c47" },
 *   setup: async ({ engine }, { tint }) => { … },
 *   frame: ({ engine, t }) => { … },
 * });
 * ```
 *
 * `setup` runs once and its return value is handed to `frame` as `state` — that
 * is where a story keeps the handles it needs to animate (`entityId`s, a clock,
 * the list of glow sprites…).
 */
export function defineStory({ title, note, args, argTypes, setup, frame, domOnly }) {
  return {
    args,
    argTypes,
    render: () => "<div></div>",
    async play({ canvasElement, args: storyArgs }) {
      await mountStory(canvasElement, {
        title,
        note,
        domOnly,
        setup: (context) => setup?.(context, storyArgs),
        frame: frame ? (context) => frame(context, storyArgs) : undefined,
      });
    },
  };
}

/**
 * Absolute URL for a file under `public/examples/`.
 *
 * `make storybook-assets` copies `examples/models` and `examples/case.jpg` into
 * `storybook/public/examples`, so the loading stories exercise the same files the
 * desktop examples do. It is not called `assets/` because that is where Vite puts
 * its own hashed chunks in a static build, and two unrelated things sharing a
 * directory name is a trap for the next person.
 */
export function assetUrl(path) {
  return staticUrl(`examples/${String(path).replace(/^\//, "")}`);
}

/** Fetch a URL as bytes. */
export async function fetchBytes(url) {
  const response = await fetch(url);
  if (!response.ok) {
    throw new Error(`GET ${url} -> ${response.status} ${response.statusText}`);
  }
  return new Uint8Array(await response.arrayBuffer());
}
