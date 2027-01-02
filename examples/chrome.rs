//! A window with a custom title bar, drag region and window buttons.
//!
//! Run with `cargo run --example chrome`. Add `-- glow` or `-- flat` to try
//! another window shadow.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    let choice = std::env::args().nth(1).unwrap_or_default();
    App::new("Chrome")
        .window(options().shadow(shadow(&choice)), chrome)
        .run()
}

/// Picks the shadow drawn around the window on Linux.
pub fn shadow(choice: &str) -> Option<WindowShadow> {
    match choice {
        // ANCHOR: shadow
        "glow" => Some(
            WindowShadow::new(Color::hex(0x19C8BC))
                .opacity(0.5)
                .offset(0.0, 0.0)
                .blur(14.0)
                .spread(2.0),
        ),
        "flat" => None,
        _ => Some(
            WindowShadow::new(Color::BLACK)
                .opacity(0.35)
                .offset(4.0, 8.0)
                .blur(16.0),
        ),
        // ANCHOR_END: shadow
    }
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
