//! A counter driven by a signal.
//!
//! Run with `cargo run --example counter`.

// ANCHOR: all
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Counter").window(options(), counter).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Counter").size(360, 240)
}

/// Builds the counter. Vide calls this once.
pub fn counter(cx: Cx) -> impl IntoElement {
    // ANCHOR: signal
    let count = cx.signal(0);
    // ANCHOR_END: signal

    column()
        .padding(24)
        .gap(16)
        .center()
        .shortcut(Shortcut::new(Key::Up), move || count.update(|c| *c += 1))
        .shortcut(Shortcut::new(Key::Down), move || count.update(|c| *c -= 1))
        // ANCHOR: binding
        .child(
            text(move || format!("Count: {}", count.get()))
                .font_size(32)
                .bold(),
        )
        // ANCHOR_END: binding
        .child(
            row()
                .gap(8)
                .child(button("−1").on_click(move |_| count.update(|c| *c -= 1)))
                .child(
                    // ANCHOR: click
                    button("+1")
                        .primary()
                        .on_click(move |_| count.update(|c| *c += 1)),
                    // ANCHOR_END: click
                )
                .child(
                    button("Reset")
                        .enabled(move || count.get() != 0)
                        .on_click(move |_| count.set(0)),
                ),
        )
        .child(
            text("Use the Up and Down arrow keys too")
                .color(move || Cx::current().theme().colors.muted),
        )
}
// ANCHOR_END: all
