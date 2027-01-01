# Accessibility

Every widget describes itself with a role and a label. Vide exposes that tree to the platform through AccessKit, so a screen reader can move focus and activate controls. Keyboard users can operate the same tree without a screen reader.

## Labels

Built-in controls take their label from their text. Custom widgets should set a role and a label:

```rust,ignore
column()
    .role(Role::Group)
    .label("Network")
    .child(checkbox("Wi-Fi", wifi))
```

Tests find widgets by the same label: `ui.click("Wi-Fi")`.

![A settings window whose controls are reachable by label](images/settings.png)

## Keyboard

- Tab and Shift+Tab move focus and show a focus ring.
- Enter and Space activate buttons, checkboxes, switches, radios and tabs.
- Arrow keys move a focused slider.
- Escape closes an open menu.
- Text fields accept typing, selection and clipboard shortcuts.

## Screen readers

On a real window Vide publishes the accessibility tree when a screen reader is listening. Click and focus actions from the screen reader are delivered to the matching widget. Headless tests do not start AccessKit; they inspect the same roles and labels.

## Realistic example

Run `cargo run --example settings`. Tab through the display name, notes and checkbox. Open About, then press Tab: focus stays inside the dialog until it closes.

## Platform differences and limitations

AccessKit needs the window to start hidden, which Vide handles when it opens the window. If a platform cannot show an accessibility tree, the rest of the interface still works with the keyboard.

## Common mistakes

- A label that changes without a role. Give composite controls a stable label.
- Duplicate labels on two visible widgets. Use distinct text, or `.id` in tests.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Role` and `Accessibility`.
- [Events, focus and shortcuts](events.md)
- [Built-in widgets](controls.md)
- [`examples/settings.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/settings.rs)
