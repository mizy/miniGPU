/**
 * A dependency-free PNG reader, used by the headless verification run.
 *
 * The probe screenshots a story with `Page.captureScreenshot` and then needs to
 * answer one question a screenshot filename cannot: *did anything actually get
 * drawn?* A black canvas, a canvas showing only the clear colour, and a fully
 * rendered scene are three different PNGs but three identical "it didn't throw"
 * results.
 *
 * `node:zlib` gives us the inflate step, so the rest is just the five PNG
 * scanline filters. Only 8-bit greyscale / RGB / RGBA non-interlaced images are
 * supported — which is exactly what Chrome's PNG encoder emits.
 */

import zlib from "node:zlib";

/** Bytes per pixel for a PNG colour type at bit depth 8. */
const CHANNELS = { 0: 1, 2: 3, 4: 2, 6: 4 };

/**
 * Decode a PNG buffer.
 *
 * @param {Buffer} buffer
 * @returns {{ width: number, height: number, pixels: Uint8Array }} RGBA8 rows.
 */
export function decodePng(buffer) {
  if (buffer.readUInt32BE(0) !== 0x89504e47) {
    throw new Error("not a PNG file");
  }

  let offset = 8;
  let width = 0;
  let height = 0;
  let channels = 0;
  let bitDepth = 0;
  let interlace = 0;
  const idat = [];

  while (offset < buffer.length) {
    const length = buffer.readUInt32BE(offset);
    const type = buffer.toString("ascii", offset + 4, offset + 8);
    const data = buffer.subarray(offset + 8, offset + 8 + length);

    if (type === "IHDR") {
      width = data.readUInt32BE(0);
      height = data.readUInt32BE(4);
      bitDepth = data[8];
      const colourType = data[9];
      interlace = data[12];
      channels = CHANNELS[colourType];
      if (!channels) throw new Error(`unsupported PNG colour type ${colourType}`);
      if (bitDepth !== 8) throw new Error(`unsupported PNG bit depth ${bitDepth}`);
      if (interlace !== 0) throw new Error("interlaced PNGs are not supported");
    } else if (type === "IDAT") {
      idat.push(data);
    } else if (type === "IEND") {
      break;
    }

    offset += 12 + length; // length + type + data + CRC
  }

  const raw = zlib.inflateSync(Buffer.concat(idat));
  const stride = width * channels;
  const pixels = new Uint8Array(width * height * 4);
  const previous = Buffer.alloc(stride);
  const current = Buffer.alloc(stride);

  let input = 0;
  for (let y = 0; y < height; y += 1) {
    const filter = raw[input];
    input += 1;
    raw.copy(current, 0, input, input + stride);
    input += stride;

    for (let i = 0; i < stride; i += 1) {
      const left = i >= channels ? current[i - channels] : 0;
      const up = previous[i];
      const upLeft = i >= channels ? previous[i - channels] : 0;

      switch (filter) {
        case 0:
          break;
        case 1:
          current[i] = (current[i] + left) & 0xff;
          break;
        case 2:
          current[i] = (current[i] + up) & 0xff;
          break;
        case 3:
          current[i] = (current[i] + ((left + up) >> 1)) & 0xff;
          break;
        case 4: {
          const p = left + up - upLeft;
          const pa = Math.abs(p - left);
          const pb = Math.abs(p - up);
          const pc = Math.abs(p - upLeft);
          const predictor = pa <= pb && pa <= pc ? left : pb <= pc ? up : upLeft;
          current[i] = (current[i] + predictor) & 0xff;
          break;
        }
        default:
          throw new Error(`unknown PNG filter ${filter} on row ${y}`);
      }
    }

    for (let x = 0; x < width; x += 1) {
      const source = x * channels;
      const destination = (y * width + x) * 4;
      if (channels >= 3) {
        pixels[destination] = current[source];
        pixels[destination + 1] = current[source + 1];
        pixels[destination + 2] = current[source + 2];
        pixels[destination + 3] = channels === 4 ? current[source + 3] : 255;
      } else {
        const grey = current[source];
        pixels[destination] = grey;
        pixels[destination + 1] = grey;
        pixels[destination + 2] = grey;
        pixels[destination + 3] = channels === 2 ? current[source + 1] : 255;
      }
    }

    current.copy(previous);
  }

  return { width, height, pixels };
}

/**
 * Summarise a decoded image.
 *
 * `unique` is the headline number: a scene with geometry and shading produces
 * thousands of distinct colours, a bare clear produces a handful, and a canvas
 * that failed to draw produces one or two.
 *
 * @param {{ width: number, height: number, pixels: Uint8Array }} image
 * @param {object} [options]
 * @param {number} [options.skipLeft]  Ignore this many pixels of the left edge —
 *   the diagnostics panel lives there and would otherwise supply thousands of
 *   colours (antialiased text) to a canvas that drew nothing.
 * @param {number} [options.skipTop]
 * @param {number} [options.bits]      Quantise per channel before counting.
 */
export function summarise(image, { skipLeft = 0, skipTop = 0, bits = 5 } = {}) {
  const { width, height, pixels } = image;
  const shift = 8 - bits;
  const seen = new Set();
  let sum = [0, 0, 0];
  let counted = 0;
  let min = [255, 255, 255];
  let max = [0, 0, 0];

  for (let y = skipTop; y < height; y += 1) {
    for (let x = skipLeft; x < width; x += 1) {
      const offset = (y * width + x) * 4;
      const r = pixels[offset];
      const g = pixels[offset + 1];
      const b = pixels[offset + 2];

      sum[0] += r;
      sum[1] += g;
      sum[2] += b;
      counted += 1;

      if (r < min[0]) min[0] = r;
      if (g < min[1]) min[1] = g;
      if (b < min[2]) min[2] = b;
      if (r > max[0]) max[0] = r;
      if (g > max[1]) max[1] = g;
      if (b > max[2]) max[2] = b;

      seen.add((r >> shift) << 10 | (g >> shift) << 5 | (b >> shift));
    }
  }

  return {
    unique: seen.size,
    mean: sum.map((value) => Math.round(value / Math.max(1, counted))),
    min,
    max,
    counted,
  };
}
