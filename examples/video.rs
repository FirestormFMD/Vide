//! Video playback with transport controls.
//!
//! Run with `cargo run --example video`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Video").window(options(), video_demo).run()
}

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Video").size(560, 420)
}

/// Builds the video demo. Vide calls this once.
pub fn video_demo(_cx: Cx) -> impl IntoElement {
    column()
        .fill()
        .padding(24)
        .gap(12)
        .child(text("Video").font_size(24))
        .child(video_player(asset("clip.webm")))
}
