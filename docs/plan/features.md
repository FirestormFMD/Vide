# Feature designs

[Back to plan](README.md)

## Retained-mode GUI

The framework owns a tree of long-lived widgets. Each widget keeps its identity, state, layout and cached drawing between frames.

- **Storage.** Nodes live in an arena and are referenced by generational IDs. Using a handle to a removed widget is a safe no-op that logs in debug builds.
- **Two ways to update.** Signals bind application state to properties. Typed handles such as `Handle<Button>` allow direct changes like `handle.set_enabled(false)`.
- **Signals.** `Signal<T>` holds state, `Memo<T>` derives values, and effects apply changes. Updates are batched until the current handler finishes. Signals belong to a scope and are freed with their widget.
- **Dynamic children.** `show(condition, ...)` and `for_each(list, key, ...)` add and remove subtrees while preserving the state of surviving items.
- **Events.** Capture and bubble phases, pointer capture, hover tracking, keyboard focus with Tab navigation, and shortcuts.
- **Custom widgets.** A `Widget` trait with hooks for measuring, painting, events and accessibility. Built-in widgets use the same trait.
- **Current scope.** Milestone 5 adds native, integrated and custom window chrome. Image, video and model widgets follow later. See [decision 0008](../decisions/0008-window-chrome-and-themes.md).
- **Overlays.** A per-window overlay layer hosts menus, popovers, tooltips and dialogs.

### Initial widget set

Text, rich text, button, icon button, checkbox, radio group, switch, slider, progress bar, text field, text area, dropdown, menu, menu bar, context menu, tooltip, dialog, tabs, scroll view, virtualized list, split pane, card, group box, badge, separator, toolbar, status bar, image, video player, model view and title bar.

## Animations

Animation is part of the core, so any animatable property can move without custom frame code.

- **Transitions** animate a property when its value changes, after the widget opts in with `.transition(...)`. Hover, press and focus restyles follow that transition.
- **Tweens** use a duration and an easing curve (standard curves and cubic Béziers).
- **Springs** are interruptible and keep their velocity when retargeted.
- **Timelines** combine keyframes in sequence or parallel, with delays, repeats and staggering.
- **Enter and exit** animations keep a removed widget alive until its exit finishes.
- **Layout animation** moves widgets smoothly to new positions after a relayout.
- **Completion callbacks** and cancellation.

An `Animatable` trait covers numbers, colors (interpolated in Oklab), points, sizes and transforms. Time comes from an injectable clock so tests are deterministic. The event loop requests frames only while an animation is active, and honors the OS reduced-motion setting.

## 3D model rendering

The `ModelView` widget displays a fixed OBJ model inside the normal layout.

**Scope.** Models are static geometry in the low-to-medium poly range. The model does not deform or simulate. Optional orbit, pan and zoom controls move only the camera.

**Loading.** `tobj` parses `.obj` and `.mtl` files on a worker thread, triangulates faces and generates normals when they are missing. Diffuse color, diffuse texture and opacity are supported. Files are untrusted input: enforce size limits and keep texture paths inside the model's directory.

**Camera.**

- Perspective projection with adjustable field of view.
- Orthographic projection with adjustable scale and front, side, top and isometric presets.
- Automatic framing from the model's bounding box.
- Switching projection keeps the model's apparent size.

**Shading.** A simple forward pass with one key light, a fill light and ambient light. 4x MSAA where supported. Optional wireframe and flat-shading modes; wireframe is drawn with generated line geometry so it does not depend on the optional `fillModeNonSolid` feature.

**Compositing.** Each view renders into its own offscreen color and depth target, which is then drawn as an image. The result is cached and redrawn only when the camera, model, lighting or size changes. Identical models share GPU buffers.

## Images

- Formats: PNG, JPEG, WebP, GIF (including animation), BMP and SVG icons.
- Sources: files, embedded bytes, in-memory pixels. Network loading is left to the app, which supplies bytes.
- Fit modes: contain, cover, fill, none and scale-down, with alignment, rounded corners and tinting.
- Asynchronous decoding with placeholder and error states.
- A shared cache keyed by source, with a memory budget and least-recently-used eviction.
- Mipmaps for large images and limits on decoded dimensions.
- SVGs are rasterized at the displayed pixel size and re-rasterized when that size changes.

## Video

The `Video` widget plays local files with play, pause, seek, loop, volume, mute and playback-rate control. A separate `VideoPlayer` widget adds standard controls.

### Backend

Decoding sits behind a `VideoBackend` trait so the choice can change without affecting apps.

The proposed default uses each platform's media framework, which already handles demuxing, seeking, audio output and synchronization:

| Platform | Backend |
| --- | --- |
| Windows | Media Foundation |
| macOS | AVFoundation |
| Linux | GStreamer, loaded from the system |

This avoids bundling codecs on Windows and macOS and relies on codecs the OS licenses. The cost is three implementations. At the start of milestone 7, prototype playback and compare this with one cross-platform GStreamer backend and with newer Rust media engines such as `alhazen-core`. Record the outcome as a decision record.

An FFmpeg backend may be offered as an opt-in feature. FFmpeg and GStreamer are LGPL (some FFmpeg builds are GPL), so they must be dynamically linked and documented for distributors.

### Pipeline

1. The backend produces timestamped frames, usually NV12 or I420, into a small bounded queue.
2. Frames are uploaded through a ring of staging buffers.
3. A shader converts YUV to RGB using the stream's color matrix and range.
4. The player picks the frame matching the audio clock and drops late frames.
5. Playback wakes the event loop only when the next frame is due, and offscreen videos stop uploading.

Zero-copy import of hardware-decoded frames is a post-1.0 optimization.

## Cross-platform support

| Platform | Window system | Vulkan |
| --- | --- | --- |
| Windows 10 and 11 (x86_64) | Win32 | GPU vendor driver |
| macOS 26+ (Apple Silicon) | AppKit | KosmicKrisp, bundled with the app |
| Linux (x86_64) | Wayland and X11 | Mesa or vendor driver |

- `winit` provides windows and input. `vide-platform` adds what it lacks through native handles.
- If no suitable Vulkan device exists, show a clear native error dialog explaining what is missing.
- Per-monitor DPI scaling, IME composition, clipboard, cursors, file drop and multiple windows.
- Platform conventions: Cmd versus Ctrl shortcuts, scroll direction, and title bar button placement.
- Follow the system light or dark theme, accent color and reduced-motion preference.
- Screen reader support through AccessKit, designed into the `Widget` trait from the start.

## Custom title bar and border

Apps choose one of three modes per window:

| Mode | Behavior |
| --- | --- |
| `Native` | Standard OS title bar and border |
| `Integrated` | App content extends into the title bar; the OS keeps its frame behavior and, on macOS, its traffic-light buttons |
| `Custom` | The app draws the entire title bar, controls and border |

Any widget can be marked as a drag region or as a minimize, maximize or close button. Interactive children inside a drag region still receive clicks. Vide supplies a default `TitleBar` widget and reports safe insets so content avoids system buttons. Border color, width, corner radius and shadow are styleable in `Custom` mode.

| Platform | Implementation |
| --- | --- |
| Windows | Handle `WM_NCCALCSIZE` and `WM_NCHITTEST` to keep Aero Snap, the Windows 11 snap layouts flyout, resizing and the system menu. Use DWM for shadow and rounded corners. |
| macOS | Use a full-size content view with a transparent title bar. Optionally hide the traffic lights in `Custom` mode. |
| Wayland | Negotiate client-side decorations, move and resize through the compositor, and draw the shadow in a transparent margin. |
| X11 | Remove decorations and use `_NET_WM_MOVERESIZE` for moving and resizing. |

Required behaviors: dragging, double-click to maximize, edge and corner resizing, minimum size, correct maximized and fullscreen states, inactive-window styling, and no shadow or rounded corners when maximized. A `capabilities()` query tells apps what the current platform supports.

## Clean, responsive UI

"Responsive" means both adapting to the available space and reacting quickly to input.

### Layout

- Flexbox and grid from `taffy`, exposed through friendly `row`, `column`, `grid` and `stack` containers.
- Fixed, percentage, fill and content-based sizing with min and max constraints.
- Window breakpoints and container queries, so a panel can adapt to its own width.
- Text wrapping, truncation with ellipsis, and scrolling for overflow.
- Layout in logical pixels, snapped to physical pixels when painted.

### Styling

- Design tokens for color, spacing, typography, radius, elevation and motion.
- Default light and dark themes with a restrained look and an accent derived from the Vide logo, plus OLED, Win 7, Win XP and Pixel.
- Drop shadows, inner shadows, outer glow, inner glow, bevel and glass shine. Win 7 applies bevel and shine; Win XP and Pixel apply a bevel.
- Application-shell widgets: menu bar, toolbar, status bar, card, group box, badge and separator.
- Menus support separators, disabled items and arrow-key movement.
- State styles for hover, pressed, focused, disabled and selected.
- A visible keyboard focus ring and WCAG AA contrast in the default themes.
- A bundled open-licensed UI font for consistent rendering, with system fonts available.

### Responsiveness

- No file I/O or decoding on the UI thread.
- Virtualized lists for thousands of rows.
- Redraw during live window resizing without stretching.
- A debug overlay showing frame times, layout bounds and repainted regions.
