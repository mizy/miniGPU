/**
 * Camera — how the scene is projected, and how a user drives it.
 *
 * Mirrors `examples/camera.rs` (perspective + the map-style controller),
 * `examples/orthographic_camera.rs` and the 2D half of `examples/graph.rs`.
 *
 * `MapController` is a Rust type fed `winit` events, so it has no wasm
 * equivalent: on the web the pointer events are already in JavaScript. What
 * these stories show is that the *camera API* is enough to rebuild it —
 * `setCameraPosition` / `setCameraTarget` are all a pan-orbit controller needs.
 */
import { defineStory } from "./_shared/engine.js";
import { makeCube, makeGround, makeGrid, makeAxes, orbit } from "./_shared/geometry.js";

export default {
  title: "Camera",
};

/** A small scene worth looking at from different angles. */
function dressScene(engine) {
  engine.setBackground(0.03, 0.04, 0.07, 1);

  const ground = makeGround(16, -1.4);
  engine.addMesh(ground.positions, ground.indices, 0.13, 0.15, 0.22, 1);

  const cube = makeCube(1.8);
  return engine.addLitMesh(cube.positions, cube.indices, cube.normals, 0.85, 0.36, 0.28, 1);
}

/**
 * `examples/camera.rs` — orbit, with a perspective camera.
 *
 * The camera position is the only thing that changes; the target stays at the
 * origin. `setCameraFov` and `setCameraClip` are applied once at setup, which is
 * all a lens change needs.
 */
export const PerspectiveOrbit = defineStory({
  title: "Perspective orbit",
  note: "setCameraPosition / setCameraTarget, one full turn. Drag-free and auto-driven.",
  args: { fov: 55, radius: 6.5, speed: 0.22, bob: 0.9 },
  argTypes: {
    fov: { control: { type: "range", min: 20, max: 110, step: 1 } },
    radius: { control: { type: "range", min: 2, max: 20, step: 0.1 } },
    speed: { control: { type: "range", min: 0, max: 1.5, step: 0.01 } },
    bob: { control: { type: "range", min: 0, max: 3, step: 0.05 } },
  },
  setup: ({ engine }, { fov }) => {
    dressScene(engine);
    engine.setCameraFov(fov);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);
  },
  frame: ({ engine, t }, { radius, speed, bob }) => {
    const [x, y, z] = orbit(t, { radius, speed, height: 2.2, bob });
    engine.setCameraPosition(x, y, z);
    return [x, y, z];
  },
});

/**
 * The same scene, driven by the pointer.
 *
 * This is `MapController` rebuilt on top of the public camera API: left-drag
 * orbits, the wheel changes the distance, and the camera always looks at the
 * origin. It exists to show that a controller is a *client* of the engine, not
 * part of it — the engine never sees a mouse event.
 */
export const PointerOrbit = defineStory({
  title: "Pointer-driven orbit",
  note: "Left-drag to orbit, wheel to zoom. A controller built entirely in JavaScript.",
  setup: ({ engine, canvas }) => {
    dressScene(engine);
    engine.setCameraFov(55);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);

    const camera = { azimuth: 0.8, elevation: 0.35, distance: 7 };
    let dragging = false;
    let lastX = 0;
    let lastY = 0;

    const apply = () => {
      const y = Math.sin(camera.elevation) * camera.distance;
      const horizontal = Math.cos(camera.elevation) * camera.distance;
      engine.setCameraPosition(
        Math.sin(camera.azimuth) * horizontal,
        y,
        Math.cos(camera.azimuth) * horizontal,
      );
    };

    const onPointerDown = (event) => {
      dragging = true;
      lastX = event.clientX;
      lastY = event.clientY;
      canvas.setPointerCapture(event.pointerId);
      canvas.style.cursor = "grabbing";
    };

    const onPointerMove = (event) => {
      if (!dragging) return;
      camera.azimuth -= (event.clientX - lastX) * 0.006;
      // Clamp so the camera never flips through the pole.
      camera.elevation = Math.max(
        -1.4,
        Math.min(1.4, camera.elevation + (event.clientY - lastY) * 0.006),
      );
      lastX = event.clientX;
      lastY = event.clientY;
      apply();
    };

    const onPointerUp = (event) => {
      dragging = false;
      canvas.releasePointerCapture?.(event.pointerId);
      canvas.style.cursor = "grab";
    };

    const onWheel = (event) => {
      event.preventDefault();
      camera.distance = Math.max(2, Math.min(30, camera.distance * (1 + event.deltaY * 0.001)));
      apply();
    };

    canvas.style.cursor = "grab";
    canvas.style.touchAction = "none";
    canvas.addEventListener("pointerdown", onPointerDown);
    canvas.addEventListener("pointermove", onPointerMove);
    canvas.addEventListener("pointerup", onPointerUp);
    canvas.addEventListener("pointercancel", onPointerUp);
    canvas.addEventListener("wheel", onWheel, { passive: false });

    apply();

    return {
      camera,
      cleanup() {
        canvas.removeEventListener("pointerdown", onPointerDown);
        canvas.removeEventListener("pointermove", onPointerMove);
        canvas.removeEventListener("pointerup", onPointerUp);
        canvas.removeEventListener("pointercancel", onPointerUp);
        canvas.removeEventListener("wheel", onWheel);
      },
    };
  },
  frame: ({ state }, { spin }) => {
    if (spin) state.camera.azimuth += 0.01;
  },
  args: { spin: false },
  argTypes: { spin: { control: "boolean", description: "Slowly rotate anyway" } },
});

/**
 * `examples/orthographic_camera.rs` — the projection CAD and map viewers want.
 *
 * `setCameraOrthographic(width)` replaces the default camera in place. After
 * that, world units map straight to screen, so there is no perspective
 * foreshortening and a grid stays a grid.
 */
export const Orthographic = defineStory({
  title: "Orthographic",
  note: "setCameraOrthographic: world units map to screen. Camera.freeProjection reports the swap.",
  args: { width: 10, zoom: 1, projection: "orthographic" },
  argTypes: {
    projection: { control: "inline-radio", options: ["perspective", "orthographic"] },
    width: { control: { type: "range", min: 2, max: 30, step: 0.5 } },
    zoom: { control: { type: "range", min: 0.2, max: 4, step: 0.05 } },
  },
  setup: ({ engine, hud }, { projection, width, zoom }) => {
    dressScene(engine);

    if (projection === "orthographic") {
      engine.setCameraOrthographic(width);
      engine.setCameraZoom(zoom);
    } else {
      engine.setCameraFov(55);
    }

    // The camera sits where it would for a perspective view; the projection is
    // the only difference, which makes the two easy to compare.
    engine.setCameraPosition(5, 4, 9);
    engine.setCameraTarget(0, 0, 0);
    engine.setCameraClip(0.1, 400);

    hud.set("projection", engine.cameraProjection);
  },
});

/**
 * `examples/camera.rs` and `examples/orthographic_camera.rs` both add the
 * engine's XYZ axis gizmo. It is three `addLine` calls — the engine has no
 * special "gizmo" object, which is the point.
 */
export const AxisGizmo = defineStory({
  title: "Axis gizmo",
  note: "Three coloured addLine ribbons. No gizmo type — a gizmo is just lines.",
  args: { length: 3, lineWidth: 0.03 },
  argTypes: {
    length: { control: { type: "range", min: 1, max: 8, step: 0.5 } },
    lineWidth: { control: { type: "range", min: 0.01, max: 0.2, step: 0.005 } },
  },
  setup: ({ engine }, { length, lineWidth }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraOrthographic(10);
    engine.setCameraPosition(0, 0, 10);
    engine.setCameraTarget(0, 0, 0);

    for (const axis of makeAxes(length)) {
      engine.addLine(new Float32Array(axis.points.flat()), lineWidth, ...axis.color);
    }
  },
});

/**
 * A wireframe ground grid, the way a viewport draws its reference plane.
 *
 * Every line is a separate `addLine` entity because the API takes a polyline,
 * not a line *list*. At 11 lines it costs nothing; at a thousand it would want
 * a single merged mesh.
 */
export const Grid = defineStory({
  title: "Grid lines",
  note: "addLine once per polyline — 22 draw calls for a 22-line grid.",
  args: { extent: 5, step: 1, lineWidth: 0.02, speed: 0.25 },
  argTypes: {
    extent: { control: { type: "range", min: 2, max: 12, step: 1 } },
    step: { control: { type: "range", min: 0.5, max: 3, step: 0.5 } },
    lineWidth: { control: { type: "range", min: 0.005, max: 0.1, step: 0.005 } },
    speed: { control: { type: "range", min: 0, max: 1, step: 0.05 } },
  },
  setup: ({ engine }, { extent, step, lineWidth }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraOrthographic(extent * 2.4);
    engine.setCameraClip(-100, 100);
    engine.setCameraTarget(0, 0, 0);

    for (const points of makeGrid({ extent, step })) {
      engine.addLine(new Float32Array(points.flat()), lineWidth, 0.35, 0.42, 0.58, 1);
    }

    // The axes sit on top, in colour.
    for (const axis of makeAxes(extent)) {
      engine.addLine(new Float32Array(axis.points.flat()), lineWidth * 1.8, ...axis.color);
    }
  },
  frame: ({ engine, t }, { speed }) => {
    // Drift the camera slightly so the orthographic projection's lack of
    // perspective is visible as motion rather than as a still frame.
    engine.setCameraPosition(Math.sin(t * speed) * 1.5, Math.cos(t * speed) * 1.5, 10);
  },
});
