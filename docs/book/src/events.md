# Events, focus and shortcuts

Events tell your code what the user did. Attach a handler to any widget to respond to clicks, pointer movement and keys.

## Clicks

```rust,ignore
{{#include ../../../examples/counter.rs:click}}
```

`on_click` works on any widget. A container with `on_click` becomes focusable and shows a pointer cursor. Give it a `label` if it has no text inside.

## Other handlers

| Handler | Runs when |
| --- | --- |
| `on_hover(\|inside\| ...)` | The pointer enters or leaves |
| `on_pointer_down`, `on_pointer_up`, `on_pointer_move` | The pointer acts over the widget |
| `on_wheel(\|e\| ...)` | The wheel or touchpad scrolls |
| `on_key_down`, `on_key_up` | A key changes while focus is inside |
| `on_focus(\|focused\| ...)` | The widget gains or loses focus |
| `on_event(\|cx, e\| ...)` | Any event arrives |
| `drop_target(child, on_drop)` | Files are dropped on the window |
| `Event::FilesDropped(paths)` | The same drop, in a raw handler |

## How events travel

An event first travels from the root down to the target (the **capture** phase) and then back up (the **bubble** phase). Ordinary handlers run while bubbling. `on_event_capture` lets a parent see events before its children.

Inside `on_event`, `cx.stop_propagation()` ends the journey, `cx.prevent_default()` cancels built-in behavior such as Tab navigation, and `cx.capture_pointer()` keeps pointer events coming to this widget during a drag.

## Focus

Tab and Shift+Tab move keyboard focus through focusable widgets in tree order. Enter and Space activate the focused widget. A focus ring appears when focus moves by keyboard.

![A focus ring around the Reset button](images/counter.png)

Use `focusable(true)` to add a widget to the order, `autofocus()` to focus it when it appears, and `Handle::focus` to move focus from code.

## Shortcuts

```rust,ignore
{{#include ../../../examples/task_list.rs:shortcut}}
```

`Shortcut::primary` means Command on macOS and Control elsewhere. Add `.shift()` or `.alt()` for combinations, or parse text such as `"Mod+Shift+S".parse::<Shortcut>()`.

A shortcut on the window's root widget works everywhere in that window. On any other widget it works only while focus is inside it.

## Platform differences and limitations

- `Shortcut::primary` follows each platform. `shortcut.label(cx.shortcut_convention())` gives text such as `Ctrl+S` or `Cmd+S`.
- On non-Latin keyboard layouts, shortcuts use the key's position on a US layout.
- Touch and pen gestures are not handled separately yet.

## Common mistakes

- **`on_key_down` never runs**: key events go to the focused widget. Make the widget focusable, or use a shortcut on the root.
- **A shortcut on an inner panel does nothing**: move it to the root if it should always work.
- **A clickable container has no name in tests**: add `.label("...")`.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Event`, `EventCx` and `Shortcut`.
- [Writing custom widgets](custom-widgets.md)
- [`examples/counter.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/counter.rs)
