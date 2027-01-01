# Your first app

A Vide interface is a tree of **widgets**, such as text, buttons and the containers that arrange them. You build the tree once and connect it to your state. This chapter walks through a small counter.

## The whole program

```rust,ignore
{{#include ../../../examples/counter.rs:all}}
```

![A counter showing "Count: 1" with three buttons](images/counter.png)

Run it with `cargo run --example counter`.

## How it works

`App::window` takes the window's options and a function that builds its content. Vide calls that function **once**, when the window opens.

### State

```rust,ignore
{{#include ../../../examples/counter.rs:signal}}
```

A `Signal` holds a value that the interface can watch. `cx` is the context for this part of the interface; anything created through it lives as long as the widgets built with it.

### Showing state

```rust,ignore
{{#include ../../../examples/counter.rs:binding}}
```

Passing a closure to `text` creates a **binding**. Vide remembers that the closure read `count` and runs it again whenever `count` changes. The rest of the tree stays as it was.

### Changing state

```rust,ignore
{{#include ../../../examples/counter.rs:click}}
```

`on_click` runs when the user clicks the button or presses Enter while it has focus. `Signal` is `Copy`, so each closure can capture `count` with `move`.

### Arranging widgets

`column` stacks its children vertically and `row` places them side by side. `center` puts the content in the middle of the window, and `gap` adds space between children.

## Options

Almost every property accepts a plain value, a signal or a closure. The Reset button uses this to disable itself at zero: `.enabled(move || count.get() != 0)`.

## Platform differences and limitations

- The same counter runs on Windows, macOS and Linux.
- Built-in controls beyond text and buttons are listed in [Built-in widgets](controls.md). You can also [write your own](custom-widgets.md).

## Common mistakes

- **The text never changes**: `text(count.get().to_string())` reads the value once. Wrap it in a closure: `text(move || count.get().to_string())`, or pass the signal itself.
- **`closure may outlive the current function`**: add `move` before the closure.
- **`expected (), found Option<...>`**: event handlers return nothing. End the body with a semicolon inside braces.

## See also

- API reference: run `cargo doc -p vide --open` and look at `App::window`, `Signal` and `Element`.
- [How Vide works](how-it-works.md)
- [State and signals](signals.md)
- [Built-in widgets](controls.md)
- [Layout](layout.md)
