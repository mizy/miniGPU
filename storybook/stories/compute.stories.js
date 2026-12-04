/**
 * Compute — a shader that draws nothing.
 *
 * `examples/compute.rs`, which deliberately skips the engine: it creates its own
 * `wgpu::Instance` / adapter / device, dispatches one compute pass and reads the
 * result back. The point of the example is "sometimes you just want a device",
 * so this is the one story in the set that is not about a render pass — hence
 * `domOnly`, and hence it does not touch the engine at all.
 *
 * The interesting half is the **readback**, because that is where native and web
 * genuinely diverge:
 *
 * ```rust
 * // examples/compute.rs — fine on native
 * slice.map_async(MapMode::Read, move |r| sender.send(r));
 * device.poll(PollType::wait_indefinitely());   // blocks the thread
 * ```
 *
 * On the web that deadlocks: the callback can only run when the browser's event
 * loop turns, and returning to the event loop is the one thing a blocked thread
 * cannot do. `device.poll` does not block on wasm, so the channel never receives.
 *
 * The fix is to resolve a promise from the callback and await it, which yields to
 * the browser so the callback can fire. That is what `runComputeDemo` does, and
 * this story's only job is to prove the values really did come back.
 */
import { defineStory, loadWasm } from "./_shared/engine.js";

export default {
  title: "Compute",
};

/** Workgroup size declared in `crates/mini_gpu_web/shaders/fill_indices.wgsl`. */
const WORKGROUP_SIZE = 8;

/** The storage buffer's capacity, mirroring the `CAPACITY` constant on the Rust side. */
const CAPACITY = 1024;

/** Run the demo and check it produced `[0, 1, 2, … count - 1]`. */
async function check(count) {
  const { runComputeDemo } = await loadWasm();

  const started = performance.now();
  const values = await runComputeDemo(count);
  const elapsed = performance.now() - started;

  const actual = Array.from(values);
  const expected = Array.from({ length: count }, (_, index) => index);
  const mismatches = actual.findIndex((value, index) => value !== index);

  return {
    count,
    actual,
    expected,
    elapsed,
    workgroups: Math.ceil(count / WORKGROUP_SIZE),
    ok: actual.length === count && mismatches === -1,
    firstMismatch: mismatches,
  };
}

/** The `count → result` table, shared by both stories. */
function renderResult(panel, result) {
  const rows = result.actual
    .slice(0, 16)
    .map((value, index) => {
      const good = value === index;
      return `<tr><td>${index}</td><td>${index}</td><td class="${good ? "ok" : "bad"}">${value}</td></tr>`;
    })
    .join("");

  panel.innerHTML = `
    <h3>dispatch_workgroups(${result.workgroups}) → ${result.actual.length} value${result.actual.length === 1 ? "" : "s"}
      <span class="${result.ok ? "ok" : "bad"}">${result.ok ? "ok" : "failed"}</span></h3>
    <p>
      Count <code>${result.count}</code>, workgroup size <code>${WORKGROUP_SIZE}</code>,
      so <code>ceil(${result.count} / ${WORKGROUP_SIZE}) = ${result.workgroups}</code> workgroup${result.workgroups === 1 ? "" : "s"}.
      Round trip including the readback: <code>${result.elapsed.toFixed(1)} ms</code>.
      ${result.actual.length > 16 ? `<br>Showing the first 16 of ${result.actual.length}.` : ""}
      ${result.ok ? "" : `<br><span class="bad">First mismatch at index ${result.firstMismatch}.</span>`}
    </p>
    <table>
      <tr><th>i</th><th>expected</th><th>actual</th></tr>
      ${rows}
    </table>
  `;
}

/**
 * The readback, with a count you can change.
 *
 * The shader writes `data.values[id.x] = id.x`, so the expected answer is the
 * sequence itself. That makes the assertion worth something: a dispatch that
 * never ran leaves zeros, and a dispatch that ran too few workgroups leaves a
 * tail of zeros — both immediately visible in the table.
 */
export const ComputeReadback = defineStory({
  title: "Compute + readback",
  domOnly: true,
  note: "runComputeDemo: own device, one compute pass, an awaited buffer map.",
  args: { count: 64 },
  argTypes: {
    count: {
      control: { type: "range", min: 1, max: 256, step: 1 },
      description: "How many of the 1024 slots to read back",
    },
  },
  setup: async ({ host, hud }, { count }) => {
    const result = await check(count);

    hud.set("shader", "fill_indices.wgsl");
    hud.set("workgroups", String(result.workgroups));
    hud.set("values", String(result.actual.length));
    hud.set("round trip", `${result.elapsed.toFixed(1)} ms`);
    hud.set("result", result.ok ? "PASS" : "FAIL");
    hud.set("device", "own instance");

    const panel = document.createElement("div");
    panel.className = "story-panel";
    renderResult(panel, result);
    host.append(panel);

    return undefined;
  },
});

/**
 * The wrinkle that makes the workgroup count worth sweeping.
 *
 * The shader is one line with no bounds guard at all:
 *
 * ```wgsl
 * struct Data { values: array<u32, 1024>, }
 *
 * @compute @workgroup_size(8)
 * fn main(@builtin(global_invocation_id) id: vec3<u32>) {
 *     data.values[id.x] = id.x;
 * }
 * ```
 *
 * `dispatch_workgroups(ceil(n / 8))` therefore overshoots whenever `n` is not a
 * multiple of 8, and the extra lanes write slots that nothing asked for. That is
 * harmless here only because those lanes are still inside the fixed 1024-element
 * array — and because `run_compute_demo` clamps `count` to the array's length,
 * so no lane ever indexes past it.
 *
 * The sweep below covers `1`, `7`, `8`, `9` (the workgroup boundary) and `1024`
 * (the whole array), because those are the counts where a missing clamp would
 * show up as a wrong value rather than as a crash.
 */
export const WorkgroupBoundary = defineStory({
  title: "Workgroup boundary sweep",
  domOnly: true,
  note: "1, 7, 8, 9, 1024 — the counts a missing range clamp would break.",
  setup: async ({ host, hud }) => {
    const counts = [1, 7, 8, 9, 16, 64, 100, 255, CAPACITY];
    const results = [];

    for (const count of counts) {
      results.push(await check(count));
    }

    const passed = results.filter((result) => result.ok).length;
    hud.set("counts", String(results.length));
    hud.set("passed", `${passed} / ${results.length}`);
    hud.set("capacity", String(CAPACITY));

    const rows = results
      .map(
        (result) => `
        <tr>
          <td>${result.count}</td>
          <td>${result.workgroups}</td>
          <td>${result.actual.length}</td>
          <td>${result.actual[result.actual.length - 1]}</td>
          <td>${result.elapsed.toFixed(1)} ms</td>
          <td class="${result.ok ? "ok" : "bad"}">${result.ok ? "ok" : `mismatch @ ${result.firstMismatch}`}</td>
        </tr>`,
      )
      .join("");

    const panel = document.createElement("div");
    panel.className = "story-panel";
    panel.innerHTML = `
      <h3>Every count a range bug would hit
        <span class="${passed === results.length ? "ok" : "bad"}">${passed} / ${results.length}</span></h3>
      <p>
        <code>1</code> is the degenerate case; <code>7</code> and <code>8</code> straddle one
        workgroup; <code>9</code> is the first count needing two; <code>${CAPACITY}</code> is the
        whole array. The last-value column is the check that matters — a dispatch that stopped
        short leaves zeros there.
      </p>
      <table>
        <tr><th>count</th><th>workgroups</th><th>values</th><th>last</th><th>round trip</th><th>check</th></tr>
        ${rows}
      </table>
      <p>
        Each row creates its own instance, adapter and device, exactly like
        <code>examples/compute.rs</code> — so nine rows cost noticeably more than
        nine times one value.
      </p>
    `;
    host.append(panel);

    return undefined;
  },
});
