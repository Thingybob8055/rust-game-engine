# Work breakdown

This file turns the [architecture plan](architecture.md) into work packages. The project manager owns it. Rules for writing code are in [AGENTS.md](../AGENTS.md).

## How work flows

1. The lead agent starts one agent per package, on a branch named `cursor/<name>-0499`. Independent packages each get their own cloud machine.
2. The author runs the checks in AGENTS.md, opens a pull request into `main`, and puts the package's proof in it.
3. The testing agent checks the acceptance test at the pull request's head commit, without relying on the author's report. It never edits engine code. A new commit needs a new approval.
4. The lead agent merges once CI is green (except as in [D22](#decisions)), the testing agent has approved the head commit, and the project manager has approved.

**Where a test can be checked**

| Mark | Meaning |
| --- | --- |
| **VM** | An agent's Linux machine: software Vulkan, and Chrome with software WebGPU. No GPU, Mac or phone. |
| **CI** | GitHub Actions: Windows, macOS, Linux, web, iOS simulator, Android emulator. |
| **USER** | Needs the user's devices, accounts, signing or money. |

**Proof** is a screenshot, a video or a saved run of the real app that shows something that was not true before the package. A test, a CI result, a diff or a merged pull request is not proof.

**Package states:** `todo`, `active`, `landed` (merged), `closed` (every CI and USER check has passed too). A milestone is met only when all its packages are closed. Unrun checks stay in [Open checks](#open-checks).

**Order:** "Depends on" lists technical needs only, and is met once that package has landed. A package may start before its milestone if its dependencies have landed.

**Capacity:** limited by file ownership, not by machines.

- **`crates/engine_render` has one package at a time.** Its packages form the longest chain, so everything else is arranged around them.
- `crates/engine_platform`, `crates/engine` and `apps/gallery/src` are shared by module: each package owns the files it adds, plus one line to register them.
- Bevy features in the root `Cargo.toml` are added one line at a time by the package that needs them.

## Overview

| Milestone | Packages | Can run in parallel |
| --- | --- | --- |
| M0 Triangle everywhere | M0-R1, M0-P1, M0-P2, M0-T1, M0-T | All but M0-T |
| M1 Life cycle and input | M1-P1, M1-P2, M1-T | M1-P1 with all of M0 |
| M2 Content | M2-R1, M2-R2, M2-C1, M2-C2, M2-P1, M2-T | M2-C1 at any time; M2-R1 with M1; M2-C2 and M2-P1 with M2-R2 |
| M3 Renderer | M3-R1 to M3-R4, M3-T1, M3-T | M3-T1 with any; the rest in order |
| M4 Playable 3D | M4-G1 to M4-G4, M4-R1, M4-P1, M4-T | M4-G1, M4-G2, M4-G3 and M4-P1 with M2 and M3 |
| M5 2D, UI and shipping | M5-P1, M5-P2, M5-G1, M5-P3, M5-T | M5-P1 with M5-P2 |
| M6 Performance | M6-T1, M6-R1, M6-C1, M6-T | M6-R1 with M6-C1 |
| M7 Editor | M7-E1, M7-E2, M7-E3, M7-T | M7-E1 with M3 to M6 |
| Sample game | SG-1, SG-2, SG-T | No |

**The renderer chain:** M0-R1, M2-R1, M2-R2, M3-R1, M3-R2, M3-R3, M3-R4, M4-R1, M6-R1, M7-E3.

## Checks for the user's Windows PC

The user can test on Windows now. Each row goes to the user after the named package has landed, with the Windows build from `main` and written steps. Ask for the GPU model and the log each time.

| After | What the user checks |
| --- | --- |
| M0-P1, with M0-R1 merged | The app starts from the zip, and the triangle follows the mouse. The web build does the same in Chrome or Edge. |
| M1-P2 | Mouse, keyboard and gamepad on the input page, and touch if the screen has it. Minimize for a minute and return: no time jump. |
| M2-R2 | The glTF scene looks right, no loading frame is over 50 ms, and the scene survives the device loss command. |
| M3-R4 | The reference scene holds 60 fps, and looks the same with Base forced. |
| M4-G4 | The third-person game can be finished by keyboard and by gamepad, with sound. |
| M5-P3 | The package installs. A save made in the older version is still there after updating. |
| M6-R1 | 10,000 objects at 60 fps, if this PC is the desktop reference machine. |
| M7-E3 | Move an object, undo, save. |
| SG-2 | Play the sample game from start to end. |

## M0. Triangle everywhere

### M0-R1 Renderer plugin and first triangle
- **Owner:** renderer. **Status:** landed.
- **Owns:** `crates/engine_render`, `apps/gallery/src`.
- **Depends on:** nothing.
- **Deliverable:** `engine_render` as a Bevy plugin with its own pass in the camera's schedule, drawing a triangle that follows mouse or touch.
- **Accept:**
  - [x] VM: on Linux and in Chrome, two screenshots with the pointer in different places show the triangle at each place.
  - [x] VM: `cargo tree` for the gallery shows no `bevy_pbr`, for Linux and for wasm32.
  - [x] VM: the gallery library has no `cfg(target_*)`.
- Proof: a video shows a triangle drawn by our own renderer plugin in a Bevy app following the pointer in a Linux desktop window, and a video shows the same triangle following the pointer in a WebGPU browser

### M0-P1 CI for desktop and web
- **Owner:** platform. **Status:** active.
- **Owns:** `.github/workflows/checks.yml`, `.github/workflows/web.yml`, `scripts`.
- **Depends on:** nothing. Its image checks need M0-R1.
- **Deliverable:** AGENTS.md checks on every pull request. Builds and launch screenshots for Windows, macOS, Linux and web. A check that fails if `bevy_pbr` or `webgl2` enters any target's build. A downloadable Windows build from every run on `main`. Read-only token, actions pinned by commit.
- **Accept:**
  - [ ] CI: all jobs green, with a screenshot of the triangle from each target.
  - [ ] CI: a throwaway branch that enables `bevy_pbr` fails.
  - [ ] USER: the first row of the Windows table.
- Proof not needed

### M0-P2 iOS and Android apps
- **Owner:** platform. **Status:** active.
- **Owns:** `apps/gallery-ios`, `apps/gallery-android`, `.github/workflows/ios.yml`, `.github/workflows/android.yml`.
- **Depends on:** nothing. Its image checks need M0-R1.
- **Deliverable:** Xcode project on the iOS 27 SDK using `bevy_ios_app_delegate` for the scene life cycle, iOS 16 minimum. Gradle project with GameActivity, NDK r28 or newer, minimum API 26, target API 36.
- **Accept:**
  - [ ] CI: the iOS app builds on `xcode-27`, launches in the simulator, and a screenshot shows the triangle.
  - [ ] CI: the Android app builds with 16 KB aligned libraries, launches in the emulator, and a screenshot shows the triangle.
  - [ ] USER: on a real iPhone and a real Android phone, the triangle follows a finger. Bevy has an open report of black screens on real iPhones only, so the simulator does not settle this.
- Proof: a video shows our triangle following an injected touch in the iOS simulator, in an app built with the iOS 27 SDK, and a video shows the same in the Android emulator

### M0-T1 Test harness
- **Owner:** testing.
- **Owns:** `tests/harness`, `docs/test-reports`.
- **Depends on:** nothing. Final check needs M0-R1.
- **Deliverable:** one command each for Linux and Chrome that starts the gallery on a named page, sends mouse, touch and key input, takes screenshots and compares regions. Usable from CI.
- **Accept:**
  - [ ] VM: passes on `main`, and fails when the triangle is deliberately not drawn.
- Proof not needed

### M0-T Milestone check
- **Owner:** testing. **Depends on:** all of M0.
- **Accept:**
  - [ ] VM: Linux and Chrome pass from a clean clone.
  - [ ] CI: all six build and launch, without `bevy_pbr`.
  - [ ] USER: the triangle follows mouse or touch on Windows, macOS, Linux, Chrome, Safari, one iPhone and one Android phone. The device names are recorded here.
- Proof not needed

## M1. Life cycle and input

### M1-P1 Message when there is no usable GPU
- **Owner:** platform.
- **Owns:** new `crates/engine_platform`, new `crates/engine` facade, the start-up lines of `apps/gallery/src/lib.rs` once M0-R1 has landed.
- **Depends on:** nothing to start; M0-R1 to finish.
- **Deliverable:** a check before Bevy starts its renderer, async on the web, with a readable message on failure on all six targets. The check also returns which texture formats the GPU supports, for M2-C1.
- **Accept:**
  - [ ] VM: Chrome with WebGPU off, Chrome with WebGPU on but no adapter, and Linux with no Vulkan driver each show the message, with no panic.
  - [ ] VM: with a GPU, start-up is unchanged.
  - [ ] CI: a build with the check forced to fail shows the message on Windows, macOS, the simulator and the emulator.
- Proof: screenshots show the gallery giving a readable message that no supported GPU was found, in Chrome with WebGPU turned off and on Linux with no Vulkan driver, where it used to crash

### M1-P2 Life cycle and input on every target
- **Owner:** platform.
- **Owns:** `crates/engine_platform/src/lifecycle`, `apps/gallery/src/pages/input.rs`, fixes in the phone shells.
- **Depends on:** M0-R1, M0-P2, M1-P1.
- **Deliverable:** a gallery page with Bevy UI text over our image, showing every pointer, key and gamepad event, a running clock, a count of resumes and the safe area. The safe area comes from a small addition to `engine_platform`, because Bevy has none. Fixes for whatever fails.
- **Accept:**
  - [ ] CI: on a simulated iPhone with a notch, the page's text stays inside the safe area.
  - [ ] VM: two touches injected in Chrome show two markers with stable IDs. A tab hidden for a minute resumes with no game-time jump.
  - [ ] CI: 20 background and foreground cycles in the emulator and in the simulator with no crash or time jump. Two-finger touch in the emulator.
  - [ ] USER: the same 20 cycles, and two-finger touch in the app and in the browser, on both real phones. The Windows row.
- Proof: a video of the gallery's new input page in the Android emulator shows a marker under each of two fingers, and its clock carrying on without a jump after the app returns from the background

### M1-T Milestone check
- **Owner:** testing. **Depends on:** all of M1.
- **Accept:** every part of M1's exit criterion in the plan has a result, or an entry in Open checks.
- Proof not needed

## M2. Content

### M2-R1 Meshes, textures and one light
- **Owner:** renderer.
- **Owns:** `crates/engine_render`, `apps/gallery/src/pages/scene.rs`.
- **Depends on:** M0-R1. The facade line waits for M1-P1.
- **Deliverable:** first, a gallery page list with one file per page, chosen at start-up, pushed early because other packages add pages. Then our own extraction of `Mesh3d` instances and lights, sending only changes (see [D5](#decisions)). Our material component with colour and base texture, filled from `GltfMaterial` through a glTF loader extension. Depth, camera and one directional light. A visible placeholder for a missing texture.
- **Accept:**
  - [ ] VM: a glTF scene looks the same on Linux and in Chrome within tolerance.
  - [ ] VM: with nothing moving, no instances are sent to the GPU per frame. A despawned entity disappears.
  - [ ] VM: a missing texture shows the placeholder and logs once.
  - [ ] VM: Bevy UI text still draws on top.
- Proof: screenshots show a textured, lit glTF scene drawn by our renderer in the gallery on Linux and in a WebGPU browser

### M2-R2 Device loss, smooth loading and overlay
- **Owner:** renderer.
- **Owns:** `crates/engine_render`, `crates/engine/src/overlay.rs`.
- **Depends on:** M2-R1.
- **Deliverable:** an error handler that recovers from device loss, because Bevy's default quits the app. A debug command that forces the loss. GPU uploads spread across frames. A small overlay with frame time, worst frame and draw count, built on Bevy UI and `bevy_diagnostic` (see [D6](#decisions)).
- **Accept:**
  - [ ] VM: after a forced loss on Linux and in Chrome, the image matches the one before. Five losses in a row leave memory flat.
  - [ ] CI: the same on the other four targets.
  - [ ] USER: no frame over 50 ms during loading on real devices. Software rendering cannot show this.
- Proof: a video shows the glTF scene coming back unchanged after the forced device loss command, on Linux and in a WebGPU browser, with the new overlay on screen

### M2-C1 Compressed textures per GPU
- **Owner:** content.
- **Owns:** `tools/process_assets`, `assets`, `crates/engine_platform/src/assets`.
- **Depends on:** nothing to start; M1-P1 and M2-R1 to finish.
- **Two pull requests:** the tool and the reference scene first. Choosing the set at start-up follows, with the proof below.
- **Deliverable:** a tool that runs Bevy's asset processor twice, for BC and for ASTC. The right folder is chosen at start-up from what the GPU supports. A reference scene whose license allows redistribution, recorded next to it.
- **Accept:**
  - [ ] VM: processing twice gives identical files. Changing one texture reprocesses only that texture.
  - [ ] VM: Chrome's network log shows only one texture variant downloaded.
  - [ ] CI: Windows loads BC; the simulator and the emulator load ASTC.
- Proof: a saved run of the web gallery shows the reference scene drawn from compressed textures, with its network log listing only the variant that GPU supports

### M2-C2 Live edits on phones and browsers
- **Owner:** content.
- **Owns:** `tools/devserver`, `crates/engine_platform/src/dev_assets`.
- **Depends on:** M2-C1, M2-R1.
- **Deliverable:** a server that watches `assets`, processes a changed file and tells connected apps to reload it. The app side is a Bevy asset source behind a `dev` feature that release builds leave out. Secure pages as in [D8](#decisions).
- **Accept:**
  - [ ] VM: a texture edit shows in Chrome within 3 seconds. A broken texture keeps the last good one.
  - [ ] VM: a release build contains no development server code.
  - [ ] CI: a texture edit shows in the emulator.
  - [ ] USER: a texture edit reaches a real phone and its browser within 3 seconds over Wi-Fi.
- Proof: a video shows a texture file being edited and the running gallery in a WebGPU browser changing within 3 seconds, without a reload of the page

### M2-P1 Smaller web build
- **Owner:** platform.
- **Owns:** `apps/gallery/index.html`, new `apps/gallery/Trunk.toml`, `.github/workflows/web.yml`, `scripts/check_policy.py`, the web lines of `README.md`.
- **Depends on:** M0-P1 and the follow-up that wires in the harness, M2-R1.
- **Deliverable:** `wasm-opt` turned on for release web builds, with its version pinned in `Trunk.toml`. CI builds with `trunk build --release`, because Trunk skips `wasm-opt` without it, and checks the `wasm-opt` download by hash. In a separate commit, the `cfg` check covers the library code of every app and game: only `src/main.rs`, `Cargo.toml` and the separate iOS and Android shell folders may use `cfg(target_*)`.
- **Accept:**
  - [ ] VM: built from the same commit with and without this change, the web file is smaller both uncompressed and compressed. All four sizes are in the pull request.
  - [ ] VM: in Chrome, the triangle and scene pages match the build without `wasm-opt` within tolerance, with no console errors.
  - [ ] CI: the web job passes, and its web file is about the same size as the optimized one built on the VM.
  - [ ] VM: a planted `cfg(target_os)` in `src/lib.rs` of a new app and of a new game fails the policy check. The same line in `src/main.rs` passes.
- Proof: screenshots show the glTF scene looking the same in a WebGPU browser before and after, and a saved run shows that browser's network log listing a smaller web file than before

### M2-T Milestone check and budgets
- **Owner:** testing. **Depends on:** all of M2, M1-T.
- **Deliverable:** results for M2's exit criterion, plus the measured web download size and peak memory. The project manager sets the budgets from these numbers and records them in Decisions.
- Proof not needed

## M3. Renderer

M3-R1 to M3-R4 all edit `engine_render`, so they run in order.

### M3-T1 Golden images
- **Owner:** testing.
- **Owns:** `tests/golden`.
- **Depends on:** M2-R1.
- **Deliverable:** renders named gallery pages, reads the image back, and compares it with a stored one, with a tolerance per backend. Runs in CI on all six.
- **Accept:** VM: catches one object moved by a few pixels, and passes on an unchanged scene twice in a row.
- Proof not needed

### M3-R1 Material and tone mapping
- **Owner:** renderer. **Owns:** `crates/engine_render`, its gallery page. **Depends on:** M2-R2, M3-T1.
- **Deliverable:** metallic-roughness material matching glTF with normal, occlusion and emissive maps, transparency, HDR with Bevy's tone mapping, and custom materials that supply a surface function.
- **Accept:** VM and CI: golden images on all six. VM: every shader variant validates.
- Proof: a screenshot of the gallery shows a grid of spheres going from rough to smooth and from plastic to metal, next to one sphere with a custom surface

### M3-R2 Clustered lights
- **Owner:** renderer. **Owns:** `crates/engine_render`, its gallery page. **Depends on:** M3-R1.
- **Deliverable:** many point and spot lights, using the cluster assignment that `bevy_light` already does on the CPU.
- **Accept:** VM: 32 lights match a slow render that loops over every light. CI: golden images.
- Proof: a video of the gallery shows 32 coloured lights moving over a scene and each lighting only the area around it

### M3-R3 Sun shadows
- **Owner:** renderer. **Owns:** `crates/engine_render`, its gallery page. **Depends on:** M3-R2.
- **Deliverable:** cascaded shadows for one directional light, using the cascades from `bevy_light`.
- **Accept:** VM and CI: golden images. VM: no shimmering edges in a slow camera move, checked frame by frame.
- Proof: a video of the gallery shows objects casting shadows on the ground that move as the sun turns

### M3-R4 GPU tiers and quality levels
- **Owner:** renderer. **Owns:** `crates/engine_render`, the reference scene page. **Depends on:** M3-R3.
- **Deliverable:** Base and a first Extended path using texture binding arrays, a switch to force Base, quality levels for shadow size, resolution scale and MSAA, and pipelines created during loading.
- **Accept:** VM: forced Base matches Extended on software Vulkan. CI: the reference scene matches on all six. USER: 60 fps for the reference scene on each device at its chosen level.
- Proof: a screenshot of the reference scene with Base forced and one with Extended look the same, while the overlay names a different tier in each

### M3-T Milestone check
- **Owner:** testing. **Depends on:** all of M3, M2-T. **Accept:** every part of M3's exit criterion has a result or an open entry.
- Proof not needed

## M4. Playable 3D

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M4-G1 | gameplay | `crates/engine/src/physics.rs`, its gallery page | M0-R1, M1-P1 | Avian 0.8 with `enhanced-determinism`, and a scripted 3,600-step scene that prints a state hash | VM: same hash on Linux, on Linux with one thread, and in Chrome. CI: same on all six. USER: same on both real phones |
| M4-G2 | gameplay | `crates/engine_platform/src/audio`, its gallery page | M1-P2 | Bevy audio that starts after a click on the web, stops on suspend or a hidden tab, and returns | VM: Chrome. CI: emulator and simulator. USER: heard on real devices |
| M4-G3 | gameplay | `crates/engine/src/touch_controls`, its gallery page | M1-P2 | On-screen stick and buttons, on Bevy UI | VM: two injected touches in Chrome move the stick and press a button together |
| M4-P1 | platform | `crates/engine_platform/src/gamepad`, the Android activity | M1-P2 | Gamepad shims for iOS and Android that send Bevy's gamepad events | CI: injected events in the emulator. USER: a real gamepad on both phones |
| M4-R1 | renderer | `crates/engine_render`, its gallery page | M3-R3 | GPU skinning for Bevy animation, including shadows | VM and CI: golden images of fixed poses |
| M4-G4 | gameplay | `apps/third_person` | M4-G1 to M4-G3, M4-P1, M4-R1, M3-R4, M2-P1 | A small third-person game with an ending | VM: a scripted run finishes it on Linux and in Chrome. CI: on all six. USER: finished by touch, keyboard and gamepad |
| M4-T | testing | reports | all of M4, M3-T | Exit check | Every part of the exit criterion has a result or an open entry |

- **M4-G1** Proof: saved runs of the gallery's physics page on Linux and in a WebGPU browser end with the same printed state hash after 3,600 steps
- **M4-G2** Proof: a recording with sound shows the gallery's music going silent when the app goes to the background and carrying on when it returns, in the Android emulator
- **M4-G3** Proof: a video shows an on-screen stick moving an object while a second finger presses an on-screen button, in a WebGPU browser
- **M4-P1** Proof: a video shows the gallery's input page in the Android emulator reacting to a gamepad stick and button, and a video shows the same in the iOS simulator
- **M4-R1** Proof: a video shows an animated glTF character walking in the gallery, with a shadow that walks with it
- **M4-G4** Proof: a video shows the third-person game played from start to ending on Linux, and one shows the same in a WebGPU browser
- **M4-T** Proof not needed

## M5. 2D, UI and shipping

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M5-P1 | platform | `crates/engine_platform/src/text_input`, the Android activity | M1-P2, M4-P1 | Soft keyboard and text entry into Bevy's text field, in phone browsers and in both phone apps ([D9](#decisions)) | VM: Chrome with phone emulation. CI: emulator and simulator. USER: both real phone keyboards |
| M5-P2 | platform | `crates/engine_platform/src/saves` | M1-P1 | Versioned key and value saves on all six | VM: Linux and Chrome keep a save after an update of the app. CI: the other four |
| M5-G1 | gameplay | `apps/small_2d` | M5-P1, M5-P2, M4-G2, M4-G3 | A small 2D game with menus and text entry, on Bevy's sprite renderer ([D7](#decisions)) | VM: a scripted run on Linux and in Chrome. CI: on all six |
| M5-P3 | platform | `packaging`, `.github/workflows/release.yml` | M5-G1 | Packages for all six. Signing reads CI secrets | CI: unsigned packages install and start. USER: signing, TestFlight, Google Play test track, public URL |
| M5-T | testing | reports | all of M5, M4-T | Exit check | USER: installs from every track; saves survive an update |

- **M5-P1** Proof: a video shows a name typed on the Android emulator's on-screen keyboard appearing in a text field in the gallery, and a video shows the same in a browser with touch
- **M5-P2** Proof: a video shows a value saved in the web gallery still being there after the browser is closed and opened again
- **M5-G1** Proof: a video shows the 2D game going from its menu, through entering a name, to the end of a game, in a WebGPU browser
- **M5-P3** Proof: a video shows the 2D game being installed from its Windows package and starting, and one shows the same for its Android package
- **M5-T** Proof not needed

## M6. Performance

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M6-T1 | testing | `tests/perf` | M3-R4 | Repeatable benchmark scenes and captures | VM: runs and reports. No speed claims from software rendering |
| M6-R1 | renderer | `crates/engine_render`, its gallery page | M6-T1, M4-R1 | Culling, batching, and multi-draw in the Extended tier | VM: 10,000 objects, Base and Extended match. USER: 60 fps on the desktop reference machine |
| M6-C1 | content | `crates/engine_platform/src/assets`, web build settings | M2-T, M4-G4 | Memory budgets, unloading, smaller web download | VM: download inside the M2 budget, and flat memory in Chrome while scenes load and unload |
| M6-T | testing | reports | all of M6, M5-T | Exit check | USER: a 30-minute session on both phones |

- **M6-T1** Proof not needed
- **M6-R1** Proof: two screenshots of 10,000 objects in the gallery show the same image, while the overlay's draw count is far lower than before the change
- **M6-C1** Proof: a saved 30-minute run of the web game shows its download inside the M2 budget and its memory staying flat while scenes load and unload
- **M6-T** Proof not needed

## M7. Editor

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M7-E1 | editor | `docs/editor-choice.md`, `experiments/editor` (its own workspace) | M3-R1 | A tested answer: can Jackdaw or Bevy's own editor use our renderer without `bevy_pbr` in the game? | Every claim has a file reference or an observed run |
| M7-E2 | editor | `tools/editor` | M7-E1, M3-R4 | Opens a scene, shows hierarchy and inspector, saves. Our own, or an adapted one, as M7-E1 finds | VM: opening and saving unchanged gives an identical file |
| M7-E3 | editor | `tools/editor/src/gizmo`, `tools/editor/src/undo`, a line pass in `crates/engine_render` | M7-E2, M6-R1, M2-C2 | Move, rotate and scale handles, undo for every edit, and saved changes sent through the development server | VM: random edits then undo restore the file exactly. An edit shows in Chrome. USER: an edit shows on a phone |
| M7-T | testing | reports | all of M7, M6-T | Exit check | USER: move, undo, save, see it on a phone |

- **M7-E1** Proof not needed
- **M7-E2** Proof: a video shows the editor opening a scene drawn by our renderer, changing a value in the inspector, saving, and showing the new value after reopening
- **M7-E3** Proof: a video shows an object being dragged in the editor, undone, dragged again and saved, and then moving in a game running in the Android emulator
- **M7-T** Proof not needed

## Sample game

Starts when M7-T has landed. Waiting USER checks do not delay it. The agent must not have worked on engine crates. If the game needs an engine change, that agent reports it, and an engine agent makes it.

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| SG-1 | sample game | `games/sample/README.md` | M7-T | One-page design that uses lighting, physics, audio, animation, UI, saves and touch | Project manager approves |
| SG-2 | sample game | `games/sample`, `docs/sample-game-findings.md` | SG-1 | A complete game, and a list of every missing or awkward part of the public API | VM: scripted run on Linux and in Chrome. CI: launches on all six |
| SG-T | testing | reports | SG-2 | Check that only the public API was used | VM: `cargo metadata` shows only `engine`, plus `engine_platform` in shells, and the branch changes no engine crate. USER: played on real devices |

- **SG-1** Proof not needed
- **SG-2** Proof: a video shows the sample game played from its menu to its ending on Linux, and one shows the same in a WebGPU browser
- **SG-T** Proof not needed

## Disputes

1. **Raise it early.** Send the lead agent the question, the options, and the evidence: a failing test, a measurement or a plan line. Keep working on whatever the dispute does not touch.
2. **The project manager decides**, in this order: the user's decisions, the plan with the Decisions below, the smallest change that meets the exit criterion, the choice easiest to undo.
3. **File ownership:** the package's owner decides inside its folders. Changes across a boundary are the project manager's call.
4. **Author against testing agent:** the testing agent's observation stands until someone reproduces a different one. The project manager may rule that a test checks the wrong thing, but may not turn a failed or unrun check into a pass.
5. **Every ruling is written down** in Decisions. It is reopened only for new evidence.

**Goes to the user, never decided here**

- Adding or removing scope, or dropping a target.
- Moving, weakening or dropping an exit criterion.
- Anything that costs money.
- Accounts, signing, store listings, and making anything public, including a website for the web build.
- Replacing a foundation the user approved: Bevy, our own renderer on `bevy_render`, the WebGPU baseline.
- Forking Bevy.

## Decisions

Bevy facts were read in its source at tag v0.20.1.

| # | Decision | Reason |
| --- | --- | --- |
| D1 | USER checks do not stop later packages from starting. The milestone stays open and is never called met. | Not all devices are available, and the criteria are unchanged. |
| D2 | App shells may use `cfg(target_*)`, and `unsafe` only for the exported entry point. | A phone entry point needs an exported symbol, which Rust counts as unsafe. |
| D3 | The M1 simulation hash is no longer a separate criterion. M4's physics match after 3,600 steps covers it. M4-G1 can start as soon as M1-P1 lands. | The lead agent dropped it in the new plan. Starting M4-G1 early keeps the main benefit, which was finding differences between platforms before a game depends on them. |
| D4 | The `engine` facade starts in M1, with `engine_platform`. | Two crates of ours exist from then on, and later packages need one place to register. |
| D5 | `engine_render` writes its own extraction for mesh instances, lights and skins. It reuses Bevy's mesh and texture upload, light cluster assignment and shadow cascades. | The plan first assumed Bevy's extraction does this, but `extract_meshes_*`, `extract_lights` and `extract_skins` are in `bevy_pbr`. Cluster assignment and cascades are in `bevy_light`, which we keep. |
| D6 | The overlay is ours, small, on Bevy UI and `bevy_diagnostic`. Don't enable `render_dev_tools`. | The plan first named Bevy's developer tools, but the `render` feature that holds the overlay in `bevy_dev_tools` depends on `bevy_pbr`. |
| D7 | 2D uses Bevy's sprite renderer. `engine_render` gets no sprite code. | `bevy_sprite_render` works without `bevy_pbr`, and our rule is Bevy first. |
| D8 | The development server offers a local certificate for browsers on other devices. | Browsers offer WebGPU only on secure pages. `localhost` counts as secure; a computer's Wi-Fi address does not. |
| D9 | Text entry on Android is a gap we fill, like browsers. | winit 0.30.13 opens the Android keyboard but handles only motion and key events, not text events. M5-P1 confirms it by running it first. |
| D10 | 3D gizmos need our own line pass. It is built in M7-E3, or earlier if a package cannot be debugged without it. | In `bevy_gizmos_render`, the 3D pipeline is compiled only with `bevy_pbr`. |
| D11 | Every GPU resource in `engine_render` is created in Bevy's `RenderStartup` schedule. | Bevy runs that schedule again after a device is recovered, so our resources come back with its own. |
| D12 | M3 includes a first Extended path. M6 adds multi-draw to it. | The plan puts tiers in M3 and Extended in M6. Without an Extended path in M3, "forcing Base still matches" would compare Base with itself. |
| D13 | The editor saves Bevy's `.scn.ron` files, which refer to glTF for meshes. | Bevy 0.20 has no `.bsn` loader and cannot write glTF. `bevy_world_serialization` reads and writes `.scn.ron` today. |
| D14 | Editing tools that need `bevy_pbr` are tested only in their own workspace, outside ours. | Jackdaw 0.20.2 depends on Bevy with default features and uses `StandardMaterial` throughout. That must not reach a game build. |
| D15 | Tools that need extra Bevy features enable them in their own `Cargo.toml`. CI checks for `bevy_pbr` and `webgl2` per app, not only for the whole workspace. | Cargo merges features of packages built together, which can hide or cause a leak. |
| D16 | The sample game is a third game, after M7, separate from the M4 and M5 games. | The user asked for it after the engine is built; the other two are exit criteria of their milestones. |
| D17 | The project is dual licensed, MIT or Apache-2.0. Every crate sets `license.workspace = true`. | It matches Bevy and most Rust crates. |
| D18 | Normal maps are read by format: X from red and Y from green in BC5; X from alpha and Y from green in ASTC. The shader computes Z. M3-R1 implements it. | Bevy's texture compressor writes the two formats that way. |
| D19 | ASTC stays at 4x4 blocks until M2-T measures the download. M2-T also measures 6x6. | On the reference scene, 4x4 saves GPU memory but only 4% of the download. 6x6 cut the ASTC files by about 46%; its quality has not been judged. |
| D20 | Tools with their own Bevy features stay out of the workspace build and test commands in CI, and get a step of their own. Clippy keeps `--workspace`. An app that uses `AssetMode::Processed` sets `use_asset_processor_override: Some(false)`. | A `--workspace` build gives the gallery the tools' features too. That can hide a missing one, or make the app process assets at start-up. |
| D21 | `default_font` is turned on by the gallery, not in the workspace list. | Cargo features only add up, so a game could not turn it off. The font covers ASCII only, and games should choose their own. |
| D22 | A pull request may merge without its macOS job if every other check is green and that job got no runner: GitHub ended it with no runner and no steps, or it queued for 30 minutes on the head commit. A job that starts and fails still blocks. This does not cover iOS jobs, or pull requests that change macOS or iOS code; #2 is covered. The lead agent checks the macOS job on `main` after every merge. If it fails, the fix merges before anything else. After three merges in a row without a pass, no more code merges until it passes. | GitHub is short of Mac runners ([issue 15291](https://github.com/actions/runner-images/issues/15291)). A missing runner says nothing about our code, but the gap must stay small. M0 is not met until the job has passed on `main`. |
| D23 | `engine_platform` may use `wgpu`, `winit` and system crates directly, in the versions Bevy uses. Its Linux message carries its own font file and does not turn on `default_font`. | The GPU check runs before Bevy starts. Turning the font on for Linux only would hide missing fonts on the other targets. |

## Open checks

Nothing here has passed. The testing agent removes a line only with evidence.

| Check | Blocked by |
| --- | --- |
| Every CI check on Windows, macOS, web, simulator and emulator | M0-P1 and M0-P2 landing |
| macOS build, tests and launch in CI on `main`, for M0 | A free GitHub Mac runner. The lead agent checks after every merge (D22) |
| The triangle checked in CI on Linux and in Chrome, for M0-P1 | A follow-up pull request that wires in the harness from #4 |
| Every row of the Windows table | Its package landing, then the user |
| All checks on a real iPhone, Android phone, Mac, Linux machine with a GPU, and Safari | User's devices |
| Installing on an iPhone, from M0 | User's Apple signing |
| Two-finger touch in phone browsers, from M1 | Public hosting that the user approves, or D8's local certificate |
| Frame rates, the 50 ms loading limit and the 30-minute session | Real GPUs and phones |
| TestFlight, Google Play, public URL, signed desktop packages (M5) | User's accounts, certificates and spending |
