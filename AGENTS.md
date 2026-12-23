# Rules for every coding agent

Read `docs/architecture.md` (the approved plan) and your package in `docs/work-breakdown.md` before editing. Where the plan and the "Decisions" section of the breakdown differ, the Decisions section wins. If a rule here blocks you, stop and report it; do not work around it.

## Scope

- Work only in your own worktree and only in the crates or folders your package owns.
- Need a change elsewhere? Ask the lead agent.
- Shared files (`Cargo.toml` at the root, the `engine` facade, the gallery page list): add lines only, never reorder.
- `Cargo.lock` conflict: take the version from `main`, then let `cargo check` update it. Never merge it by hand.
- No new dependency or version change without the project manager's approval. Versions live in `[workspace.dependencies]` only.

## Crate boundaries

- The engine is full Bevy 0.20.1 plus our own renderer. Use Bevy's feature or an existing Bevy 0.20 plugin first. Add our own code only for a gap listed in the plan.
- `engine_render` is a Bevy plugin on `bevy_render` and `bevy_core_pipeline`. `bevy_pbr` and the `webgl2` feature must never enter the build, for any target.
- Read Bevy's own scene components (`Mesh3d`, `Camera3d`, `Transform`, lights). Only the material component is ours.
- Follow the arrows in the plan's workspace diagram. Never depend upward or sideways.
- Every feature must work within WebGPU's default limits. Anything beyond that is an optional faster path with the same image.
- Do not fork or patch Bevy without the project manager's approval.

## Platform code and unsafe

- `cfg(target_*)`, in Rust or in `Cargo.toml`, is allowed only in `engine_platform` and app shells. The renderer asks the GPU what it supports instead.
- `unsafe` is allowed only in `engine_platform`, each block with a `// SAFETY:` reason. App shells may use it only for the exported entry point attribute.
- `third_party/` holds vendored code and is exempt. Change it only through a package that says so.

## No blocking

- Never block in engine or game code: no `block_on`, no `thread::sleep`, no blocking channel receive, no synchronous file or network access. Tools and tests may block.
- Load through Bevy's asset server. Use Bevy's task pools, never `std::thread`.
- Long jobs yield in slices, because the web build has one thread.
- Use Bevy's clock. `std::time::Instant` panics in the browser.

## Errors

- Libraries return typed errors with `thiserror`. Tools use `anyhow`.
- No `unwrap` or `panic!` in library code. `expect` only for a true invariant, with the invariant as its message.
- Missing asset: visible placeholder, log once. Unsupported GPU: message to the player, not a crash.
- Log with `tracing`, never `println!`, except in command-line tools.

## Checks before every commit

Run all of these and fix what fails. CI runs them again, with the other targets.

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo check --target wasm32-unknown-unknown -p gallery`

To test WebGPU in Chrome without a real GPU, use all of these flags. On our Linux VM, the GPU device was lost without the last three:
`--enable-unsafe-webgpu --enable-features=Vulkan --use-vulkan=swiftshader --use-webgpu-adapter=swiftshader --use-gl=angle --use-angle=swiftshader --enable-unsafe-swiftshader`

Do not silence a lint, delete a test or loosen a tolerance to get a pass. Run one cargo command at a time.

## Commits and branches

- Branches are `cursor/<name>-0499`, all lowercase, cut from `main`.
- One logical change per commit, with an imperative subject that starts with the package ID, for example `M1-03: Map touches to pointer events`.
- Push your branch and open a pull request into `main`. Do not amend or force-push shared commits.
- Never merge your own pull request. The project manager approves merges after CI passes and the testing agent approves.

## Code style

- Comments explain a reason, a constraint or a safety argument. No comments that narrate what the code does or describe the change being made.
- No dead code, placeholder features or unused options.
- No secrets, signing files, tokens or personal data in the repo, logs or reports.

## Honesty

- Never claim a result you did not observe. Say what you ran, on what machine, at which commit, and what it printed.
- "Compiles for iOS" is not "runs on iOS". A simulator is not an iPhone. Software rendering says nothing about frame rate.
- Report skipped, failing and untested items as such. Device, account and signing checks stay open until the user confirms them.
