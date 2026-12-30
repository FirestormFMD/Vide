//! Opens a main window and a fixed-size tool window that share one GPU device.
//!
//! Run with `cargo run --example two_windows`.

// ANCHOR: all
use vide::prelude::*;

fn main() -> vide::Result<()> {
    let accent: Color = "oklch(75% 0.12 185)".parse().unwrap_or(Color::WHITE);

    App::new("Studio")
        .power_preference(PowerPreference::LowPower)
        .window(
            WindowOptions::new("Studio")
                .size(960, 600)
                .min_size(480, 320),
            |_| empty(),
        )
        .window(
            WindowOptions::new("Palette")
                .size(280, 360)
                .resizable(false)
                .background(accent),
            |_| empty(),
        )
        .run()
}
// ANCHOR_END: all
