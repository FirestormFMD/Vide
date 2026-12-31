# Timers and background work

Event handlers run on the UI thread, so slow work there freezes the window. `cx.spawn` moves work to another thread, and timers run code later without blocking.

## Background work

```rust,ignore
{{#include ../../../examples/custom_widget.rs:spawn}}
```

![A mixer app with an Analyze button](images/custom_widget.png)

The first closure runs on a background thread. When it returns, Vide wakes the event loop and passes the result to the second closure on the UI thread, where it can update signals.

## Timers

- `cx.after(delay, f)` runs `f` once.
- `cx.every(interval, f)` runs `f` repeatedly.

Both return a `TaskHandle` with a `cancel()` method. Dropping the handle leaves the work running.

## Ownership

Timers and tasks belong to the `cx` that started them and are cancelled when that part of the tree is removed. Inside a handler, `Cx::current()` refers to the widget handling the event. Move the window's `cx` into the handler, as above, to tie work to the whole window.

## Platform differences and limitations

- Each `spawn` starts its own thread. For many small jobs, batch them.
- If the background closure panics, the result closure is not called.
- Cancelling a task discards its result but does not stop the running thread.

## Common mistakes

- **`cannot move out of cx`**: clone `cx` before moving it into each handler.
- **`Rc<...>` cannot be sent between threads**: pass plain data into the background closure and keep signals in the result closure.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Cx` and `TaskHandle`.
- [Testing your app](testing.md)
- [`examples/custom_widget.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/custom_widget.rs)
