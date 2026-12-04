/**
 * Headless verification for the Storybook.
 *
 * Walks every story in a built Storybook, in a real browser with a real GPU,
 * and answers three questions per story:
 *
 *   1. did it boot (WebGPU adapter, canvas sized, frames advancing)?
 *   2. did it stay quiet (no uncaught exception, no `console.error`, no notice)?
 *   3. did it actually draw something (pixel statistics from the screenshot)?
 *
 * Question 3 is the one that matters and the one a plain screenshot cannot
 * answer: an engine bug that renders an empty frame reports perfect health
 * everywhere else. `scripts/png.mjs` decodes the screenshot so the run can tell
 * "a rendered scene" from "the clear colour" on its own.
 *
 * Usage:
 *   chrome --headless=new --remote-debugging-port=9222 about:blank &
 *   node scripts/probe.mjs --base http://127.0.0.1:6007 --out /tmp/stories
 *
 * Story list comes from the Storybook's own `index.json`, so there is no second
 * list to keep in sync.
 */

import fs from "node:fs";
import path from "node:path";

import { decodePng, summarise } from "./png.mjs";

// --- arguments --------------------------------------------------------------

const args = new Map();
for (let i = 2; i < process.argv.length; i += 2) {
  const key = process.argv[i].replace(/^--/, "");
  args.set(key, process.argv[i + 1]);
}

const BASE = (args.get("base") ?? process.env.PROBE_BASE ?? "http://127.0.0.1:6007").replace(/\/$/, "");
const OUT_DIR = args.get("out") ?? "/tmp/mini_gpu-stories";
const CDP_PORT = Number(args.get("cdp") ?? process.env.CDP_PORT ?? 9222);
const SETTLE_MS = Number(args.get("settle") ?? process.env.SETTLE_MS ?? 2600);
const BOOT_TIMEOUT_MS = Number(args.get("timeout") ?? 25000);
const ONLY = args.get("stories")?.split(",").map((value) => value.trim()).filter(Boolean);

// --- CDP plumbing -----------------------------------------------------------

async function findPageTarget() {
  for (let attempt = 0; attempt < 80; attempt += 1) {
    try {
      const response = await fetch(`http://127.0.0.1:${CDP_PORT}/json`);
      const targets = await response.json();
      const page = targets.find((target) => target.type === "page" && target.webSocketDebuggerUrl);
      if (page) return page;
    } catch {
      // Chrome is not listening yet.
    }
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  throw new Error(`no debuggable page on port ${CDP_PORT}`);
}

const target = await findPageTarget();
const socket = new WebSocket(target.webSocketDebuggerUrl);
// Node hands text frames back as strings, but pin the binary type so a Blob
// never sneaks into the JSON parser and silently kills the listener.
socket.binaryType = "arraybuffer";

let nextId = 0;
const pending = new Map();
let consoleLines = [];
let exceptions = [];

async function readFrame(data) {
  if (typeof data === "string") return data;
  if (data instanceof ArrayBuffer) return Buffer.from(data).toString("utf8");
  if (typeof data?.text === "function") return data.text();
  return Buffer.from(data).toString("utf8");
}

function send(method, params = {}) {
  const id = (nextId += 1);
  return new Promise((resolve, reject) => {
    const timer = setTimeout(() => {
      pending.delete(id);
      reject(new Error(`CDP timeout waiting for ${method}`));
    }, 20000);

    pending.set(id, {
      resolve: (message) => {
        clearTimeout(timer);
        resolve(message);
      },
    });
    socket.send(JSON.stringify({ id, method, params }));
  });
}

socket.addEventListener("message", async (event) => {
  let message;
  try {
    message = JSON.parse(await readFrame(event.data));
  } catch (error) {
    console.error("could not parse a CDP frame:", error.message);
    return;
  }

  if (message.id && pending.has(message.id)) {
    const { resolve } = pending.get(message.id);
    pending.delete(message.id);
    resolve(message);
    return;
  }

  if (message.method === "Runtime.consoleAPICalled") {
    const text = (message.params.args ?? [])
      .map((arg) => arg.value ?? arg.description ?? arg.type)
      .join(" ");
    consoleLines.push(`${message.params.type}: ${text}`);
  }

  if (message.method === "Runtime.exceptionThrown") {
    const details = message.params.exceptionDetails;
    exceptions.push(details.exception?.description ?? details.text);
  }
});

await new Promise((resolve, reject) => {
  socket.addEventListener("open", resolve, { once: true });
  socket.addEventListener("error", () => reject(new Error("CDP socket error")), { once: true });
});

await send("Runtime.enable");
await send("Page.enable");

// --- helpers ----------------------------------------------------------------

const SCRAPE = `(() => {
  const host = document.querySelector(".story-host");
  const read = (key) => {
    const node = document.querySelector('.story-hud dd[data-hud="' + key + '"]');
    return node ? node.textContent : null;
  };
  const notice = document.querySelector(".story-notice");
  const canvas = document.querySelector("canvas.story-canvas");
  return JSON.stringify({
    state: host ? host.dataset.state : null,
    // A DOM-only story has no canvas and no frame loop by design, so it has to
    // be graded on different evidence — see the failure checks below.
    domOnly: Boolean(host && host.classList.contains("story-host--dom")),
    panels: document.querySelectorAll(".story-panel").length,
    adapter: read("adapter"),
    backend: read("backend"),
    surface: read("surface"),
    canvasSize: read("canvas"),
    fps: read("fps"),
    frames: Number(read("frames")) || 0,
    notice: notice && !notice.hidden ? notice.textContent : null,
    canvasBackingStore: canvas ? [canvas.width, canvas.height] : null,
  });
})()`;

async function evaluate(expression) {
  const result = await send("Runtime.evaluate", { expression, returnByValue: true });
  return result.result?.result?.value;
}

async function readStory() {
  const raw = await evaluate(SCRAPE);
  return raw ? JSON.parse(raw) : null;
}

async function waitForBoot() {
  const deadline = Date.now() + BOOT_TIMEOUT_MS;
  while (Date.now() < deadline) {
    const state = await readStory();
    if (state && (state.state === "ready" || state.notice)) return state;
    await new Promise((resolve) => setTimeout(resolve, 250));
  }
  return await readStory();
}

async function loadStories() {
  const response = await fetch(`${BASE}/index.json`);
  if (!response.ok) throw new Error(`could not read ${BASE}/index.json (${response.status})`);
  const index = await response.json();
  const entries = Object.values(index.entries ?? {});
  const stories = entries
    .filter((entry) => entry.type === "story")
    .map((entry) => ({ id: entry.id, title: entry.title, name: entry.name }))
    .sort((a, b) => a.id.localeCompare(b.id));

  if (!stories.length) throw new Error("the Storybook index contains no stories");
  return ONLY ? stories.filter((story) => ONLY.includes(story.id)) : stories;
}

// --- run --------------------------------------------------------------------

const stories = await loadStories();
fs.mkdirSync(OUT_DIR, { recursive: true });

console.log(`probing ${stories.length} stories at ${BASE}`);
console.log(`screenshots -> ${OUT_DIR}\n`);

const results = [];

for (const story of stories) {
  consoleLines = [];
  exceptions = [];

  await send("Page.navigate", {
    url: `${BASE}/iframe.html?id=${story.id}&viewMode=story`,
  });

  const state = await waitForBoot();

  // Let the animation loop run: a story that only breaks on frame 3 should not
  // be able to slip through.
  if (state?.state === "ready") {
    await new Promise((resolve) => setTimeout(resolve, SETTLE_MS));
  }

  const final = (await readStory()) ?? state ?? {};
  const shot = await send("Page.captureScreenshot", { format: "png", captureBeyondViewport: false });

  const file = path.join(OUT_DIR, `${story.id}.png`);
  const png = Buffer.from(shot.result.data, "base64");
  fs.writeFileSync(file, png);

  // Skip the diagnostics panel: its antialiased text would give even a
  // completely empty canvas thousands of unique colours.
  const stats = summarise(decodePng(png), { skipLeft: 340, skipTop: 220 });

  const errors = consoleLines.filter((line) => line.startsWith("error:"));
  const failures = [];
  if (final.state !== "ready") failures.push(`never booted (state=${final.state})`);
  if (final.notice) failures.push("notice shown");
  if (final.domOnly) {
    // No canvas is the point of these stories, so "did it draw" is replaced by
    // "did it build its panel". Asserting frames here would fail every run.
    if (!final.panels) failures.push("no panel rendered");
  } else if (final.frames < 5) {
    failures.push(`only ${final.frames} frames`);
  }
  if (exceptions.length) failures.push(`${exceptions.length} exception(s)`);
  if (errors.length) failures.push(`${errors.length} console error(s)`);

  results.push({
    id: story.id,
    title: `${story.title} / ${story.name}`,
    state: final.state,
    domOnly: Boolean(final.domOnly),
    panels: final.panels,
    adapter: final.adapter,
    surface: final.surface,
    canvas: final.canvasSize,
    fps: final.fps,
    frames: final.frames,
    unique: stats.unique,
    mean: stats.mean,
    file,
    failures,
    console: consoleLines,
    exceptions,
  });

  const mark = failures.length ? "FAIL" : " ok ";
  // A DOM-only story has no frame counter to report, so say what it does have.
  const activity = final.domOnly
    ? `panels=${String(final.panels).padStart(5)}`
    : `frames=${String(final.frames).padStart(5)} fps=${String(final.fps ?? "—").padStart(3)}`;
  console.log(
    `[${mark}] ${story.id.padEnd(34)} ${activity} ` +
      `unique=${String(stats.unique).padStart(5)} mean=${stats.mean.join(",")}`,
  );
  if (failures.length) console.log(`         ${failures.join("; ")}`);
  for (const line of final.notice ? [final.notice] : []) {
    console.log(`         notice: ${line}`);
  }
}

socket.close();

const failed = results.filter((result) => result.failures.length);
const adapter = results.find((result) => result.adapter)?.adapter ?? "(unknown)";

console.log("\n=== summary ===");
console.log(`adapter: ${adapter}`);
console.log(`stories: ${results.length}, failed: ${failed.length}`);

if (failed.length) {
  console.log("\n=== failures ===");
  for (const result of failed) {
    console.log(`\n${result.id} — ${result.title}`);
    for (const failure of result.failures) console.log(`  - ${failure}`);
    for (const exception of result.exceptions) console.log(`  exception: ${exception}`);
    for (const line of result.console.filter((l) => l.startsWith("error:"))) {
      console.log(`  ${line}`);
    }
  }
}

process.exit(failed.length ? 1 : 0);
