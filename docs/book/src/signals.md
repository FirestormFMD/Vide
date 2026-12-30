# State and signals

Signals connect your application's data to the interface. When a signal changes, Vide updates only the properties that depend on it.

## Signals

```rust,ignore
{{#include ../../../examples/counter.rs:signal}}
```

| Method | Does |
| --- | --- |
| `get()` | Returns a copy of the value |
| `with(\|v\| ...)` | Lends the value without copying |
| `set(v)` | Replaces the value |
| `set_if_changed(v)` | Replaces it only if different |
| `update(\|v\| ...)` | Changes the value in place |
| `toggle()` | Flips a `bool` |
| `get_untracked()` | Reads without subscribing |

Several writes in one handler are applied together before the next frame.

## Memos

A `Memo` caches a value computed from other signals. It notifies its readers only when the result changes.

```rust,ignore
{{#include ../../../examples/task_list.rs:memo}}
```

## Showing and hiding

`show` builds content when a condition becomes true and removes it when it becomes false. Add `.otherwise(...)` for the other case.

```rust,ignore
{{#include ../../../examples/task_list.rs:show}}
```

Use `.hidden(...)` instead when the content should keep its state while out of sight.

## Lists

`for_each` builds one child per item. The second argument picks a **key** that identifies each item across changes.

```rust,ignore
{{#include ../../../examples/task_list.rs:for_each}}
```

When the list changes, items with a surviving key keep their widgets, focus and local state. The builder receives a `Signal` holding that item's current value.

![A task list driven by for_each](images/task_list.png)

## Effects

`cx.effect(move || ...)` runs a closure now and again after any signal it read changes. Use effects for side effects such as logging. For derived values, use a memo.

## Lifetime

A signal lives as long as the part of the tree whose `cx` created it. Signals from the window's builder last until the window closes. Signals created inside `show` or `for_each` go away with that content.

## Platform differences and limitations

- Signals belong to the UI thread. Use [`cx.spawn`](background.md) to bring in results from other threads.
- `for_each` builds every item. Long lists will get a virtualized list in a later milestone.

## Common mistakes

- **A property does not update**: the signal was read outside a closure. Pass `move || value.get()`.
- **`read a signal whose widget was removed`**: a signal outlived the content that owned it. Create it in an outer `cx`, or use `try_get`.
- **Items lose state or swap places oddly**: give `for_each` a stable, unique key such as a database id. The index in the list is a poor key.
- **`for_each` needs `Clone` and `PartialEq`**: derive both on the item type.

## See also

- API reference: run `cargo doc -p vide --open` and look at `Signal`, `Memo`, `Cx`, `show` and `for_each`.
- [Widgets and handles](widgets.md)
- [`examples/task_list.rs`](https://github.com/FirestormFMD/Vide/blob/main/examples/task_list.rs)
