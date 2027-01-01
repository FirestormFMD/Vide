# Drawing shapes

A `Canvas` is a surface you draw on directly with rectangles, gradients, shadows and images. Use it for static content. For custom graphics inside an interactive interface, [write a custom widget](custom-widgets.md), which draws with the same shapes.

## A first drawing

`App::canvas_window` takes the same `WindowOptions` as `App::window`, followed by a function that draws.

```rust,ignore
{{#include ../../../examples/hello_canvas.rs:all}}
```

![A rounded teal card with the text "Hello, Vide"](images/hello_canvas.png)

Vide calls your function when the window opens and again after every change of size or display scale. In between, the window keeps the same picture and the app sleeps.

Coordinates are in logical pixels, starting at the top-left corner. Vide snaps edges to whole physical pixels, so shapes stay sharp on scaled displays. Things drawn later appear on top.

## Options

### Rectangles, borders and shadows

`canvas.fill_rect(rect, color)` draws a plain rectangle. `Quad` adds rounded corners and a border, and `Shadow` adds a soft shadow underneath.

```rust,ignore
{{#include ../../../examples/shapes.rs:quad}}
```

- `radius` takes one number for all corners or a `Corners` value such as `Corners::top(8.0)`.
- `border(width, color)` draws inside the rectangle, so it never grows.
- `Shadow` has `offset`, `blur`, `spread` and `inset()`, which work like CSS `box-shadow`. Draw an outer shadow or glow before its shape, and an inset shadow or glow after the fill. `Canvas` also has `glow`, `inner_shadow` and `inner_glow`.

### Gradients

Anywhere a fill is accepted you can pass a `Gradient`.

```rust,ignore
{{#include ../../../examples/shapes.rs:gradient}}
```

The angle of a linear gradient is in degrees, clockwise from straight up: `90.0` runs left to right and `180.0` runs top to bottom. Use `Gradient::linear_stops` or `Gradient::radial_stops` for more than two colors.

### Images

Create a `Texture` from raw RGBA pixels and draw it with `canvas.image` or `canvas.image_with`.

```rust,ignore
{{#include ../../../examples/shapes.rs:image}}
```

`Texture::from_rgba8` takes a `PhysicalSize` and four bytes per pixel. Cloning a `Texture` is cheap. Keep it outside the drawing function in real programs so the pixels are uploaded only once.

### Clipping

`canvas.clip` hides everything drawn inside the closure that falls outside a rectangle.

```rust,ignore
{{#include ../../../examples/shapes.rs:clip}}
```

Together, these pieces produce the `shapes` example:

![Rounded rectangles, gradients, a checkerboard image and clipped stripes](images/shapes.png)

## A realistic example

`cargo run --example mock_interface` combines all of this with [text](text.md) into a dashboard that adapts to the window width.

![A mock dashboard with a sidebar, statistic cards and a project list](images/mock_interface.png)

The full source is in [`examples/mock_interface.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/mock_interface.rs).

## Platform differences and limitations

- Drawing looks the same on Windows, macOS and Linux.
- Canvas content is static. It does not respond to the mouse or keyboard.
- A texture can be at most 4096 pixels on each side. Use the [`image` widget](images.md) to load PNG, JPEG, WebP, GIF, BMP and SVG files.
- Corner radii are limited to half the shorter side of the rectangle.
- Canvas drawing supports rectangles, gradients, shadows, glows, images and text. Rotation, group opacity, backdrop blur and free-form paths are not supported.
- Vide caches compiled GPU programs on disk to start faster. Turn this off with `App::pipeline_cache(false)`.

## Common mistakes

- **A shadow is invisible**: draw it before the shape. The area under the shape itself is left empty.
- **`expected N bytes of pixel data`**: pass exactly `width × height × 4` bytes to `Texture::from_rgba8`.
- **Resizing feels slow**: the drawing function runs on every resize. Create textures once and move them into the closure.
- **`cannot borrow` or lifetime errors**: the closure must own what it uses, so write `move |canvas| { ... }`.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Canvas`, `Quad`, `Gradient`, `Shadow` and `Texture`.
- [Text](text.md)
- [Your first window](first-window.md)
