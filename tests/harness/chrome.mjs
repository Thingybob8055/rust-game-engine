import { createReadStream, createWriteStream, statSync } from "node:fs";
import { createServer } from "node:http";
import { extname, join, normalize } from "node:path";

import { chromium } from "playwright-core";

// AGENTS.md lists these. Without the last three, Chrome loses the GPU device on a machine without a GPU.
const SOFTWARE_WEBGPU = [
  "--enable-unsafe-webgpu",
  "--enable-features=Vulkan",
  "--use-vulkan=swiftshader",
  "--use-webgpu-adapter=swiftshader",
  "--use-gl=angle",
  "--use-angle=swiftshader",
  "--enable-unsafe-swiftshader",
];
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };

/** Serves the built gallery and opens it in Chrome, with software WebGPU. */
export async function startChrome({ site, query, size, logPath }) {
  const server = await serve(site);
  const log = createWriteStream(logPath);
  let browser;
  const stop = async () => {
    await browser?.close();
    await new Promise((resolve) => server.close(resolve));
    log.end();
  };
  try {
    browser = await chromium.launch({
      channel: "chrome",
      args: SOFTWARE_WEBGPU,
    });
    const context = await browser.newContext({ viewport: size, deviceScaleFactor: 1, hasTouch: true });
    const page = await context.newPage();
    const problems = [];
    const note = (kind, text) => {
      log.write(`[${kind}] ${text}\n`);
      return text;
    };
    page.on("console", (message) => {
      const text = note(message.type(), message.text());
      if (message.type() === "error") problems.push(text);
    });
    page.on("pageerror", (error) => {
      const text = note("exception", error.message);
      // winit leaves `main` in a browser by throwing this.
      if (!text.includes("Using exceptions for control flow")) problems.push(text);
    });
    page.on("crash", () => problems.push(note("crash", "the browser tab crashed")));

    await page.goto(`http://127.0.0.1:${server.address().port}/${query}`);
    // The page has the same colour as the gallery's background. Paint it differently, so that
    // a canvas that draws nothing cannot be mistaken for an empty scene.
    await page.addStyleTag({ content: "html, body { background: rgb(255, 0, 255) !important; }" });

    const session = await context.newCDPSession(page);
    const fingers = new Map();
    const sendTouches = (type, touches = [...fingers]) => session.send("Input.dispatchTouchEvent", {
      type,
      touchPoints: touches.map(([id, { x, y }]) => ({ id, x, y })),
    });
    return {
      problems,
      stop,
      screenshot: () => page.screenshot({ type: "png" }),
      mouse: {
        move: ({ x, y }) => page.mouse.move(x, y),
        down: () => page.mouse.down(),
        up: () => page.mouse.up(),
      },
      keys: {
        down: (key) => page.keyboard.down(key),
        up: (key) => page.keyboard.up(key),
      },
      touch: {
        async down(id, point) {
          fingers.set(id, point);
          await sendTouches("touchStart");
        },
        async move(id, point) {
          fingers.set(id, point);
          await sendTouches("touchMove");
        },
        async up(id) {
          // Unlike the other two, this event lists the fingers that leave, not those that stay.
          await sendTouches("touchEnd", [[id, fingers.get(id)]]);
          fingers.delete(id);
        },
      },
    };
  } catch (error) {
    await stop();
    throw error;
  }
}

async function serve(site) {
  const server = createServer((request, response) => {
    const { pathname } = new URL(request.url, "http://localhost");
    const path = join(site, normalize(pathname === "/" ? "/index.html" : pathname));
    if (!statSync(path, { throwIfNoEntry: false })?.isFile()) {
      // Chrome asks for this by itself, and a 404 would count as a problem of the gallery.
      response.writeHead(pathname === "/favicon.ico" ? 204 : 404).end();
      return;
    }
    response.writeHead(200, { "content-type": TYPES[extname(path)] ?? "application/octet-stream" });
    createReadStream(path).pipe(response);
  });
  await new Promise((resolve) => server.listen(0, "127.0.0.1", resolve));
  return server;
}
