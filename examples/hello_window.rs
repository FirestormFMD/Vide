//! Opens a single window filled with a color.
//!
//! Run with `cargo run --example hello_window`.

// ANCHOR: all
use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Hello")
        .window(
            WindowOptions::new("Hello, Vide")
                .size(640, 400)
                .background(Color::hex(0x00B8B0)),
            |_| empty(),
        )
        .run()
}
// ANCHOR_END: all
