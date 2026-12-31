# Roadmap

[Back to plan](README.md)

Each milestone ends with something that runs on Windows, macOS and Linux, plus its tests and documentation.

| # | Milestone | Status |
| --- | --- | --- |
| 0 | Foundations | Implemented; awaiting verification on real macOS and Windows hardware |
| 1 | 2D renderer and text | Implemented; awaiting verification on real macOS and Windows hardware |
| 2 | Retained core | Implemented; awaiting verification on real macOS and Windows hardware |
| 3 | Widgets, styling and responsive layout | Implemented; awaiting verification on real macOS and Windows hardware |
| 4 | Animation | Implemented; awaiting verification on real macOS and Windows hardware |
| 5 | Custom window chrome | Implemented; awaiting verification on real macOS and Windows hardware |
| 6 | Images and 3D models | Implemented; awaiting verification on real macOS and Windows hardware |
| 7 | Video | Implemented; awaiting verification on real macOS and Windows hardware |
| 8 | Hardening and 1.0 | Implemented; awaiting verification on real macOS and Windows hardware. Publishing 1.0 remains the owner's call. |

Milestones 4 through 7 are largely independent once milestone 3 is complete.

## 0. Foundations

- Cargo workspace, CI on all three platforms, formatting, clippy and license checks.
- `winit` window with a Vulkan 1.3 swapchain that clears to a color.
- Confirm KosmicKrisp bundling and descriptor indexing support.
- Offscreen rendering and screenshot test harness on lavapipe.
- Skeleton mdBook and the first decision records.

**Done when** a window opens, resizes and closes cleanly on all three platforms with no validation errors.

## 1. 2D renderer and text

- Persisted pipeline cache.
- Instanced quad pipeline: rounded rectangles, borders, gradients, shadows, clipping.
- Texture management and uploads.
- Text shaping, layout and glyph atlas.

**Done when** a static mock interface renders crisply at 100%, 150% and 200% scale and matches reference images.

## 2. Retained core

- Widget tree, handles, signals, events, focus.
- Flexbox and grid layout.
- Redraw on demand.
- Headless test harness in `vide-test`.
- Prototype the public API on three small apps before settling it.

[Decision 0005](../decisions/0005-retained-core-api.md) records the outcome.

**Done when** a counter and a dynamic list work, idle CPU is near zero, and the getting-started chapter exists.

## 3. Widgets, styling and responsive layout

- Core widget set, text editing with IME and clipboard.
- Themes, design tokens, breakpoints.
- Overlays, scrolling, virtualized lists.
- AccessKit integration.

**Done when** a settings-style app adapts from narrow to wide windows and is usable by keyboard and screen reader.

## 4. Animation

- Transitions, tweens, springs, timelines, enter and exit, layout animation.

**Done when** animated interactions hold the frame budget and clock-driven tests cover interruption.

## 5. Custom window chrome

- Native, integrated and custom modes on every platform.
- Default `TitleBar` widget and multi-window support.

**Done when** the manual chrome checklist passes on Windows 11, macOS, GNOME Wayland, KDE Wayland and an X11 session.

## 6. Images and 3D models

- Asynchronous image loading, caching, SVG.
- OBJ loading, `ModelView`, both projections, cached offscreen rendering.

**Done when** a model browser shows thumbnails and switches between perspective and orthographic views, and a still model costs no GPU work.

## 7. Video

- Backend prototype and decision.
- `Video` and `VideoPlayer` widgets.

**Done when** a 1080p H.264 file plays in sync with audio, seeks reliably and releases its resources on all three platforms.

## 8. Hardening and 1.0

- Gallery app and the full tutorial.
- Meet the performance targets; add device-loss recovery.
- Packaging guides and templates.
- API review, accessibility audit and a newcomer documentation test.

**Done when** 1.0 is published with complete documentation.

## Testing strategy

| Level | Method |
| --- | --- |
| Unit | Signals, layout, animation math, event routing, OBJ parsing |
| Interaction | `vide-test` drives input headlessly and finds widgets by role and label |
| Visual | Offscreen renders compared with reference images within a tolerance |
| GPU correctness | Vulkan validation and synchronization validation in CI |
| Robustness | Fuzz OBJ and image loading; test malformed input |
| Performance | Benchmarks for layout, text and frame building |
| Platform | CI builds and tests on Windows, macOS and Linux; manual checklist on real hardware each milestone |

## Risks

| Risk | Mitigation |
| --- | --- |
| Scope of a full UI toolkit | Ship a narrow vertical slice first; hold to the out-of-scope list |
| Vulkan complexity and driver bugs | Small fixed set of pipelines, validation in CI, early testing on all platforms |
| Slow `ash` release cadence | Stay on Vulkan 1.3 and keep `ash` types inside `vide-vulkan` |
| macOS depends on KosmicKrisp | Validate in milestone 0 and pin a tested version |
| Custom chrome edge cases | Keep native decorations available and test on real desktops |
| Video licensing and packaging | Pluggable backend, off unless enabled, documented obligations |
| Text input quality | Use `parley`'s editing support and test IME early |
| Awkward Rust API | Prototype real apps in milestone 2 |
