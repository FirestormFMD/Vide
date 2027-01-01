//! Shadows, group opacity, blur and backdrop blur.
//!
//! Run with `cargo run --example effects`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Effects").window(options(), effects).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Effects")
        .size(760, 520)
        .min_size(520, 360)
}

fn swatch(title: &'static str) -> Element {
    column()
        .width(140)
        .height(88)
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
                    swatch("Soft shadow").shadow(
                        Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.4))
                            .offset(0.0, 0.0)
                            .blur(18.0)
                            .spread(2.0),
                    ),
                )
                .child(
                    swatch("Inset shadow").shadow(
                        Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.45))
                            .inset()
                            .offset(0.0, 2.0)
                            .blur(8.0),
                    ),
                )
                .child(swatch("Group opacity").opacity(0.55))
                .child(swatch("Content blur").blur(6.0))
                .child(swatch("Raised bevel").bevel(Bevel::Raised))
                .child(swatch("Sunken bevel").bevel(Bevel::Sunken)),
        )
        .child(
            stack()
                .height(140)
                .radius(12)
                .clip()
                .child(
                    row()
                        .fill()
                        .child(
                            column()
                                .grow(1)
                                .background(|| Cx::current().theme().colors.accent),
                        )
                        .child(
                            column()
                                .grow(1)
                                .background(|| Cx::current().theme().colors.raised),
                        ),
                )
                .child(
                    row().fill().center().child(
                        swatch("Glass")
                            .width(200)
                            .height(88)
                            .background(|| Cx::current().theme().colors.surface.with_alpha(0.35))
                            .backdrop_blur(20.0)
                            .border(1.0, || Cx::current().theme().colors.line),
                    ),
                ),
        )
        .child(
            text("Win 7, Win XP and Pixel apply a bevel to filled controls.").color({
                let cx = cx.clone();
                move || cx.theme().colors.muted
            }),
        )
    // ANCHOR_END: effects
}
