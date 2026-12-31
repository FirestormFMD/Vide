# Widgets

Vide includes the controls a settings-style app needs: choices, text editing, menus, dialogs, scrolling and lists. Use them the same way as `text` and `button`: create the widget, bind it to a signal, and add it to a container.

## Smallest example

```rust,ignore
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Controls").window(WindowOptions::new("Controls"), |cx| {
        let wifi = cx.signal(true);
        let name = cx.signal(String::new());
        column()
            .padding(24)
            .gap(12)
            .child(checkbox("Wi-Fi", wifi))
            .child(text_field(name).placeholder("Name").label("Name"))
    }).run()
}
```

![A settings window built from fields, a checkbox and navigation](images/settings.png)

## Controls

| Function | Creates |
| --- | --- |
| `checkbox(label, signal)` | A checkbox bound to a `bool` |
| `switch(label, signal)` | An on/off switch |
| `radio_group(signal, options)` | One choice from a list |
| `slider(signal)` | A value from 0 to 1, or another range with `.range` |
| `progress(value)` | A read-only progress bar |
| `icon_button(label)` | A square button |
| `text_field(signal)` | A single-line editor |
| `text_area(signal)` | A multi-line editor |
| `dropdown(signal, options)` | A closed list that opens a menu |
| `menu(label, items)` | A button that opens commands |
| `context_menu(child, items)` | A menu on secondary click |
| `tooltip(child, tip)` | A delayed tip in the overlay layer |
| `dialog(open, title, body)` | A modal dialog |
| `tabs(selected, tabs)` | Tab labels and one visible panel |
| `scroll_view(child)` | Scrolls overflow |
| `virtual_list(items, key, row_height, build)` | Mounts only nearby rows |
| `split_pane(ratio, start, end)` | Two panes with a draggable divider |

Text fields support caret movement, selection, Ctrl/Cmd+A/C/X/V, and IME composition. Tab moves focus. Enter and Space activate the focused control.

## Overlays

Menus, tooltips and dialogs mount in a window overlay above the normal layout. A dialog is modal: Tab stays inside it until it closes. The overlay layer lets clicks through empty space, so the window underneath still receives them.

## Realistic example

The [settings example](../../../examples/settings.rs) combines these widgets with breakpoints. A narrow window uses tabs; a wide window uses a sidebar.

```rust,ignore
{{#include ../../../examples/settings.rs:state}}
```

Run `cargo run --example settings` and switch between General and Appearance.

## Platform differences and limitations

- Clipboard shortcuts use Control on Windows and Linux and Command on macOS.
- IME composition depends on the platform input method. Headless tests type committed text only.
- Image, video and model widgets are covered in their own chapters. Title bars are covered in [Window chrome](chrome.md).

## Common mistakes

- Giving two widgets the same accessibility label. Tests and screen readers then cannot tell them apart.
- Putting a text field inside a clickable parent without a label. Give the field `.label("...")`.
- Expecting `virtual_list` to size itself. Give it a bounded height, usually with `.grow(1)` or `.fill()`.

## See also

- API reference: run `cargo doc -p vide --open` and look at `checkbox`, `text_field` and `dialog`.
- [Styling and themes](themes.md)
- [Accessibility](accessibility.md)
- [`examples/settings.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/settings.rs)
