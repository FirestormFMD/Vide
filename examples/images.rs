//! Images, SVG icons, fit modes and tinting.
//!
//! Run with `cargo run --example images`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Images").window(options(), images).run()
}

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Images").size(640, 420)
}

/// Builds the images demo. Vide calls this once.
pub fn images(_cx: Cx) -> impl IntoElement {
    column()
        .fill()
        .padding(24)
        .gap(16)
        .child(text("Images").font_size(24))
        .child(
            row()
                .gap(16)
                .child(
                    image(asset("checker.png"))
                        .fit(ObjectFit::Cover)
                        .size(160, 120)
                        .radius(8)
                        .alt("Checker"),
                )
                .child(
                    image(asset("icon.svg"))
                        .fit(ObjectFit::Contain)
                        .size(120, 120)
                        .tint(Color::hex(0xF4C95D))
                        .alt("Icon"),
                )
                .child(
                    image(ImageSource::pixels(
                        2,
                        2,
                        vec![
                            255, 80, 80, 255, 80, 160, 255, 255, 80, 200, 120, 255, 240, 240, 240,
                            255,
                        ],
                    ))
                    .fit(ObjectFit::Fill)
                    .size(120, 120)
                    .alt("Pixels"),
                ),
        )
        .child(text("PNG cover, a tinted SVG, and in-memory pixels."))
}
