# Styling and themes

Vide ships a light theme and a dark theme. Built-in widgets read the active theme, so a window can follow the operating system or stay on one scheme. Breakpoints let the same window rearrange itself as it grows from a phone-sized width to a desktop width.

## Choosing a theme

Windows follow the system by default. Pin a scheme on the window when you need a fixed look:

```rust,ignore
WindowOptions::new("Settings").theme(ThemePreference::Dark)
```

`ThemePreference::Light`, `ThemePreference::Dark` and `ThemePreference::System` are the three choices. Headless tests default to dark so screenshots stay stable.

Read the active theme inside a binding with `cx.theme()`. The binding runs again when the theme changes.

```rust,ignore
column().background(move || cx.theme().colors.background)
```

Change the preference later with `cx.set_theme_preference(...)`.

![A settings window using the dark theme and a sidebar](images/settings.png)

## Tokens

`Theme` holds colors, spacing, corner radii, a type scale and motion durations. The dark theme keeps the original palette: background `#12181C`, accent `#19C8BC`. The light theme uses the same spacing with darker text on pale surfaces. `theme.motion.fast`, `normal` and `slow` are 120, 180 and 280 milliseconds.

`palette` still exposes the dark colors for custom drawing.

## Breakpoints

`cx.breakpoint()` classifies the window width:

| Breakpoint | Width |
| --- | --- |
| Compact | below 640 px |
| Medium | 640 px up to 960 px |
| Expanded | 960 px and wider |

`Breakpoint::is_wide()` is true for Medium and Expanded. The [settings example](../../../examples/settings.rs) uses that to switch from tabs to a sidebar.

```rust,ignore
{{#include ../../../examples/settings.rs:state}}
```

![The same settings window stacked into tabs on a narrow width](images/settings_compact.png)

## Realistic example

On Appearance, choosing Light, Dark or System updates the window theme. The density dropdown is a separate preference and does not change the theme.

Run `cargo run --example settings`, then resize the window past 640 pixels.

## Platform differences and limitations

- Windows, macOS and Linux report the system scheme when the desktop provides one. If the scheme is unknown, System falls back to dark.
- A theme change redraws the window. It does not reload the operating system's accent color.

## Common mistakes

- Reading `cx.window_size()` once during the builder and storing the number. The builder runs once, so the stored size never updates. Read the size or breakpoint inside a binding or memo.
- Hard-coding dark colors in a custom widget. Read `style.theme` in `Widget::style` so light mode stays readable.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Theme`, `ThemePreference` and `Breakpoint`.
- [Layout](layout.md)
- [Widgets](controls.md)
- [`examples/settings.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/settings.rs)
