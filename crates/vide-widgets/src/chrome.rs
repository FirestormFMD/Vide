//! Default title bar and the frame drawn for custom decorations.

use vide_core::{
    Cx, Decorations, Element, Insets, IntoElement, WindowControl, column, row, spacer,
};
use vide_scene::{Color, Rect, Shadow};

use crate::button::{ButtonExt, button};
use crate::text::text;

/// A window title bar with a drag region and window buttons.
///
/// Place it at the top of a window that uses
/// [`Decorations::Integrated`](vide_core::Decorations::Integrated) or
/// [`Decorations::Custom`](vide_core::Decorations::Custom). On macOS the
/// system traffic lights stay in integrated mode, so this bar leaves room
/// for them and draws its own buttons only in custom mode.
///
/// ```
/// use vide_core::prelude::*;
/// use vide_widgets::{text, title_bar};
///
/// let page = column().child(title_bar("Notes")).child(text("Hello"));
/// ```
pub fn title_bar(title: impl Into<String>) -> impl IntoElement {
    let title = title.into();
    let on_left = vide_core::ChromeCapabilities::current().controls_on_left;
    row()
        .drag_region()
        .height(36)
        .gap(8)
        .align(vide_core::Align::Center)
        .padding(move || {
            let insets = Cx::current().chrome().safe_insets;
            Insets::new(4.0, 8.0 + insets.right, 4.0, 8.0 + insets.left)
        })
        .background(move || {
            let theme = Cx::current().theme();
            if Cx::current().chrome().focused {
                theme.colors.surface
            } else {
                theme.colors.background
            }
        })
        .child(controls(on_left))
        .child(text(title).color(move || {
            let theme = Cx::current().theme();
            if Cx::current().chrome().focused {
                theme.colors.text
            } else {
                theme.colors.muted
            }
        }))
        .child(spacer())
        .child(controls(!on_left))
}

/// Type name for the default title bar. Build one with [`title_bar`].
pub struct TitleBar;

fn controls(show: bool) -> impl IntoElement {
    vide_core::show(
        move || {
            if !show {
                return false;
            }
            let chrome = Cx::current().chrome();
            match chrome.decorations {
                Decorations::Native => false,
                Decorations::Integrated => {
                    !vide_core::ChromeCapabilities::current().controls_on_left
                }
                Decorations::Custom => true,
            }
        },
        move |_| {
            row()
                .gap(4)
                .child(control("Minimize", WindowControl::Minimize))
                .child(
                    button(move || {
                        if Cx::current().chrome().maximized {
                            "Restore".to_owned()
                        } else {
                            "Maximize".to_owned()
                        }
                    })
                    .subtle()
                    .window_control(WindowControl::Maximize),
                )
                .child(control("Close", WindowControl::Close))
        },
    )
}

fn control(label: &'static str, control: WindowControl) -> Element<crate::button::Button> {
    button(label).subtle().window_control(control)
}

/// Frames `child` when the window draws its own border or shadow.
///
/// Native windows pass the content through. Other modes fill the window
/// background, inset the content by the shadow margin, and draw a border
/// unless the window is maximized or fullscreen.
pub fn chrome_shell(child: impl IntoElement) -> impl IntoElement {
    let child = child.into_element();
    column()
        .fill()
        .background(move || {
            if Cx::current().chrome().shadow_margin > 0.0 {
                Color::TRANSPARENT
            } else {
                Cx::current().theme().colors.background
            }
        })
        .padding(move || Insets::all(Cx::current().chrome().shadow_margin))
        .child(
            column()
                .grow(1)
                .background(move || Cx::current().theme().colors.background)
                .border(
                    move || {
                        let chrome = Cx::current().chrome();
                        if chrome.decorations == Decorations::Native
                            || chrome.maximized
                            || chrome.fullscreen
                        {
                            0.0
                        } else {
                            1.0
                        }
                    },
                    move || Cx::current().theme().colors.line,
                )
                .radius(move || {
                    let chrome = Cx::current().chrome();
                    if chrome.decorations == Decorations::Custom
                        && !chrome.maximized
                        && !chrome.fullscreen
                    {
                        Cx::current().theme().radii.lg
                    } else {
                        0.0
                    }
                })
                .shadow(move || {
                    let chrome = Cx::current().chrome();
                    if chrome.shadow_margin > 0.0 && !chrome.maximized && !chrome.fullscreen {
                        Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::rgba(0, 0, 0, 140))
                            .offset(0.0, 2.0)
                            .blur(chrome.shadow_margin * 2.0)
                    } else {
                        Shadow::new(Rect::new(0.0, 0.0, 0.0, 0.0), Color::TRANSPARENT)
                            .offset(0.0, 0.0)
                            .blur(0.0)
                    }
                })
                .child(child),
        )
}
