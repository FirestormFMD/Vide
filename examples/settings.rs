//! A settings window that adapts from a narrow stack to a wide sidebar.
//!
//! Run with `cargo run --example settings`.

use vide::prelude::*;

fn main() -> vide::Result<()> {
    App::new("Settings").window(options(), settings).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Settings")
        .size(720, 520)
        .min_size(360, 420)
}

/// Builds the settings interface. Vide calls this once.
pub fn settings(cx: Cx) -> impl IntoElement {
    // ANCHOR: state
    let section = cx.signal(0usize);
    let name = cx.signal(String::from("Ada"));
    let notes = cx.signal(String::from("Keep release notes short."));
    let wifi = cx.signal(true);
    let mute = cx.signal(false);
    let volume = cx.signal(0.6);
    let theme = cx.signal("System");
    let density = cx.signal("Comfortable");
    let about = cx.signal(false);
    // ANCHOR_END: state

    cx.effect(move || {
        let preference = match theme.get() {
            "Light" => ThemePreference::Light,
            "Dark" => ThemePreference::Dark,
            _ => ThemePreference::System,
        };
        Cx::current().set_theme_preference(preference);
    });

    let wide = cx.memo({
        let cx = cx.clone();
        move || cx.breakpoint().is_wide()
    });

    column()
        .fill()
        .background(move || cx.theme().colors.background)
        .child(
            row()
                .padding(16)
                .gap(12)
                .child(text("Settings").font_size(22).bold())
                .child(spacer())
                .child(button("About").on_click(move |_| about.set(true))),
        )
        .child(show(
            move || !wide.get(),
            move |_| {
                column().padding(16).child(tabs(
                    section,
                    [
                        tab("General", move |_| general(name, notes, wifi)),
                        tab("Appearance", move |_| {
                            appearance(theme, density, mute, volume)
                        }),
                    ],
                ))
            },
        ))
        .child(show(wide, move |_| {
            row()
                .grow(1)
                .child(
                    column()
                        .width(200)
                        .padding(12)
                        .gap(4)
                        .background(move || Cx::current().theme().colors.surface)
                        .child(nav("General", section, 0))
                        .child(nav("Appearance", section, 1)),
                )
                .child(
                    scroll_view(
                        column()
                            .padding(20)
                            .gap(16)
                            .child(show(
                                move || section.get() == 0,
                                move |_| general(name, notes, wifi),
                            ))
                            .child(show(
                                move || section.get() == 1,
                                move |_| appearance(theme, density, mute, volume),
                            )),
                    )
                    .grow(1),
                )
        }))
        .child(dialog(about, "About Vide", |_| {
            text("Vide draws this settings window with Vulkan.")
        }))
}

fn nav(label: &'static str, section: Signal<usize>, index: usize) -> impl IntoElement {
    button(label)
        .subtle()
        .selected(move || section.get() == index)
        .on_click(move |_| section.set(index))
}

fn general(name: Signal<String>, notes: Signal<String>, wifi: Signal<bool>) -> impl IntoElement {
    column()
        .gap(12)
        .child(text("General").font_size(18).bold())
        .child(text("Display name").color(move || Cx::current().theme().colors.muted))
        .child(
            text_field(name)
                .placeholder("Your name")
                .label("Display name"),
        )
        .child(checkbox("Connect automatically", wifi))
        .child(text("Notes").color(move || Cx::current().theme().colors.muted))
        .child(text_area(notes).label("Notes").height(96))
}

fn appearance(
    theme: Signal<&'static str>,
    density: Signal<&'static str>,
    mute: Signal<bool>,
    volume: Signal<f32>,
) -> impl IntoElement {
    column()
        .gap(12)
        .child(text("Appearance").font_size(18).bold())
        .child(text("Theme").color(move || Cx::current().theme().colors.muted))
        .child(radio_group(theme, ["System", "Light", "Dark"]))
        .child(text("Density").color(move || Cx::current().theme().colors.muted))
        .child(dropdown(density, ["Comfortable", "Compact"]))
        .child(switch("Mute interface sounds", mute))
        .child(text("Volume").color(move || Cx::current().theme().colors.muted))
        .child(slider(volume).label("Volume"))
        .child(text(move || format!("{:.0}%", volume.get() * 100.0)))
}
