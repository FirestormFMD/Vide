# Styling and themes

Vide ships six built-in themes: Dark, Light, OLED, Win 7, Win XP and Pixel. Built-in widgets read the active theme, so a window can follow the operating system or stay on one scheme. Breakpoints let the same window rearrange itself as it grows from a phone-sized width to a desktop width.

## Choosing a theme

Windows follow the system by default. Pin a scheme on the window when you need a fixed look:

```rust,ignore
WindowOptions::new("Settings").theme(ThemePreference::Dark)
```

`ThemePreference` can be `System`, `Light`, `Dark`, `Oled`, `Windows7`, `WindowsXp` or `Pixel`. Headless tests default to dark so screenshots stay stable.

```rust,ignore
{{#include ../../../examples/themes.rs:state}}
```

![A settings menu for choosing a theme](images/themes.png)

Read the active theme inside a binding with `cx.theme()`. The binding runs again when the theme changes.

```rust,ignore
column().background(move || cx.theme().colors.background)
```

Change the preference later with `cx.set_theme_preference(...)`.

![A settings window using the dark theme and a sidebar](images/settings.png)

## Tokens

`Theme` holds colors, spacing, corner radii, a type scale, motion durations and a control look. The dark theme keeps the original palette: background `#12181C`, accent `#19C8BC`. The light theme uses the same spacing with darker text on pale surfaces. OLED uses a true-black background. Win 7 is a light theme with smaller corners and a bevel. Win XP and Pixel use a bevel; Pixel also uses square corners. `theme.motion.fast`, `normal` and `slow` are 120, 180 and 280 milliseconds. See [Visual effects](effects.md) for shadows, blur and bevels.

`Theme::oled()`, `Theme::windows_7()`, `Theme::windows_xp()` and `Theme::pixel()` build those themes. `cx.set_theme(theme)` applies any `Theme`, including one your app builds.

`palette` still exposes the dark colors for custom drawing.

### A separate accent for lines

A bright accent can look good behind button text and still be too faint for a slider. Set `line_accent` to give thin marks their own color:

```rust,ignore
{{#include ../../../examples/line_accent.rs:theme}}
cx.set_theme(theme);
```

These use the line accent:

- Sliders, progress bars, switches, checkboxes and radio buttons
- The border of a focused text field
- The hovered or dragged divider of a split pane
- The tint behind selected table and tree rows
- The outline of a selected button or tab
- The first default chart color

Primary buttons and the fill of selected buttons and tabs keep `accent` and `on_accent`. The check mark in a checkbox uses `on_accent`, or `surface` when `on_accent` is hard to see on the line accent. `focus` and `selection` stay separate, so set them too if they should match.

`line_accent` is `None` in every built-in theme, which means `accent` is used. In custom widgets, read `style.theme.colors.indicator()` to get whichever applies. Run `cargo run --example line_accent` to compare.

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

The themes example is a settings menu. Choosing Dark, Light, OLED, Win 7, Win XP or Pixel updates the window immediately, including the preview controls.

Run `cargo run --example themes`.

On the settings example, Appearance still offers System, Light and Dark. The density dropdown is a separate preference and does not change the theme.

## Trying out a palette

Run `cargo run --example palette_tester` to experiment with your own colors before writing a theme. The example shows a mock finance page beside an editor for separate light and dark palettes.

![A mock finance page beside the palette editor](images/palette_tester.png)

- Pick a color in the list, then drag in the picker or type a hex value such as `#1F5FBF` or `#1F5FBF80`.
- **line-accent** sets the color of lines and indicators. Until you edit it, it follows `accent`.
- **Derived** holds colors computed from the main ones. Edit one to override it and choose **Use auto** to undo that. `problem` (errors) and `danger` (irreversible actions) come from `loss`, `success` (finished actions) from `gain`, `item-mark` and `item-mark-text` from `accent` and `on-accent`, and `unknown-item` from `muted`. `warning` marks things that need attention.
- **Contrast** lists WCAG ratios. Text needs 4.5:1, and focus rings, progress bars and chart lines need 3:1.
- **Copy JSON** copies every color of both palettes.

The editor keeps its own fixed theme. The preview gets its theme from a custom widget that sets `style.theme` in `Widget::style`, which built-in controls inside it inherit.

## Platform differences and limitations

- Windows, macOS and Linux report the system scheme when the desktop provides one. If the scheme is unknown, System falls back to dark.
- A theme change redraws the window. It does not reload the operating system's accent color.

## Common mistakes

- Reading `cx.window_size()` once during the builder and storing the number. The builder runs once, so the stored size never updates. Read the size or breakpoint inside a binding or memo.
- Hard-coding dark colors in a custom widget. Read `style.theme` in `Widget::style` so light mode stays readable.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Theme`, `ThemePreference` and `Breakpoint`.
- [Layout](layout.md)
- [Built-in widgets](controls.md)
- [`examples/themes.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/themes.rs)
- [`examples/palette_tester.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/palette_tester.rs)
- [`examples/settings.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/settings.rs)
- [Window chrome](chrome.md)
- [Charts](charts.md)
