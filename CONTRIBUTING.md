# Contributing to Vide

Read the [documentation index](docs/README.md), the [architecture](docs/architecture.md) and the [working rules](AGENTS.md) before changing the framework.

## Setup

Follow the [installation guide](docs/book/src/installation.md). For development, also install the Vulkan validation layer. It ships with the Vulkan SDK on Windows and macOS, and as `vulkan-validationlayers` on Debian and Ubuntu.

mdBook and a Markdown link checker are needed for the documentation checks:

```sh
cargo install mdbook lychee --locked
```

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

## Shaders

Shaders live in `crates/vide-vulkan/shaders` as GLSL, with the compiled SPIR-V committed beside them. After editing a shader, install [glslang 16.7.0](https://github.com/KhronosGroup/glslang/releases/tag/16.7.0) and run:

```sh
scripts/build-shaders.sh          # regenerate SPIR-V
scripts/build-shaders.sh --check  # what CI runs
```

Set `GLSLANG` if the compiler is not on your `PATH`. Other glslang versions may produce different bytes.

## GPU and window tests

`cargo test` runs the offscreen GPU tests when a device exists and skips them otherwise. These variables change that:

| Variable | Effect |
| --- | --- |
| `VIDE_REQUIRE_GPU=1` | Fail if no device or validation layer is available, and enable synchronization validation |
| `VIDE_WINDOW_TESTS=1` | Run the tests that open real windows |
| `VIDE_UPDATE_SNAPSHOTS=1` | Overwrite reference images and book screenshots |
| `VIDE_SNAPSHOT_OUTPUT=<dir>` | Directory for failing screenshot output |

Reference images for the examples are in `examples/reference` and `docs/book/src/images`. After an intended visual change, regenerate them with `VIDE_UPDATE_SNAPSHOTS=1 cargo test -p vide-examples`.

Run the full suite as CI does:

```sh
VIDE_REQUIRE_GPU=1 VIDE_WINDOW_TESTS=1 cargo test --workspace
```

CI runs this on Linux (X11 and Wayland) and Windows using lavapipe. GitHub-hosted macOS runners have no KosmicKrisp device, so run the command above on a real Mac before treating a GPU change as verified.

## Manual checklist

On each platform, run `cargo run --example hello_window` and confirm that:

- The window opens filled with teal.
- Dragging an edge resizes the window and the color keeps filling it.
- Minimizing and restoring works.
- Moving between displays with different scaling keeps the window filled.
- Closing the window ends the process with exit code 0.

Then run `cargo run --example mock_interface` and confirm that:

- Shapes and text are sharp and match the reference image.
- Resizing the window reflows the content.
- Moving between displays with different scaling redraws the content sharply.

Then run `cargo run --example counter` and `cargo run --example task_list` and confirm that:

- Clicking buttons updates the content, and hover and press states appear.
- Tab and Shift+Tab move a visible focus ring, and Enter and Space activate the focused button.
- Ctrl+N (Cmd+N on macOS) adds a task.
- The process uses close to no CPU while idle.

Then run `cargo run --example settings` and confirm that:

- A narrow window shows tabs; a wide window shows a sidebar.
- Tab moves through fields and controls, and typing edits the focused field.
- The window follows the system light or dark theme.

Then run `cargo run --example animation` and confirm that:

- Toggle width eases the card and slides the box beside it.
- Pulse grows the accent bar and then shows that the spring finished.
- Hide panel fades the panel out, and showing it again fades it in.
- The process uses close to no CPU after the motion stops.

Then run `cargo run --example themes` and confirm that:

- Choosing Dark, Light, OLED, Win 7, Win XP or Pixel updates the window immediately.

Then run `cargo run --example line_accent` and confirm that:

- The first switch changes the color of the slider, progress bar, controls and chart while the Save button stays yellow.

Then run `cargo run --example palette_tester` and confirm that:

- Dragging in the color picker or typing a hex color updates the preview at once.
- Light and Dark keep separate edits, and Reset restores the current one.
- Unreadable colors raise contrast failures while the settings panel stays readable.
- Editing line-accent recolors the progress bar and switch, and Use auto makes it follow accent again.
- Copy JSON puts both palettes on the clipboard.

Then run `cargo run --example effects` and confirm that:

- Drop shadows, inset shadows, group opacity, blur, glass and bevels are visible.
- Choosing Win 7, Win XP or Pixel restyles the swatches immediately.

Then run `cargo run --example studio` and confirm that:

- The window uses a custom frame and title bar. Dragging the title bar moves the window, and the window buttons work.
- File, Edit, View, Tools and Help open under their buttons and reopen on the next click.
- Library, Timeline, Inspector and Effects switch the main panel.
- About and Preferences open dialogs that close with Escape or Close.

Then run `cargo run --example chrome` and confirm that:

- The custom title bar moves the window, double-click maximizes, and the edges resize.
- Minimize, maximize and close work, and the frame loses its shadow when maximized.
- On Linux with a transparent surface, the shadow falls down and to the right and fades out fully. `-- glow` shows a teal glow and `-- flat` shows no shadow.

Then run `cargo run --example images`, `cargo run --example model_browser` and `cargo run --example video` and confirm that:

- Images appear, the SVG tints, and a missing file shows an error state.
- The model orbits, pans and zooms, and switching projection keeps a similar size.
- The sample clip plays, pauses, seeks and stops using CPU when paused.

Then run `cargo run --example data_table` and confirm that:

- The table opens at once, scrolls smoothly and its scrollbar can be dragged.
- Selecting a row and then sorting keeps that row selected.
- Amounts line up on the right, and typing in the filter narrows the rows.

Then run `cargo run --example gallery` and `cargo run --example media_browser` and confirm that every tab and library entry opens.

Then run `cargo run --example dashboard` and `cargo run --example browser` and confirm that:

- Clicking a table header sorts the rows, and clicking a row selects it.
- Line and bar charts appear beside the table.
- The browser opens the sample page, and Go loads another address.

Then run `cargo run --example charts` and confirm that:

- Axis labels, a zero line and legends are readable.
- Moving the pointer over a chart shows the exact values at that position.
- Light and Dark recolor the charts immediately.

## Documentation

Every change to public behavior updates rustdoc, the relevant page in `docs/book`, an example in `examples/` and `CHANGELOG.md`. Rust snippets in the book are included from `examples/` with mdBook anchors. Record design changes in [`docs/decisions/`](docs/decisions/README.md) and update [`docs/architecture.md`](docs/architecture.md) when the implementation story changes.

### Guide pages

Each feature page contains:

1. One paragraph on what the feature does and when to use it.
2. The smallest complete working example, with a screenshot when one exists.
3. An explanation of the main options.
4. A realistic example.
5. Platform differences and limitations.
6. Common mistakes and how to fix them.
7. Links to the API reference and related pages.

Write in plain language, define terms on first use, and show the code before the theory.

### rustdoc

- Every public item is documented, enforced with `#![deny(missing_docs)]`.
- The first line is a one-sentence summary.
- Every widget and major type has a runnable example.
- Document errors (`# Errors`), panics (`# Panics`), defaults and platform-specific behavior.
- Cross-link related items with intra-doc links.
- Crate-level docs give an overview and a quick start.
