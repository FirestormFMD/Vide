//! Shows font sizes, weights, rich text, wrapping, alignment and truncation.
//!
//! Run with `cargo run --example text`.

// ANCHOR: all
use vide::prelude::*;

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Text").size(560, 340)
}

/// Draws the contents of the example window.
pub fn draw(canvas: &mut Canvas) {
    let width = canvas.size().width - 64.0;
    // ANCHOR: style
    let body = TextStyle::new().size(15.0).color(Color::hex(0xC9D3DA));
    let title = TextStyle::new().size(28.0).bold();
    // ANCHOR_END: style

    // ANCHOR: simple
    let used = canvas.text("Typography", (32.0, 28.0), &title);
    // ANCHOR_END: simple
    let mut y = 28.0 + used.height + 12.0;

    // ANCHOR: wrap
    let paragraph = "Vide shapes text with full Unicode support and wraps it \
        to the width you give. Glyphs are rasterized at the display's own \
        resolution, so they stay sharp at 100%, 150% and 200% scaling.";
    let wrap = TextOptions::new().max_width(width);
    let used = canvas.text_with(paragraph, (32.0, y), &body, &wrap);
    // ANCHOR_END: wrap
    y += used.height + 20.0;

    let mut x = 32.0;
    for (label, weight) in [
        ("Light", 300),
        ("Regular", 400),
        ("Medium", 500),
        ("Bold", 700),
    ] {
        let style = body.clone().size(18.0).weight(weight);
        x += canvas.text(label, (x, y), &style).width + 20.0;
    }
    y += 44.0;

    // ANCHOR: rich
    let rich = RichText::new()
        .span("Mix ", body.clone())
        .span("bold", body.clone().bold())
        .span(", ", body.clone())
        .span("italic", body.clone().italic(true))
        .span(", ", body.clone())
        .span("color", body.clone().color(Color::hex(0x2EE6D6)))
        .span(", ", body.clone())
        .span("underline", body.clone().underline(true))
        .span(" and ", body.clone())
        .span("strikethrough", body.clone().strikethrough(true))
        .span(" in one paragraph.", body.clone());
    let used = canvas.rich_text(&rich, (32.0, y), &wrap);
    // ANCHOR_END: rich
    y += used.height + 20.0;

    // ANCHOR: truncate
    let one_line = TextOptions::new().max_width(260.0).max_lines(1);
    let long = "A file name that is much too long to fit on a single line.txt";
    let used = canvas.text_with(long, (32.0, y), &body, &one_line);
    // ANCHOR_END: truncate
    y += used.height + 20.0;

    // ANCHOR: align
    let centered = TextOptions::new().max_width(width).align(TextAlign::Center);
    canvas.text_with("Centered across the window", (32.0, y), &body, &centered);
    // ANCHOR_END: align
}

fn main() -> vide::Result<()> {
    App::new("Text").canvas_window(options(), draw).run()
}
// ANCHOR_END: all
