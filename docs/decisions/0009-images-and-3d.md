# 0009. Images, SVG and 3D model views

Status: Accepted, 2026-12-31

## Context

Milestone 6 adds image loading and a static OBJ viewer. The open question was whether users can orbit the camera around a still model.

## Decisions

- **Orbit is opt-in.** `.orbit(true)` moves the camera. The model itself stays fixed. Pan and zoom come with the same flag.
- **Images decode off the UI thread.** `image` shows a placeholder, then the cached texture. The shared cache evicts least-recently-used entries.
- **3D views render into a CPU texture.** The Vulkan pass writes an offscreen target, reads it back, and the 2D renderer composites it as an image. A still view skips that pass while the camera, model, lighting and size stay the same.
- **OBJ input is untrusted.** Loads enforce size limits and keep MTL and texture paths inside the model directory.

## Consequences

- Apps can show a model browser with perspective and orthographic cameras.
- Device-loss recovery can rebuild GPU objects from the same CPU textures.
- Readback costs more than sampling a GPU image directly. That trade keeps the 2D path and recovery simpler for 1.0.
