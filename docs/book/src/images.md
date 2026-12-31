# Images

The `image` widget shows a still picture, an animated GIF or an SVG icon. Decoding runs in the background, so a large file does not freeze the window. Use it for photos, thumbnails and interface icons.

## Smallest example

```rust,ignore
{{#include ../../../examples/images.rs}}
```

![PNG, tinted SVG and pixel images](images/images.png)

The example loads files from `examples/assets`. Run `cargo run --example images`.

## Sources and fit

`image` accepts a path, encoded bytes or raw pixels through `ImageSource`.

| Method | Effect |
| --- | --- |
| `.fit(ObjectFit::Contain)` | Scale to fit inside the box. This is the default. |
| `.fit(ObjectFit::Cover)` | Fill the box and crop the overflow. |
| `.fit(ObjectFit::Fill)` | Stretch to the box. |
| `.fit(ObjectFit::None)` | Keep the intrinsic size. |
| `.fit(ObjectFit::ScaleDown)` | Like contain, but never enlarge. |
| `.align_image(x, y)` | Place the image in the leftover space, from 0 to 1. |
| `.tint(color)` | Multiply the pixels by a color. White leaves the image unchanged. |
| `.radius(r)` | Round the corners. |
| `.alt(name)` | Accessible name used by tests and screen readers. |

While a file is decoding the widget shows `Loading image`. If the file is missing or damaged it shows `Image failed`.

## Realistic example

The [media browser tutorial](tutorial.md) puts images in a sidebar-driven viewer.

## Platform differences and limitations

- Vide decodes PNG, JPEG, WebP, GIF, BMP and SVG. Other formats fail with an error state.
- Network URLs are not loaded. Download the bytes in the app and pass `ImageSource::bytes`.
- Each decoded side is limited to 4096 pixels.
- SVG icons are rasterized again when the displayed size changes.

## Common mistakes

- Giving the image no size. A still image uses its pixel size, which can overflow a small window. Set `.size` or put it in a growing parent.
- Reusing the same label for two images. Tests then cannot tell them apart.
- Decoding on the UI thread yourself. Prefer `image`, which already loads in the background and uses the shared cache.

## See also

- API reference: `image`, `ImageSource`, `ObjectFit`
- [Video](video.md)
- [`examples/images.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/images.rs)
