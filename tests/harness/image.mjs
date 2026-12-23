import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

/** Decodes a PNG buffer to `{ width, height, data }`, with four bytes per pixel. */
export function decodePng(png) {
  const width = png.readUInt32BE(16);
  const height = png.readUInt32BE(20);
  const data = execFileSync("convert", ["png:-", "-depth", "8", "rgba:-"], {
    input: png,
    maxBuffer: 1 << 30,
  });
  if (data.length !== width * height * 4) {
    throw new Error(`decoding a ${width}x${height} PNG gave ${data.length} bytes`);
  }
  return { width, height, data };
}

export function readPng(path) {
  return decodePng(readFileSync(path));
}

export function pixel(image, x, y) {
  const at = (Math.round(y) * image.width + Math.round(x)) * 4;
  return [...image.data.subarray(at, at + 3)];
}

/** The largest difference in any one colour channel, from 0 to 255. */
export function colorDistance(a, b) {
  return Math.max(...a.map((value, channel) => Math.abs(value - b[channel])));
}

/** The colour that covers the most pixels, and the share of the image it covers. */
export function mainColor(image) {
  const counts = new Map();
  for (let at = 0; at < image.data.length; at += 4) {
    const key = image.data.readUIntBE(at, 3);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const [key, count] = [...counts].reduce((best, entry) => (entry[1] > best[1] ? entry : best));
  return {
    color: [key >> 16, (key >> 8) & 255, key & 255],
    share: count / (image.width * image.height),
  };
}

/** The share of pixels in a region that differ between two images by more than `tolerance`. */
export function regionDifference(a, b, region, tolerance = 8) {
  if (a.width !== b.width || a.height !== b.height) {
    throw new Error(`cannot compare ${a.width}x${a.height} with ${b.width}x${b.height}`);
  }
  let different = 0;
  for (let y = region.y; y < region.y + region.height; y++) {
    for (let x = region.x; x < region.x + region.width; x++) {
      if (colorDistance(pixel(a, x, y), pixel(b, x, y)) > tolerance) different++;
    }
  }
  return different / (region.width * region.height);
}

/**
 * Bounds, centre of mass and pixel count of everything that is not the background colour,
 * or `null` if the image is only background.
 */
export function findShape(image, background, tolerance = 12) {
  let left = Infinity, top = Infinity, right = -1, bottom = -1, pixels = 0, sumX = 0, sumY = 0;
  for (let y = 0; y < image.height; y++) {
    for (let x = 0; x < image.width; x++) {
      const at = (y * image.width + x) * 4;
      const distance = Math.max(
        Math.abs(image.data[at] - background[0]),
        Math.abs(image.data[at + 1] - background[1]),
        Math.abs(image.data[at + 2] - background[2]),
      );
      if (distance <= tolerance) continue;
      pixels++;
      sumX += x + 0.5;
      sumY += y + 0.5;
      left = Math.min(left, x);
      right = Math.max(right, x);
      top = Math.min(top, y);
      bottom = Math.max(bottom, y);
    }
  }
  if (pixels === 0) return null;
  const width = right - left + 1;
  const height = bottom - top + 1;
  return {
    x: left, y: top, width, height, pixels,
    center: { x: sumX / pixels, y: sumY / pixels },
    fill: pixels / (width * height),
  };
}
