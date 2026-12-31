//! An interactive settings menu for switching built-in themes.
//!
//! Run with `cargo run --example themes`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Themes").window(options(), themes).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Themes")
        .size(760, 540)
        .min_size(420, 420)
}

/// Builds the theme settings menu. Vide calls this once.
pub fn themes(cx: Cx) -> impl IntoElement {
    // ANCHOR: state
    let theme = cx.signal("Dark");
    let name = cx.signal(String::from("Ada"));
    let wifi = cx.signal(true);
    let volume = cx.signal(0.55);
    // ANCHOR_END: state

    cx.effect(move || {
        let preference = match theme.get() {
            "Light" => ThemePreference::Light,
            "OLED" => ThemePreference::Oled,
            "Win 7" => ThemePreference::Windows7,
            "Win XP" => ThemePreference::WindowsXp,
            "Pixel" => ThemePreference::Pixel,
            _ => ThemePreference::Dark,
        };
        Cx::current().set_theme_preference(preference);
    });

    column()
        .fill()
        .background(move || cx.theme().colors.background)
        .child(
            row()
                .padding(16)
                .gap(12)
                .child(text("Themes").font_size(22).bold())
                .child(spacer())
                .child(text(move || format!("Current: {}", theme.get()))),
        )
        .child(
            row()
                .grow(1)
                .child(
                    column()
                        .width(200)
                        .padding(12)
                        .gap(6)
                        .background(move || Cx::current().theme().colors.surface)
                        .child(text("Appearance").bold())
                        .child(text("Theme").color(move || Cx::current().theme().colors.muted))
                        .child(radio_group(
                            theme,
                            ThemePreference::choices().map(ThemePreference::label),
                        )),
                )
                .child(
                    scroll_view(
                        column()
                            .padding(20)
                            .gap(14)
                            .child(text("Preview").font_size(18).bold())
                            .child(
                                text("Pick a theme. The window updates immediately.")
                                    .color(move || Cx::current().theme().colors.muted),
                            )
                            .child(
                                text("Display name")
                                    .color(move || Cx::current().theme().colors.muted),
                            )
                            .child(
                                text_field(name)
                                    .placeholder("Your name")
                                    .label("Display name"),
                            )
                            .child(checkbox("Connect automatically", wifi))
                            .child(text("Volume").color(move || Cx::current().theme().colors.muted))
                            .child(slider(volume).label("Volume"))
                            .child(
                                row()
                                    .gap(8)
                                    .child(button("Secondary"))
                                    .child(button("Primary").primary()),
                            )
                            .child(progress(volume).label("Level")),
                    )
                    .grow(1),
                ),
        )
}
