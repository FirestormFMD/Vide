# 0016. Configurable window shadow

Status: Accepted, 2027-01-02

## Context

The Linux client shadow was fixed in `chrome_shell` and drawn in a fixed 8 pixel margin. The blur reached further than the margin, so the shadow ended in a hard edge. The frame was also cleared to an opaque color, and resize edges sat on the outer edge of the surface.

## Decision

- `WindowOptions::shadow` takes a `WindowShadow` or `None`. A dedicated type leaves out the rectangle, corners and inset flag of `Shadow`, which have no meaning for a window.
- Each side gets its own margin: 1.5 times the blur, plus spread and offset. That matches the three standard deviations the renderer draws. Inputs are capped at 64 pixels.
- The default is black at 35% opacity, offset (4, 8), blur 16. It suggests light from the upper left, and the largest margin stays at 32 pixels.
- The margin stays inside the requested window size, as before. Whether the surface is transparent is known only after the window exists.
- Resize edges follow the visible frame and reach 10 pixels into the margin. The rest of the margin ignores the pointer unless an overlay covers the whole frame.
- In-flow overlays are laid out inside the frame. Absolute children of those overlays keep window coordinates, and the overlay layer is clipped to the frame.
- `WindowChrome::shadow_margin` remains and reports the largest side.

## Consequences

- A wider shadow leaves less room for content.
- `winit` 0.30 cannot report frame extents or an input region, so window managers count the margin as part of the window.
- Windows and macOS keep the system shadow. `ChromeCapabilities::client_shadow` reports the difference.
