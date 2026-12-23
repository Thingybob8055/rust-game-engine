#!/usr/bin/env node
// Opens a built site in Chrome with a software WebGPU device, watches it for 10 seconds and takes
// a screenshot of the canvas.
//
// Fails on any console error, uncaught exception or failed request, if the engine never reports a
// GPU, or if the canvas shows nothing. It needs Node 22, Chrome and Python, and no npm packages.
//
// Usage: node scripts/web_check.mjs <site folder> <output folder>

import { spawn, spawnSync } from "node:child_process";
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize, resolve } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const START_TIMEOUT_MS = 60_000;
const WATCH_MS = 10_000;
// The page has the same colour as the engine's clear colour, so a canvas that drew nothing would
// look right. The check recolours the page behind the canvas to tell the two apart.
const BACKDROP = "ff00ff";

const CHROME = process.env.CHROME ?? "google-chrome";
const CHROME_FLAGS = [
  "--headless=new",
  "--remote-debugging-port=0",
  "--no-first-run",
  "--window-size=1280,720",
  // AGENTS.md explains this set: without the last three, the GPU device was lost.
  "--enable-unsafe-webgpu",
  "--enable-features=Vulkan",
  "--use-vulkan=swiftshader",
  "--use-webgpu-adapter=swiftshader",
  "--use-gl=angle",
  "--use-angle=swiftshader",
  "--enable-unsafe-swiftshader",
];

const TYPES = { ".html": "text/html", ".js": "text/javascript", ".wasm": "application/wasm" };
const BAD_TEXT = /panicked at|Caught rendering error|DeviceLost|Validation Error/i;

const [site, output] = process.argv.slice(2).map((path) => resolve(path));
if (!site || !output) {
  console.error("Usage: node scripts/web_check.mjs <site folder> <output folder>");
  process.exit(2);
}
mkdirSync(output, { recursive: true });

const log = [];
const problems = [];
const record = (level, text) => {
  log.push(`${level.toUpperCase()} ${text}`);
  if (level === "error" || level === "assert" || BAD_TEXT.test(text)) {
    problems.push(`console ${level}: ${text}`);
  }
};

function serve() {
  const server = createServer((request, response) => {
    const path = normalize(decodeURIComponent(new URL(request.url, "http://localhost").pathname));
    if (path === "/favicon.ico") {
      response.writeHead(204).end();
      return;
    }
    try {
      const file = path === "/" ? "/index.html" : path;
      const body = readFileSync(join(site, file));
      response.writeHead(200, { "content-type": TYPES[extname(file)] ?? "application/octet-stream" });
      response.end(body);
    } catch {
      response.writeHead(404).end();
    }
  });
  return new Promise((done) => server.listen(0, "127.0.0.1", () => done(server)));
}

function startChrome(profile) {
  const chrome = spawn(CHROME, [...CHROME_FLAGS, `--user-data-dir=${profile}`, "about:blank"], {
    stdio: ["ignore", "ignore", "pipe"],
  });
  const address = new Promise((done, fail) => {
    let text = "";
    chrome.stderr.on("data", (chunk) => {
      text += chunk;
      const match = text.match(/DevTools listening on ws:\/\/([^/]+)/);
      if (match) done(match[1]);
    });
    chrome.on("error", fail);
    chrome.on("exit", (code) => fail(new Error(`Chrome exited with code ${code}:\n${text}`)));
  });
  return { chrome, address };
}

async function connect(address, onEvent) {
  const pages = await (await fetch(`http://${address}/json/list`)).json();
  const socket = new WebSocket(pages.find((page) => page.type === "page").webSocketDebuggerUrl);
  await new Promise((done, fail) => {
    socket.onopen = done;
    socket.onerror = () => fail(new Error("could not connect to Chrome"));
  });
  const waiting = new Map();
  let id = 0;
  socket.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    if (!message.id) {
      onEvent(message.method, message.params);
      return;
    }
    const { done, fail } = waiting.get(message.id);
    waiting.delete(message.id);
    if (message.error) fail(new Error(message.error.message));
    else done(message.result);
  };
  return (method, params = {}) =>
    new Promise((done, fail) => {
      waiting.set(++id, { done, fail });
      socket.send(JSON.stringify({ id, method, params }));
    });
}

function onEvent(method, params) {
  if (method === "Runtime.consoleAPICalled") {
    const text = params.args.map((arg) => arg.value ?? arg.description ?? arg.type).join(" ");
    // The engine styles its log lines with `%c` and CSS arguments.
    record(params.type, text.replaceAll("%c", "").replace(/\s*(?:color|background):[^\n]*$/, ""));
  } else if (method === "Runtime.exceptionThrown") {
    const { text, exception } = params.exceptionDetails;
    record("error", `${text} ${exception?.description ?? exception?.value ?? ""}`);
  } else if (method === "Log.entryAdded") {
    record(params.entry.level, `${params.entry.text} ${params.entry.url ?? ""}`);
  } else if (method === "Inspector.targetCrashed") {
    record("error", "the page crashed");
  }
}

async function check(address, url) {
  const send = await connect(address, onEvent);
  for (const domain of ["Runtime", "Log", "Page", "Inspector"]) await send(`${domain}.enable`);
  const evaluate = async (expression) => {
    const { result } = await send("Runtime.evaluate", { expression, returnByValue: true });
    return result.value;
  };

  console.log((await send("Browser.getVersion")).product);
  await send("Page.navigate", { url });

  const deadline = Date.now() + START_TIMEOUT_MS;
  while (!log.some((line) => line.includes("AdapterInfo {"))) {
    if (problems.length) return;
    if (Date.now() > deadline) {
      problems.push("the engine did not report a GPU within 60 seconds");
      return;
    }
    await sleep(200);
  }

  await evaluate(`document.head.insertAdjacentHTML("beforeend",
    "<style>html, body { background: #${BACKDROP} !important }</style>")`);
  await sleep(WATCH_MS);

  const box = await evaluate(`(() => {
    const box = document.querySelector("canvas")?.getBoundingClientRect();
    return box && { x: box.x, y: box.y, width: box.width, height: box.height };
  })()`);
  if (!box?.width || !box?.height) {
    problems.push("the page has no visible canvas");
    return;
  }
  const { data } = await send("Page.captureScreenshot", { format: "png", clip: { ...box, scale: 1 } });
  const image = join(output, "web.png");
  writeFileSync(image, Buffer.from(data, "base64"));
  const result = spawnSync(
    "python3",
    [join(import.meta.dirname, "screenshot.py"), image, "--backdrop", BACKDROP],
    { encoding: "utf8" },
  );
  console.log(`Canvas ${box.width}x${box.height}. ${result.stdout ?? ""}`.trim());
  if (result.status !== 0) problems.push((result.stderr || String(result.error)).trim());
}

const profile = mkdtempSync(join(tmpdir(), "web-check-"));
const server = await serve();
const { chrome, address } = startChrome(profile);
try {
  await check(await address, `http://127.0.0.1:${server.address().port}/`);
} catch (error) {
  problems.push(error.message);
}
if (chrome.exitCode === null && chrome.signalCode === null) {
  const gone = new Promise((done) => chrome.once("exit", done));
  chrome.kill();
  await gone;
}
server.close();

writeFileSync(join(output, "web.log"), `${log.join("\n")}\n`);
console.log(`--- web.log\n${log.join("\n")}\n---`);
for (const problem of problems) console.error(`FAILED: ${problem}`);
if (!problems.length) console.log("Ran for 10 seconds after opening the GPU, with no console errors.");

try {
  rmSync(profile, { recursive: true, force: true });
} catch {
  // Chrome's helper processes can still be writing here, and a leftover temporary folder is harmless.
}
process.exit(problems.length ? 1 : 0);
