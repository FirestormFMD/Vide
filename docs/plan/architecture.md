# Architecture

[Back to plan](README.md)

## Layers

```mermaid
flowchart TD
    App[Application code] --> Vide[vide facade crate]
    Vide --> Widgets[vide-widgets]
    Vide --> Media[vide-media]
    Vide --> Scene3D[vide-3d]
    Widgets --> Core[vide-core]
    Media --> Core
    Scene3D --> Core
    Core --> Text[vide-text]
    Core --> Anim[vide-anim]
    Core --> Scene[vide-scene]
    Vide --> Platform[vide-platform]
    Vide --> Vulkan[vide-vulkan]
    Vulkan --> Scene
    Vulkan --> Platform
```

`vide-core` produces a backend-neutral display list defined in `vide-scene`. Only `vide-vulkan` knows about Vulkan. This keeps layout, input and animation testable without a GPU or a window.

## Workspace layout

```text
Cargo.toml              workspace root
crates/
  vide/                 public facade; the only crate apps depend on
  vide-core/            widget tree, signals, events, focus, layout, style
  vide-anim/            easing, tweens, springs, timelines
  vide-text/            font loading, shaping, text layout, glyph cache
  vide-scene/           display list, geometry, color, resource handles
  vide-vulkan/          Vulkan device, swapchain, 2D and 3D pipelines, shaders
  vide-platform/        windows, event loop, custom chrome, clipboard, IME
  vide-widgets/         built-in widgets and default theme
  vide-media/           image loading and video playback
  vide-3d/              OBJ loading, cameras, lighting
  vide-test/            headless test harness and image comparison
examples/
docs/
  book/                 user guide
  decisions/            architecture decision records
  plan/
assets/branding/        logo and derived icons
```

Create each crate when its milestone starts. Video and 3D sit behind Cargo features so simple apps stay small.

## Dependencies

| Need | Choice | Notes |
| --- | --- | --- |
| Vulkan bindings | `ash`, `ash-window` | Thin bindings; Vide owns all rendering decisions |
| GPU memory | `gpu-allocator` | Must match the `ash` version |
| Windowing | `winit` | Hidden behind `vide-platform` |
| Native OS calls | `windows`, `objc2` | Custom chrome and platform queries |
| Layout | `taffy` | Flexbox and grid through its low-level traits |
| Text | `parley` | Brings `fontique`, `harfrust`, `skrifa` and ICU4X |
| Glyph rasterization | `skrifa` + `vello_cpu` | Supports color emoji through `glifo` |
| 2D geometry and color | Own types, `kurbo`, `color` | `kurbo` only inside `vide-text` |
| Tree storage | `slotmap` | Generational keys |
| Accessibility | `accesskit` | |
| Clipboard | `arboard` | |
| Images | `image`, `resvg` | Raster formats and SVG |
| 3D | `tobj`, `glam` | |
| Logging | `tracing` | |

Keep third-party types out of the public API where practical, so a dependency upgrade does not break applications.

## Public API

The sketch below shows the intended style. [Decision 0005](../decisions/0005-retained-core-api.md) records the API settled in milestone 2. [Decision 0007](../decisions/0007-animation.md) records animation. [Decision 0008](../decisions/0008-window-chrome-and-themes.md) records window chrome.

```rust
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Counter")
        .window(
            WindowOptions::new("Counter")
                .size(480, 320)
                .decorations(Decorations::Custom),
            |cx| {
                let count = cx.signal(0);

                column()
                    .padding(24)
                    .gap(12)
                    .align(Align::Center)
                    .child(text(move || format!("Count: {}", count.get())).font_size(28))
                    .child(
                        button("Add one")
                            .transition(Transition::spring())
                            .on_click(move |_| count.update(|c| *c += 1)),
                    )
            },
        )
        .run()
}
```

Principles:

- The builder closure runs **once** and creates persistent widgets. Later changes flow through signals or handles.
- Builders receive an owned, cheaply cloned `Cx` and return an `Element<W>`.
- Any property accepts either a plain value or a reactive binding.
- No required macros and no deeply nested generic types.
- Fallible operations return `vide::Result`. Library code does not panic on bad user input or missing files.

## Frame loop

The event loop sleeps until input, a state change, a timer, an animation or a new video frame wakes it.

1. **Events.** Dispatch input to widgets and run handlers.
2. **State.** Flush batched signal updates into widget properties. In practice, state, style and layout settle after each event so the next event sees current bounds.
3. **Animation.** Advance active animations to the current frame time.
4. **Style.** Resolve styles for dirty subtrees.
5. **Layout.** Recompute layout for dirty subtrees only. `taffy` walks from the root and reuses cached results for clean subtrees.
6. **Compose.** Apply transforms, scroll offsets and opacity.
7. **Paint.** Rebuild display lists for dirty subtrees and reuse the rest.
8. **Render.** Upload changes, record Vulkan commands and present.

Each widget carries separate dirty flags for style, layout, compose and paint. Moving or fading a widget skips layout entirely.

### Threading

The widget tree lives on the main thread, as windowing APIs require. Image decoding, OBJ parsing and video decoding run on worker threads and post results back through a channel that wakes the event loop. Apps get a `spawn` helper for background work. A separate render thread is a later option; the display list is an owned, sendable value so that it remains possible.

## Vulkan renderer

### Baseline

Require **Vulkan 1.3** and use dynamic rendering, synchronization2 and timeline semaphores. This covers current Windows and Linux drivers and KosmicKrisp on macOS. Do not use `VK_KHR_portability_subset`, which was removed in Vulkan SDK 1.4.370.0. See [decision 0001](../decisions/0001-macos-kosmickrisp.md).

### Device and frames

- One `VkInstance` and one device shared by all windows; one swapchain per window.
- Prefer the integrated GPU on laptops to save power, with an override for high performance.
- Two frames in flight, FIFO presentation, and a persisted pipeline cache.
- Handle resize, minimize, DPI changes and out-of-date swapchains. On device loss, rebuild GPU resources from retained CPU-side state.
- Defer destruction of GPU resources until the frame that used them has finished.
- Enable validation layers in debug builds and treat validation errors as test failures.
- Provide an offscreen render target for screenshot tests.

### 2D rendering

Most UI is drawn as instanced quads in one shader. Each instance describes one of:

- Rounded rectangle with fill, gradient and border, antialiased with signed distance fields
- Soft shadow
- Glyph from an atlas
- Textured image, video frame or 3D viewport

Instances are read from a storage buffer and drawn in painter's order. Textures are bound through a descriptor-indexed array so that switching textures does not break batches. [Decision 0002](../decisions/0002-descriptor-indexing.md) lists the required descriptor indexing features.

Clipping uses scissor rectangles for axis-aligned clips and shader-side rounded clips otherwise. Group opacity and effects such as blur render into pooled offscreen layers.

Arbitrary vector paths and icons are rasterized on the CPU into an atlas at first. A GPU path renderer can follow if profiling calls for it.

Offscreen layers and vector paths are deferred until a milestone needs them. [Decision 0004](../decisions/0004-2d-renderer-and-text.md) records the details of the 2D renderer and text stack.

### Text

Glyphs are rasterized at the target pixel size into a dynamically growing atlas, with subpixel horizontal positioning. The Inter font is bundled. Large or continuously scaled text uses a separate path, such as distance-field glyphs, added after the basic path works.

### Color

Blend 2D UI in sRGB-encoded space with premultiplied alpha, which matches what design tools and browsers show. Light 3D scenes in linear space and encode the result before compositing.

### Shaders

Write shaders in GLSL and commit the compiled SPIR-V, so application developers never need a shader compiler. A maintainer command regenerates the SPIR-V, and CI checks that it matches the sources.

### Safety

`vide-vulkan` wraps Vulkan objects in owning types and exposes a small safe interface to the rest of the workspace. All other core crates use `#![forbid(unsafe_code)]`.
