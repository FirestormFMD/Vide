//! A bright accent for buttons and a darker one for lines and indicators.
//!
//! Run with `cargo run --example line_accent`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Line accent").window(options(), line_accent).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Line accent").size(520, 600)
}

/// A light theme with a yellow accent.
pub fn theme(separate: bool) -> Theme {
    // ANCHOR: theme
    let mut theme = Theme::light();
    theme.colors.background = Color::hex(0xFFFFFF);
    theme.colors.surface = Color::hex(0xF9FAFA);
    theme.colors.accent = Color::hex(0xFFCB00);
    theme.colors.accent_hover = Color::hex(0xFFD633);
    theme.colors.accent_press = Color::hex(0xE6B700);
    theme.colors.on_accent = Color::hex(0x1B1B1B);
    theme.colors.focus = Color::hex(0xA78401);
    theme.colors.selection = Color::hex(0xFFCB00).with_alpha(0.35);
    // Sliders, progress bars, switches and other thin marks.
    theme.colors.line_accent = Some(Color::hex(0xA78401));
    // ANCHOR_END: theme
    if !separate {
        theme.colors.line_accent = None;
    }
    theme
}

/// Builds the demo. Vide calls this once.
pub fn line_accent(cx: Cx) -> impl IntoElement {
    demo(cx, true, "Separate line accent")
}

/// Builds the demo with or without the separate color.
pub fn demo(cx: Cx, separate: bool, title: &str) -> impl IntoElement {
    let on = cx.signal(separate);
    let apply = cx.clone();
    cx.effect(move || apply.set_theme(theme(on.get())));

    column()
        .fill()
        .padding(24)
        .gap(14)
        .background(Color::hex(0xFFFFFF))
        .child(text(title).font_size(20).bold())
        .child(switch("Use a separate line accent", on))
        .child(tabs(
            cx.signal(0),
            [
                tab("General", |cx| {
                    column()
                        .gap(14)
                        .child(text_field(cx.signal("Weekly report".to_owned())).label("Name"))
                        .child(checkbox("Send reminders", cx.signal(true)))
                        .child(radio("Every week", cx.signal(true)))
                        .child(switch("Sync automatically", cx.signal(true)))
                        .child(slider(cx.signal(0.6)).label("Volume"))
                        .child(progress(0.7).label("Upload"))
                        .child(
                            line_chart(vec![ChartSeries::new(
                                "Visits",
                                vec![3.0, 5.0, 4.0, 8.0, 6.0, 9.0],
                            )])
                            .size(Length::Fill, 130),
                        )
                        .child(
                            row()
                                .gap(8)
                                .child(button("Save").primary())
                                .child(button("Cancel")),
                        )
                }),
                tab("Advanced", |_| text("Nothing here yet.")),
            ],
        ))
}
