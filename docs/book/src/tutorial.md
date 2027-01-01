# Tutorial: a media browser

This tutorial builds a small media browser: a list of items on the left, and an image, model or video on the right. The finished program is [`examples/media_browser.rs`](../../../examples/media_browser.rs).

## 1. Create the window

Start from the same shape as [your first app](first-app.md):

```rust,ignore
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Media browser")
        .window(WindowOptions::new("Media browser").size(880, 560), media_browser)
        .run()
}
```

## 2. Keep the selection in a signal

```rust,ignore
{{#include ../../../examples/media_browser.rs:state}}
```

`selected` is the index of the current item. Buttons write to it; the rest of the interface reads it.

## 3. Show one viewer at a time

`show` mounts a child only while its condition is true:

```rust,ignore
show(move || selected.get() == 0, |_| {
    image("examples/assets/checker.png").size(320, 240).alt("Checker")
})
```

The example resolves paths from the crate directory so it runs from any working directory.

## 4. Add a model and a clip

Use `model_file(...).orbit(true)` for the cube and `video_player` for the sample clip.

## 5. Run it

```sh
cargo run --example media_browser
```

![The media browser tutorial](images/media_browser.png)

Click each library entry. The right-hand pane should switch without rebuilding the whole window.

## Common mistakes

- Reading `selected.get()` once while building. Pass a closure so the text and `show` conditions stay live.
- Forgetting `.alt` on images and models. Tests and screen readers use that name.

## See also

- [Images](images.md), [Video](video.md), [3D models](models.md)
- [Examples](../../../examples/README.md)
- [The gallery](../../../examples/gallery.rs)
