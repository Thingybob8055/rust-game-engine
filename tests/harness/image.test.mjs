import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { test } from "node:test";

import { whyNotTriangleAt } from "./checks.mjs";
import { decodePng, mainColor, pixel, regionDifference } from "./image.mjs";

const draw = (...shapes) => decodePng(execFileSync("convert", [
  "-size", "300x200", "xc:rgb(13,18,31)", "-fill", "orange", ...shapes.flatMap((shape) => ["-draw", shape]), "png:-",
]));
const TRIANGLE = "polygon 100,60 140,130 60,130";
const POINT = { x: 100, y: 106.7 };

test("decodes pixels and finds the background colour", () => {
  const image = draw(TRIANGLE);
  assert.deepEqual([image.width, image.height], [300, 200]);
  assert.deepEqual(pixel(image, 100, 100), [255, 165, 0]);
  assert.deepEqual(mainColor(image).color, [13, 18, 31]);
});

test("accepts a triangle at the pointer", () => {
  assert.equal(whyNotTriangleAt(draw(TRIANGLE), POINT), null);
});

test("rejects everything else", () => {
  const rejects = (image, reason, point = POINT) => assert.match(whyNotTriangleAt(image, point) ?? "accepted", reason);
  rejects(draw(), /only the background/);
  rejects(draw(TRIANGLE), /not at \(220, 100\)/, { x: 220, y: 100 });
  rejects(draw("rectangle 60,60 140,130"), /not a triangle/, { x: 100, y: 95 });
  rejects(draw(TRIANGLE, "rectangle 250,10 280,30"), /not at|too large|not a triangle/);
  rejects(draw("polygon 100,95 105,105 95,105"), /too small/);
});

test("compares only the region asked for", () => {
  const empty = draw();
  const triangle = draw(TRIANGLE);
  assert.equal(regionDifference(empty, triangle, { x: 200, y: 0, width: 100, height: 200 }), 0);
  assert.ok(regionDifference(empty, triangle, { x: 60, y: 60, width: 80, height: 70 }) > 0.4);
});
