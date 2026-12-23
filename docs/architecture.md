# Rust game engine: architecture plan

Versions and maintenance status were checked on 23 December 2026.

## The short version

- **If the goal is to ship a game, use [Bevy](https://bevy.org/news/bevy-0-20/) and stop here.** It already runs on all six targets. Build this engine only if owning the renderer, content pipeline and tools is itself the goal.
- Reuse Bevy's ECS, app, reflection, task and asset crates. Own the renderer, the platform layer, the cook tool and the editor.
- Every feature must work on a **base GPU tier equal to WebGPU's default limits**. Better hardware gets faster paths, not different content.
- Web and phones run from milestone 0, because they set the hardest constraints: no blocking, no guaranteed threads, and a surface that can vanish.

## Assumptions

| Assumption | If it were different |
| --- | --- |
| **Targets are Windows, macOS, Linux, web (WASM), iOS and Android** (your requirement; edit this list freely) | Dropping web removes the strictest limits: bindless and threads could become the baseline. Dropping mobile removes suspend/resume, touch and ASTC work. |
| Consoles are not committed, but not blocked | Committing needs platform-holder approval first; see [Consoles](#consoles). |
| General purpose, 3D first, 2D supported | 2D first would cut M3 to a sprite renderer and move UI and text earlier. |
| Solo developer or small team | A larger team could build editor and renderer in parallel, and could afford a custom ECS. |
| Code-first, editor later | Editor-first would move the scene format and reflection work ahead of rendering. |
| Build on proven crates | From scratch would add windowing, GPU backends, physics and audio on six platforms. Not realistic for this team size. |
| CI on GitHub Actions | Any CI works if it has macOS machines; iOS cannot be built without them. |

## Goals and non-goals

**Goals**

- One game library crate, unchanged across six targets. Only a thin shell differs.
- Asset edits visible in seconds, including on a connected phone or browser.
- Headless simulation that runs in tests and on servers.
- Clear failures: unsupported devices get a message, not a crash.

**Non-goals**

- Matching Unreal, Unity or Bevy feature for feature.
- Ray tracing, virtual geometry or virtual reality.
- WebGL2, OpenGL or Vulkan 1.0 fallbacks.
- A stable public API before M5.

## Should this engine exist?

Bevy 0.20 has PBR, 2D, UI, scenes, animation, audio, and [Android and iOS examples](https://github.com/bevyengine/bevy/blob/latest/examples/README.md). The release drew on [227 contributors and 817 pull requests](https://bevy.org/news/bevy-0-20/). A small team will not catch up, and the multi-platform requirement widens the gap, since platform quirks are where shared maintenance pays most.

| Your aim | Better choice |
| --- | --- |
| Ship a game | Bevy |
| Ship a game with an unusual look | Bevy plus a custom renderer. [Tiny Glade](https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games) used a modified Bevy with its own Vulkan renderer. |
| Get a Rust editor today | [Fyrox 1.0](https://github.com/FyroxEngine/Fyrox), or Bevy with the community [Jackdaw](https://jackdaweditor.com/) editor. Bevy's official editor is [the lead's next priority](https://bevy.org/news/bevys-sixth-birthday/) but has not shipped. |
| Own and understand the renderer, pipeline and tools | This plan |

Because gameplay code here uses Bevy's ECS directly, moving to full Bevy later keeps most of it. Gate G1 tests that choice before the expensive renderer work.

## Workspace layout

Arrows mean "depends on". Nothing may point upward.

```mermaid
flowchart TD
  shells["App shells: desktop, web, iOS, Android"] --> game["Game library crate"]
  shells --> hosts["engine_host_desktop / web / ios / android"]
  game --> engine["engine (facade)"]
  editor["tools/editor"] --> engine
  engine --> sims["engine_physics, engine_audio, engine_input"]
  engine --> visuals["engine_ui, engine_anim"]
  visuals --> extract["engine_extract"]
  hosts --> winit["engine_winit"]
  winit --> app["engine_app"]
  sims --> asset["engine_asset"]
  extract --> asset
  extract --> render["engine_render"]
  asset --> app
  asset --> formats["engine_formats"]
  cook["tools/cook"] --> formats
  render --> gpu["engine_gpu"]
  render --> formats
  app --> platform["engine_platform"]
  gpu --> platform
  platform --> core["engine_core"]
  formats --> core
```

| Crate | Responsibility |
| --- | --- |
| `engine_core` | Math re-exports, time, IDs, error types, logging macros |
| `engine_platform` | Platform **contract** only: traits, lifecycle and input event types |
| `engine_winit` | Shared event loop for all six targets |
| `engine_host_*` | Per-target code: files, saves, gamepads, soft keyboard, safe area |
| `engine_formats` | Cooked mesh, texture and scene layouts. No file access. |
| `engine_app` | Bevy app and ECS re-exports, schedules, fixed timestep |
| `engine_asset` | Loading, handles, packs, scenes, hot reload |
| `engine_gpu` | wgpu device, GPU tiers, surface lifecycle, render graph |
| `engine_render` | Render scene, lighting, materials, 2D. **No ECS dependency.** |
| `engine_extract` | Render components, and copying changes into the render scene |
| `engine_physics`, `_audio`, `_input`, `_anim`, `_ui` | One optional plugin each |
| `tools/cook`, `tools/editor`, `apps/gallery` | Content tool, editor, conformance app |

Create a crate when its milestone starts, not before.

## Platform layer

### Where platform code may live

- `cfg(target_os)` and `cfg(target_arch)` are allowed only in `engine_winit`, `engine_host_*`, and backend selection in `engine_gpu`. A CI check rejects them elsewhere.
- Engine and game code ask what a host can do (`caps`), never which platform it is.
- Swift, Kotlin and JavaScript live only in app shells and hosts.

```rust
pub trait Host: 'static {
    fn caps(&self) -> HostCaps;
    fn read_pack(&self, id: &str) -> BoxFuture<Result<Vec<u8>, ReadError>>;
    fn save(&self, key: &str, data: Vec<u8>) -> BoxFuture<Result<(), SaveError>>;
    fn load(&self, key: &str) -> BoxFuture<Result<Option<Vec<u8>>, SaveError>>;
    fn poll_gamepads(&mut self, out: &mut Vec<GamepadEvent>);
    fn set_text_input(&mut self, request: Option<TextInputRequest>);
    fn safe_area(&self) -> Insets;
}

pub enum Lifecycle { Running, Suspending, Suspended, Resuming, LowMemory }
```

All I/O is async and uses keys, not paths, because browsers have no file system to block on.

### Support by target

| | Windows | macOS | Linux | Web | iOS | Android |
| --- | --- | --- | --- | --- | --- | --- |
| **Minimum** | Windows 10 | 14.2 | Vulkan 1.1 driver | WebGPU browser | iOS 16 | API 26, Vulkan 1.1 |
| **Graphics** | DX12 | Metal | Vulkan | WebGPU | Metal | Vulkan |
| **Windowing** | winit | winit | winit (X11, Wayland) | winit canvas | winit plus scene fix | winit with GameActivity |
| **Pointer and keys** | Mouse, keys, touch | Mouse, keys | Mouse, keys, touch | Mouse, keys, touch | Touch | Touch, keys |
| **Gamepad** | gilrs | gilrs | gilrs | gilrs | Own shim | Own shim |
| **Audio** | WASAPI | CoreAudio | ALSA | Web Audio | CoreAudio | AAudio |
| **Assets** | Folder or pack | App bundle | Folder or pack | HTTP fetch | App bundle | APK assets |
| **Saves** | App data folder | App Support | XDG folder | IndexedDB | App container | App internal storage |
| **Threads** | Yes | Yes | Yes | **No** (stable Rust) | Yes | Yes |
| **Textures** | BC | BC and ASTC | BC | BC or ASTC | ASTC | ASTC |
| **Main limit** | Unsigned builds trigger warnings | Notarization needed | Driver variety, no cursor lock on X11 | No blocking, no audio streaming | Scene lifecycle, memory kills | Surface loss, driver bugs |

Limits that shaped the design:

- **iOS launch blocker.** Apps built with the iOS 27 SDK [must adopt scenes or they fail to launch](https://developer.apple.com/documentation/uikit/transitioning-to-the-uikit-scene-based-life-cycle), and winit [has not merged support](https://github.com/rust-windowing/winit/pull/4888). Apple [requires that SDK from April 2027](https://developer.apple.com/app-store/submitting/). M0 must use the upstream fix or carry the [73-line patch](https://github.com/rust-windowing/winit/issues/4224) reported there.
- **Browser reach.** WebGPU is on by default in Chrome, Edge and Safari 26, but [not in stable Firefox on Linux, Android or Intel Macs, nor in Chrome on AMD Linux](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status).
- **Android reach.** About [89% of handhelds support Vulkan 1.1 or newer](https://developer.android.com/about/dashboards) (data from November 2025).
- **Gamepads on phones.** gilrs has [no Android backend](https://docs.rs/gilrs/latest/gilrs/), and its [iOS backend is unmerged](https://gitlab.com/gilrs-project/gilrs/-/merge_requests/177). iOS polls Apple's framework through `objc2-game-controller`. Android captures events in the Kotlin activity.
- **Browser multitouch.** winit 0.30 [lists it as missing](https://github.com/rust-windowing/winit/blob/v0.30.13/FEATURES.md), though its web code does report touches. M1 tests two-finger input; if it fails, the web host reads browser pointer events itself.
- **Web text input.** winit cannot open a browser's soft keyboard. The web host uses a hidden text field, [as egui does](https://docs.rs/crate/eframe/latest/source/src/web/text_agent.rs).
- **Minimum versions.** macOS 14.2 and Android API 26 come from [cpal](https://crates.io/crates/cpal), the audio backend. iOS 16 is chosen so that recent Metal features are available.

### Consoles

Not in any milestone. PlayStation, Xbox and Switch each need:

- Approval, a confidentiality agreement, and licensed SDKs and hardware.
- A Rust toolchain story. Rust's public list has [no PS5 or Xbox Series target, and only a no-standard-library, tier 3 target for the original Switch](https://doc.rust-lang.org/rustc/platform-support.html).
- Private backends for GPU, window, input and audio. wgpu has no public console backend.

What keeps the door open: platform code stays in hosts, wgpu types never appear in the game-facing API, shaders are compiled offline, and nothing generates machine code at runtime. A port would be a private `engine_host_*` crate plus a private wgpu fork.

## Core runtime

**App and plugins.** Use [`bevy_app`](https://crates.io/crates/bevy_app) 0.20. A plugin registers components, systems and resources. The engine supplies its own runner from `engine_winit`.

**ECS.** Use [`bevy_ecs`](https://crates.io/crates/bevy_ecs) 0.20 and expose it openly. Wrapping it would hide its best features and still not make it replaceable. It brings parallel scheduling, change detection, observers and reflection. [`hecs`](https://crates.io/crates/hecs) is smaller but has no scheduler, and a custom ECS would consume the project.

**Startup is a state machine.** Getting a GPU device is async on the web, and a phone may have no surface yet. The app moves through waiting for window, requesting GPU, loading boot pack, and running. No code calls a blocking wait.

**Main loop**

1. Collect platform events and lifecycle changes.
2. Run zero or more fixed steps at 60 Hz: gameplay, then physics.
3. Run the per-frame update: animation, camera, UI.
4. Extract changes to the render scene, then draw with interpolated transforms.

Limit catch-up to 4 fixed steps per frame and drop the rest. Reset the clock on resume, so a phone waking after an hour does not simulate an hour.

**Suspend and resume**

1. `Suspending`: save state, pause audio, stop the simulation.
2. `Suspended`: drop the surface but keep the device. Submit no GPU work.
3. `Resuming`: recreate the surface and size-dependent textures, then reset the clock.
4. If the device was lost, rebuild all GPU resources from retained asset handles. A debug command forces this on every target.

**Threading**

- Native: the event loop stays on the main thread, as Apple platforms require. Systems and loading use [`bevy_tasks`](https://crates.io/crates/bevy_tasks) pools.
- Web: the same task API runs on one thread. Long jobs must yield in slices, and CI tests this by running with one thread on desktop too.
- Threaded WASM still needs [nightly Rust, a rebuilt standard library](https://github.com/RReverser/wasm-bindgen-rayon) and special server headers, so it is a later experiment.
- A separate render thread waits until M6, and only if measurements justify it.

## Rendering

**API layer: [wgpu](https://github.com/gfx-rs/wgpu) 30, not 31.** wgpu 31 came out on 4 December, but Bevy 0.20, egui 0.38 and wgpu-profiler still use 30. wgpu ships a breaking release about every three months. Upgrade only when those catch up.

**GPU tiers**

| Tier | Requires | Used for |
| --- | --- | --- |
| Base | WebGPU default limits, plus BC or ASTC textures | Every feature, all six targets |
| Extended | Texture binding arrays, multi-draw | Fewer binds and draws on capable native GPUs |

Texture binding arrays are [native-only in wgpu](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html), so bindless cannot be the foundation. Quality settings such as shadow size, resolution scale and MSAA are separate from tier. Any desktop can be forced to Base for testing.

**Technique.** Clustered forward shading. It handles many lights, supports MSAA and transparency, and avoids the large intermediate buffers that hurt mobile GPUs. 2D sprites share the same pipeline, sorted by layer.

**Render graph.** Small and owned. Passes declare what they read and write. The graph orders passes, reuses temporary textures, and discards contents that are not needed later, which matters on phones. It does not try to schedule multiple GPU queues.

**Extraction.** The renderer keeps its own scene and never reads the ECS. Only changes are copied:

```rust
fn extract_instances(
    changed: Query<
        (Entity, &GlobalTransform, &MeshInstance),
        Or<(Changed<GlobalTransform>, Changed<MeshInstance>)>,
    >,
    mut removed: RemovedComponents<MeshInstance>,
    mut scene: ResMut<RenderScene>,
) {
    for entity in removed.read() {
        scene.remove(entity.into());
    }
    for (entity, transform, instance) in &changed {
        scene.upsert(entity.into(), Instance {
            transform: transform.0,
            mesh: instance.mesh,
            material: instance.material,
        });
    }
}
```

This makes the renderer testable without gameplay, and makes a render thread possible later.

**Materials.** One standard metallic-roughness material matching glTF, plus custom materials that supply a surface function. No node graph.

**Shaders.** Write in [WESL](https://github.com/webgpu-tools/wesl-rs) 0.6, a WGSL extension with imports and conditions. The cook tool produces the listed variants as plain WGSL and validates each one. Bevy moved to WESL in 0.20, and the older `naga_oil` is [archived](https://github.com/bevyengine/naga_oil). Pipelines are created during loading to avoid hitches.

## Assets

- **Runtime:** [`bevy_asset`](https://crates.io/crates/bevy_asset) 0.20 for handles, dependencies, async loading and reload. It has Android and web readers. Bevy is [reworking assets into entities](https://bevy.org/news/bevys-sixth-birthday/), so game code uses only our handle and loader re-exports.
- **Import:** glTF for models, PNG or JPEG for textures, WAV or Ogg for audio. The [`gltf`](https://crates.io/crates/gltf) crate last released in May 2024 and [extension requests sit unmerged](https://github.com/gltf-rs/gltf/pulls). Use it only in the cook tool, where replacing it cannot affect shipped games.
- **Cook:** a desktop tool turns sources into hashed packs per target. Source files never ship.
- **Textures:** two variants, BC and ASTC, made with [`ctt`](https://crates.io/crates/ctt) and stored as KTX2. WebGPU [guarantees BC, or ETC2 with ASTC](https://www.w3.org/TR/webgpu/), so web builds host both and download one. This avoids runtime transcoding; the `basis-universal` crate has had no release since 2023.
- **Hot reload:** desktop watches files. Phones and browsers connect to a development server that recooks and pushes changes. Shader errors keep the last working version.
- **Scenes:** text files (RON) through `bevy_reflect`, with a format version, stable entity IDs and explicit component names that survive Rust renames. Cooking converts them to a compact binary. Bevy's own `.bsn` file loader [has not landed](https://bevy.org/news/bevy-0-20/).

## Other systems

| System | Decision | Six-target notes |
| --- | --- | --- |
| Physics | [Rapier](https://crates.io/crates/rapier3d) 0.36, 2D and 3D | [Cross-platform deterministic mode](https://rapier.rs/docs/user_guides/rust/determinism) covers WASM |
| Audio | [Kira](https://crates.io/crates/kira) 0.12 | [No streaming on web](https://github.com/tesselode/kira/blob/main/readme.md), so the web host plays long music through the browser. Start audio after a user gesture. |
| Input | Own action map over winit, gilrs and two shims | Mouse and touch become one pointer type. On-screen controls are built in. |
| Animation | Own skeletal clips and blending, on the CPU | Skinning on the GPU at Base tier. Blend trees later. |
| UI, tools | [egui](https://crates.io/crates/egui) 0.38 | Debug overlay runs on all six |
| UI, games | [Taffy](https://crates.io/crates/taffy) layout, [Parley](https://crates.io/crates/parley) text, own small widget set | Respects safe areas. From M5. |
| Scripting | **Deferred.** Game code is Rust. | If needed, Luau through [mlua](https://crates.io/crates/mlua): no JIT required, but [web builds need extra C setup](https://github.com/mlua-rs/mlua/blob/main/docs/wasm32.md) |
| Networking | **Deferred.** Keep the simulation headless, fixed-step and serializable. | Browsers cannot open UDP sockets. Plan on WebTransport, [in all major browsers since March 2026](https://developer.mozilla.org/en-US/docs/Web/API/WebTransport_API). Evaluate [lightyear](https://crates.io/crates/lightyear) first. |

## Engineering rules

**Errors.** Libraries return typed errors with `thiserror`; tools use `anyhow`. A missing asset shows a visible placeholder and logs once. An unsupported GPU shows a native message. Panics mean bugs, and WASM cannot recover from them.

**Unsafe.** Forbidden by lint everywhere except `engine_host_*`, `engine_winit` and `engine_gpu`. There, each block needs a written safety reason and review. Run Miri on whatever code it can execute.

**Profiling.** Use `tracing` spans throughout, [Tracy](https://crates.io/crates/tracing-tracy) on desktop, and [wgpu-profiler](https://crates.io/crates/wgpu-profiler) for GPU times where supported. An on-screen overlay shows frame time, draw calls and memory on all six targets, since phones and browsers are hard to attach tools to. Logs go to the platform's native log.

**Testing**

- Headless simulation tests, plus property tests for scenes and the render graph.
- Golden images rendered offscreen and read back, with a tolerance per backend.
- A simulation hash compared across all targets.
- `apps/gallery` as the conformance app: one page per feature, scriptable, run on every target.

## Build, packaging and CI

Pin the Rust toolchain (1.100.1 is current stable) and commit `Cargo.lock`.

| Target | Build | Package | CI on every change | Manual, per milestone |
| --- | --- | --- | --- | --- |
| Windows | cargo | Signed installer or zip | Tests and images on DX12's software device | One real GPU |
| macOS | cargo | Signed, notarized app | Tests and images on `macos-26` | One Apple silicon Mac |
| Linux | cargo | AppImage or Steam | Tests and images on software Vulkan | One AMD or NVIDIA machine |
| Web | [Trunk](https://crates.io/crates/trunk), then `wasm-opt` | Static site | Chrome with software WebGPU, pixels read back | Safari and Firefox |
| iOS | Xcode project linking a Rust static library | TestFlight | Simulator run on the `xcode-27` image | One iPhone |
| Android | [cargo-ndk](https://crates.io/crates/cargo-ndk) plus Gradle | App bundle | Emulator run on Linux | One mid-range phone |

- **Android tooling:** Bevy's guide calls `cargo-apk` [deprecated and without GameActivity support](https://github.com/bevyengine/bevy/blob/latest/examples/README.md), so use Gradle from the start.
- **Google Play** requires [API level 36](https://support.google.com/googleplay/android-developer/answer/11926878?hl=en) and [16 KB memory pages](https://developer.android.com/guide/practices/page-sizes). NDK r28 or newer handles the page size by default.
- **Cost control:** type-check all six targets on each change. Run simulator and emulator jobs on merge if they become slow.
- **Accounts:** Apple and Google developer accounts, and signing certificates, must be yours. They are needed by M5; testing on an iPhone needs Apple signing from M0.

## Crate check against all six targets

A trial manifest with these libraries passed `cargo check` for all six targets on Rust 1.100.1. That proves versions resolve and types compile, **not** that anything links or runs; M0 does that.

| Crate | Version (release) | Targets | Watch for |
| --- | --- | --- | --- |
| `bevy_ecs`, `_app`, `_reflect`, `_tasks`, `_asset` | 0.20.1 (Oct 2026) | All | Breaking releases every 3 to 5 months |
| [`wgpu`](https://crates.io/crates/wgpu) | 30.0.2, held back from 31.0.1 | All | Upgrade together with egui |
| [`winit`](https://crates.io/crates/winit) | 0.30.13 (Mar 2026) | All | iOS scenes. [0.31 is near release](https://github.com/rust-windowing/winit/pull/4893), but egui needs 0.30. |
| [`wesl`](https://crates.io/crates/wesl) | 0.6.0 (Oct 2026) | All | Young; output is plain WGSL, so exit is cheap |
| `rapier2d`, `rapier3d` | 0.36.1 (Oct 2026) | All | |
| `kira` | 0.12.6 (Oct 2026) | All | Web streaming; uses a newer `glam`, so convert at the boundary |
| [`gilrs`](https://crates.io/crates/gilrs) | 0.11.2 (May 2026) | Desktop, web | Shims for phones |
| [`glam`](https://crates.io/crates/glam) | 0.33, held back from 0.34 | All | Must match Bevy and Rapier |
| `egui`, `egui-wgpu`, `egui-winit` | 0.38.1 (Dec 2026) | All | Disable default features on phones |
| `taffy`, `parley` | 0.17.0, 0.14.0 (Dec 2026) | All | Frequent breaking releases |
| [`ktx2`](https://crates.io/crates/ktx2), [`ruzstd`](https://crates.io/crates/ruzstd) | 0.5.0, 0.9.1 (2026) | All | Pure Rust |
| `gltf`, `ctt`, [`meshopt`](https://crates.io/crates/meshopt) | 1.4.1, 0.7.0, 0.7.0 | Desktop tools only | `gltf` is stale |
| `tracing-tracy`, `wgpu-profiler` | 0.12.0, 0.28.0 | Desktop only here | Leave the profiler's own Tracy feature off; versions differ |

Tool and profiler rows were checked on Linux only.

## Key decisions

| Area | Choice | Main alternative | Reason |
| --- | --- | --- | --- |
| Foundation | Selected Bevy crates | Full Bevy | Own the renderer and tools, keep a way back |
| ECS | `bevy_ecs`, exposed | Custom or `hecs` | Scheduler, reflection and maintenance included |
| Windowing | winit | [SDL3](https://crates.io/crates/sdl3) | Fits wgpu's web build; SDL3 has better gamepads but targets the web through Emscripten |
| Graphics | wgpu | Vulkan plus Metal directly | One API covers all six |
| GPU baseline | WebGPU limits | Native bindless | Same content everywhere |
| Web fallback | None | WebGL2 | WebGL2 has no compute shaders and would need a second renderer |
| Lighting | Clustered forward | Deferred | Better on mobile GPUs, simpler transparency |
| Textures | BC and ASTC variants | Basis Universal | No runtime transcoder |
| Assets | `bevy_asset` plus own cook tool | Fully custom | Hard async work already solved |
| Physics | Rapier | [Avian](https://crates.io/crates/avian3d) | Independent of Bevy releases |

## Risks

| Risk | Response |
| --- | --- |
| **Scope outruns the team** | G1 gate, one reference game, no feature without a user in it |
| Platform upkeep never ends | Pinned versions, one planned upgrade per Bevy release, small hosts |
| iOS and winit gap | Resolve in M0; keep the patch until upstream merges |
| Android driver bugs | Mid-range reference phone, per-device workaround list, [Bevy's issue list](https://github.com/bevyengine/bevy/issues/26282) as early warning |
| Browser memory limits and download size | Budgets from M2, only one texture variant fetched |
| Bevy's asset rework breaks us | Re-export boundary, upgrade on our schedule |

**Hardest to reverse, most binding first**

1. The ECS. Every gameplay system uses its types.
2. The WebGPU baseline. Materials, lighting and shaders all assume it.
3. The scene format and component names, once real content exists.
4. Async, non-blocking startup and I/O. Very costly to retrofit.
5. Conventions: right-handed, Y up, metres, matching glTF.

## Milestones

I give order and exit criteria, not dates, because who builds this and for how many hours is not known. M3 is the largest engine milestone and M7 the most open-ended. "All six" means a desktop machine per OS, Chrome and Safari, one real iPhone and one real mid-range Android phone. Name the exact devices in M0.

**M0. Triangle everywhere.** Workspace, hosts, shells, CI.
*Exit:* one `gallery` library draws a triangle that follows mouse or touch on all six. The iPhone build uses the iOS 27 SDK. CI builds all six.

**M1. Runtime and lifecycle.** App, schedules, fixed step, input, overlay.
*Exit:* two-finger touch works on both phones, in the app and in the browser. On both phones, 20 background and foreground cycles with no crash or time jump. A hidden browser tab resumes cleanly. A scripted 3,600-step simulation gives the same hash on all six.

**M2. Assets.** Cook tool, packs, scenes, hot reload, forced device loss.
*Exit:* the same cooked glTF scene appears on all six. A texture edit reaches the phone and browser within 3 seconds. No frame exceeds 50 ms during loading. The scene survives a forced device loss.

**G1. Continue or switch.** Rebuild the M2 scene in Bevy on a phone and in a browser.
*Continue only if* you can name at least two needs that Bevy with plugins cannot meet. Otherwise move the gameplay code to Bevy.

**M3. Renderer.** PBR, clustered lights, shadows, tone mapping, render graph, tiers.
*Exit:* golden images pass on all six. The reference scene (500 objects, 32 lights, one shadowed sun) holds 60 fps at each device's chosen quality level. Forcing Base on desktop still matches.

**M4. Playable 3D.** Physics, audio, animation, touch controls, phone gamepads.
*Exit:* a small third-person game is completable on all six by touch, keyboard or gamepad. Physics hashes match across all six. Audio stops on suspend and returns.

**M5. 2D, UI and shipping.** Sprites, text, widgets, saves, packaging.
*Exit:* a small 2D game with menus and text entry installs from TestFlight, a Google Play test track, a public URL and signed desktop packages. Saves survive an update.

**M6. Performance.** Extended tier, memory budgets, optional render thread.
*Exit:* 10,000 objects at 60 fps on the desktop reference machine. A 30-minute phone session with no memory growth and no drop below target frame rate. Web download within the budget set in M2.

**M7. Editor.** Desktop egui app: hierarchy, inspector, gizmos, undo, remote connection.
*Exit:* move an object, undo, save, and see the change in a game running on a phone. Reopening and saving an unchanged scene produces an identical file.

After M7, choose scripting or networking based on what the two games actually needed.
