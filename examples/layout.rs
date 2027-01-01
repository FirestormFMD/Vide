//! Rows, columns, grids and stacks.
//!
//! Run with `cargo run --example layout`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Layout").window(options(), layout).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Layout")
        .size(720, 460)
        .min_size(480, 360)
}

fn tile(label: &str) -> Element {
    column()
        .height(72)
        .center()
        .background(|| Cx::current().theme().colors.raised)
        .radius(10)
        .child(text(label))
}

/// Builds the layout demo.
pub fn layout(cx: Cx) -> impl IntoElement {
    // ANCHOR: shell
    row()
        .child(
            column()
                .width(180)
                .padding(16)
                .gap(8)
                .background(move || cx.theme().colors.surface)
                .child(text("Library").font_size(18).bold())
                .child(text("Recent").color(move || Cx::current().theme().colors.accent))
                .child(text("Shared").color(move || Cx::current().theme().colors.muted))
                .child(spacer())
                .child(text("6 items").color(move || Cx::current().theme().colors.muted)),
        )
        .child(
            column()
                .grow(1)
                .padding(24)
                .gap(16)
                .child(header())
                .child(banner())
                .child(tiles()),
        )
    // ANCHOR_END: shell
}

fn header() -> impl IntoElement {
    // ANCHOR: row
    row()
        .gap(8)
        .align(Align::Center)
        .child(text("Recent").font_size(22).bold())
        .child(spacer())
        .child(button("Sort"))
        .child(button("New").primary())
    // ANCHOR_END: row
}

fn banner() -> impl IntoElement {
    // ANCHOR: stack
    stack()
        .height(96)
        .padding(16)
        .radius(12)
        .background(Gradient::linear(
            120.0,
            Color::hex(0x0F766E),
            Color::hex(0x4338CA),
        ))
        .child(
            text("Pinned project")
                .font_size(18)
                .bold()
                .align_self(Align::Start),
        )
        .child(
            column()
                .align_self(Align::End)
                .padding(Insets::xy(10.0, 4.0))
                .radius(12)
                .background(Color::BLACK.with_alpha(0.35))
                .child(text("Draft").color(Color::WHITE)),
        )
    // ANCHOR_END: stack
}

fn tiles() -> impl IntoElement {
    // ANCHOR: grid
    grid()
        .auto_columns(140)
        .gap(12)
        .children(["Aurora", "Basalt", "Cedar", "Delta", "Ember", "Fjord"].map(tile))
    // ANCHOR_END: grid
}
