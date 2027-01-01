# How Vide works

Vide is **retained mode**. You build a tree of widgets once. Vide keeps that tree, remembers layout and drawing, and updates only the parts that changed. An idle window sleeps until input, a timer, an animation or a new video frame arrives.

This page is the mental model. Later chapters cover each piece in detail. Implementation notes live in the repository [architecture](../../architecture.md) page.

## Build once

`App::window` takes a function that builds the window content. Vide calls that function **once**, when the window opens:

```rust,ignore
App::new("Counter")
    .window(WindowOptions::new("Counter"), |cx| {
        let count = cx.signal(0);
        column()
            .child(text(move || format!("Count: {}", count.get())))
            .child(button("Add one").on_click(move |_| count.update(|c| *c += 1)))
    })
    .run()
```

The closure does not run again on every frame. If you read a signal while building, you capture the value at that moment. Pass the signal, or a closure such as `move || count.get()`, when a property should stay live.

## State lives in signals

A `Signal` holds a value the interface can watch. When a click handler calls `count.update(...)`, Vide finds every property that read `count` and writes the new values. Unrelated widgets stay as they were.

Use:

- `Signal` for values the interface displays or edits
- `Memo` for values derived from other signals
- `show` and `for_each` to add or remove parts of the tree
- `Handle` when you need to change one specific widget
- `cx.spawn` for work that must leave the UI thread

See [State and signals](signals.md) and [Timers and background work](background.md).

## Widgets share one set of methods

Every widget is an `Element`. Layout, color, events and accessibility methods are the same on a button, a column and a custom widget. Containers such as `row`, `column`, `grid` and `stack` arrange children. Built-in controls are listed in [Built-in widgets](controls.md).

Keyboard focus moves with Tab. Tests and screen readers find widgets by `label` and `role`.

## Drawing and the GPU

After state and layout settle, Vide paints a display list of rectangles, text, images and viewports. The Vulkan renderer turns that list into frames. Only `vide-vulkan` talks to Vulkan. Your app, and most of the framework, never names a Vulkan type.

On macOS, Vulkan comes from KosmicKrisp. See [Installation](installation.md) and [Platform differences](platforms.md).

## Crates

Your program depends on `vide`. That crate re-exports the public API. Inside the repository:

| Crate | Role |
| --- | --- |
| `vide` | Public API |
| `vide-core` | Widget tree, signals, events, layout |
| `vide-widgets` | Built-in controls |
| `vide-text` | Fonts, shaping, glyph cache |
| `vide-scene` | Display list and drawing types |
| `vide-vulkan` | GPU renderer |
| `vide-platform` | Windows and OS integration |
| `vide-media` | Images and video |
| `vide-3d` | OBJ models and cameras |
| `vide-test` | Headless tests |

## See also

- [Your first app](first-app.md)
- [Widgets and handles](widgets.md)
- [Architecture](../../architecture.md)
- [Examples](../../../examples/README.md)
