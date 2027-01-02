# Architecture

This page describes how Vide 1.0 is put together. Application developers can start with [How Vide works](book/src/how-it-works.md). This page is for people reading or changing the implementation.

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

`vide-core` produces a backend-neutral display list defined in `vide-scene`. Only `vide-vulkan` knows about Vulkan. Layout, input and animation therefore run in tests without a GPU or a window.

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
  vide-platform/        windows, event loop, chrome, clipboard, IME, dialogs
  vide-widgets/         built-in widgets and themes
  vide-media/           image loading and video playback
  vide-html/            HTML fetch and document parsing
  vide-3d/              OBJ loading, cameras, lighting
  vide-test/            headless test harness and image comparison
examples/               runnable programs used by the book and tests
docs/
  book/                 user guide
  architecture.md       this page
  decisions/            architecture decision records
assets/branding/        logo sources
scripts/                shader, packaging and macOS bundling helpers
```

`vide` enables image and video support in `vide-media` and always includes 3D views. Applications depend only on `vide`.

## Public API

Applications write plain Rust. There is no markup language and no scripting runtime.

```rust
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Counter")
        .window(WindowOptions::new("Counter").size(480, 320), |cx| {
            let count = cx.signal(0);
            column()
                .padding(24)
                .gap(12)
                .center()
                .child(text(move || format!("Count: {}", count.get())).font_size(28))
                .child(button("Add one").primary().on_click(move |_| count.update(|c| *c += 1)))
        })
        .run()
}
```

- The builder closure runs **once** and creates persistent widgets. Later changes flow through signals or handles.
- Builders receive an owned, cheaply cloned `Cx` and return an element.
- A property accepts either a plain value or a reactive binding.
- Fallible operations return `vide::Result`. Library code does not panic on bad user input or missing files.
- Third-party types stay out of the public API where practical.

`use vide::prelude::*` imports the types most apps need. Custom widgets import `vide::custom::*`. Headless tests enable the `test` feature and use `vide::test`.

The settled public API is recorded in [decision 0005](decisions/0005-retained-core-api.md). Animation, chrome, media and effects are recorded in later decision records.

## Frame loop

The event loop sleeps until input, a state change, a timer, an animation or a new video frame wakes it.

1. **Events.** Dispatch input to widgets and run handlers.
2. **State.** Flush batched signal updates into widget properties.
3. **Animation.** Advance active animations to the current frame time.
4. **Style.** Resolve styles for dirty subtrees.
5. **Layout.** Recompute layout for dirty subtrees only.
6. **Compose.** Apply transforms, scroll offsets and opacity.
7. **Paint.** Rebuild display lists for dirty subtrees and reuse the rest.
8. **Render.** Upload changes, record Vulkan commands and present.

Each widget carries separate dirty flags for style, layout, compose and paint. Moving or fading a widget can skip layout.

### Threading

The widget tree lives on the main thread. Image decoding, OBJ parsing and video decoding run on worker threads and post results back through a channel that wakes the event loop. Apps use `Cx::spawn` for their own background work. Rendering currently stays on the UI thread. The display list is an owned value, so a later render thread remains possible.

## Retained tree

Widgets live in an arena and are addressed by generational handles. Using a handle to a removed widget is a no-op.

- `Signal<T>` holds state, `Memo<T>` derives values, and effects run side effects.
- `show` and `for_each` add and remove subtrees while keeping the state of surviving items.
- Events travel in capture and bubble phases. Focus moves with Tab. Shortcuts can sit on a widget or on the window root.
- Custom widgets implement the `Widget` trait. Built-in widgets use the same trait.
- Menus, tooltips and dialogs mount in a per-window overlay layer.
- Tables in `vide-widgets` build only visible rows of a fixed height and sort an index over borrowed rows. See [decision 0014](decisions/0014-virtualized-tables.md).
- Widgets draw thin accent marks with `theme.colors.indicator()` and filled buttons with `accent`. See [decision 0015](decisions/0015-line-accent.md).

## Vulkan renderer

Vide requires **Vulkan 1.3** and uses dynamic rendering, synchronization2 and timeline semaphores. macOS uses KosmicKrisp. See [decision 0001](decisions/0001-macos-kosmickrisp.md).

- One `VkInstance` and one device are shared by all windows. Each window has its own swapchain.
- The default GPU preference is the integrated GPU. `PowerPreference::HighPerformance` selects the discrete GPU.
- Two frames are in flight, presentation uses FIFO, and compiled pipelines are cached on disk.
- Resize, minimize, DPI changes and out-of-date swapchains are handled. On device loss, GPU resources are rebuilt from retained CPU-side state.
- Validation layers are enabled in debug builds. Offscreen rendering supports screenshot tests.
- Shaders are written in GLSL. Compiled SPIR-V is committed, so app developers do not need a shader compiler.

Most UI is drawn as instanced quads: rounded rectangles, gradients, borders, shadows, glyphs, images, video frames and 3D viewports. Textures are bound through a descriptor-indexed array. See [decision 0002](decisions/0002-descriptor-indexing.md). Group opacity, content blur and backdrop blur composite through offscreen layers; see [decision 0012](decisions/0012-effect-building-blocks.md).

3D model views render into an offscreen target, then composite as an image. A still view skips that pass until the camera, model, lighting or size changes.

`vide-vulkan` wraps Vulkan objects in owning types and exposes a small safe interface. Other core crates use `#![forbid(unsafe_code)]`.

## Platforms

| Platform | Window system | Vulkan |
| --- | --- | --- |
| Windows 10 and 11 (x86_64) | Win32 | GPU vendor driver |
| macOS 26+ (Apple Silicon) | AppKit | KosmicKrisp, bundled with the app |
| Linux (x86_64) | Wayland and X11 | Mesa or vendor driver |

`winit` provides windows and input. `vide-platform` adds chrome, clipboard, IME, native file dialogs, file drops and the macOS application menu. If no suitable Vulkan device exists, Vide shows a native error dialog.

On Linux the host passes a `WindowShadow` to the widget tree through `WindowChrome`. The tree clears the frame to transparent, keeps overlays and hit testing inside the visible frame, and the host measures resize edges from that frame. See [decision 0016](decisions/0016-configurable-window-shadow.md).

`vide-html` fetches `http`, `https` and local files and parses HTML into headings, paragraphs, lists, tables and images. `vide-widgets` draws that document. Scripts are ignored. See [decision 0013](decisions/0013-html-document-renderer.md).

Charts in `vide-widgets` rasterize lines, bars and slices on the CPU into a texture. The texture is cached by size, scale, data and theme, so a theme change redraws it. Axis labels, the legend and the hover readout are ordinary text and quads drawn over the texture, and moving the pointer does not redraw it.

Windows, chrome modes and packaging details are in [Platform differences](book/src/platforms.md) and [Packaging](book/src/packaging.md).

## Out of scope for 1.0

- Mobile and web targets
- A general 3D engine
- A separate markup or stylesheet language
- Rendering backends other than Vulkan
- A full browser engine with JavaScript and CSS
- Free-form vector paths and arbitrary CSS filter stacks

## Further reading

- [The Vide Book](book/src/SUMMARY.md)
- [Decision records](decisions/README.md)
- [Contributing](../CONTRIBUTING.md)
