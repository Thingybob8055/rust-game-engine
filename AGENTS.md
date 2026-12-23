# Rules for every coding agent

Read `docs/architecture.md` (the approved plan) and your package in `docs/work-breakdown.md` before editing. Where the plan and the "Decisions" section of the breakdown differ, the Decisions section wins. If a rule here blocks you, stop and report it; do not work around it.

## Scope

- Work only in your own worktree and only in the crates or folders your package owns.
- Need a change elsewhere? Ask the lead agent. Exception: whoever changes an `engine_platform` trait also fixes every implementer in the same commit.
- Shared files (`Cargo.toml` at the root, the `engine` facade, the gallery page list): add lines only, never reorder.
- `Cargo.lock` conflict: take the version from `main`, then let `cargo check` update it. Never merge it by hand.
- No new dependency or version change without the project manager's approval. Versions live in `[workspace.dependencies]` only.

## Crate boundaries

- Follow the arrows in the plan's workspace diagram. A crate may depend on anything reachable along the arrows, never upward or sideways.
- `engine_render` and `engine_gpu` never depend on the ECS. ECS meets GPU only in `engine_extract`.
- `winit` types stay inside `engine_winit` and hosts. `wgpu` types never appear in the `engine` facade.
- Games depend on `engine` only. Their shells may also depend on `engine_host_*`.
- `gltf`, `ctt` and `meshopt` are for `tools/` only.

## Platform code and unsafe

- `cfg(target_*)`, in Rust or in `Cargo.toml`, is allowed only in `engine_winit`, `engine_host_*`, app shells, and backend selection in `engine_gpu`. Everywhere else, ask the host's `caps()`.
- `unsafe` is allowed only in `engine_winit`, `engine_host_*` and `engine_gpu`, each block with a `// SAFETY:` reason. App shells may use it only for the exported entry point attribute.
- `third_party/` holds vendored code and is exempt. Change it only through a package that says so.

## No blocking

- Never block a thread that also runs the event loop: no `block_on`, no `thread::sleep`, no blocking channel receive, no synchronous file or network access in engine or game crates. Tools and tests may block.
- All engine I/O is async and uses keys, not paths.
- Long jobs yield in slices, because the web build has one thread.
- Use the clock from `engine_core`. `std::time::Instant` panics in the browser.
- No `std::thread` in engine crates; use the `bevy_tasks` pools.

## Errors

- Libraries return typed errors with `thiserror`. Tools use `anyhow`.
- No `unwrap` or `panic!` in library code. `expect` only for a true invariant, with the invariant as its message.
- Missing asset: visible placeholder, log once. Unsupported GPU: message to the player, not a crash.
- Log with `tracing`, never `println!`, except in command-line tools.

## Checks before every commit

Run all of these and fix what fails. After M0-02 lands, `cargo xtask check` runs them together.

1. `cargo fmt --all --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `cargo check --target wasm32-unknown-unknown -p <gallery web shell>`

Do not silence a lint, delete a test or loosen a tolerance to get a pass. The machine has 4 cores shared by all agents: run one cargo command at a time.

## Commits and branches

- Branches are `cursor/<name>-0499`, all lowercase, cut from `main`.
- One logical change per commit, with an imperative subject that starts with the package ID, for example `M1-03: Map touches to pointer events`.
- Do not amend or force-push shared commits. Do not push until the lead agent says the remote is ready.
- Only the project manager merges into `main`, after checks pass and the testing agent approves.

## Code style

- Comments explain a reason, a constraint or a safety argument. No comments that narrate what the code does or describe the change being made.
- No dead code, placeholder features or unused options.
- No secrets, signing files, tokens or personal data in the repo, logs or reports.

## Honesty

- Never claim a result you did not observe. Say what you ran, on what machine, at which commit, and what it printed.
- "Compiles for iOS" is not "runs on iOS". A simulator is not an iPhone. Software rendering says nothing about frame rate.
- Report skipped, failing and untested items as such. Device, account and signing checks stay open until the user confirms them.
