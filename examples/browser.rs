//! A document browser that draws HTML with Vide widgets.
//!
//! Run with `cargo run --example browser`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Browser")
        .window(WindowOptions::new("Browser").size(840, 640), browser_page)
        .run()
}

fn sample_page() -> String {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join("page.html")
        .to_string_lossy()
        .into_owned()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Browser").size(840, 640)
}

/// Builds the browser. Vide calls this once.
pub fn browser_page(_cx: Cx) -> impl IntoElement {
    // ANCHOR: browser
    browser(sample_page())
    // ANCHOR_END: browser
}
