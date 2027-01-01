//! A model browser with thumbnails and projection switching.
//!
//! Run with `cargo run --example model_browser`.

use std::path::PathBuf;

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Models").window(options(), models).run()
}

fn asset(name: &str) -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("assets")
        .join(name)
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Models").size(900, 520)
}

fn ortho_cube(view: OrthoView) -> impl IntoElement {
    model_cube()
        .orbit(true)
        .projection(ModelProjection::Orthographic)
        .view(view)
        .size(420, 280)
        .alt("Orthographic cube")
}

/// Builds the model browser. Vide calls this once.
pub fn models(cx: Cx) -> impl IntoElement {
    let ortho = cx.signal(false);
    let selected = cx.signal(0usize);
    let view = cx.signal(OrthoView::Isometric);
    column()
        .fill()
        .padding(24)
        .gap(16)
        .child(text("Model browser").font_size(24))
        .child(
            row()
                .gap(8)
                .child(button("Perspective").on_click(move |_| ortho.set(false)))
                .child(button("Orthographic").on_click(move |_| ortho.set(true)))
                .child(button("Cube file").on_click(move |_| selected.set(1)))
                .child(button("Built-in cube").on_click(move |_| selected.set(0)))
                .child(button("Front").on_click(move |_| {
                    ortho.set(true);
                    view.set(OrthoView::Front);
                }))
                .child(button("Side").on_click(move |_| {
                    ortho.set(true);
                    view.set(OrthoView::Side);
                }))
                .child(button("Top").on_click(move |_| {
                    ortho.set(true);
                    view.set(OrthoView::Top);
                })),
        )
        .child(show(
            move || !ortho.get() && selected.get() == 0,
            |_| {
                model_cube()
                    .orbit(true)
                    .projection(ModelProjection::Perspective)
                    .size(420, 280)
                    .alt("Perspective cube")
            },
        ))
        .child(show(
            move || ortho.get() && selected.get() == 0 && view.get() == OrthoView::Isometric,
            |_| ortho_cube(OrthoView::Isometric),
        ))
        .child(show(
            move || ortho.get() && selected.get() == 0 && view.get() == OrthoView::Front,
            |_| ortho_cube(OrthoView::Front),
        ))
        .child(show(
            move || ortho.get() && selected.get() == 0 && view.get() == OrthoView::Side,
            |_| ortho_cube(OrthoView::Side),
        ))
        .child(show(
            move || ortho.get() && selected.get() == 0 && view.get() == OrthoView::Top,
            |_| ortho_cube(OrthoView::Top),
        ))
        .child(show(
            move || selected.get() == 1,
            move |_| {
                model_file(asset("cube.obj"))
                    .orbit(true)
                    .size(420, 280)
                    .alt("Loaded cube")
            },
        ))
        .child(
            row()
                .gap(12)
                .child(model_cube().size(96, 72).alt("Thumb cube"))
                .child(text("Drag to orbit, right-drag to pan, scroll to zoom.")),
        )
}
