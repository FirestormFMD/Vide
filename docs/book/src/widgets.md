# Widgets and handles

Vide keeps your widgets alive between frames in a **retained tree**. Each widget remembers its own state, position and drawing. This page covers the core widgets and containers, how to reuse pieces of interface, and how to reach a widget later through a handle.

## Built-in widgets

| Function | Creates |
| --- | --- |
| `text(content)` | Read-only text that wraps to fit |
| `rich_text(spans)` | Text with differently styled spans |
| `button(label)` | A push button |
| `row()`, `column()`, `grid()`, `stack()` | Containers, described in [Layout](layout.md) |
| `empty()` | Nothing |

The rest of the control set is listed on the [Built-in widgets](controls.md) page.

```rust,ignore
{{#include ../../../examples/task_list.rs:text}}
```

![A task list built from text, buttons and containers](images/task_list.png)

## Options

Every widget is an `Element` and shares the same methods.

- **Appearance**: `background`, `hover_background`, `border`, `radius`, `shadow`, `opacity`.
- **Text**: `color`, `font_size`, `font_weight`, `bold`, `font_family`. Children inherit these from their parents.
- **Behavior**: `enabled`, `hidden`, `cursor`, `clip`.
- **Meaning**: `role` and `label` describe a widget for tests and screen readers. `id` names it for tests.

`text` adds `text_align`, `max_lines`, `truncate`, `italic`, `underline`, `strikethrough`, `line_height` and `tabular_numbers`. `button` adds `primary` for the main action and `subtle` for a quieter one.

Built-in widgets read colors from the active theme. `palette` still holds the dark-theme constants for custom drawing.

## Reusing pieces

A plain function that returns `impl IntoElement` is the simplest component. When the piece needs its own state, wrap it in `component(|cx| ...)`. Its signals are then freed when that piece is removed.

To return different kinds of widgets from one function, call `.into_any()` on each and return `AnyElement`.

## Handles

Signals cover most updates. When you want to change one specific widget directly, attach a `Handle`.

```rust,ignore
{{#include ../../../examples/custom_widget.rs:handle}}
```

A handle can change size, colors, visibility and children, move focus with `focus()`, and read the widget's `bounds()`. Clone it to share it between closures. Calls on a handle whose widget has been removed do nothing.

## Platform differences and limitations

- Windows follow the system light or dark theme unless you pin one. See [Styling and themes](themes.md).
- `opacity` fades each shape separately, so overlapping shapes show through one another.
- Borders are drawn inside the widget and do not change its size.

## Common mistakes

- **A handle's change is undone later**: a binding on the same property overwrites it the next time that binding runs. Prefer one or the other for each property.
- **`bounds()` returns `None`**: the widget has not been added to a window yet, or was removed.
- **`if and else have incompatible types`**: call `.into_any()` on both branches.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Element`, `Handle`, `TextExt` and `ButtonExt`.
- [State and signals](signals.md)
- [Writing custom widgets](custom-widgets.md)
- [`examples/task_list.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/task_list.rs)
