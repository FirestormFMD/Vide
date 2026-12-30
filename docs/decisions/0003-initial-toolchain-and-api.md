# 0003. Initial toolchain, crate choices and provisional API

Status: Accepted, 2026-12-30

## Decisions

- **Rust 2024 edition, minimum 1.88.** `Cargo.lock` is committed so CI is reproducible. Crates are marked `publish = false` until the owner decides on the crate name.
- **`winit` 0.30.** Version 0.31 was still in beta.
- **`ash` 0.38 and `gpu-allocator` 0.28.** The allocator's default 256 MB blocks exceed the memory target, so Vide starts with small blocks.
- **`png` for the test harness.** `vide-test` only reads and writes PNG, so the full `image` crate waits for milestone 6. `kurbo` waits for the 2D renderer.
- **Single-threaded renderer.** `Renderer` and its targets are confined to one thread, which satisfies Vulkan's external synchronization rules. `DisplayList` remains sendable.
- **Provisional window API.** `App::window` takes only `WindowOptions` because there is no content to build yet. Milestone 2 adds the builder closure.
- **Deferred items.** The persisted pipeline cache moves to milestone 1, when the first pipeline exists. Device-loss recovery stays in milestone 8; for now device loss is returned as an error.
