# Contributing to Vide

Read the [project plan](docs/plan/README.md) and the [working rules](AGENTS.md) before starting. Work follows the order in the [roadmap](docs/plan/roadmap.md).

## Setup

Follow the [installation guide](docs/book/src/installation.md). For development, also install the Vulkan validation layer. It ships with the Vulkan SDK on Windows and macOS, and as `vulkan-validationlayers` on Debian and Ubuntu.

## Checks

```sh
cargo fmt --all --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
RUSTDOCFLAGS="-D warnings" cargo doc --workspace --no-deps
cargo deny check
mdbook build docs/book
mdbook test docs/book
lychee --offline --include-fragments --exclude-path target --exclude-path docs/book/book './**/*.md'
```

## GPU and window tests

`cargo test` runs the offscreen GPU tests when a device exists and skips them otherwise. These variables change that:

| Variable | Effect |
| --- | --- |
| `VIDE_REQUIRE_GPU=1` | Fail if no device or validation layer is available, and enable synchronization validation |
| `VIDE_WINDOW_TESTS=1` | Run the tests that open real windows |
| `VIDE_UPDATE_SNAPSHOTS=1` | Overwrite reference images and book screenshots |
| `VIDE_SNAPSHOT_OUTPUT=<dir>` | Directory for failing screenshot output |

Run the full suite as CI does:

```sh
VIDE_REQUIRE_GPU=1 VIDE_WINDOW_TESTS=1 cargo test --workspace
```

CI runs this on Linux (X11 and Wayland) and Windows using lavapipe. GitHub-hosted macOS runners have no KosmicKrisp device, so run the command above on a real Mac before closing a milestone.

## Manual checklist

On each platform, run `cargo run --example hello_window` and confirm that:

- The window opens filled with teal.
- Dragging an edge resizes the window and the color keeps filling it.
- Minimizing and restoring works.
- Moving between displays with different scaling keeps the window filled.
- Closing the window ends the process with exit code 0.

## Documentation

Every change to public behavior updates rustdoc, the relevant page in `docs/book`, an example in `examples/` and `CHANGELOG.md`. Rust snippets in the book are included from `examples/` with mdBook anchors. Record design changes in [`docs/decisions/`](docs/decisions/README.md).
