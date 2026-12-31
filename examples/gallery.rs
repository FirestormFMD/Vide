//! A gallery of Vide widgets, themes, images, models and video.
//!
//! Run with `cargo run --example gallery`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Gallery").window(options(), gallery).run()
}

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Gallery")
        .size(840, 620)
        .min_size(480, 400)
}

/// Builds the gallery. Vide calls this once.
pub fn gallery(cx: Cx) -> impl IntoElement {
    let section = cx.signal(0usize);
    let wifi = cx.signal(true);
    column()
        .fill()
        .padding(20)
        .gap(12)
        .child(text("Vide gallery").font_size(26))
        .child(tabs(
            section,
            [
                tab("Controls", move |_| {
                    column()
                        .gap(8)
                        .child(checkbox("Wi-Fi", wifi))
                        .child(button("Primary").primary())
                        .child(progress(0.4))
                }),
                tab("Images", |_| {
                    row()
                        .gap(12)
                        .child(
                            image(asset("checker.png"))
                                .size(140, 100)
                                .alt("Gallery checker"),
                        )
                        .child(image(asset("icon.svg")).size(100, 100).alt("Gallery icon"))
                }),
                tab("Models", |_| {
                    model_cube().orbit(true).size(360, 240).alt("Gallery cube")
                }),
                tab("Video", |_| video_player(asset("clip.webm"))),
                tab("Themes", move |_| {
                    column()
                        .gap(8)
                        .child(button("Dark").on_click({
                            let cx = cx.clone();
                            move |_| cx.set_theme(Theme::dark())
                        }))
                        .child(button("Light").on_click({
                            let cx = cx.clone();
                            move |_| cx.set_theme(Theme::light())
                        }))
                        .child(button("OLED").on_click({
                            let cx = cx.clone();
                            move |_| cx.set_theme(Theme::oled())
                        }))
                }),
            ],
        ))
}
