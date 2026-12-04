/**
 * Sprites — camera-facing quads generated in the vertex shader.
 *
 * `examples/sprite.rs` and the sprite half of `examples/graph.rs`.
 *
 * A sprite is not a plane with a rotation applied. It is four vertices
 * manufactured in the vertex shader from one centre point, then offset in *view*
 * space — which is why it billboards for free, and why `size` is measured in
 * view-space units rather than pixels or normalised screen coordinates.
 *
 * These stories also pin down two things about the built-in sprite material that
 * are easy to be surprised by: sprites shrink with distance (the default
 * `size_attenuation` path), and the quad is masked to a **disc** by a radial
 * SDF in the fragment shader with no way to opt out.
 */
import { defineStory } from "./_shared/engine.js";
import {
  makeSolidPixels,
  makeGlowPixels,
  makeDiscPixels,
  orbit,
} from "./_shared/geometry.js";

export default {
  title: "Sprites",
};

/**
 * `examples/sprite.rs` with the texture left as the built-in white one.
 *
 * Worth seeing before any textured sprite, because the shape is the surprise:
 * the fragment shader rejects anything outside the inscribed circle, so
 * `addSprite` produces a white **disc**, not a white square.
 */
export const WhiteDisc = defineStory({
  title: "Default sprite (white disc)",
  note: "addSprite uses a 1×1 white texture — and the quad is SDF-masked to a disc.",
  args: { size: 0.7, radius: 4.5, speed: 0.3 },
  argTypes: {
    size: { control: { type: "range", min: 0.1, max: 2, step: 0.02 } },
    radius: { control: { type: "range", min: 1.5, max: 12, step: 0.1 } },
    speed: { control: { type: "range", min: 0, max: 1.5, step: 0.01 } },
  },
  setup: ({ engine, hud }, { size }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraTarget(0, 0, 0);

    // Six sprites on a ring, so the billboarding is obvious as the camera moves:
    // a plane in this arrangement would turn edge-on.
    const ids = [];
    for (let index = 0; index < 6; index += 1) {
      const angle = (index / 6) * Math.PI * 2;
      const id = engine.addSprite(Math.cos(angle) * 2.4, Math.sin(index * 1.1) * 0.6, Math.sin(angle) * 2.4, size);
      ids.push({ id, angle });
    }

    hud.set("sprites", String(ids.length));

    return { ids };
  },
  frame: ({ engine, state, t }, { size, radius, speed }) => {
    const [x, y, z] = orbit(t, { radius, speed, height: 1.6, bob: 0.7 });
    engine.setCameraPosition(x, y, z);

    // `size` is a live value on the material, so a control change is visible
    // without rebuilding the sprites.
    state.ids.forEach(({ id, angle }, index) => {
      const pulse = size * (1 + Math.sin(t * 1.4 + index) * 0.22);
      engine.setSpriteSize(id, pulse);
      engine.setSpritePosition(id, Math.cos(angle + t * 0.2) * 2.4, Math.sin(index * 1.1 + t * 0.5) * 0.6, Math.sin(angle + t * 0.2) * 2.4);
    });
  },
});

/**
 * Textured sprites, with the textures generated rather than fetched.
 *
 * `addSpriteFromPixels` takes the same `{ width, height, rgba }` record that
 * `Engine.fetchImagePixels` returns, so a generated texture and a decoded file
 * are interchangeable here.
 *
 * The mask is always circular, so the useful textures are the ones that are
 * already round — a soft radial glow, or a shaded disc with a visible rim.
 */
export const TexturedDisc = defineStory({
  title: "Textured sprites (generated)",
  note: "addSpriteFromPixels with a glow and a shaded disc. The disc mask makes round textures the useful ones.",
  args: { size: 1.5, spin: 0.25, ring: true },
  argTypes: {
    size: { control: { type: "range", min: 0.3, max: 4, step: 0.05 } },
    spin: { control: { type: "range", min: 0, max: 1, step: 0.01 } },
    ring: { control: "boolean", description: "Add the four dimmer satellites" },
  },
  setup: ({ engine, hud }, { size, ring }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 200);
    engine.setCameraPosition(0, 1.4, 6.4);
    engine.setCameraTarget(0, 0, 0);

    const glowWarm = makeGlowPixels(96, [255, 214, 150], 2.2);
    const glowCool = makeGlowPixels(96, [148, 206, 255], 2.6);
    const shaded = makeDiscPixels(128, [255, 238, 200], [188, 62, 58]);

    const centreId = engine.addSpriteFromPixels(0, 0, 0, size, shaded.width, shaded.height, shaded.rgba);

    const satellites = [];
    if (ring) {
      for (let index = 0; index < 4; index += 1) {
        const angle = (index / 4) * Math.PI * 2;
        const texture = index % 2 === 0 ? glowWarm : glowCool;
        const id = engine.addSpriteFromPixels(
          Math.cos(angle) * 3,
          0,
          Math.sin(angle) * 3,
          size * 0.62,
          texture.width,
          texture.height,
          texture.rgba,
        );
        satellites.push({ id, angle });
      }
    }

    hud.set("sprites", String(satellites.length + 1));
    hud.set("texture", `${shaded.width}×${shaded.height}`);

    return { centreId, satellites };
  },
  frame: ({ engine, state, t }, { size, spin }) => {
    const angle = t * spin;
    engine.setSpritePosition(state.centreId, 0, Math.sin(t * 0.8) * 0.35, 0);
    engine.setSpriteSize(state.centreId, size * (1 + Math.sin(t * 1.6) * 0.06));

    state.satellites.forEach(({ id, angle: base }, index) => {
      const a = base + angle;
      engine.setSpritePosition(id, Math.cos(a) * 3, Math.sin(t * 0.9 + index) * 0.5, Math.sin(a) * 3);
    });
  },
});

/**
 * The thing to know before sizing a sprite: the default material attenuates.
 *
 * Six sprites of the *same* `size` are placed at increasing depth. Because the
 * quad is offset in view space at the sprite's own depth, it shrinks with
 * distance exactly like a world-space object would — the size argument is in
 * view-space units, not a fraction of the viewport.
 *
 * `SpriteMaterialConfig::size_attenuation = false` is the opt-out, and it
 * collapses the quad onto the camera plane; the JS API's built-in sprite always
 * takes the attenuating default.
 */
export const DepthAttenuation = defineStory({
  title: "Depth attenuation",
  note: "Identical size, increasing depth. Sprites attenuate — `size` is not a screen fraction.",
  args: { size: 1.2, count: 6, spacing: 4, sway: 0.4 },
  argTypes: {
    size: { control: { type: "range", min: 0.3, max: 4, step: 0.05 } },
    count: { control: { type: "range", min: 2, max: 20, step: 1 } },
    spacing: { control: { type: "range", min: 1.5, max: 10, step: 0.1 } },
    sway: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
  },
  setup: ({ engine, hud }, { size, count, spacing }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(50);
    engine.setCameraClip(0.1, 400);

    // Camera at the origin looking straight down −Z, so depth is literal and the
    // only variable is distance.
    engine.setCameraPosition(0, 0, 0);
    engine.setCameraTarget(0, 0, -1);

    const glow = makeGlowPixels(96, [190, 220, 255], 2.0);
    const ids = [];
    for (let index = 0; index < count; index += 1) {
      const z = -(3 + index * spacing);
      const id = engine.addSpriteFromPixels(0, 0, z, size, glow.width, glow.height, glow.rgba);
      ids.push({ id, z });
    }

    hud.set("sprites", String(ids.length));
    hud.set("nearest z", ids[0].z.toFixed(1));
    hud.set("farthest z", ids[ids.length - 1].z.toFixed(1));
    hud.set("same size", String(size));

    return { ids };
  },
  frame: ({ engine, state, t }, { sway }) => {
    // A gentle sideways drift so the row is unmistakably in depth rather than
    // painted on the screen.
    state.ids.forEach(({ id, z }, index) => {
      const offset = Math.sin(t * 1.2 + index * 0.4) * sway;
      engine.setSpritePosition(id, offset, Math.sin(t * 0.9 + index * 0.25) * sway * 0.5, z);
    });
  },
});

/**
 * A swarm, to show what the per-frame setters cost.
 *
 * Every sprite here is moved and resized each frame through
 * `setSpritePosition` / `setSpriteSize`, which are small buffer writes. At this
 * count that is free; the interesting part is that a sprite is a full entity, so
 * a thousand of them is a thousand draws — which is exactly the case
 * `addInstancedMesh` exists for.
 */
export const Swarm = defineStory({
  title: "Swarm (per-frame setters)",
  note: "Every sprite moved and resized per frame. Sprites are entities, so this is one draw call each.",
  args: { count: 90, size: 0.34, radius: 5, speed: 0.5, pulse: 0.5 },
  argTypes: {
    count: { control: { type: "range", min: 10, max: 300, step: 5 } },
    size: { control: { type: "range", min: 0.05, max: 1.2, step: 0.01 } },
    radius: { control: { type: "range", min: 1, max: 12, step: 0.1 } },
    speed: { control: { type: "range", min: 0, max: 2, step: 0.05 } },
    pulse: { control: { type: "range", min: 0, max: 1, step: 0.05 } },
  },
  setup: ({ engine, hud }, { count, size, radius }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(55);
    engine.setCameraClip(0.1, 300);
    engine.setCameraPosition(0, 0, radius * 2.6);
    engine.setCameraTarget(0, 0, 0);

    const cool = makeGlowPixels(64, [150, 200, 255], 2.4);
    const warm = makeGlowPixels(64, [255, 200, 140], 2.4);

    const sprites = [];
    for (let index = 0; index < count; index += 1) {
      const texture = index % 5 === 0 ? warm : cool;
      // A deterministic pseudo-scatter — no RNG, so a reload looks identical and
      // a screenshot is comparable between runs.
      const a = index * 2.399963;
      const r = Math.sqrt((index + 0.5) / count) * radius;
      const y = Math.sin(index * 1.7) * 1.6;

      const id = engine.addSpriteFromPixels(
        Math.cos(a) * r,
        y,
        Math.sin(a) * r,
        size,
        texture.width,
        texture.height,
        texture.rgba,
      );
      sprites.push({ id, a, r, y, phase: index * 0.7 });
    }

    hud.set("sprites", String(sprites.length));
    hud.set("draws/frame", `~${sprites.length}`);
    hud.set("entities", String(engine.entityCount));

    return { sprites };
  },
  frame: ({ engine, state, t }, { size, speed, pulse, radius }) => {
    engine.setCameraPosition(Math.sin(t * speed * 0.3) * radius * 2.6, 2.2, Math.cos(t * speed * 0.3) * radius * 2.6);
    engine.setCameraTarget(0, 0, 0);

    for (const sprite of state.sprites) {
      const a = sprite.a + t * speed;
      engine.setSpritePosition(
        sprite.id,
        Math.cos(a) * sprite.r,
        sprite.y + Math.sin(t * 1.1 + sprite.phase) * 0.6,
        Math.sin(a) * sprite.r,
      );
      engine.setSpriteSize(sprite.id, size * (1 + Math.sin(t * 2 + sprite.phase) * pulse * 0.6));
    }
  },
});

/**
 * A solid-colour sprite, for completeness.
 *
 * `makeSolidPixels` makes the disc mask obvious: an opaque texture with no alpha
 * falloff is still rendered as a circle, because the cut is geometric and
 * happens after sampling.
 */
export const SolidColour = defineStory({
  title: "Solid colour (mask is geometric)",
  note: "An opaque texture with hard alpha is still a circle: the SDF discard happens after sampling.",
  args: { size: 2.4 },
  argTypes: { size: { control: { type: "range", min: 0.5, max: 5, step: 0.05 } } },
  setup: ({ engine }, { size }) => {
    engine.setBackground(0.03, 0.04, 0.07, 1);
    engine.setCameraFov(45);
    engine.setCameraPosition(0, 0, 5);
    engine.setCameraTarget(0, 0, 0);

    const texture = makeSolidPixels(64, 64, [236, 196, 120, 255]);
    engine.addSpriteFromPixels(0, 0, 0, size, texture.width, texture.height, texture.rgba);
  },
});
