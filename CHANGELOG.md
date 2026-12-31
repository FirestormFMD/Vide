# Changelog

## Unreleased

### Added

- 2D renderer for rounded rectangles, borders, linear and radial gradients, soft shadows, images and nested clipping.
- `App::canvas_window` and `Canvas` for drawing static content in a window.
- `vide-text`: text shaping, wrapping, alignment, ellipsis truncation, rich text, color emoji and a glyph atlas, with the Inter font bundled.
- `App::font` for adding custom fonts.
- `Texture` handles with partial uploads and automatic release.
- Persisted pipeline cache, controlled by `App::pipeline_cache`.
- `hello_canvas`, `shapes`, `text` and `mock_interface` examples and guide pages for drawing and text.

- Cargo workspace with `vide`, `vide-scene`, `vide-platform`, `vide-vulkan` and `vide-test`.
- `App` and `WindowOptions` for opening one or more windows filled with a background color.
- Vulkan 1.3 renderer with swapchain presentation, resize handling and offscreen rendering.
- `PowerPreference` for choosing between integrated and discrete GPUs.
- Native error dialog when Vulkan is unavailable.
- Screenshot test harness in `vide-test`.
- CI for Linux, Windows and macOS, and the first chapters of the Vide Book.

### Changed

- The minimum Rust version is now 1.96.
