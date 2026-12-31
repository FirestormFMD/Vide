//! Tutorial app: browse images, inspect a model and play a clip.
//!
//! Run with `cargo run --example media_browser`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Media browser")
        .window(options(), media_browser)
        .run()
}

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Media browser")
        .size(880, 560)
        .min_size(520, 400)
}

/// Builds the media browser. Vide calls this once.
pub fn media_browser(cx: Cx) -> impl IntoElement {
    // ANCHOR: state
    let selected = cx.signal(0usize);
    let items = ["Checker", "Icon", "Cube", "Clip"];
    // ANCHOR_END: state
    row()
        .fill()
        .child(
            column()
                .width(200)
                .padding(16)
                .gap(8)
                .child(text("Library").font_size(20))
                .children(
                    items
                        .into_iter()
                        .enumerate()
                        .map(|(i, name)| button(name).on_click(move |_| selected.set(i))),
                ),
        )
        .child(
            column()
                .grow(1)
                .padding(20)
                .gap(12)
                .child(text(move || items[selected.get()]).font_size(24))
                .child(show(
                    move || selected.get() == 0,
                    |_| image(asset("checker.png")).size(320, 240).alt("Checker"),
                ))
                .child(show(
                    move || selected.get() == 1,
                    |_| image(asset("icon.svg")).size(180, 180).alt("Icon"),
                ))
                .child(show(
                    move || selected.get() == 2,
                    |_| {
                        model_file(asset("cube.obj"))
                            .orbit(true)
                            .size(360, 240)
                            .alt("Cube")
                    },
                ))
                .child(show(
                    move || selected.get() == 3,
                    |_| video_player(asset("clip.webm")),
                )),
        )
}
