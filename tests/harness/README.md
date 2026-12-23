# Test harness

Starts the gallery, sends real mouse, touch and key input, and checks what it draws. It needs no GPU.

```sh
node tests/harness/run.mjs linux
node tests/harness/run.mjs chrome
```

Each command builds the gallery first. To test one that is already built, pass `--gallery` with the program (Linux) or the built site's folder (Chrome). `--help` lists every option.

| Exit code | Meaning |
| --- | --- |
| 0 | Every check passed |
| 1 | A check failed. The reason is printed |
| 2 | The checks could not run: a tool is missing, the build failed, or the command is wrong |

Screenshots and the gallery's log are in `target/harness/<linux or chrome>`. A panic, an error in the log, or an early exit fails the check that was running.

## Set up

Both need Node.js 20 or newer and ImageMagick. On Ubuntu 24.04:

```sh
# Linux
sudo apt-get install g++ pkg-config libwayland-dev libxkbcommon-dev libxkbcommon-x11-0 libx11-dev libasound2-dev libudev-dev \
  mesa-vulkan-drivers libvulkan1 xvfb xdotool imagemagick \
  xserver-xorg-core xserver-xorg-video-dummy x11-xkb-utils

# Chrome: also Google Chrome, and Trunk 0.22
sudo apt-get install imagemagick
```

The first Chrome run installs Playwright, at the version in `package-lock.json`. It drives the installed Google Chrome and downloads no browser.

## How it works

- **Linux:** each check gets its own Xvfb server and the software Vulkan driver, so nothing appears on your desktop. `xdotool` sends mouse and keys. Xvfb has no touch device, so touch checks run in Xorg with no screen, using its `inputtest` driver.
- **Chrome:** headless, with the software WebGPU flags from `AGENTS.md`.
- **Checks** are in `checks.mjs`. The gallery has one screen today; choosing a page waits for the page list in M2-R1.

Run the tests of the image comparison itself with `node --test tests/harness/image.test.mjs`.

Do not share one `CARGO_TARGET_DIR` between worktrees. Cargo can then leave the other worktree's gallery in place, and the harness would test the wrong program.
