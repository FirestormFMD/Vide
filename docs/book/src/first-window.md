# Your first window

Every Vide program starts with an `App` and at least one window. `App` owns the event loop, which is the part of the program that waits for input and decides when to redraw.

## A minimal window

```rust,ignore
{{#include ../../../examples/hello_window.rs:all}}
```

![A window filled with teal](images/hello_window.png)

`use vide::prelude::*` imports the types most programs need. `App::run` opens the window and returns when the user closes it.

## Options

`WindowOptions` describes a single window.

| Method | What it does | Default |
| --- | --- | --- |
| `size(w, h)` | Initial size of the content area | 800 × 600 |
| `min_size(w, h)` | Smallest size the user can resize to | None |
| `resizable(bool)` | Whether the user can resize the window | `true` |
| `background(color)` | Color that fills the window | `#12181C` |

Sizes are in **logical pixels**. On a high-DPI display with 200% scaling, a 640 × 400 window covers 1280 × 800 physical pixels.

`App` has a few options of its own:

- `power_preference` picks a GPU on machines that have more than one. The default, `PowerPreference::LowPower`, prefers the integrated GPU. `PowerPreference::HighPerformance` prefers the discrete one.
- `error_dialog(false)` turns off the dialog Vide shows when Vulkan is unavailable.
- `pipeline_cache(false)` stops Vide from caching compiled GPU programs on disk.

Create colors with `Color::rgb`, `Color::hex(0xRRGGBB)`, or by parsing any CSS color string.

## More than one window

Call `.window` once for each window. All windows share one GPU device, and the app exits when the last window closes.

```rust,ignore
{{#include ../../../examples/two_windows.rs:all}}
```

![The fixed-size palette window](images/two_windows.png)

## Platform differences and limitations

- `.window` shows only a background color. Use `.canvas_window` to [draw content](drawing.md). Widgets arrive in a later milestone, and `.window` will then take a second argument that builds the content.
- Windows are opaque. The alpha channel of the background color is ignored.
- On Linux, the error dialog needs `zenity` or `kdialog`.

## Common mistakes

- **`the app has no windows`**: add a window with `.window(...)` before calling `run`.
- **`invalid window options`**: each side of a window must be between 1 and 16384 logical pixels.
- **An event loop error**: call `run` once, from the main thread. Operating systems do not allow a second event loop in the same process.
- **`no suitable Vulkan 1.3 device`**: see [Troubleshooting](troubleshooting.md).

## See also

- API reference: run `cargo doc -p vide --open` and look at `App`, `WindowOptions` and `Color`.
- [Drawing shapes](drawing.md)
- [Platform differences](platforms.md)
- [Troubleshooting](troubleshooting.md)
