//! Draws one rounded card with a line of text.
//!
//! Run with `cargo run --example hello_canvas`.

// ANCHOR: all
use vide::prelude::*;

fn main() -> vide::Result<()> {
    let options = WindowOptions::new("Canvas").size(360, 200);
    App::new("Canvas").canvas_window(options, draw).run()
}

/// Draws the contents of the example window.
pub fn draw(canvas: &mut Canvas) {
    let card = canvas.bounds().inset(40.0);
    canvas.quad(Quad::new(card, Color::hex(0x00A89F)).radius(16.0));
    canvas.text_centered("Hello, Vide", card, &TextStyle::new().size(28.0).bold());
}
// ANCHOR_END: all
