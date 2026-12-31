//! A window with a custom title bar, drag region and window buttons.
//!
//! Run with `cargo run --example chrome`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Chrome").window(options(), chrome).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Chrome")
        .size(640, 420)
        .min_size(420, 280)
        .decorations(Decorations::Custom)
}

/// Builds the custom-chrome window. Vide calls this once.
pub fn chrome(cx: Cx) -> impl IntoElement {
    let note = cx.signal(String::from("Drag the title bar to move the window."));
    column()
        .fill()
        .background(move || cx.theme().colors.background)
        .child(title_bar("Chrome"))
        .child(
            column()
                .padding(24)
                .gap(12)
                .child(text("Custom window chrome").font_size(22).bold())
                .child(text(note))
                .child(
                    text("Double-click the title bar to maximize. Drag an edge to resize.")
                        .color(move || Cx::current().theme().colors.muted),
                ),
        )
}
