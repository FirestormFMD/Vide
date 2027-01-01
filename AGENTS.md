# Vide: guide for coding agents

Vide is a retained-mode desktop UI framework for Rust, rendered directly with Vulkan. It targets Windows, macOS and Linux. Version 1.0 is complete.

Start with [`docs/README.md`](docs/README.md). Application setup is in the book. Implementation details are in [`docs/architecture.md`](docs/architecture.md).

## Where things are

| What | Path |
| --- | --- |
| Documentation index | [`docs/README.md`](docs/README.md) |
| User guide | [`docs/book/src/SUMMARY.md`](docs/book/src/SUMMARY.md) |
| Architecture and crate layout | [`docs/architecture.md`](docs/architecture.md) |
| Decision records | [`docs/decisions/`](docs/decisions/README.md) |
| Crates | `crates/` |
| HTML documents | `crates/vide-html/` |
| Examples | [`examples/`](examples/README.md) |
| Build and test commands | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Official logo (PNG) | [`assets/branding/vide.png`](assets/branding/vide.png) |
| Official logo (SVG) | [`assets/branding/vide.svg`](assets/branding/vide.svg) |
| Logo usage notes | [`assets/branding/README.md`](assets/branding/README.md) |

Apps depend only on the `vide` crate. Internal crates are listed in the architecture page.

## Working rules

- Read the architecture page and the matching book chapter before changing a feature.
- Keep both logo files unchanged. Put resized or padded derivatives next to them and list them in `assets/branding/README.md`.
- Render with Vulkan directly. Keep all Vulkan calls inside `vide-vulkan` and all OS-specific calls inside `vide-platform` or the video backends.
- Confine `unsafe` to those low-level crates. Every `unsafe` block needs a `// SAFETY:` comment.
- Keep the public API safe, idiomatic Rust. Applications are written in plain Rust.
- Every feature must work on Windows, macOS and Linux. Where a platform cannot support something, expose a capability query and document the difference.
- A feature is done only when its rustdoc, guide page and runnable example are done. See [Documentation](CONTRIBUTING.md#documentation).
- When a design decision changes, record why in `docs/decisions/` and update [`docs/architecture.md`](docs/architecture.md) in the same change.
- Dependencies must be compatible with the repository's Apache-2.0 license. Keep LGPL or GPL components optional and off by default.
