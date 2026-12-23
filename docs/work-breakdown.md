# Work breakdown

> **Being rewritten.** The user changed direction to full Bevy with a custom renderer. Follow the [plan](architecture.md) and [AGENTS.md](../AGENTS.md); the packages below describe the old design.

This file turns the [architecture plan](architecture.md) into work packages. The project manager owns it. Rules for writing code are in [AGENTS.md](../AGENTS.md).

## How work flows

1. The lead agent starts one agent per package, in its own worktree, on a branch named `cursor/<name>-0499`.
2. The author runs the checks in AGENTS.md and reports the commit and what was observed.
3. The testing agent checks the acceptance test at that commit, without relying on the author's report. It writes its result to `docs/test-reports/<package>.md` and never edits engine code.
4. The project manager merges into `main`.

**Where a test can be checked**

| Mark | Meaning |
| --- | --- |
| **VM** | The shared Linux machine: 4 cores, software Vulkan, Chrome. No GPU, Mac, phone or Android emulator. |
| **CI** | GitHub Actions. Blocked until someone can push. |
| **USER** | Needs the user's devices, accounts, signing or money. |

**Package states:** `todo`, `active`, `landed` (VM checks passed, testing agent approved, merged), `closed` (every CI and USER check has passed too). A milestone is met only when all its packages are closed. Unrun checks stay in [Open checks](#open-checks).

**Order:** milestones run in plan order. "Depends on" lists technical needs only, and is met once that package has landed.

**Capacity:** at most two agents compile at once, and the testing agent counts as one of them. Writing and reviewing are not limited.

## Overview

| Milestone | Packages | Can run in parallel |
| --- | --- | --- |
| M0 Triangle everywhere | M0-01 to M0-07, M0-T | M0-02 with M0-07; then M0-03, M0-04, M0-06 |
| M1 Runtime and lifecycle | M1-01 to M1-07, M1-T | After M1-01: M1-02, M1-03, M1-05, M1-06 |
| M2 Assets | M2-01 to M2-08, M2-T | M2-01 during M1; then M2-02, M2-03, M2-04, M2-05 |
| G1 Bevy report | G1-01 | With M3-01 and M3-02 |
| M3 to M7, sample game | Lighter, below | Noted per milestone |

Packages listed together own different folders. "In parallel" always means within the capacity limit above.

## M0. Triangle everywhere

### M0-01 Workspace and first triangle
- **Owner:** platform. **Status:** active in `/agent/worktrees/m0`.
- **Owns:** root `Cargo.toml`, `crates/engine_core`, `engine_platform`, `engine_winit`, `engine_gpu`, `engine_host_desktop`, `engine_host_web`, `apps/gallery` with its desktop and web shells.
- **Depends on:** nothing.
- **Deliverable:** one gallery library that draws a triangle following the pointer, on Linux and in Chrome.
- **Accept:**
  - [ ] VM: the Linux app under a virtual display shows the triangle, and it moves after a simulated mouse move (two screenshots that differ as expected).
  - [ ] VM: the same in Chrome with software WebGPU, with no console errors.
  - [ ] VM: the gallery library has no `cfg(target_*)` and is the same crate in both builds.
- Anything here that does not land moves into M0-02.

### M0-02 Enforced rules and pinned versions
- **Owner:** platform.
- **Owns:** root `Cargo.toml`, `tools/xtask`, `.cargo/config.toml`, lint settings in each crate.
- **Depends on:** M0-01.
- **Deliverable:** `members` as globs, so new crates need no root edit. Every version from the plan in `[workspace.dependencies]` up front. `cargo xtask check` running all AGENTS.md checks, a type-check of all six targets, a `cfg(target_*)` location check, and a crate-direction check from `cargo metadata`. Unsafe forbidden except in the crates AGENTS.md lists; there, undocumented unsafe blocks are denied.
- **Accept:**
  - [ ] VM: `cargo xtask check` passes on `main`.
  - [ ] VM: it fails, naming the file, for each planted violation: a misplaced `cfg(target_os)`, an `unsafe` block in `engine_core`, and an upward dependency.
  - [ ] VM: all six targets type-check. If one needs a system tool the machine lacks, record which; that target is then a CI check.

### M0-03 iOS host and shell
- **Owner:** platform.
- **Owns:** `crates/engine_host_ios`, `apps/gallery/ios`, `third_party/winit`, and the single `[patch.crates-io]` line.
- **Depends on:** M0-02.
- **Deliverable:** Xcode project linking the gallery static library, iOS 16 minimum, built with the iOS 27 SDK. winit 0.30.13 with scene support: the upstream fix if released for 0.30, otherwise a vendored copy with the patch from [issue 4224](https://github.com/rust-windowing/winit/issues/4224) and a note of what changed.
- **Accept:**
  - [ ] VM: type-checks for `aarch64-apple-ios`; Linux and web still pass M0-01's tests with the patched winit.
  - [ ] CI: builds on the `xcode-27` image, launches in the simulator, screenshot shows the triangle.
  - [ ] USER: on a real iPhone, the triangle follows a finger.

### M0-04 Android host and shell
- **Owner:** platform.
- **Owns:** `crates/engine_host_android`, `apps/gallery/android`.
- **Depends on:** M0-02.
- **Deliverable:** Gradle project with GameActivity, built through cargo-ndk with NDK r28 or newer. Minimum API 26, target API 36. Logs go to logcat.
- **Accept:**
  - [ ] VM: type-checks for `aarch64-linux-android`. Building the APK here is optional.
  - [ ] CI: APK builds, its native libraries are 16 KB aligned, it launches in an emulator, screenshot shows the triangle.
  - [ ] USER: on a real mid-range phone, the triangle follows a finger.

### M0-05 CI workflows
- **Owner:** platform.
- **Owns:** `.github/workflows` (separate files for checks, web, iOS and Android).
- **Depends on:** M0-02, M0-03, M0-04, M0-07.
- **Deliverable:** workflows that build all six targets and run the launch tests: Windows on DX12's software device, `macos-26`, Linux on software Vulkan, Chrome, `xcode-27` simulator, Android emulator. Read-only token permissions, actions pinned by commit, no secrets.
- **Accept:**
  - [ ] VM: workflow files pass `actionlint`, and every Linux step was run by hand here.
  - [ ] CI: all six jobs are green on `main`, with a screenshot artifact from each.

### M0-06 GPU start-up and failure handling
- **Owner:** renderer.
- **Owns:** `crates/engine_gpu`; the error message path in `engine_host_desktop` and `engine_host_web`.
- **Depends on:** M0-02.
- **Deliverable:** async adapter and device request at Base limits, surface configure, resize and loss handling, offscreen render with pixel readback, adapter report in the log. Start-up failure is a typed error that the host displays, so the host contract does not change.
- **Accept:**
  - [ ] VM: a headless test renders the triangle offscreen and checks pixels.
  - [ ] VM: 200 random resizes, including zero size, produce no validation error or panic.
  - [ ] VM: Chrome with WebGPU disabled shows the message; so does Linux with no Vulkan driver.

### M0-07 Test harness
- **Owner:** testing.
- **Owns:** `tests/harness`, `docs/test-reports`.
- **Depends on:** M0-01.
- **Deliverable:** scripts that launch the gallery on Linux and in Chrome, send pointer input, take screenshots and compare regions. One command each, usable from CI.
- **Accept:**
  - [ ] VM: passes on `main`, and fails when the triangle is deliberately not drawn.

### M0-T Milestone check
- **Owner:** testing. **Depends on:** all of M0.
- **Accept:**
  - [ ] VM: Linux and Chrome pass from a clean clone.
  - [ ] CI: all six build and launch.
  - [ ] USER: the triangle follows mouse or touch on one Windows, macOS and Linux machine, Chrome, Safari, one iPhone and one Android phone. The device names are recorded here.

## M1. Runtime and lifecycle

### M1-01 App core and host contract
- **Owner:** runtime and assets.
- **Owns:** `crates/engine_core`, `engine_platform`, `engine_app`, new facade `crates/engine`; host edits only where the trait change forces them.
- **Depends on:** M0-02, and M0-03 and M0-04 landed so all hosts exist.
- **Deliverable:** Bevy app, ECS and transform re-exports. Start-up states: waiting for window, requesting GPU, loading boot pack, running. 60 Hz fixed step with at most 4 catch-up steps, clock reset on resume, simulation paused while suspended. Host contract split as in [D4](#decisions).
- **Accept:**
  - [ ] VM: headless tests with a fake clock show: 1 second gives 60 steps; a 10-second stall gives 4 steps; an hour suspended gives no extra steps.
  - [ ] VM: the same tests pass with one thread.
  - [ ] VM: an app runs headless with no window or GPU crate in its dependency tree.

### M1-02 winit runner and lifecycle
- **Owner:** platform.
- **Owns:** `crates/engine_winit`, `engine_host_*`, gallery shells.
- **Depends on:** M1-01.
- **Deliverable:** the runner that drives `engine_app` from winit on all targets and replaces M0's interim loop. Maps window, visibility, suspend, resume and low-memory events to `Lifecycle`. The window handle is passed on through `engine_platform`. iOS and Android show the GPU start-up error natively.
- **Accept:**
  - [ ] VM: on Linux and Chrome, the gallery runs through the new runner and passes the M0 harness.
  - [ ] VM: a Chrome tab hidden and shown again resumes with no time jump in the log.
  - [ ] CI: 20 background and foreground cycles in the emulator and simulator, with no crash or time jump.
  - [ ] USER: the same 20 cycles on the real iPhone and Android phone.

### M1-03 Input actions
- **Owner:** runtime and assets.
- **Owns:** `crates/engine_input`.
- **Depends on:** M1-01.
- **Deliverable:** action map over keys, pointer and gamepad events from `engine_platform`. Mouse and touch become one pointer type with IDs. Fixed steps never lose or repeat a press.
- **Accept:**
  - [ ] VM: event-script tests cover rebinding, two simultaneous pointers, a press and release inside one frame, and focus loss releasing held keys.

### M1-04 Two-finger touch and gamepads
- **Owner:** platform.
- **Owns:** `crates/engine_host_web`, `engine_host_desktop`, touch handling in `engine_winit`, gallery input page.
- **Depends on:** M1-02, M1-03.
- **Deliverable:** two-finger input on the web, reading browser pointer events in the web host if winit's do not work. gilrs gamepads on desktop and web. Safe-area values from every host.
- **Accept:**
  - [ ] VM: two touches injected through Chrome's debugging protocol appear as two pointers with stable IDs.
  - [ ] CI: two-finger input is injected in the emulator.
  - [ ] USER: two fingers tracked on both phones, in the app and in the browser; one real gamepad on desktop.

### M1-05 GPU plugin and debug overlay
- **Owner:** renderer.
- **Owns:** `crates/engine_extract`, new `crates/engine_debug_ui`, `crates/engine_gpu`.
- **Depends on:** M0-06, M1-01 (final wiring after M1-02).
- **Deliverable:** the plugin that takes the window handle, starts the GPU and moves the start-up state on. Drops the surface on suspend and rebuilds it on resume. egui overlay with frame time, draw calls and memory, fed from engine input events.
- **Accept:**
  - [ ] VM: overlay visible on Linux and in Chrome, with values that change.
  - [ ] VM: 20 simulated suspend and resume cycles on Linux with no validation error and no GPU work while suspended.
  - [ ] CI: overlay visible on the other four targets.

### M1-06 Simulation hash
- **Owner:** runtime and assets.
- **Owns:** `crates/engine_app/src/sim_hash`, gallery simulation page.
- **Depends on:** M1-01.
- **Deliverable:** a scripted 3,600-step simulation with movement, rotation, spawning and despawning. State hash ordered by stable ID, printed in one fixed log format. Math rules from [D12](#decisions).
- **Accept:**
  - [ ] VM: same hash on Linux debug, Linux release, Linux with one thread, and Chrome.
  - [ ] VM: changing one input event changes the hash.
  - [ ] CI: same hash on all six, compared by a job that fails on a mismatch.
  - [ ] USER: same hash on the real iPhone and Android phone.

### M1-07 Lifecycle and hash automation
- **Owner:** testing.
- **Owns:** `tests/harness`, the test steps in `.github/workflows`.
- **Depends on:** M0-05, M1-02, M1-06.
- **Deliverable:** scripts for the 20-cycle test, tab hiding and hash comparison.
- **Accept:**
  - [ ] VM: Linux and Chrome parts pass, and fail on a planted time jump and a planted hash mismatch.
  - [ ] CI: emulator and simulator parts run on `main`.

### M1-T Milestone check
- **Owner:** testing. **Depends on:** all of M1.
- **Accept:** every line of M1's exit criterion in the plan has a result, or an entry in Open checks.

## M2. Assets

### M2-01 Cooked formats
- **Owner:** runtime and assets.
- **Owns:** `crates/engine_formats`.
- **Depends on:** M0-02. Can run during M1.
- **Deliverable:** versioned layouts for meshes, textures, packs and scenes, with no file access. The scene document model from [D8](#decisions), in RON text and compact binary.
- **Accept:**
  - [ ] VM: property tests show text to binary to text is lossless, and writing an unchanged scene gives identical bytes.
  - [ ] VM: truncated, corrupted and wrong-version input returns typed errors and never panics, over a fuzz run of at least 1 million inputs.

### M2-02 Cook tool
- **Owner:** runtime and assets.
- **Owns:** `tools/cook`, `assets/`.
- **Depends on:** M2-01.
- **Deliverable:** glTF, PNG and JPEG in; content-hashed packs out, one per target, with BC or ASTC textures in KTX2. A reference glTF scene whose license allows redistribution.
- **Accept:**
  - [ ] VM: cooking twice gives identical packs; changing one texture recooks only what depends on it.
  - [ ] VM: broken input gives an error naming the file. No source file is in any pack.

### M2-03 Asset runtime
- **Owner:** runtime and assets.
- **Owns:** `crates/engine_asset`.
- **Depends on:** M1-01, M2-01.
- **Deliverable:** pack reader on the host I/O contract, our handle and loader re-exports, scene loading through reflection with stable IDs and explicit component names, placeholders for missing assets.
- **Accept:**
  - [ ] VM: a headless test loads a scene pack from an in-memory host, on many threads and on one.
  - [ ] VM: a missing texture gives a placeholder and exactly one log line; an unknown component gives an error naming it.

### M2-04 Pack reading on every host
- **Owner:** platform.
- **Owns:** `crates/engine_host_*`, packaging steps in the gallery shells.
- **Depends on:** M1-02, M1-04 (same folders).
- **Deliverable:** `read_pack` from a folder on desktop, app bundle on Apple, APK assets on Android, HTTP on web. The web build downloads only the texture variant the GPU supports.
- **Accept:**
  - [ ] VM: Linux and Chrome read the same pack and report the same content hash; Chrome's network log shows one texture variant.
  - [ ] CI: the same hash on Windows, macOS, simulator and emulator.

### M2-05 Minimal scene renderer
- **Owner:** renderer.
- **Owns:** `crates/engine_render`.
- **Depends on:** M0-06, M2-01.
- **Deliverable:** render scene with upsert and remove, meshes, textures, camera, depth, one directional light. No ECS. Just enough to show the M2 scene.
- **Accept:**
  - [ ] VM: an offscreen test draws a textured mesh from in-memory cooked data and matches a stored image within tolerance.
  - [ ] VM: `cargo tree` shows no ECS crate.

### M2-06 Extraction and scene page
- **Owner:** renderer.
- **Owns:** `crates/engine_extract`, gallery scene page, facade additions.
- **Depends on:** M1-05, M2-02, M2-03, M2-04, M2-05.
- **Deliverable:** change-only extraction, interpolated transforms, and a gallery page showing the reference scene from a pack.
- **Accept:**
  - [ ] VM: the page matches on Linux and in Chrome within tolerance.
  - [ ] VM: with nothing moving, zero instances are extracted per frame; a despawned entity disappears.
  - [ ] CI: matching images on the other four targets.
  - [ ] USER: the scene appears on the real iPhone, the Android phone and in Safari.

### M2-07 Device loss and smooth loading
- **Owner:** renderer.
- **Owns:** `crates/engine_gpu`, `engine_render`, `engine_extract`.
- **Depends on:** M2-06.
- **Deliverable:** a debug command that forces device loss on every target and rebuilds GPU resources from asset handles. Uploads split across frames under a budget. Frame-time log during loading.
- **Accept:**
  - [ ] VM: after a forced loss on Linux and in Chrome, the image matches the one before; five losses in a row leave memory flat.
  - [ ] CI: the same on the other four targets.
  - [ ] USER: no frame over 50 ms during loading on real devices. Software rendering cannot prove this.

### M2-08 Hot reload
- **Owner:** runtime and assets.
- **Owns:** `tools/devserver`, `crates/engine_asset/src/dev`, a `dev_link` module in each host.
- **Depends on:** M2-02, M2-04, M2-06. Can run in parallel with M2-07.
- **Deliverable:** desktop file watching, and a development server that recooks and pushes changes to phones and browsers. All behind a `dev` feature that release builds leave out. Secure connections as in [D9](#decisions).
- **Accept:**
  - [ ] VM: a texture edit appears on Linux and in Chrome within 3 seconds; a broken texture keeps the last good one.
  - [ ] VM: a release build contains no development-server code.
  - [ ] USER: a texture edit reaches a real phone within 3 seconds over local Wi-Fi.

### M2-T Milestone check and budgets
- **Owner:** testing. **Depends on:** all of M2.
- **Deliverable:** results for M2's exit criterion, plus measured web download size and peak memory. The project manager sets the budgets from these numbers and records them in Decisions.

### G1-01 Bevy comparison
- **Owner:** gameplay systems.
- **Owns:** `experiments/g1-bevy` (its own workspace, outside ours), `docs/g1-report.md`.
- **Depends on:** M2-06.
- **Deliverable:** the M2 scene in Bevy 0.20 on Linux and web, and a report of at most one page: what Bevy covered, what it did not, download size and build effort. The phone part is added when a phone is available.
- **Accept:**
  - [ ] VM: the Bevy scene runs in Chrome; every number in the report has the command that produced it.

## M3. Renderer

Detailed when M2 lands. The render graph comes first. After it, M3-03 to M3-05 all edit `engine_render`, so they run one after another.

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M3-01 | renderer | `engine_gpu/src/graph` | M2-07 | Render graph with pass ordering, texture reuse, discard | VM: property tests on ordering and lifetimes |
| M3-02 | renderer | `tools/cook/src/shaders`, `engine_render/shaders` | M2-02 | WESL variants cooked to validated WGSL | VM: all variants validate; a bad shader names its file and line |
| M3-03 | renderer | `engine_render` | M3-01, M3-02, M3-07 | Metallic-roughness material, tone mapping, custom surface functions | VM: golden images |
| M3-04 | renderer | `engine_render` | M3-03 | Clustered lights | VM: 32 lights match a brute-force reference |
| M3-05 | renderer | `engine_render` | M3-04 | Sun shadows | VM: golden images |
| M3-06 | renderer | `engine_gpu/src/tier`, quality settings | M3-05 | Tiers, forced Base, quality levels | VM: forced Base matches |
| M3-07 | testing | `tests/golden` | M2-06; parallel with M3-01 | Golden image tool with a tolerance per backend | VM: catches a planted one-object shift |
| M3-T | testing | reports | all | Exit check | CI: images on all six. USER: 60 fps for the reference scene on each device |

## M4. Playable 3D

M4-01 to M4-05 own different files and can run in parallel.

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M4-01 | gameplay systems | `engine_physics` | M1-06, M2-03 | Rapier in fixed step, deterministic mode | VM: hash equal on Linux and Chrome. CI: on all six |
| M4-02 | gameplay systems | `engine_audio` | M2-03 | Kira, start after user gesture, browser music on web, stop on suspend | VM: state tests, Chrome run. USER: heard on real devices |
| M4-03 | gameplay systems | `engine_anim`, `tools/cook/src/anim`, `engine_render/src/skin` | M2-02, M3-03 | Skeletal clips, blending, GPU skinning at Base | VM: golden poses |
| M4-04 | platform | `engine_host_ios`, `engine_host_android` | M1-04 | Phone gamepad shims | CI: builds. USER: a real gamepad on both phones |
| M4-05 | gameplay systems | `engine_ui` (new, controls only), `engine_render/src/quad` | M1-03, M3-05 | On-screen stick and buttons | VM: injected touches in Chrome |
| M4-06 | gameplay systems | `apps/third_person` | M4-01 to M4-05 | Small third-person game with an ending | VM: a scripted run finishes it on Linux and Chrome |
| M4-T | testing | reports | all | Exit check | CI: scripted run on all six. USER: finished by touch, keyboard and gamepad |

## M5. 2D, UI and shipping

Sprites, UI, and saves can run in parallel. Packaging is one package per platform.

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M5-01 | renderer | `engine_render/src/sprite`, sprite extraction | M3-06 | Sorted 2D sprites | VM: golden images |
| M5-02 | gameplay systems | `engine_ui` | M4-05 | Taffy layout, Parley text, small widget set, safe areas | VM: golden images, input tests |
| M5-03 | platform | `engine_host_*` text input | M5-02 | Soft keyboard and text entry | VM: Chrome. USER: both phone keyboards |
| M5-04 | platform | `engine_host_*` storage | M1-02; not with M5-03 | Saves on every target, versioned | VM: Linux and Chrome survive an update. CI: the rest |
| M5-05 | gameplay systems | `apps/small_2d` | M5-01 to M5-04 | Small 2D game with menus and text entry | VM: scripted run |
| M5-06 | platform | `packaging/`, release workflows | M5-05 | Unsigned packages for all six; signing reads CI secrets | CI: packages install and launch. USER: signing, TestFlight, Google Play, public URL |
| M5-T | testing | reports | all | Exit check | USER: installs from every store track; saves survive an update |

## M6. Performance

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M6-01 | testing | `tests/perf` | M3-T | Repeatable benchmark scenes and captures | VM: runs and reports; no speed claims from this machine |
| M6-02 | renderer | `engine_render` | M6-01 | Culling, batching, Extended tier | VM: 10,000 objects, Base and Extended match. USER: 60 fps on the desktop reference machine |
| M6-03 | runtime and assets | `engine_asset`, `engine_app` | M6-01; parallel with M6-02 | Memory budgets, eviction, web download size | VM: download within the M2 budget, memory flat in Chrome |
| M6-04 | renderer | render thread | USER measurements | Only if measurements justify it | Project manager decides from the numbers |
| M6-T | testing | reports | all | Exit check | USER: 30-minute session on both phones |

## M7. Editor

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| M7-01 | editor | `tools/editor` | M3-T | Window, viewport, hierarchy, scene open and save | VM: open and save unchanged gives an identical file |
| M7-02 | editor | `tools/editor/src/inspector` | M7-01 | Inspector from reflection, undo for every edit | VM: random edits then undo restores the file exactly |
| M7-03 | editor | `tools/editor/src/gizmo` | M7-01; parallel with M7-02 | Move, rotate, scale gizmos | VM: scripted drag moves the object by the right amount |
| M7-04 | runtime and assets | `tools/devserver`, `engine_asset/src/dev` | M2-08, M7-01 | Live connection to a running game | VM: an edit appears in Chrome. USER: on a phone |
| M7-T | testing | reports | all | Exit check | USER: move, undo, save, see it on a phone |

## Sample game

Starts when M7-T has landed. Waiting USER checks do not delay it. The agent must not have worked on engine crates.

| ID | Owner | Owns | Depends on | Deliverable | Accept |
| --- | --- | --- | --- | --- | --- |
| SG-01 | sample game | `games/sample/README.md` | M7-T | One-page design that uses rendering, physics, audio, animation, UI, saves and touch | Project manager approves |
| SG-02 | sample game | `games/sample` | SG-01 | The game, playable from start to end | VM: scripted run on Linux and Chrome. CI: launches on all six |
| SG-03 | sample game | `docs/sample-game-findings.md` | SG-02 | Every missing, confusing or awkward public API it met | Each item becomes a package or a recorded decision |
| SG-T | testing | reports | SG-02 | Check that only the public API was used | VM: `cargo metadata` shows only `engine`, plus `engine_host_*` in shells; no engine edits on the branch. USER: played on real devices |

If the game needs an engine change, the sample game agent reports it. An engine agent makes it.

## Disputes

1. **Raise it early.** Send the lead agent the question, the options, and the evidence: a failing test, a measurement or a plan line. Keep working on whatever the dispute does not touch.
2. **The project manager decides**, in this order: the user's decisions, the plan with the Decisions below, the smallest change that meets the exit criterion, the choice easiest to undo.
3. **Crate ownership:** the package's owner decides inside its folders. Changes across a boundary are the project manager's call.
4. **Author against testing agent:** the testing agent's observation stands until someone reproduces a different one. The project manager may rule that a test checks the wrong thing, but may not turn a failed or unrun check into a pass.
5. **Every ruling is written down** in Decisions. It is reopened only for new evidence.

**Goes to the user, never decided here**

- Adding or removing scope, or dropping a target.
- Relaxing or removing an exit criterion.
- Anything that costs money.
- Accounts, signing, store listings, and making anything public, including a website for the web build.
- The project's license.
- Replacing a foundation the user approved: Bevy ECS, wgpu, the WebGPU baseline.

## Decisions

| # | Decision | Reason |
| --- | --- | --- |
| D1 | USER checks do not stop the next milestone from starting. The milestone stays open and is never called met. | No devices are available now, and the criteria are unchanged. |
| D2 | Until we can push, `main` is merged locally on VM checks plus testing approval. Once we can push, the first job is a green CI on `main`; no feature merges before that. | Waiting would stop all work. This limits how much untested platform code can pile up. |
| D3 | App shells may use `cfg(target_*)`, and `unsafe` only for the exported entry point. | The plan forbids both outside hosts, but a phone entry point needs an exported symbol, which Rust counts as unsafe. |
| D4 | The host contract is split in two: a main-thread `Host`, and a shareable `HostIo` for packs and saves. | Asset loading runs on task pools; the plan's single trait has `&mut` main-thread calls. |
| D5 | Host futures use `bevy_tasks::BoxedFuture`, so `engine_platform` may depend on `bevy_tasks`. | Futures must be `Send` on native and cannot be on web. Doing that ourselves needs a `cfg(target_*)` the plan forbids in that crate. |
| D6 | Use `bevy_transform` 0.20.1, re-exported by `engine_app`. | The plan uses `GlobalTransform` but names no owner. This keeps the way back to Bevy. Its inner field is private, so the plan's `transform.0` becomes `transform.affine()`. |
| D7 | `engine_extract` starts in M1 and `engine_render` in M2, both minimal. The window handle goes through `engine_platform`. In M0, `engine_winit` runs without `engine_app`. | The plan puts the renderer in M3, but M2 must show a scene. This also keeps winit and wgpu apart. |
| D8 | `engine_formats` owns a scene document model that needs no component types. `engine_asset` converts it to and from reflection. | `tools/cook` depends only on `engine_formats`, so it cannot know a game's component types. |
| D9 | The development server is `tools/devserver`, with a local certificate for browsers on other devices. | Browsers offer WebGPU only on secure pages. `localhost` counts as secure; a computer's Wi-Fi address does not. |
| D10 | The overlay is its own crate, `engine_debug_ui`, on top of `engine_extract` and fed by engine input events. The runtime does not use `egui-winit`. | The plan gives the overlay no crate, and `egui-winit` would pull winit out of `engine_winit`. |
| D11 | `engine_ui` may depend on `engine_input`, and starts in M4 with only the touch controls. | UI needs input, and the plan has no arrow for it. Touch controls are due in M4 and must draw, which `engine_input` cannot do. |
| D12 | Hashed simulation uses `libm`-based math, Rapier's `enhanced-determinism`, and iteration in stable ID order. | Standard `sin` and `cos` may differ between platforms, which would break the hash criteria in M1 and M4. |
| D13 | A patched winit is vendored in `third_party/winit` until upstream supports scenes. | We cannot publish a fork, and the build must not depend on someone else's branch. |
| D14 | Saves and text input are built in M5, phone gamepads in M4. Until then those host calls return "unsupported". M1 only delivers the suspend event. | The plan's host trait lists them all, but their milestones come later. |
| D15 | G1 is a report. Its "otherwise move to Bevy" clause does not apply. | The user chose to build this engine, and was told G1 would become a report. |
| D16 | The sample game is a third game, after M7, separate from the M4 and M5 games. | The user asked for it after the engine is built; the other two are exit criteria of their milestones. |
| D17 | The project is dual licensed, MIT or Apache-2.0. Every crate sets `license.workspace = true`. | The user asked the lead agent to choose. It matches Bevy and most Rust crates. |

## Open checks

Nothing here has passed. The testing agent removes a line only with evidence.

| Check | Blocked by |
| --- | --- |
| All CI checks: Windows, macOS, iOS simulator, Android emulator | Permission to push |
| All checks on a real iPhone, Android phone, Mac, Windows PC and Safari | User's devices |
| Installing on an iPhone, from M0 | User's Apple signing |
| Phone browser tests over the internet, from M1 | User's approval of public hosting |
| Frame rates, the 50 ms loading limit and the 30-minute session | Real GPUs and phones |
| TestFlight, Google Play, signed desktop packages (M5) | User's accounts, certificates and spending |
