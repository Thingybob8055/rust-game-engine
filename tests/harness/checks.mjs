import { colorDistance, findShape, mainColor, regionDifference } from "./image.mjs";
import { until } from "./until.mjs";

// Software rendering is slow, and slower still on a shared CI machine.
const PATIENCE = 30_000;
const BLACK = [0, 0, 0];
// `chrome.mjs` puts this behind the canvas.
const UNDRAWN_CANVAS = [255, 0, 255];

/** Takes screenshots until `judge` finds nothing wrong, and returns the last one. */
async function lookUntil(app, what, judge) {
  let image;
  await until(what, PATIENCE, async () => {
    image = await app.look();
    return judge(image) ?? "ok";
  }, (value) => value === "ok");
  app.keep();
  return image;
}

function whyNotDrawn(image) {
  const { color } = mainColor(image);
  if (colorDistance(color, BLACK) <= 4) return "a black window";
  if (colorDistance(color, UNDRAWN_CANVAS) <= 4) return "a canvas with nothing drawn on it";
  return null;
}

/** Says why the image is not one triangle on a plain background at `point`, or `null` if it is. */
export function whyNotTriangleAt(image, point) {
  const undrawn = whyNotDrawn(image);
  if (undrawn) return undrawn;
  const shape = findShape(image, mainColor(image).color);
  if (!shape) return `only the background colour, rgb(${mainColor(image).color})`;
  const seen = `a ${shape.width}x${shape.height} shape centred at `
    + `(${shape.center.x}, ${shape.center.y}) that fills ${Math.round(shape.fill * 100)}% of its bounds`;
  const reach = 0.3 * Math.max(shape.width, shape.height);
  const offset = Math.hypot(shape.center.x - point.x, shape.center.y - point.y);
  if (shape.width < 20 || shape.height < 20) return `${seen}, too small`;
  if (shape.width > image.width / 2 || shape.height > image.height / 2) return `${seen}, too large`;
  if (offset > reach) return `${seen}, not at (${point.x}, ${point.y})`;
  // A triangle with one side along its bounds covers half of them; a rectangle covers all.
  if (shape.fill < 0.4 || shape.fill > 0.6) return `${seen}, not a triangle`;
  return null;
}

async function triangleFollows(app, moveTo) {
  const { width, height } = app.size;
  const first = { x: width / 4, y: height / 3 };
  const second = { x: (width * 3) / 4, y: (height * 2) / 3 };
  const seeAt = async (point) => {
    await moveTo(point);
    return lookUntil(app, `the triangle is at (${point.x}, ${point.y})`, (image) => whyNotTriangleAt(image, point));
  };
  const before = await seeAt(first);
  await seeAt(second);
  const after = await seeAt(first);
  const changed = regionDifference(before, after, { x: 0, y: 0, width, height });
  if (changed > 0.001) {
    throw new Error(`back at the first place, ${(changed * 100).toFixed(2)}% of the image differs from before`);
  }
}

const opens = {
  name: "opens",
  run: (app) => lookUntil(app, "the gallery draws its first frame", whyNotDrawn),
};

const PAGES = {
  triangle: [
    opens,
    { name: "triangle follows the mouse", run: (app) => triangleFollows(app, app.mouse.move) },
    {
      name: "triangle follows a finger",
      touch: true,
      async run(app) {
        let down = false;
        await triangleFollows(app, async (point) => {
          await (down ? app.touch.move(1, point) : app.touch.down(1, point));
          down = true;
        });
        await app.touch.up(1);
      },
    },
  ],
};

/** The checks for a page. A page without its own checks only has to open. */
export function checksFor(page) {
  return PAGES[page] ?? [opens];
}
