# Testing your app

`TestUi` runs an interface without opening a window or using a GPU. Tests find widgets by their labels and interact with them as a user would.

## Setup

Enable the `test` feature for tests:

```toml
[dev-dependencies]
vide = { git = "https://github.com/FirestormFMD/Vide", features = ["test"] }
```

Put the builder in its own function so both `main` and the tests can call it.

## A first test

```rust,ignore
{{#include ../../../examples/book_screenshots.rs:test}}
```

![The counter under test](images/counter.png)

`vide::test::window` uses the window's size and background. `TestUi::new(builder)` uses 800 × 600.

## Finding widgets

- `get(label)` finds the one widget with that label.
- `by_role(Role::Button, label)` narrows the search by role.
- `by_id(id)` finds a widget named with `.id("...")`.
- `all(role)` and `labels(role)` list widgets. `exists(label)` checks for one.

If a search finds no widget or several, the test fails and prints the tree.

## Interacting

`click`, `click_on`, `hover`, `drag`, `scroll`, `key` and `shortcut` send input. Each one applies the resulting changes before returning.

Time stands still until you call `advance(duration)`. Animations use that clock, so a tween is still at its start until time moves. `wait_for_tasks()` waits for background work.

## Screenshots

`ScreenshotHarness::new_or_skip()` creates an offscreen renderer when a GPU is available. `ui.screenshot(&harness)` renders the interface and `assert_matches_reference` compares it with a stored PNG. Set `VIDE_UPDATE_SNAPSHOTS=1` to write new reference images.

## Platform differences and limitations

- `TestUi` uses only the bundled font, so results match across platforms.
- Shortcuts in tests use Control unless you build with `UiConfig { shortcuts: ShortcutConvention::Command, .. }`.

## Common mistakes

- **`could not find test in vide`**: enable the `test` feature.
- **A change made by setting a signal directly is not visible**: call `ui.settle()`. Searches settle on their own.
- **`2 widgets match`**: use `by_role` or give the widget an `id`.

## See also

- API reference: run `cargo doc -p vide --features test --open` and look at `vide::test`.
- [Your first app](first-app.md)
