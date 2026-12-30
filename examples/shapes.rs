//! Draws rounded rectangles, borders, gradients, shadows, an image and a clip.
//!
//! Run with `cargo run --example shapes`.

// ANCHOR: all
use vide::PhysicalSize;
use vide::prelude::*;

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Shapes").size(560, 320)
}

/// Builds a small checkerboard texture from raw pixels.
fn checkerboard() -> Texture {
    let mut pixels = Vec::new();
    for y in 0..128 {
        for x in 0..128 {
            let color = if (x / 16 + y / 16) % 2 == 0 {
                0xF4B860
            } else {
                0xE0607E
            };
            pixels.extend(Color::hex(color).to_rgba8());
        }
    }
    Texture::from_rgba8(PhysicalSize::new(128, 128), &pixels).expect("valid texture")
}

/// Draws the contents of the example window.
pub fn draw(canvas: &mut Canvas) {
    let tile = |i: f32| Rect::new(32.0 + i * 128.0, 40.0, 112.0, 112.0);

    // ANCHOR: quad
    // A card with a shadow, rounded corners and a thin border.
    canvas.shadow(
        Shadow::new(tile(0.0), Color::BLACK.with_alpha(0.8))
            .radius(16.0)
            .offset(0.0, 8.0)
            .blur(20.0),
    );
    canvas.quad(
        Quad::new(tile(0.0), Color::hex(0x26323A))
            .radius(16.0)
            .border(1.0, Color::WHITE.with_alpha(0.15)),
    );
    // ANCHOR_END: quad

    // ANCHOR: gradient
    let teal = Color::hex(0x00C2B8);
    let violet = Color::hex(0x7C5CFF);
    canvas.quad(Quad::new(tile(1.0), Gradient::linear(135.0, teal, violet)).radius(16.0));
    canvas.quad(Quad::new(tile(2.0), Gradient::radial(Color::WHITE, teal)).radius(56.0));
    // ANCHOR_END: gradient

    // ANCHOR: image
    let texture = checkerboard();
    canvas.image_with(ImageDraw::new(&texture, tile(3.0)).radius(24.0));
    // ANCHOR_END: image

    // ANCHOR: clip
    // Stripes drawn inside a rounded clip stay within its corners.
    let bar = Rect::new(32.0, 196.0, 496.0, 84.0);
    canvas.clip(bar, 20.0, |canvas| {
        for i in 0..16 {
            let shade = if i % 2 == 0 { teal } else { violet };
            canvas.fill_rect(
                Rect::new(bar.x + i as f32 * 32.0, bar.y, 32.0, bar.height),
                shade,
            );
        }
    });
    // ANCHOR_END: clip
}

fn main() -> vide::Result<()> {
    App::new("Shapes").canvas_window(options(), draw).run()
}
// ANCHOR_END: all
