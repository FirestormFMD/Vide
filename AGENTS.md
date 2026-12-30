# Vide: guide for coding agents

Vide is a retained-mode desktop UI framework for Rust, rendered directly with Vulkan. It targets Windows, macOS and Linux.

## Where things are

| What | Path |
| --- | --- |
| Project plan (start here) | [`docs/plan/README.md`](docs/plan/README.md) |
| Architecture and crate layout | [`docs/plan/architecture.md`](docs/plan/architecture.md) |
| Feature designs | [`docs/plan/features.md`](docs/plan/features.md) |
| Documentation standards | [`docs/plan/documentation.md`](docs/plan/documentation.md) |
| Milestones and progress | [`docs/plan/roadmap.md`](docs/plan/roadmap.md) |
| Crates | `crates/` |
| Examples | [`examples/`](examples/README.md) |
| User guide | [`docs/book/`](docs/book/src/SUMMARY.md) |
| Decision records | [`docs/decisions/`](docs/decisions/README.md) |
| Build and test commands | [`CONTRIBUTING.md`](CONTRIBUTING.md) |
| Official logo (PNG) | [`assets/branding/vide.png`](assets/branding/vide.png) |
| Official logo (SVG, for varying scales or close-up display) | [`assets/branding/vide.svg`](assets/branding/vide.svg) |
| Logo usage notes | [`assets/branding/README.md`](assets/branding/README.md) |

## Working rules

- Read the relevant plan section before starting work, and follow the milestone order in the roadmap.
- Keep both logo files unchanged. Put resized or padded derivatives next to them and list them in `assets/branding/README.md`.
- Render with Vulkan directly. Keep all Vulkan calls inside `vide-vulkan` and all OS-specific calls inside `vide-platform` or the video backends.
- Confine `unsafe` to those low-level crates. Every `unsafe` block needs a `// SAFETY:` comment.
- Keep the public API safe, idiomatic Rust. Applications are written in plain Rust.
- Every feature must work on Windows, macOS and Linux. Where a platform cannot support something, expose a capability query and document the difference.
- A feature is done only when its rustdoc, guide page and runnable example are done. See [`docs/plan/documentation.md`](docs/plan/documentation.md).
- When a design decision in the plan changes, update the plan in the same change and record why in `docs/decisions/`.
- Update milestone status in [`docs/plan/roadmap.md`](docs/plan/roadmap.md) as work lands.
- Dependencies must be compatible with the repository's Apache-2.0 license. Keep LGPL or GPL components optional and off by default.
