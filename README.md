# Rust game engine

A multi-platform game engine for Windows, macOS, Linux, web, iOS and Android.

It is [Bevy](https://bevy.org) 0.20 with its own renderer. It needs a modern GPU: a WebGPU browser, or Vulkan 1.1, Metal or DirectX 12.

**Status:** early development. Milestone 0 is in progress, and nothing is usable yet.

- [Architecture plan](docs/architecture.md): design, crate layout, milestones and exit criteria

## Run it

On Linux, first install Bevy's [system packages](https://github.com/bevyengine/bevy/blob/v0.20.1/docs/linux_dependencies.md).

```sh
cargo run -p gallery
```

The gallery has one page per feature. Name a page to open it: `cargo run -p gallery -- triangle` on desktop, or `?page=triangle` in the browser's address.

- `triangle`, the default: a triangle, drawn by our own renderer, that follows the mouse or the first touch.
- `scene`: a textured glTF scene with one light, and UI text on top.

For the web, install [Trunk](https://trunkrs.dev), then run `trunk serve` in `apps/gallery` and open the address it prints.

## License

Licensed under either the [Apache License, Version 2.0](LICENSE-APACHE) or the [MIT license](LICENSE-MIT), at your option.

Unless you state otherwise, any contribution you intentionally submit for inclusion in this project, as defined in the Apache-2.0 license, is dual licensed as above, without any additional terms or conditions.
