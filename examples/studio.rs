//! A desktop studio shell with a custom frame, menus, a toolbar and fake project data.
//!
//! Run with `cargo run --example studio`.

use vide::prelude::*;

#[derive(Clone, PartialEq)]
struct Project {
    title: &'static str,
    detail: &'static str,
}

const PROJECTS: [Project; 6] = [
    Project {
        title: "Aurora",
        detail: "Motion study",
    },
    Project {
        title: "Basalt",
        detail: "Brand stills",
    },
    Project {
        title: "Cedar",
        detail: "UI kit",
    },
    Project {
        title: "Delta",
        detail: "Launch reel",
    },
    Project {
        title: "Ember",
        detail: "Title sequence",
    },
    Project {
        title: "Fjord",
        detail: "Location plates",
    },
];

fn main() -> vide::Result<()> {
    App::new("Vide Studio").window(options(), studio).run()
}

/// Settings for the example window.
pub fn options() -> WindowOptions {
    WindowOptions::new("Vide Studio")
        .size(1080, 720)
        .min_size(720, 480)
        .decorations(Decorations::Custom)
}

/// Builds the studio interface. Vide calls this once.
pub fn studio(cx: Cx) -> impl IntoElement {
    let section = cx.signal("Library");
    let status = cx.signal(String::from("Ready"));
    let query = cx.signal(String::new());
    let notes = cx.signal(String::from(
        "No backend is connected. These controls only change local UI state.",
    ));
    let wifi = cx.signal(true);
    let notify = cx.signal(true);
    let volume = cx.signal(0.7);
    let density = cx.signal("Comfortable");
    let about = cx.signal(false);
    let prefs = cx.signal(false);
    let selected = cx.signal("");
    let muted = cx.signal(vec![false; 8]);

    let set_status = move |message: &str| {
        status.set(message.to_owned());
    };

    column()
        .fill()
        .background(move || cx.theme().colors.background)
        .child(title_bar("Vide Studio"))
        .child(menu_bar([
            (
                "File",
                vec![
                    MenuItem::new("New project", move || set_status("New project")),
                    MenuItem::new("Open…", move || set_status("Open is a placeholder")),
                    MenuItem::new("Save", move || set_status("Saved locally")),
                    MenuItem::separator(),
                    MenuItem::new("Export", move || set_status("Export queued")),
                    MenuItem::separator(),
                    MenuItem::disabled("Recent files"),
                ],
            ),
            (
                "Edit",
                vec![
                    MenuItem::new("Undo", move || set_status("Undo")),
                    MenuItem::new("Redo", move || set_status("Redo")),
                    MenuItem::separator(),
                    MenuItem::new("Find", move || set_status("Find")),
                    MenuItem::new("Preferences", move || prefs.set(true)),
                ],
            ),
            (
                "View",
                vec![
                    MenuItem::new("Library", move || section.set("Library")),
                    MenuItem::new("Timeline", move || section.set("Timeline")),
                    MenuItem::new("Inspector", move || section.set("Inspector")),
                    MenuItem::new("Effects", move || section.set("Effects")),
                ],
            ),
            (
                "Tools",
                vec![
                    MenuItem::new("Analyze", move || set_status("Analyze finished")),
                    MenuItem::separator(),
                    MenuItem::new("Theme: Dark", move || {
                        Cx::current().set_theme_preference(ThemePreference::Dark);
                        set_status("Dark theme");
                    }),
                    MenuItem::new("Theme: Win 7", move || {
                        Cx::current().set_theme_preference(ThemePreference::Windows7);
                        set_status("Win 7 theme");
                    }),
                    MenuItem::new("Theme: Win XP", move || {
                        Cx::current().set_theme_preference(ThemePreference::WindowsXp);
                        set_status("Win XP theme");
                    }),
                ],
            ),
            (
                "Help",
                vec![
                    MenuItem::new("Studio guide", move || set_status("Guide is offline")),
                    MenuItem::new("About Vide Studio", move || about.set(true)),
                ],
            ),
        ]))
        .child(toolbar([
            button("New")
                .on_click(move |_| set_status("New project"))
                .into_any(),
            button("Open")
                .on_click(move |_| set_status("Open is a placeholder"))
                .into_any(),
            button("Save")
                .primary()
                .on_click(move |_| set_status("Saved locally"))
                .into_any(),
            separator().width(1).height(20).into_any(),
            button("Preview")
                .on_click(move |_| set_status("Preview"))
                .into_any(),
            button("Export")
                .on_click(move |_| set_status("Export queued"))
                .into_any(),
            spacer().into_any(),
            badge("Offline").into_any(),
        ]))
        .child(
            row().grow(1).child(sidebar(section)).child(
                column()
                    .grow(1)
                    .padding(16)
                    .gap(12)
                    .child(
                        row()
                            .align(Align::Center)
                            .gap(8)
                            .child(text(move || section.get()).font_size(22).bold())
                            .child(spacer())
                            .child(text_field(query).placeholder("Search").label("Search")),
                    )
                    .child(show(
                        move || section.get() == "Library",
                        move |_| library(selected, status, query),
                    ))
                    .child(show(
                        move || section.get() == "Timeline",
                        move |_| timeline(muted, status),
                    ))
                    .child(show(
                        move || section.get() == "Inspector",
                        move |_| inspector(notes, wifi, notify, volume, density),
                    ))
                    .child(show(
                        move || section.get() == "Effects",
                        |_| effects_panel(),
                    )),
            ),
        )
        .child(status_bar(
            row()
                .gap(12)
                .align(Align::Center)
                .child(text(move || status.get()))
                .child(
                    text("Vide Studio · fake data only")
                        .color(move || Cx::current().theme().colors.muted),
                ),
        ))
        .child(dialog(about, "About Vide Studio", |_| {
            column()
                .gap(8)
                .child(text("A sample desktop shell built with Vide."))
                .child(text("Menus, toolbars and panels use local state only."))
        }))
        .child(dialog(prefs, "Preferences", move |_| {
            column()
                .gap(8)
                .child(checkbox("Enable Wi-Fi", wifi))
                .child(checkbox("Show notifications", notify))
                .child(slider(volume).label("Preview volume"))
        }))
}

fn sidebar(section: Signal<&'static str>) -> impl IntoElement {
    column()
        .width(200)
        .padding(12)
        .gap(4)
        .background(|| Cx::current().theme().colors.surface)
        .child(text("Workspace").bold())
        .children(["Library", "Timeline", "Inspector", "Effects"].map(|name| {
            button(name)
                .subtle()
                .selected(move || section.get() == name)
                .on_click(move |_| section.set(name))
        }))
        .child(spacer())
        .child(group_box(
            "Session",
            column()
                .gap(4)
                .child(text("User: Ada"))
                .child(text("Project: Northwind")),
        ))
}

fn library(
    selected: Signal<&'static str>,
    status: Signal<String>,
    query: Signal<String>,
) -> impl IntoElement {
    column()
        .gap(12)
        .grow(1)
        .child(grid().auto_columns(180).gap(12).child(for_each(
            move || {
                let needle = query.get().to_lowercase();
                PROJECTS
                    .iter()
                    .filter(|&project| {
                        needle.is_empty()
                            || project.title.to_lowercase().contains(&needle)
                            || project.detail.to_lowercase().contains(&needle)
                    })
                    .cloned()
                    .collect::<Vec<_>>()
            },
            |project| project.title,
            move |_, project| {
                let title = project.get().title;
                let detail = project.get().detail;
                context_menu(
                    card(
                        column()
                            .gap(6)
                            .child(text(title).bold())
                            .child(text(detail).color(|| Cx::current().theme().colors.muted))
                            .child(
                                button("Open")
                                    .selected(move || selected.get() == title)
                                    .on_click(move |_| {
                                        selected.set(title);
                                        status.set(format!("Opened {title}"));
                                    }),
                            ),
                    ),
                    vec![
                        MenuItem::new("Open", move || {
                            selected.set(title);
                            status.set(format!("Opened {title}"));
                        }),
                        MenuItem::new("Duplicate", move || {
                            status.set(format!("Duplicated {title}"));
                        }),
                        MenuItem::separator(),
                        MenuItem::new("Remove", move || {
                            status.set(format!("Removed {title} from the shelf"));
                        }),
                    ],
                )
            },
        )))
}

fn timeline(muted: Signal<Vec<bool>>, status: Signal<String>) -> impl IntoElement {
    card(
        column()
            .gap(8)
            .child(text("Sequence").bold())
            .child(for_each(
                move || (0..muted.get().len()).collect::<Vec<_>>(),
                |index| *index,
                move |_, index| {
                    let i = index.get();
                    row()
                        .gap(8)
                        .align(Align::Center)
                        .child(badge(format!("Track {}", i + 1)))
                        .child(progress(0.15 * (i as f32 + 1.0)).grow(1))
                        .child(
                            button(move || {
                                if muted.get().get(i).copied().unwrap_or(false) {
                                    format!("Unmute {}", i + 1)
                                } else {
                                    format!("Mute {}", i + 1)
                                }
                            })
                            .subtle()
                            .on_click(move |_| {
                                muted.update(|flags| {
                                    if let Some(flag) = flags.get_mut(i) {
                                        *flag = !*flag;
                                    }
                                });
                                let silenced = muted.get().get(i).copied().unwrap_or(false);
                                status.set(if silenced {
                                    format!("Muted track {}", i + 1)
                                } else {
                                    format!("Unmuted track {}", i + 1)
                                });
                            }),
                        )
                },
            )),
    )
}

fn inspector(
    notes: Signal<String>,
    wifi: Signal<bool>,
    notify: Signal<bool>,
    volume: Signal<f32>,
    density: Signal<&'static str>,
) -> impl IntoElement {
    column()
        .gap(12)
        .child(group_box(
            "Document",
            column()
                .gap(8)
                .child(text_field(notes).label("Notes"))
                .child(dropdown(density, ["Compact", "Comfortable", "Spacious"]))
                .child(checkbox("Enable Wi-Fi", wifi))
                .child(switch("Notifications", notify))
                .child(slider(volume).label("Volume")),
        ))
        .child(card(text_area(notes).label("Notes detail")))
}

fn effects_panel() -> impl IntoElement {
    row()
        .gap(12)
        .wrap(true)
        .child(card(text("Drop shadow")).shadow(Shadow::drop(
            Rect::new(0.0, 0.0, 0.0, 0.0),
            Color::BLACK.with_alpha(0.4),
        )))
        .child(
            card(text("Soft shadow")).shadow(
                Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.35))
                    .offset(0.0, 0.0)
                    .blur(18.0)
                    .spread(2.0),
            ),
        )
        .child(
            card(text("Inset shadow")).shadow(
                Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::BLACK.with_alpha(0.4))
                    .inset()
                    .offset(0.0, 2.0)
                    .blur(8.0),
            ),
        )
        .child(
            stack()
                .width(220)
                .height(120)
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
                        card(text("Glass"))
                            .background(|| Cx::current().theme().colors.surface.with_alpha(0.4))
                            .backdrop_blur(18.0),
                    ),
                ),
        )
}
