# Window chrome

Vide can leave the operating system title bar in place, extend content into it, or let the app draw the whole frame. The same window code runs on Windows, macOS and Linux. Where a platform cannot offer a behavior, `cx.chrome_capabilities()` reports that.

## Smallest example

```rust,ignore
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Notes")
        .window(
            WindowOptions::new("Notes")
                .size(480, 320)
                .decorations(Decorations::Custom),
            |_| column().child(title_bar("Notes")).child(text("Hello")),
        )
        .run()
}
```

![A window with a custom title bar](images/chrome.png)

Run `cargo run --example chrome`.

## Decoration modes

| Mode | Behavior |
| --- | --- |
| `Decorations::Native` | The system draws the title bar and border. This is the default. |
| `Decorations::Integrated` | Content extends into the title bar. On macOS the traffic lights stay. |
| `Decorations::Custom` | The app draws the title bar, buttons and border. |

`title_bar` adds a drag region, the window title, and minimize, maximize and close buttons. Mark any other widget with `.drag_region()`. Clicks on buttons inside that region still reach the buttons.

Double-click a drag region to maximize or restore. Right-click it to open the system window menu where the platform provides one. Drag an edge or corner to resize, unless the window is maximized or fullscreen.

## Safe insets and state

`cx.chrome()` reports whether the window is focused, maximized or fullscreen, plus the inset reserved for system buttons. Title bars dim when the window is inactive. On macOS integrated mode, the left inset leaves room for the traffic lights.

Border, corner radius and shadow follow the active theme. Maximized and fullscreen windows drop the shadow and rounded corners.

## Platform differences and limitations

- Windows keeps the native frame styles and removes the caption in `WM_NCCALCSIZE`, so snap, resize and the system menu stay available. Hovering Maximize can report `HTMAXBUTTON` for the Windows 11 snap flyout.
- macOS uses a full-size content view with a transparent title bar. Custom mode hides the traffic lights.
- Linux removes decorations. Wayland and X11 move and resize through the window system. A transparent margin holds the shadow when the compositor can composite alpha. Without that, the window stays opaque and the margin is zero.
- Native, integrated and custom modes run on Windows, macOS, Wayland and X11. Capability differences are reported by `cx.chrome_capabilities()`.

## Common mistakes

- Drawing a title bar on a `Native` window. The system already shows one. Use `Integrated` or `Custom`.
- Putting a button in a drag region without making it clickable. `title_bar` already does this for its window buttons.
- Expecting a headless test to move a real window. Tests record the command with `Ui::take_window_command`.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Decorations`, `title_bar` and `WindowChrome`.
- [Styling and themes](themes.md)
- [`examples/chrome.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/chrome.rs)
