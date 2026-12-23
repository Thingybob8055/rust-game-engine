# Rust game engine: architecture plan

Revised on 23 December 2026, after the decision to use Bevy with a custom renderer. Versions were checked the same day.

## The short version

- **Use full [Bevy](https://bevy.org/news/bevy-0-20/) 0.20 for everything except how things look.** That covers the app, windowing, input, assets, scenes, audio, animation and UI.
- **Own the renderer.** `engine_render` is a Bevy plugin that replaces `bevy_pbr`, Bevy's 3D renderer.
- **Build it on `bevy_render`, not directly on wgpu.** Bevy's UI, sprites and post effects then keep working on top of ours.
- **Modern GPUs only.** WebGPU browsers and Vulkan 1.1 or newer, with no WebGL2 or OpenGL fallback.
- **Add another crate of our own only for a gap in Bevy that we can name.** The list is [below](#gaps-in-bevy-that-we-fill).

This is a proven shape: [Tiny Glade](https://80.lv/articles/exclusive-tiny-glade-developers-discuss-bevy-proceduralism-publishers-cozy-games) shipped on a modified Bevy with its own renderer.

## Assumptions

| Assumption | If it were different |
| --- | --- |
| Targets are Windows, macOS, Linux, web, iOS and Android | Dropping web would let bindless textures become the baseline. Dropping mobile removes suspend, touch and ASTC work. |
| Bevy with a custom renderer (user decision) | Using Bevy's renderer too would remove most of M3. |
| WebGPU and Vulkan 1.1+, no fallback (user decision) | Supporting WebGL2 would rule out compute shaders and need a second renderer. |
| Consoles are not committed, but not blocked | See [Consoles](#consoles). |
| 3D first, 2D supported | 2D first would cut M3 to a sprite renderer. |
| Code-first, editor later | Editor-first would move M7 ahead of M4. |

## Goals and non-goals

**Goals**

- One game library crate, unchanged across six targets. Only a thin shell differs.
- A renderer we fully control: materials, lighting, shadows and passes.
- Game code that stays ordinary Bevy code, so Bevy's plugins and documentation keep applying.
- Asset edits visible in seconds, including on a phone or in a browser.

**Non-goals**

- Matching every feature of Bevy's own renderer.
- Ray tracing, virtual geometry or virtual reality.
- Forking Bevy. We patch only when a target is broken and no plugin can fix it.

## Renderer foundation: bevy_render or wgpu?

**Decision: build on `bevy_render`.**

| | On `bevy_render` | Directly on wgpu |
| --- | --- | --- |
| Window surfaces, including loss on Android | Provided | We write and test it on six targets |
| Bevy UI, sprites, post effects | Work on top of ours | We rewrite each one |
| Mesh and texture upload, pipeline cache, render thread | Provided | We write them |
| Control over passes, materials and lighting | Full | Full |
| Cost | We follow Bevy's breaking releases | A second GPU device or a replaced render app |

Checked in Bevy 0.20.1's source:

- Features are split into `3d_api` (scene data) and `3d_bevy_render` (Bevy's renderer), and its [manifest](https://github.com/bevyengine/bevy/blob/v0.20.1/Cargo.toml) names custom renderers as the reason.
- Each camera names the schedule that draws it, so our passes can be ordinary systems in that schedule. A pass gets the real wgpu command encoder, so nothing is hidden from us.
- Bevy's UI, sprite and post-processing renderers depend on `bevy_render` and `bevy_core_pipeline`, not on `bevy_pbr`.
- Some pieces do need `bevy_pbr`, so we write our own: extraction of meshes, lights and skins, 3D debug lines, and the on-screen overlay.
- The glTF loader produces a renderer-neutral `GltfMaterial`, which we convert to our own material.

A CI check fails if `bevy_pbr` or `webgl2` enters the build.

## Workspace layout

Arrows mean "depends on". Nothing may point upward.

```mermaid
flowchart TD
  shells["App shells: desktop, web, iOS, Android"] --> game["Game or gallery library"]
  game --> engine["engine (facade)"]
  engine --> render["engine_render"]
  engine --> platform["engine_platform"]
  engine --> physics["Avian physics"]
  engine --> bevy["bevy 0.20"]
  render --> brender["bevy_render, bevy_core_pipeline"]
  platform --> bevy
  platform --> wgpu["wgpu 30, same version as Bevy"]
  platform -->|Linux only| winit["winit 0.30, same version as Bevy"]
  physics --> bevy
  bevy --> brender
  bevy --> winit
  brender --> wgpu
  devserver["tools/devserver"] --> bevy
```

| Crate | Responsibility | Starts in |
| --- | --- | --- |
| `engine_render` | Our renderer: passes, extraction, materials, lights, shadows, GPU tiers | M0 |
| `engine_platform` | Only the platform gaps listed below | M0 |
| `engine` | One plugin group and re-exports, so a game adds one dependency | M2 |
| `apps/gallery` | One page per feature, and the conformance app for every target | M0 |
| `tools/devserver` | Sends asset edits to phones and browsers | M2 |

## Gaps in Bevy that we fill

| Gap | Evidence | What we do |
| --- | --- | --- |
| iOS 27 scene life cycle | See below | Use an existing plugin |
| No usable GPU | Bevy 0.20.1 [panics](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_render/src/renderer/mod.rs) | Check first, then show a message |
| Gamepads on phones | Bevy uses gilrs, which has [no Android backend](https://docs.rs/gilrs/latest/gilrs/) and an [unmerged iOS one](https://gitlab.com/gilrs-project/gilrs/-/merge_requests/177) | Two small shims that send Bevy's own gamepad events |
| Text entry in browsers and on Android | winit cannot open a browser's keyboard, and on Android it opens one but ignores its text events | A hidden text field in browsers, as [egui does](https://docs.rs/crate/eframe/latest/source/src/web/text_agent.rs), and a small Android shim |
| Phone notches | Bevy has no safe-area support | Report the safe area, so UI can stay inside it |
| Audio on suspend | Bevy audio does not react to it | Pause and resume it ourselves |
| Live edits on phones and browsers | Bevy's file watcher covers desktop | A small development server |
| Choosing BC or ASTC textures on the web | Bevy's asset processor writes [one format per run](https://github.com/bevyengine/bevy/blob/v0.20.1/crates/bevy_image/src/compressed_image_saver/mod.rs) | Process twice, and pick the folder at startup |
| Saves | Bevy has a settings crate but no save-game system | A small key and value store |

**iOS 27.** Apps built with the iOS 27 SDK [fail to launch unless they adopt scenes](https://developer.apple.com/documentation/uikit/transitioning-to-the-uikit-scene-based-life-cycle), and Apple [requires that SDK from April 2027](https://developer.apple.com/app-store/submitting/). Bevy 0.20.1 uses winit 0.30, which [has not merged support](https://github.com/rust-windowing/winit/pull/4888), and Bevy's own iOS example does not declare scenes. [`bevy_ios_app_delegate`](https://crates.io/crates/bevy_ios_app_delegate) 0.7 supplies the scene delegate for Bevy 0.20 and needs one `Info.plist` entry. So we no longer need to patch winit. The fallback is the [73-line winit patch](https://github.com/rust-windowing/winit/issues/4224). Neither has been run by us yet, and M0 tests it.

## Platforms

`cfg(target_*)` is allowed only in `engine_platform` and app shells. The renderer asks the GPU what it supports, never which platform it is on.

| | Windows | macOS | Linux | Web | iOS | Android |
| --- | --- | --- | --- | --- | --- | --- |
| **Minimum** | Windows 10 | 14.2 | Vulkan 1.1 driver | WebGPU browser | iOS 16 | API 26, Vulkan 1.1 |
| **Graphics** | DX12 or Vulkan | Metal | Vulkan | WebGPU | Metal | Vulkan |
| **Windowing** | Bevy | Bevy | Bevy | Bevy canvas | Bevy plus scene plugin | Bevy, GameActivity |
| **Input** | Mouse, keys, touch, gamepad | Mouse, keys, gamepad | Mouse, keys, touch, gamepad | Mouse, keys, touch, gamepad | Touch, gamepad shim | Touch, keys, gamepad shim |
| **Audio** | Bevy | Bevy | Bevy | Bevy, after a click | Bevy | Bevy |
| **Assets** | Folder | App bundle | Folder | HTTP | App bundle | APK |
| **Threads** | Yes | Yes | Yes | **No** | Yes | Yes |
| **Textures** | BC | BC or ASTC | BC | BC or ASTC | ASTC | ASTC |
| **Main limit** | Unsigned builds warn | Notarization | Driver variety | No blocking | Memory kills, [rendering bugs](https://github.com/bevyengine/bevy/issues/26511) | [Known issue list](https://github.com/bevyengine/bevy/issues/26282) |

- **Browser reach.** WebGPU is on by default in Chrome, Edge and Safari 26, but [not in stable Firefox on Linux or Android, nor in Chrome on AMD Linux](https://github.com/gpuweb/gpuweb/wiki/Implementation-Status).
- **Android reach.** About [89% of handhelds have Vulkan 1.1 or newer](https://developer.android.com/about/dashboards) (data from November 2025).
- **iPhone risk.** Bevy has an open report of black screens on a real iPhone 12 that do not happen in the simulator. A green simulator run is therefore weak evidence, and the real-device check matters.

### Consoles

Not in any milestone. Each needs platform-holder approval, licensed SDKs, a Rust toolchain ([none public for PS5 or Xbox Series](https://doc.rust-lang.org/rustc/platform-support.html)), and private backends for wgpu and winit. Keeping platform code in one crate and shaders compiled ahead of time leaves the door open.

## Renderer design

**GPU tiers**

| Tier | Requires | Used for |
| --- | --- | --- |
| Base | WebGPU default limits, plus BC or ASTC textures | Every feature, all six targets |
| Extended | Texture binding arrays, multi-draw | The same image with fewer binds and draws |

Bindless textures are [native-only in wgpu](https://docs.rs/wgpu/30.0.2/wgpu/struct.Features.html), so they cannot be the foundation. Quality settings such as shadow size are separate from tier. Any desktop can be forced to Base for testing.

**Technique.** Clustered forward shading. It handles many lights, supports MSAA and transparency, and avoids the large buffers that hurt phone GPUs.

**Passes.** Bevy's per-camera schedule is the render graph. Our passes are systems in it, in this order: depth, shadows, opaque, transparent, then tone mapping. We don't write a second graph.

**Scene data.** We read Bevy's own components: `Mesh3d`, `Camera3d`, `Transform`, `PointLight`, `DirectionalLight`. Our own extraction copies only what changed. We reuse Bevy's mesh and texture upload, light clustering and shadow cascades. Only the material component is ours, so scenes and glTF files load normally.

**Materials.** One metallic-roughness material that matches glTF, plus custom materials that supply a surface function. No node graph.

**Shaders.** [WESL](https://crates.io/crates/wesl), as Bevy 0.20 does. CI validates every variant. Pipelines are created during loading to avoid hitches.

**Device loss.** By default Bevy quits the app. We install a handler that recovers instead, and create our GPU resources in the schedule Bevy reruns after recovery. A debug command forces a loss.

## Other systems

| System | Decision | Note |
| --- | --- | --- |
| Assets | Bevy, with its asset processor | glTF, PNG and Ogg in; compressed KTX2 out |
| Scenes | Bevy scenes and `bsn!` | Bevy's `.bsn` file loader [has not landed](https://bevy.org/news/bevy-0-20/), so files use glTF until it does |
| Physics | [Avian](https://crates.io/crates/avian3d) 0.8 | Built for Bevy's ECS, with a cross-platform deterministic mode. Alternative: [`bevy_rapier3d`](https://crates.io/crates/bevy_rapier3d) |
| Audio | Bevy audio | If M4 finds web playback stutters, switch to [`bevy_kira_audio`](https://crates.io/crates/bevy_kira_audio) |
| Animation | Bevy animation | Our renderer supplies GPU skinning |
| UI | Bevy UI and its widgets | Drawn by Bevy's UI renderer over our image |
| 2D | Bevy's sprite renderer | It works without `bevy_pbr` |
| Debug overlay | Our own, small, on Bevy UI | Bevy's needs `bevy_pbr` |
| Scripting | **Deferred** | Game code is Rust |
| Networking | **Deferred** | Evaluate [lightyear](https://crates.io/crates/lightyear) first |

## Engineering rules

- **Errors.** Libraries return typed errors. A missing asset shows a visible placeholder and logs once. An unsupported GPU shows a message.
- **Unsafe.** Denied everywhere except `engine_platform`, where each block needs a written reason.
- **Blocking.** Nothing may block in engine or game code, because the web build has one thread.
- **Upgrades.** Pin Bevy exactly. Upgrade once per Bevy release, as its own change, with golden images as the safety net.
- **Profiling.** Bevy's tracing spans, Tracy on desktop, and GPU timings where supported.
- **Testing.** Golden images with a tolerance per backend, headless logic tests, and the gallery run on every target.

## Build, packaging and CI

| Target | Build | Package | CI | Manual, per milestone |
| --- | --- | --- | --- | --- |
| Windows | cargo | Zip, later a signed installer | Tests and images on DX12's software device | One real GPU |
| macOS | cargo | Signed, notarized app | `macos-26` | One Apple silicon Mac |
| Linux | cargo | AppImage or Steam | Software Vulkan | One real GPU |
| Web | Trunk, then `wasm-opt` | Static site | Chrome with software WebGPU | Safari |
| iOS | Xcode project | TestFlight | Simulator on `xcode-27` | One iPhone |
| Android | cargo-ndk plus Gradle | App bundle | Emulator | One mid-range phone |

- Every CI run on `main` keeps a runnable Windows build as an artifact.
- Google Play requires [API level 36](https://support.google.com/googleplay/android-developer/answer/11926878?hl=en) and [16 KB memory pages](https://developer.android.com/guide/practices/page-sizes). NDK r28 or newer handles the page size by default.
- Apple and Google accounts and signing certificates must be yours.

## Key decisions

| Area | Choice | Main alternative | Reason |
| --- | --- | --- | --- |
| Foundation | Full Bevy | Own engine on Bevy's ECS | User decision; platform work is shared with Bevy |
| Renderer base | `bevy_render` | wgpu directly | Keeps Bevy's UI, sprites and surfaces |
| Scene components | Bevy's | Our own | Loaders, editors and plugins keep working |
| Material | Ours | Bevy's `StandardMaterial` | It lives in `bevy_pbr`, and materials are the point of a custom renderer |
| GPU baseline | WebGPU limits | WebGL2 too | User decision; one renderer with compute everywhere |
| Lighting | Clustered forward | Deferred | Better on phone GPUs, simpler transparency |
| Physics | Avian | Rapier plugin | Native to Bevy's ECS |

## Risks

| Risk | Response |
| --- | --- |
| Bevy breaks `bevy_render` in each release | Exact pin, planned upgrades, golden images |
| Third-party plugins that need `StandardMaterial` don't draw | Convert common materials; document the limit |
| iOS: scene life cycle and black screens | Test in M0 on the iOS 27 SDK and on a real iPhone |
| Android driver bugs | Mid-range reference phone, and Bevy's issue list as early warning |
| Renderer scope grows without end | Only what the two test games and the sample game need |
| Browser memory and download size | Budgets from M2; only one texture variant fetched |

**Hardest to reverse, most binding first:** Bevy itself, the WebGPU baseline, our material format once content exists, then the choice of `bevy_render`.

## Milestones

Order and exit criteria, not dates. "All six" means a desktop machine per OS, Chrome and Safari, one real iPhone and one real mid-range Android phone. The largest is M3.

**M0. Triangle everywhere.** Renderer plugin, app shells, CI.
*Exit:* a triangle drawn by our plugin follows the mouse or touch on all six. The iPhone build uses the iOS 27 SDK. CI builds all six, without `bevy_pbr`.

**M1. Life cycle and input.** Mostly testing Bevy on each target and filling the gaps found.
*Exit:* on both phones, 20 background and foreground cycles with no crash or time jump. A hidden browser tab resumes cleanly. Two-finger touch works on both phones, in the app and in the browser. UI stays clear of notches. An unsupported GPU shows a message on every target.

**M2. Content.** Meshes, textures, camera, one light, asset processing, live edits.
*Exit:* the same glTF scene appears on all six. A texture edit reaches the phone and browser within 3 seconds. No frame exceeds 50 ms during loading. The scene survives a forced device loss.

**M3. Renderer.** Materials, clustered lights, shadows, tone mapping, and tiers with a first Extended path.
*Exit:* golden images pass on all six. The reference scene (500 objects, 32 lights, one shadowed sun) holds 60 fps at each device's chosen quality level. Forcing Base on desktop still matches.

**M4. Playable 3D.** Physics, audio, animation, touch controls, phone gamepads.
*Exit:* a small third-person game is completable on all six by touch, keyboard or gamepad. Physics results match across all six after 3,600 steps. Audio stops on suspend and returns.

**M5. 2D, UI and shipping.** Sprites, text entry, saves, packaging.
*Exit:* a small 2D game with menus and text entry installs from TestFlight, a Google Play test track, a public URL and signed desktop packages. Saves survive an update.

**M6. Performance.** Multi-draw in the Extended tier, and memory budgets.
*Exit:* 10,000 objects at 60 fps on the desktop reference machine. A 30-minute phone session with no memory growth and no drop below target frame rate. Web download within the M2 budget.

**M7. Editor.** Bevy's own editor is [the lead's next priority](https://bevy.org/news/bevys-sixth-birthday/), and the community [Jackdaw](https://jackdaweditor.com/) editor already supports Bevy 0.20. Jackdaw is built around Bevy's `StandardMaterial`, so expect to adapt it or build our own. Test both editors with our renderer first.
*Exit:* move an object, undo, save, and see the change in a game running on a phone. Reopening and saving an unchanged scene produces an identical file.

**Sample game.** A separate agent builds a complete game with only the public API, and reports every awkward or missing part.
