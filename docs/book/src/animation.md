# Animation

Animation is part of the core. A property can move to a new value without custom frame code. Vide asks for frames only while something is moving, and it jumps straight to the end when the operating system requests reduced motion.

## Smallest example

```rust,ignore
use std::time::Duration;
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Fade").window(WindowOptions::new("Fade").size(320, 200), |cx| {
        let shown = cx.signal(true);
        column()
            .padding(24)
            .gap(12)
            .child(button("Toggle").on_click(move |_| shown.toggle()))
            .child(show(shown, |_| {
                column()
                    .padding(16)
                    .background(Color::hex(0x1A2228))
                    .enter(Transition::ease_out(Duration::from_millis(180)))
                    .exit(Transition::ease_in(Duration::from_millis(120)))
                    .child(text("Hello"))
            }))
    }).run()
}
```

![The animation example with a card, a spring bar and a panel](images/animation.png)

Run `cargo run --example animation`.

## Transitions

Call `.transition(...)` on a widget. Later changes to opacity, offset and style, including hover, press and focus, follow that transition.

```rust,ignore
column()
    .opacity(move || if active.get() { 1.0 } else { 0.45 })
    .transition(Transition::ease_out(Duration::from_millis(180)))
```

`Transition::tween(duration)` uses the CSS `ease` curve. `ease_out`, `ease_in` and `.easing(Easing::Linear)` pick other curves, including `Easing::CubicBezier`. `Transition::spring()` is interruptible: retargeting keeps the current velocity.

Theme tokens live on `theme.motion`: `fast` is 120 ms, `normal` is 180 ms and `slow` is 280 ms.

## Signals, timelines and callbacks

`cx.animate(signal, target, transition)` moves a signal. Headless tests advance the same clock with `ui.advance(...)`.

```rust,ignore
{{#include ../../../examples/animation.rs:toggle}}
```

A `Timeline` groups animations:

```rust,ignore
cx.play(
    Timeline::sequence([
        Timeline::animate(x, 80.0, Transition::tween(Duration::from_millis(160))),
        Timeline::animate(opacity, 1.0, Transition::spring()),
    ]),
);
```

`Timeline::parallel`, `Timeline::stagger`, `.delay(...)` and `.repeat(Repeat::Count(3))` cover the usual cases. `Timeline::wait` pauses without changing a signal.

`AnimationHandle` can `cancel()`, `finish()`, or run `on_complete`. Cancel does not run the completion callback. Dropping the handle leaves the animation running.

## Enter, exit and layout

`.enter(...)` fades a widget in when it mounts. `.exit(...)` keeps a removed widget alive until the fade finishes. `show` and `for_each` wait for that exit before dropping the subtree.

`.layout_animation(...)` moves a widget, and descendants that do not set their own, from the old layout position to the new one after a relayout. Moving or fading skips a second layout pass. Width and height still change immediately unless you animate the size through a signal, as the example does for the card.

## Colors and other values

The `Animatable` trait covers numbers, [`Color`] (mixed in Oklab), points, sizes, corners and [`Transform`]. Springs keep a velocity on each channel.

## Realistic example

The [animation example](../../../examples/animation.rs) eases a card width, slides the box beside it, pulses a bar with a spring, and fades a panel in and out.

## Platform differences and limitations

- Reduced motion comes from the OS: client-area animations on Windows, Reduce motion on macOS, and the GNOME or GTK animation setting on Linux. Headless tests leave motion enabled unless `UiConfig::reduced_motion` is set.
- Hover transitions are opt-in. Built-in widgets still change style immediately unless you add `.transition(...)`.
- Rotation and non-uniform scale can be interpolated as a `Transform`. Widget paint currently applies translation through `offset`.
- Gradients snap to the new brush; solid colors interpolate.

## Common mistakes

- Calling `cx.animate` once during the builder and expecting a later click to restart it. Start the animation from the handler that changes the target.
- Checking a value immediately after a click in a test. Advance the clock past the duration, or the tween is still at the start.
- Forgetting `.exit(...)` on content shown with `show`. Without it, the widget disappears at once.
- Expecting `.layout_animation` to interpolate width. It interpolates position after layout. Bind width to an animated signal when the size itself should ease.

## See also

- API reference: `Transition`, `Timeline`, `AnimationHandle`, `Animatable`
- [State and signals](signals.md)
- [Timers and background work](background.md)
- [Testing your app](testing.md)
