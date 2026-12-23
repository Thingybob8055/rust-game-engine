import { execFile, spawn } from "node:child_process";
import { createWriteStream, existsSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import { connect } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { promisify } from "node:util";

import { until } from "./until.mjs";

const run = promisify(execFile);
const XORG = "/usr/lib/xorg/Xorg";
const SOFTWARE_VULKAN = "/usr/share/vulkan/icd.d/lvp_icd.json";
const WINDOW_TITLE = "^Engine gallery$";

/** Starts the gallery in its own X server, with software Vulkan. */
export async function startLinux({ binary, args, size, touch, logPath }) {
  if (!existsSync(SOFTWARE_VULKAN)) {
    throw new Error(`no software Vulkan at ${SOFTWARE_VULKAN}: install mesa-vulkan-drivers`);
  }
  const folder = mkdtempSync(join(tmpdir(), "gallery-harness-"));
  const cleanups = [() => rmSync(folder, { recursive: true, force: true })];
  const stop = async () => {
    while (cleanups.length > 0) await cleanups.pop()();
  };
  try {
    const server = touch ? touchServer(folder, size) : xvfb(size);
    const display = await startServer(server, join(folder, "server.log"), cleanups);
    const env = { ...process.env, DISPLAY: display, VK_DRIVER_FILES: SOFTWARE_VULKAN };
    // winit prefers Wayland when this is set, and would open on the developer's own desktop.
    delete env.WAYLAND_DISPLAY;

    if (touch) {
      // Without this, Xorg numbers the keys in an old order that winit does not know.
      await run("setxkbmap", ["-rules", "evdev", "-model", "pc105", "-layout", "us"], { env });
    }

    const log = createWriteStream(logPath);
    const gallery = spawn(binary, args, { env, stdio: ["ignore", "pipe", "pipe"] });
    const problems = [];
    let stopping = false;
    for (const stream of [gallery.stdout, gallery.stderr]) {
      stream.on("data", (data) => {
        log.write(data);
        for (const line of data.toString().split("\n")) {
          if (/panicked at|\bERROR\b/.test(line)) problems.push(line.trim());
        }
      });
    }
    gallery.on("error", (error) => problems.push(`cannot start ${binary}: ${error.message}`));
    gallery.on("exit", (code, signal) => {
      if (!stopping) problems.unshift(`the gallery exited early, with ${signal ?? `code ${code}`}`);
    });
    cleanups.push(async () => {
      stopping = true;
      await terminate(gallery);
      log.end();
    });

    const xdotool = async (...command) => (await run("xdotool", command, { env })).stdout.trim();
    const window = await until("the gallery window opens", 60_000, async () => {
      if (problems.length > 0) throw new Error(problems.join("\n"));
      const found = await xdotool("search", "--onlyvisible", "--name", WINDOW_TITLE).catch(() => "");
      return found.split("\n")[0] || "no window has that title yet";
    }, (value) => /^\d+$/.test(value));

    // There is no window manager, so nothing else places the window or gives it the keyboard.
    await xdotool("windowmove", window, "0", "0");
    await xdotool("windowsize", "--sync", window, `${size.width}`, `${size.height}`);
    await xdotool("windowfocus", "--sync", window);

    const fingers = touch ? await connectTouch(join(folder, "touch.sock"), size) : null;
    if (fingers) cleanups.push(() => fingers.close());

    return {
      problems,
      stop,
      async screenshot() {
        const { stdout } = await run("import", ["-window", window, "png:-"], {
          env, encoding: "buffer", maxBuffer: 1 << 28,
        });
        return stdout;
      },
      mouse: {
        move: ({ x, y }) => xdotool("mousemove", "--window", window, `${x}`, `${y}`),
        down: () => xdotool("mousedown", "1"),
        up: () => xdotool("mouseup", "1"),
      },
      keys: {
        down: (key) => xdotool("keydown", key),
        up: (key) => xdotool("keyup", key),
      },
      touch: fingers,
    };
  } catch (error) {
    await stop();
    throw error;
  }
}

function xvfb({ width, height }) {
  return {
    command: "Xvfb",
    args: ["-screen", "0", `${width}x${height}x24`, "-nolisten", "tcp"],
    packages: "xvfb",
  };
}

/**
 * Xvfb has no touch device and xdotool cannot send touches. Xorg can run without a screen
 * too, and its `inputtest` driver takes touches from a socket.
 */
function touchServer(folder, { width, height }) {
  const config = join(folder, "xorg.conf");
  writeFileSync(config, `
Section "ServerFlags"
  Option "AutoAddDevices" "false"
EndSection
Section "Device"
  Identifier "screenless"
  Driver "dummy"
  VideoRam 64000
EndSection
Section "Monitor"
  Identifier "monitor"
  HorizSync 1-2000
  VertRefresh 1-500
  Modeline "harness" 60 ${width} ${width + 8} ${width + 16} ${width + 24} ${height} ${height + 1} ${height + 2} ${height + 3}
EndSection
Section "Screen"
  Identifier "screen"
  Device "screenless"
  Monitor "monitor"
  DefaultDepth 24
  SubSection "Display"
    Depth 24
    Modes "harness"
    Virtual ${width} ${height}
  EndSubSection
EndSection
Section "InputDevice"
  Identifier "touchscreen"
  Driver "inputtest"
  Option "SocketPath" "${join(folder, "touch.sock")}"
  Option "DeviceType" "Touch"
  Option "TouchCount" "10"
EndSection
Section "ServerLayout"
  Identifier "layout"
  Screen "screen"
  InputDevice "touchscreen" "SendCoreEvents"
EndSection
`);
  return {
    command: XORG,
    args: ["-config", config, "-logfile", join(folder, "xorg.log"),
      "-noreset", "-novtswitch", "-sharevts", "-nolisten", "tcp"],
    packages: "xserver-xorg-core xserver-xorg-video-dummy",
  };
}

async function startServer({ command, args, packages }, logPath, cleanups) {
  const log = createWriteStream(logPath);
  // The server picks a free display number and writes it to file descriptor 3.
  const server = spawn(command, ["-displayfd", "3", ...args], {
    stdio: ["ignore", "pipe", "pipe", "pipe"],
  });
  let failure = null;
  let output = "";
  let number = "";
  for (const stream of [server.stdout, server.stderr]) {
    stream.on("data", (data) => {
      log.write(data);
      output += data;
    });
  }
  server.stdio[3].on("data", (data) => (number += data));
  server.on("error", (error) => {
    failure = error.code === "ENOENT" ? `${command} is missing: install ${packages}` : error.message;
  });
  server.on("exit", (code) => (failure ??= `${command} exited with code ${code}:\n${output}`));
  cleanups.push(async () => {
    await terminate(server);
    log.end();
  });
  await until(`${command} starts`, 20_000, () => {
    if (failure) throw new Error(failure);
    return number;
  }, (value) => value.endsWith("\n"));
  return `:${number.trim()}`;
}

async function terminate(child) {
  if (child.pid === undefined || child.exitCode !== null || child.signalCode !== null) return;
  const exited = new Promise((resolve) => child.once("exit", resolve));
  child.kill("SIGTERM");
  const timer = setTimeout(() => child.kill("SIGKILL"), 5_000);
  await exited;
  clearTimeout(timer);
}

/**
 * Speaks the protocol of Xorg's `inputtest` driver, from `xf86-input-inputtest-protocol.h`
 * in the package xserver-xorg-dev. Every message starts with its length and type.
 */
async function connectTouch(path, { width, height }) {
  const VERSION = 0, WAIT_FOR_SYNC = 1, TOUCH = 6;
  const PHASES = { down: 18, move: 19, up: 20 };
  const AXIS_MAX = 0xffff;

  const socket = connect(path);
  await new Promise((resolve, reject) => socket.once("connect", resolve).once("error", reject));
  const reply = () => new Promise((resolve, reject) => {
    socket.once("data", resolve);
    socket.once("error", reject);
  });

  const version = Buffer.alloc(12);
  version.writeUInt32LE(version.length, 0);
  version.writeUInt32LE(VERSION, 4);
  version.writeUInt16LE(1, 8);
  version.writeUInt16LE(1, 10);
  let answer = reply();
  socket.write(version);
  await answer;

  const send = async (phase, id, { x, y }) => {
    const event = Buffer.alloc(1056);
    event.writeUInt32LE(event.length, 0);
    event.writeUInt32LE(TOUCH, 4);
    event.writeUInt32LE(id, 8);
    event.writeUInt32LE(PHASES[phase], 12);
    event.writeUInt8(0b11, 20);
    event.writeDoubleLE((x / width) * AXIS_MAX, 32);
    event.writeDoubleLE((y / height) * AXIS_MAX, 40);
    const sync = Buffer.alloc(8);
    sync.writeUInt32LE(sync.length, 0);
    sync.writeUInt32LE(WAIT_FOR_SYNC, 4);
    answer = reply();
    socket.write(Buffer.concat([event, sync]));
    await answer;
  };
  const last = new Map();
  return {
    async down(id, point) {
      last.set(id, point);
      await send("down", id, point);
    },
    async move(id, point) {
      last.set(id, point);
      await send("move", id, point);
    },
    async up(id) {
      await send("up", id, last.get(id));
      last.delete(id);
    },
    close: () => socket.destroy(),
  };
}
