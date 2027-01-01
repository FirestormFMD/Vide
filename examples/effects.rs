//! Drop shadows, inner shadows, glows, bevels and glass shine.
//!
//! Run with `cargo run --example effects`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Effects").window(options(), effects).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Effects")
        .size(760, 420)
        .min_size(520, 320)
}

fn swatch(title: &'static str) -> Element {
    column()
        .width(150)
        .height(96)
        .padding(12)
        .center()
        .radius(12)
        .background(|| Cx::current().theme().colors.raised)
        .child(text(title))
}

/// Builds the effects gallery. Vide calls this once.
pub fn effects(cx: Cx) -> impl IntoElement {
    // ANCHOR: effects
    let theme = cx.signal("Dark");
    cx.effect(move || {
        let preference = match theme.get() {
            "Light" => ThemePreference::Light,
            "Win 7" => ThemePreference::Windows7,
            "Win XP" => ThemePreference::WindowsXp,
            "Pixel" => ThemePreference::Pixel,
            _ => ThemePreference::Dark,
        };
        Cx::current().set_theme_preference(preference);
    });

    column()
        .fill()
        .padding(20)
        .gap(16)
        .background({
            let cx = cx.clone();
            move || cx.theme().colors.background
        })
        .child(text("Visual effects").font_size(22).bold())
        .child(
            row()
                .gap(8)
                .children(["Dark", "Light", "Win 7", "Win XP", "Pixel"].map(|name| {
                    button(name)
                        .selected(move || theme.get() == name)
                        .on_click(move |_| theme.set(name))
                })),
        )
        .child(
            row()
                .gap(16)
                .wrap(true)
                .child(swatch("Drop shadow").shadow(Shadow::drop(
                    Rect::new(0.0, 0.0, 0.0, 0.0),
                    Color::BLACK.with_alpha(0.45),
                )))
                .child(
                    swatch("Outer glow")
                        .glow(move || Cx::current().theme().colors.accent.with_alpha(0.85)),
                )
                .child(swatch("Inner shadow").inner_shadow(Color::BLACK.with_alpha(0.45)))
                .child(
                    swatch("Inner glow")
                        .inner_glow(move || Cx::current().theme().colors.accent.with_alpha(0.7)),
                )
                .child(swatch("Raised bevel").bevel(Bevel::Raised))
                .child(swatch("Sunken bevel").bevel(Bevel::Sunken))
                .child(
                    swatch("Glass shine")
                        .shine(Shine::Glass)
                        .bevel(Bevel::Raised),
                ),
        )
        .child(
            text(
                "Win 7 applies bevel and shine to filled controls. Win XP and Pixel apply a bevel.",
            )
            .color({
                let cx = cx.clone();
                move || cx.theme().colors.muted
            }),
        )
    // ANCHOR_END: effects
}
