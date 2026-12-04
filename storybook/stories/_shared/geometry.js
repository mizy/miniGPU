/**
 * Geometry and texture generators.
 *
 * Everything here is plain JavaScript — no files, no loaders. That keeps the
 * stories about the *engine*: a story that failed because a `.obj` was missing
 * would be telling you nothing about the renderer.
 *
 * The buffers are shaped for the JavaScript API: flat `Float32Array`s for
 * attributes, `Uint32Array` for indices, and a `{ width, height, rgba }` record
 * for textures (exactly what `Engine.fetchImagePixels` hands back).
 */

/** A unit cube centred on the origin, optionally with per-face normals and UVs. */
export function makeCube(size = 1.7, { normals = true, uvs = false } = {}) {
  const h = size / 2;
  const faces = [
    { normal: [0, 0, 1], corners: [[-h, -h, h], [h, -h, h], [h, h, h], [-h, h, h]] },
    { normal: [0, 0, -1], corners: [[h, -h, -h], [-h, -h, -h], [-h, h, -h], [h, h, -h]] },
    { normal: [1, 0, 0], corners: [[h, -h, h], [h, -h, -h], [h, h, -h], [h, h, h]] },
    { normal: [-1, 0, 0], corners: [[-h, -h, -h], [-h, -h, h], [-h, h, h], [-h, h, -h]] },
    { normal: [0, 1, 0], corners: [[-h, h, h], [h, h, h], [h, h, -h], [-h, h, -h]] },
    { normal: [0, -1, 0], corners: [[-h, -h, -h], [h, -h, -h], [h, -h, h], [-h, -h, h]] },
  ];

  const cornerUv = [[0, 0], [1, 0], [1, 1], [0, 1]];
  const positions = [];
  const normalData = [];
  const uvData = [];
  const indices = [];

  faces.forEach((face, faceIndex) => {
    const base = faceIndex * 4;
    face.corners.forEach((corner, cornerIndex) => {
      positions.push(...corner);
      normalData.push(...face.normal);
      uvData.push(...cornerUv[cornerIndex]);
    });
    indices.push(base, base + 1, base + 2, base, base + 2, base + 3);
  });

  return {
    positions: new Float32Array(positions),
    indices: new Uint32Array(indices),
    ...(normals ? { normals: new Float32Array(normalData) } : {}),
    ...(uvs ? { uvs: new Float32Array(uvData) } : {}),
  };
}

/** A flat quad in the XY plane. */
export function makePlane(width = 1, height = 1, { uvs = true } = {}) {
  const w = width / 2;
  const h = height / 2;
  return {
    positions: new Float32Array([-w, -h, 0, w, -h, 0, w, h, 0, -w, h, 0]),
    indices: new Uint32Array([0, 1, 2, 0, 2, 3]),
    ...(uvs ? { uvs: new Float32Array([0, 1, 1, 1, 1, 0, 0, 0]) } : {}),
  };
}

/** A horizontal ground quad, for scenes that want a floor. */
export function makeGround(size = 14, y = -1.35) {
  const h = size / 2;
  return {
    positions: new Float32Array([-h, y, -h, h, y, -h, h, y, h, -h, y, h]),
    indices: new Uint32Array([0, 1, 2, 0, 2, 3]),
  };
}

/** A UV sphere. `segments` is the count in each direction. */
export function makeSphere(radius = 1, segments = 48) {
  const widthSegments = Math.max(3, segments);
  const heightSegments = Math.max(2, Math.round(segments / 2));

  const positions = [];
  const normalData = [];
  const uvData = [];
  const indices = [];

  for (let y = 0; y <= heightSegments; y += 1) {
    const v = y / heightSegments;
    const phi = v * Math.PI;

    for (let x = 0; x <= widthSegments; x += 1) {
      const u = x / widthSegments;
      const theta = u * Math.PI * 2;

      const nx = Math.sin(phi) * Math.cos(theta);
      const ny = Math.cos(phi);
      const nz = Math.sin(phi) * Math.sin(theta);

      positions.push(nx * radius, ny * radius, nz * radius);
      normalData.push(nx, ny, nz);
      uvData.push(u, 1 - v);
    }
  }

  for (let y = 0; y < heightSegments; y += 1) {
    for (let x = 0; x < widthSegments; x += 1) {
      const a = y * (widthSegments + 1) + x;
      const b = a + widthSegments + 1;

      // Poles collapse to a point; the degenerate triangle is skipped.
      if (y !== 0) indices.push(a, b, a + 1);
      if (y !== heightSegments - 1) indices.push(b, b + 1, a + 1);
    }
  }

  return {
    positions: new Float32Array(positions),
    normals: new Float32Array(normalData),
    uvs: new Float32Array(uvData),
    indices: new Uint32Array(indices),
  };
}

/**
 * A set of line segments from a point list.
 *
 * `addLine` draws a polyline, so a "grid" is just several polylines; this helper
 * returns the point lists rather than a single mesh.
 */
export function makeGrid({ extent = 5, step = 1, y = 0 } = {}) {
  const lines = [];
  for (let i = -extent; i <= extent; i += step) {
    lines.push([
      [-extent, y, i],
      [extent, y, i],
    ]);
    lines.push([
      [i, y, -extent],
      [i, y, extent],
    ]);
  }
  return lines;
}

/** The three axis lines, with a per-axis colour. */
export function makeAxes(length = 3) {
  return [
    { points: [[0, 0, 0], [length, 0, 0]], color: [1.0, 0.35, 0.35, 1] },
    { points: [[0, 0, 0], [0, length, 0]], color: [0.45, 0.9, 0.45, 1] },
    { points: [[0, 0, 0], [0, 0, length]], color: [0.45, 0.6, 1.0, 1] },
  ];
}

/** A solid RGBA block. */
export function makeSolidPixels(width, height, [r, g, b, a = 255]) {
  const rgba = new Uint8Array(width * height * 4);
  for (let i = 0; i < width * height; i += 1) {
    const offset = i * 4;
    rgba[offset] = r;
    rgba[offset + 1] = g;
    rgba[offset + 2] = b;
    rgba[offset + 3] = a;
  }
  return { width, height, rgba };
}

/** A two-colour checkerboard — the classic "the UVs are correct" test image. */
export function makeCheckerPixels(size = 256, cells = 8, colourA = [232, 236, 246], colourB = [38, 44, 60]) {
  const rgba = new Uint8Array(size * size * 4);
  const cell = size / cells;

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const odd = (Math.floor(x / cell) + Math.floor(y / cell)) % 2 === 0;
      const [r, g, b] = odd ? colourA : colourB;
      const offset = (y * size + x) * 4;
      rgba[offset] = r;
      rgba[offset + 1] = g;
      rgba[offset + 2] = b;
      rgba[offset + 3] = 255;
    }
  }

  return { width: size, height: size, rgba };
}

/** A soft radial glow — the sprite story's texture, with no image file. */
export function makeGlowPixels(size = 96, [r, g, b] = [255, 255, 255], exponent = 2.2) {
  const rgba = new Uint8Array(size * size * 4);
  const centre = (size - 1) / 2;

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const distance = Math.hypot(x - centre, y - centre) / centre;
      const falloff = Math.max(0, 1 - distance) ** exponent;
      const offset = (y * size + x) * 4;
      rgba[offset] = r;
      rgba[offset + 1] = g;
      rgba[offset + 2] = b;
      rgba[offset + 3] = Math.round(falloff * 255);
    }
  }

  return { width: size, height: size, rgba };
}

/** A radially shaded disc with a hard rim — reads as a real texture under UVs. */
export function makeDiscPixels(size = 128, inner = [255, 214, 140], outer = [196, 68, 52]) {
  const rgba = new Uint8Array(size * size * 4);
  const centre = (size - 1) / 2;

  for (let y = 0; y < size; y += 1) {
    for (let x = 0; x < size; x += 1) {
      const distance = Math.hypot(x - centre, y - centre) / centre;
      const mix = Math.min(1, distance);
      const offset = (y * size + x) * 4;
      rgba[offset] = Math.round(inner[0] + (outer[0] - inner[0]) * mix);
      rgba[offset + 1] = Math.round(inner[1] + (outer[1] - inner[1]) * mix);
      rgba[offset + 2] = Math.round(inner[2] + (outer[2] - inner[2]) * mix);
      rgba[offset + 3] = distance > 1 ? 0 : 255;
    }
  }

  return { width: size, height: size, rgba };
}

// --- small maths helpers ----------------------------------------------------

/** `#rrggbb` → `[r, g, b, a]` in 0..1, for colour controls. */
export function hexToRgba(hex, alpha = 1) {
  const value = hex.replace("#", "");
  const full = value.length === 3 ? value.split("").map((c) => c + c).join("") : value;
  return [
    parseInt(full.slice(0, 2), 16) / 255,
    parseInt(full.slice(2, 4), 16) / 255,
    parseInt(full.slice(4, 6), 16) / 255,
    alpha,
  ];
}

/** Orbit `radius` around the Y axis, with an optional vertical bob. */
export function orbit(t, { radius = 6, speed = 0.25, height = 2, bob = 0 }) {
  const angle = t * speed;
  return [
    Math.sin(angle) * radius,
    height + Math.sin(t * 0.35) * bob,
    Math.cos(angle) * radius,
  ];
}
