# 3D models

`ModelView` draws a static OBJ model inside the normal layout. The mesh stays fixed. Orbit, pan and zoom move only the camera. Perspective and orthographic cameras are both available.

## Smallest example

```rust,ignore
{{#include ../../../examples/model_browser.rs}}
```

![A model browser showing a cube](images/model_browser.png)

Run `cargo run --example model_browser`.

## Options

| Function or method | Effect |
| --- | --- |
| `model_cube()` | Built-in cube, useful when no file is present. |
| `model_file(path)` | Load an OBJ on a worker thread. |
| `model_view(model)` | Show an already loaded `Model`. |
| `.orbit(true)` | Enable drag to orbit, right-drag or middle-drag to pan, and scroll to zoom. |
| `.projection(...)` | `Perspective` or `Orthographic`, keeping the apparent size. |
| `.view(OrthoView::Front)` | Front, side, top or isometric orthographic camera. |
| `.shade(ShadeMode::Wireframe)` | Lit, flat or wireframe drawing. |
| `.alt(name)` | Accessible name. |

A still model is cached. Vide redraws the 3D pass only when the camera, model, lighting, shading or size changes.

## Realistic example

The model browser shows a thumbnail strip and switches projection.

## Platform differences and limitations

- Only Wavefront OBJ and MTL are loaded. Keep texture paths inside the model's folder.
- Files are untrusted: oversized models and malformed data are rejected.
- This is a viewer, not a 3D engine. There is no skeletal animation, physics or shadows.

## Common mistakes

- Leaving orbit off and expecting drag to rotate the camera. Call `.orbit(true)`.
- Loading a huge OBJ on the UI thread with `load_obj` inside a click handler. Use `model_file`, which loads in the background.
- Pointing an MTL texture at a path outside the model directory. Vide ignores that texture.

## See also

- API reference: `model_view`, `model_file`, `Model`, `Camera`
- [Decision 0009](../../decisions/0009-images-and-3d.md)
- [`examples/model_browser.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/model_browser.rs)
