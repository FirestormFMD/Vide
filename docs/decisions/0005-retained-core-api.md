# 0005. Retained core and public API

Status: Accepted, 2026-12-30

## Context

Milestone 2 settles the public API sketched during design. The current crate layout and public API are described in [architecture](../architecture.md). The API was tried on three small apps, now the `counter`, `task_list` and `custom_widget` examples, plus the `layout` example.

## Decisions

- **`App::window` takes a builder closure**, replacing the one-argument form from [decision 0003](0003-initial-toolchain-and-api.md). `App` is no longer `Clone`, because builders run once.
- **Builders receive `Cx` by value.** With `&mut Cx`, passing a named function that returns `impl IntoElement` fails with an obscure lifetime error, since Rust 2024 captures the reference's lifetime. An owned, cheaply cloned `Cx` also moves straight into handlers.
- **One generic `Element<W>`** carries all shared builder methods. Widget-specific methods come from extension traits in the prelude, such as `ButtonExt`.
- **Properties accept values, signals, memos and closures** through `IntoProp`, which uses a hidden marker parameter. Integer literals work for lengths and `&str` for text.
- **Signals are `Copy` handles** into a per-thread arena, owned by scopes tied to widgets. Writes to a freed signal are ignored. `Signal::update` returns nothing so it fits in one-line handlers. Reading a freed signal panics with an explanation, and `try_get` is available; values freed during the current event stay readable until that event finishes.
- **Handles are created before mounting** and attached with `.handle(&h)`, so any handler can refer to any widget.
- **`show`, `for_each` and `component` add no layout box.** Their children join the parent's layout directly.
- **Layout uses `taffy` 0.17 through its low-level traits** on the widget arena. Fixed pixel sizes along the main axis do not shrink by default, and buttons keep their natural width, which matched expectations in the prototypes better than CSS defaults.
- **`vide-widgets` starts now** with `text`, `rich_text` and `button`, the minimum the milestone's exit criteria need. A fixed dark palette stands in for themes.
- **Updates settle after each event.** Writes inside one handler are batched, then applied with style and layout before the next event, so later input hits current bounds. Painting still happens once per frame.
- **Timers and `cx.spawn`** are included because redraw on demand has to wake for them. Each task gets its own thread for now.
- **Testing** lives in `vide-test` and is re-exported as `vide::test` behind the `test` feature.
- **`Canvas` and `App::canvas_window` stay** as the low-level drawing interface.
- **Opacity** is applied per shape until offscreen layers exist.

## Consequences

- Moving or fading a widget with an offset or opacity reuses its cached drawing. Offset glyphs shift by whole physical pixels.
- The primary shortcut modifier is chosen by `vide-platform` and passed into `vide-core`, which stays free of platform checks.
