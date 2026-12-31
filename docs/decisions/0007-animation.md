# 0007. Animation

Status: Accepted, 2026-12-31

## Context

Milestone 4 adds motion to the retained core from [decision 0005](0005-retained-core-api.md). The plan asks for transitions, tweens, springs, timelines, enter and exit, layout animation, an injectable clock and reduced motion.

## Decisions

- **Animation math lives in `vide-anim`.** That crate knows nothing about widgets or windows, so tweens, springs and timelines can be tested with a fake clock. `vide-core` drives those types from the UI clock.
- **Transitions are opt-in.** A widget animates opacity, offset and style only after `.transition(...)`. Built-in hover and press styles stay instant unless the app asks for motion, which keeps earlier screenshots stable.
- **Springs keep velocity.** Retargeting a spring on the same signal keeps the current value and velocity. Tweens restart from the value on screen.
- **Enter and exit are opacity fades.** An exiting widget stays mounted until the fade finishes. `show` and `for_each` wait for that exit. Hit testing and accessibility skip exiting widgets.
- **Layout animation moves widgets after layout.** The previous layout position is stored, and a visual shift eases back to zero. Size still comes from layout; animate a size signal when the size itself should ease.
- **Reduced motion jumps to the end.** Windows reads client-area animations, macOS reads Reduce motion, and Linux reads the GNOME or GTK animation setting. Headless tests leave motion on unless `UiConfig::reduced_motion` is set.
- **The event loop requests frames only while an animation is active.**

## Consequences

- Clock-driven tests can interrupt a tween or spring and assert the in-between value.
- Apps that never call `.transition`, `.enter` or `cx.animate` keep the previous immediate updates.
- Rotation and scale can be interpolated as values. Widget painting currently applies translation through `offset`.
