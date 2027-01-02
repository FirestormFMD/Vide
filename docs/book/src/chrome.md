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

Border and corner radius follow the active theme. Maximized and fullscreen windows drop the shadow and rounded corners.

## Window shadow

On Linux, Vide draws the shadow around `Integrated` and `Custom` windows. `WindowOptions::shadow` changes how it looks or turns it off.

```rust,ignore
let options = WindowOptions::new("Notes")
    .decorations(Decorations::Custom)
    .shadow(
        WindowShadow::new(Color::BLACK)
            .opacity(0.4)
            .offset(6.0, 10.0)
            .blur(20.0),
    );

let flat = WindowOptions::new("Notes")
    .decorations(Decorations::Custom)
    .shadow(None);
```

![A custom window with a soft shadow falling down and to the right](images/window_shadow.png)

| Option | Meaning |
| --- | --- |
| `color(color)` | Shadow color. `WindowShadow::new(color)` sets it too. |
| `opacity(alpha)` | Opacity from 0 to 1. It replaces the alpha of the color. |
| `offset(x, y)` | Shift in logical pixels. Positive values move the shadow right and down. |
| `blur(radius)` | Softness in logical pixels, as in CSS `box-shadow`. Zero gives a hard edge. |
| `spread(amount)` | Growth on every side. Negative values shrink the shadow. |

The default is black at 35% opacity, shifted 4 pixels right and 8 down, with a 16 pixel blur. It looks like light coming from the upper left, which matches the usual direction of desktop shadows while adding a slight lean to the right. The moderate blur keeps the shadow soft without reserving much space.

Vide reserves a transparent margin on each side, just wide enough for the shadow to fade out. The blur reaches 1.5 times its radius, so the default margin is 16 pixels on top, 28 on the right, 32 at the bottom and 20 on the left. `WindowShadow::insets` computes it, and `cx.chrome().shadow_insets()` reports the margin in use. Offset, blur and spread are limited to 64 pixels.

The margin is part of the size given to `WindowOptions::size`, so a wider shadow leaves less room for content. Dragging near the visible edge of the frame resizes the window. Widgets ignore the pointer in the margin, except that a click there closes an open menu or dialog. Menus, tooltips and dialogs are clipped to the frame.

The `chrome` example picks a shadow from its command-line argument:

```rust,ignore
{{#include ../../../examples/chrome.rs:shadow}}
```

Run `cargo run --example chrome -- glow` or `cargo run --example chrome -- flat`.

## Platform differences and limitations

- Windows keeps the native frame styles and removes the caption in `WM_NCCALCSIZE`, so snap, resize and the system menu stay available. Hovering Maximize can report `HTMAXBUTTON` for the Windows 11 snap flyout.
- macOS uses a full-size content view with a transparent title bar. Custom mode hides the traffic lights.
- Linux removes decorations. Wayland and X11 move and resize through the window system. A transparent margin holds the shadow when the compositor can composite alpha. Without that, the window stays opaque and the margin is zero.
- Windows and macOS keep the system window shadow and ignore `WindowOptions::shadow`. `cx.chrome_capabilities().client_shadow` is `true` only where the setting applies.
- The window manager treats the margin as part of the window, so a snapped window can sit a little away from the screen edge. The far part of the margin also takes clicks meant for windows behind it.
- Native, integrated and custom modes run on Windows, macOS, Wayland and X11. Capability differences are reported by `cx.chrome_capabilities()`.

## Common mistakes

- Drawing a title bar on a `Native` window. The system already shows one. Use `Integrated` or `Custom`.
- Putting a button in a drag region without making it clickable. `title_bar` already does this for its window buttons.
- Expecting `WindowOptions::shadow` to affect a `Native` window. Use `Integrated` or `Custom`.
- Content looks smaller than the requested size on Linux. Add the margin from `WindowShadow::insets` to the size, or use a smaller blur.
- Expecting a shadow in `vide::test::window`. Headless tests draw content only. Wrap it in `vide::chrome_shell` and call `ui.set_chrome(chrome.with_shadow(Some(shadow)))` to test the frame.
- Expecting a headless test to move a real window. Tests record the command with `Ui::take_window_command`.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Decorations`, `title_bar`, `WindowChrome` and `WindowShadow`.
- [Styling and themes](themes.md)
- [`examples/chrome.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/chrome.rs)
