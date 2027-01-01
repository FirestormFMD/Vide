# Writing custom widgets

When combining existing widgets is not enough, implement the `Widget` trait to measure, draw and handle input yourself. The built-in widgets use the same trait.

## A slider

Import `vide::custom::*` alongside the prelude.

```rust,ignore
{{#include ../../../examples/custom_widget.rs:widget}}
```

![A custom volume slider](images/custom_widget.png)

## Hooks

Every hook has a default implementation.

| Hook | Purpose |
| --- | --- |
| `measure` | Choose the content size. Called for widgets without children. |
| `style` | Set default colors for the current hover, press and focus state. |
| `paint` | Draw content above the background. |
| `event` | React to input. |
| `accessibility` | Describe the widget's role, label and value. |
| `focusable`, `clickable`, `cursor`, `stretches` | Declare behavior. |

Vide draws the background, border, shadow and focus ring for you. `PaintCx` offers the same shapes, images and text as a [`Canvas`](drawing.md), including `push_layer` for group opacity, content blur and backdrop blur.

## Updating

Inside `event`, call `cx.request_paint()`, `cx.request_layout()` or `cx.request_style()` after changing the widget. To follow outside state, connect a property with `.bind(Prop::bound(...), Invalidate::Paint, |widget, value| ...)`.

## Platform differences and limitations

- Drawing is limited to rectangles, rounded rectangles, gradients, shadows, images and text.
- Set a role and a label in `accessibility` so tests and screen readers can find the widget. See [Accessibility](accessibility.md).

## Common mistakes

- **The widget does not redraw**: reading a signal in `paint` does not subscribe to it. Use `bind`.
- **The widget draws in the corner of the window**: coordinates are relative to the window. Start from `cx.bounds()`.
- **`measure` is never called**: widgets with children are sized by their layout.

## See also

- API reference: run `cargo doc -p vide --open` and look at the `custom` module.
- [Events, focus and shortcuts](events.md)
- [`examples/custom_widget.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/custom_widget.rs)
